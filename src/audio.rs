//! Motor de audio nativo en tiempo real de baja latencia (WASAPI) con:
//! - Prioridad de hilo `TIME_CRITICAL` en Windows para evitar cortes a 64/128 muestras.
//! - Entrada de guitarra + Doble Salida Simultánea:
//!     1) Salida Principal (Monitorización en cascos/altavoces).
//!     2) Salida Virtual / Secundaria (ej. VB-Cable / VoiceMeeter) para enviar la guitarra
//!        ya modulada como micrófono/entrada a cualquier programa (Audacity, OBS, Discord, etc.).
//! - Ring buffers SPSC lock-free sin `Mutex` ni asignaciones de memoria en el hilo de audio.
//! - Remuestreo fraccional automático si entrada, monitor y cable virtual usan distintos Hz.
//! - Grabadora WAV de 32-bit float integrada, reproductor de Backing Tracks y generador de Riff de prueba.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat, SampleRate, Stream, StreamConfig};
use crossbeam_channel::{bounded, Receiver, Sender};
use serde::{Deserialize, Serialize};

use crate::blocks::RackChain;
use crate::presets::generate_test_riff;
use crate::tuner::{ChromaticTuner, TunerReading};

// =====================================================================
// Ring Buffer Estéreo SPSC Lock-Free (100% safe Rust, sin allocs)
// =====================================================================
pub struct StereoRing {
    buf_l: Box<[AtomicU32]>,
    buf_r: Box<[AtomicU32]>,
    capacity: usize,
    mask: usize,
    write_pos: AtomicUsize,
    read_pos: AtomicUsize,
}

impl StereoRing {
    pub fn new_pow2(pow2_capacity: usize) -> Self {
        let cap = pow2_capacity.next_power_of_two().max(256);
        let mut vl = Vec::with_capacity(cap);
        let mut vr = Vec::with_capacity(cap);
        for _ in 0..cap {
            vl.push(AtomicU32::new(0));
            vr.push(AtomicU32::new(0));
        }
        Self {
            buf_l: vl.into_boxed_slice(),
            buf_r: vr.into_boxed_slice(),
            capacity: cap,
            mask: cap - 1,
            write_pos: AtomicUsize::new(0),
            read_pos: AtomicUsize::new(0),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        let w = self.write_pos.load(Ordering::Acquire);
        let r = self.read_pos.load(Ordering::Acquire);
        w.wrapping_sub(r)
    }

    #[inline]
    pub fn push(&self, l: f32, r: f32) -> bool {
        let w = self.write_pos.load(Ordering::Relaxed);
        let rd = self.read_pos.load(Ordering::Acquire);
        if w.wrapping_sub(rd) >= self.capacity {
            return false;
        }
        let idx = w & self.mask;
        self.buf_l[idx].store(l.to_bits(), Ordering::Relaxed);
        self.buf_r[idx].store(r.to_bits(), Ordering::Relaxed);
        self.write_pos.store(w.wrapping_add(1), Ordering::Release);
        true
    }

    #[inline]
    pub fn pop(&self) -> Option<(f32, f32)> {
        let rd = self.read_pos.load(Ordering::Relaxed);
        let w = self.write_pos.load(Ordering::Acquire);
        if rd == w {
            return None;
        }
        let idx = rd & self.mask;
        let l = f32::from_bits(self.buf_l[idx].load(Ordering::Relaxed));
        let r = f32::from_bits(self.buf_r[idx].load(Ordering::Relaxed));
        self.read_pos.store(rd.wrapping_add(1), Ordering::Release);
        Some((l, r))
    }

    /// Si hay acumulación por deriva de reloj, descarta muestras antiguas manteniendo `keep` frames.
    #[inline]
    pub fn skip_to_keep(&self, keep: usize) {
        let w = self.write_pos.load(Ordering::Acquire);
        let rd = self.read_pos.load(Ordering::Relaxed);
        let avail = w.wrapping_sub(rd);
        if avail > keep {
            let advance = avail - keep;
            self.read_pos
                .store(rd.wrapping_add(advance), Ordering::Release);
        }
    }

    pub fn clear(&self) {
        let w = self.write_pos.load(Ordering::Acquire);
        self.read_pos.store(w, Ordering::Release);
    }
}

/// Remuestreador lineal de baja latencia sobre `StereoRing`.
struct RingResampler {
    prev: (f32, f32),
    curr: (f32, f32),
    phase: f64,
}

impl Default for RingResampler {
    fn default() -> Self {
        Self {
            prev: (0.0, 0.0),
            curr: (0.0, 0.0),
            phase: 0.0,
        }
    }
}

impl RingResampler {
    #[inline]
    fn next_frame(&mut self, ring: &StereoRing, src_sr: u32, dst_sr: u32) -> (f32, f32) {
        if src_sr == dst_sr || src_sr == 0 || dst_sr == 0 {
            if let Some(s) = ring.pop() {
                self.curr = s;
                s
            } else {
                // Decaimiento suave a cero en caso de underrun puntual para evitar chasquidos
                self.curr.0 *= 0.92;
                self.curr.1 *= 0.92;
                self.curr
            }
        } else {
            let step = src_sr as f64 / dst_sr as f64;
            while self.phase >= 1.0 {
                self.phase -= 1.0;
                self.prev = self.curr;
                if let Some(s) = ring.pop() {
                    self.curr = s;
                } else {
                    self.curr.0 *= 0.92;
                    self.curr.1 *= 0.92;
                }
            }
            let f = self.phase as f32;
            let l = self.prev.0 + (self.curr.0 - self.prev.0) * f;
            let r = self.prev.1 + (self.curr.1 - self.prev.1) * f;
            self.phase += step;
            (l, r)
        }
    }
}

// =====================================================================
// Prioridad de hilo en tiempo real en Windows
// =====================================================================
#[inline]
fn boost_audio_thread_once() {
    thread_local! {
        static BOOSTED: Cell<bool> = const { Cell::new(false) };
    }
    BOOSTED.with(|b| {
        if !b.get() {
            b.set(true);
            #[cfg(windows)]
            unsafe {
                use windows_sys::Win32::System::Threading::{
                    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
                };
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            }
        }
    });
}

// =====================================================================
// Tipos públicos para configuración, dispositivos y telemetría
// =====================================================================
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub is_virtual: bool,
    pub is_guitar_hint: bool,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioDeviceList {
    pub inputs: Vec<AudioDeviceInfo>,
    pub outputs: Vec<AudioDeviceInfo>,
    pub has_virtual_cable: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioRoutingConfig {
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub virtual_output_device: Option<String>,
    pub virtual_enabled: bool,
    pub virtual_include_backing: bool,
    /// Tamaño de búfer objetivo en muestras: 0 = Auto (mínima del sistema), o 64, 128, 256, 512.
    pub buffer_size: u32,
}

impl Default for AudioRoutingConfig {
    fn default() -> Self {
        Self {
            input_device: None,
            output_device: None,
            virtual_output_device: None,
            virtual_enabled: false,
            virtual_include_backing: false,
            buffer_size: 128,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct AudioTelemetry {
    pub running: bool,
    pub sample_rate: u32,
    pub active_buffer_frames: u32,
    pub estimated_latency_ms: f32,
    pub in_peak: f32,
    pub out_peak_l: f32,
    pub out_peak_r: f32,
    pub clipped: bool,
    pub virtual_active: bool,
    pub is_recording: bool,
    pub record_seconds: f32,
    pub last_recording_path: Option<String>,
    pub test_riff_playing: bool,
    pub backing_loaded: Option<String>,
    pub backing_playing: bool,
    pub backing_loop: bool,
    pub backing_pos_sec: f32,
    pub backing_dur_sec: f32,
    pub tuner: TunerReading,
    pub status_error: Option<String>,
}

pub enum RtCommand {
    SwapChain(Box<RackChain>),
    SetHeader {
        in_sel: u8,
        in_gain_db: f64,
        out_vol_db: f64,
        tuner_mute: bool,
        bypass_all: bool,
    },
    SetBypass {
        uid: u64,
        on: bool,
    },
    SetParam {
        uid: u64,
        param_idx: usize,
        value: f64,
    },
    TriggerTestRiff(Vec<f32>),
    StopTestRiff,
    LoadBacking {
        samples_l: Vec<f32>,
        samples_r: Vec<f32>,
    },
    SetBackingState {
        playing: bool,
        looping: bool,
        volume: f32,
    },
    SeekBacking(usize),
}

struct SharedAtomics {
    in_peak: AtomicU32,
    out_peak_l: AtomicU32,
    out_peak_r: AtomicU32,
    clipped: AtomicBool,
    callback_frames: AtomicU32,
    in_srate: AtomicU32,
    out1_srate: AtomicU32,
    out2_srate: AtomicU32,
    virtual_enabled: AtomicBool,
    virtual_include_backing: AtomicBool,
    is_recording: AtomicBool,
    recorded_frames: AtomicU64,
    test_riff_playing: AtomicBool,
    backing_playing: AtomicBool,
    backing_loop: AtomicBool,
    backing_pos_frames: AtomicUsize,
    backing_len_frames: AtomicUsize,
}

impl Default for SharedAtomics {
    fn default() -> Self {
        Self {
            in_peak: AtomicU32::new(0),
            out_peak_l: AtomicU32::new(0),
            out_peak_r: AtomicU32::new(0),
            clipped: AtomicBool::new(false),
            callback_frames: AtomicU32::new(0),
            in_srate: AtomicU32::new(48000),
            out1_srate: AtomicU32::new(48000),
            out2_srate: AtomicU32::new(48000),
            virtual_enabled: AtomicBool::new(false),
            virtual_include_backing: AtomicBool::new(false),
            is_recording: AtomicBool::new(false),
            recorded_frames: AtomicU64::new(0),
            test_riff_playing: AtomicBool::new(false),
            backing_playing: AtomicBool::new(false),
            backing_loop: AtomicBool::new(true),
            backing_pos_frames: AtomicUsize::new(0),
            backing_len_frames: AtomicUsize::new(0),
        }
    }
}

#[inline]
fn atomic_max_f32(atom: &AtomicU32, val: f32) {
    let mut cur = atom.load(Ordering::Relaxed);
    loop {
        let cur_f = f32::from_bits(cur);
        if val <= cur_f {
            break;
        }
        match atom.compare_exchange_weak(cur, val.to_bits(), Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(actual) => cur = actual,
        }
    }
}

fn is_virtual_name(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("cable")
        || low.contains("vb-audio")
        || low.contains("voicemeeter")
        || low.contains("virtual audio")
        || low.contains("vac ")
        || low.contains("blackhole")
        || low.contains("soundflower")
        || low.contains("loopback")
        || low.contains("null")
        || low.contains("tonerack")
}

fn is_guitar_interface_name(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("usb audio codec")
        || low.contains("guitar")
        || low.contains("focusrite")
        || low.contains("scarlett")
        || low.contains("behringer")
        || low.contains("umc")
        || low.contains("steinberg")
        || low.contains("audient")
        || low.contains("presonus")
        || low.contains("audiobox")
        || low.contains("m-audio")
        || low.contains("volt")
        || low.contains("line 6")
        || low.contains("ik multimedia")
        || low.contains("irig")
}

pub fn enumerate_devices() -> AudioDeviceList {
    let host = cpal::default_host();
    let def_in = host
        .default_input_device()
        .and_then(|d| d.name().ok())
        .unwrap_or_default();
    let def_out = host
        .default_output_device()
        .and_then(|d| d.name().ok())
        .unwrap_or_default();

    let mut inputs = Vec::new();
    if let Ok(devs) = host.input_devices() {
        for d in devs {
            if let Ok(name) = d.name() {
                let (sr, ch) = d
                    .default_input_config()
                    .map(|c| (c.sample_rate().0, c.channels()))
                    .unwrap_or((48000, 1));
                inputs.push(AudioDeviceInfo {
                    is_default: name == def_in,
                    is_virtual: is_virtual_name(&name),
                    is_guitar_hint: is_guitar_interface_name(&name),
                    name,
                    sample_rate: sr,
                    channels: ch,
                });
            }
        }
    }

    let mut outputs = Vec::new();
    let mut has_virtual_cable = false;
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            if let Ok(name) = d.name() {
                let is_virt = is_virtual_name(&name);
                if is_virt {
                    has_virtual_cable = true;
                }
                let (sr, ch) = d
                    .default_output_config()
                    .map(|c| (c.sample_rate().0, c.channels()))
                    .unwrap_or((48000, 2));
                outputs.push(AudioDeviceInfo {
                    is_default: name == def_out,
                    is_virtual: is_virt,
                    is_guitar_hint: is_guitar_interface_name(&name),
                    name,
                    sample_rate: sr,
                    channels: ch,
                });
            }
        }
    }

    AudioDeviceList {
        inputs,
        outputs,
        has_virtual_cable,
    }
}

/// Elige una configuración inteligente inicial para el usuario (detectando su interfaz USB de guitarra y cable virtual si existe).
pub fn smart_default_routing() -> AudioRoutingConfig {
    let list = enumerate_devices();
    let input_device = list
        .inputs
        .iter()
        .find(|d| d.is_guitar_hint)
        .or_else(|| list.inputs.iter().find(|d| d.is_default && !d.is_virtual))
        .or_else(|| list.inputs.first())
        .map(|d| d.name.clone());

    let output_device = list
        .outputs
        .iter()
        .find(|d| d.is_default && !d.is_virtual)
        .or_else(|| list.outputs.iter().find(|d| !d.is_virtual))
        .or_else(|| list.outputs.first())
        .map(|d| d.name.clone());

    let virtual_output_device = list
        .outputs
        .iter()
        .find(|d| d.is_virtual)
        .map(|d| d.name.clone());

    let virtual_enabled = virtual_output_device.is_some();

    AudioRoutingConfig {
        input_device,
        output_device,
        virtual_output_device,
        virtual_enabled,
        virtual_include_backing: false,
        buffer_size: 128,
    }
}

// =====================================================================
// Motor principal de Audio (AudioEngine)
// =====================================================================
enum WorkerCmd {
    StartRecording(PathBuf, u32),
    StopRecording,
    Shutdown,
}

pub struct AudioEngine {
    routing: AudioRoutingConfig,
    atomics: Arc<SharedAtomics>,
    input_ring: Arc<StereoRing>,
    virtual_ring: Arc<StereoRing>,
    tuner_ring: Arc<StereoRing>,
    record_ring: Arc<StereoRing>,

    cmd_tx: Option<Sender<RtCommand>>,
    garbage_rx: Option<Receiver<Box<RackChain>>>,

    worker_tx: Option<Sender<WorkerCmd>>,
    worker_handle: Option<JoinHandle<()>>,
    shared_tuner: Arc<std::sync::Mutex<TunerReading>>,
    last_recording_path: Arc<std::sync::Mutex<Option<String>>>,

    in_stream: Option<Stream>,
    out1_stream: Option<Stream>,
    out2_stream: Option<Stream>,

    backing_name: Option<String>,
    backing_volume: f32,
    backing_cache: Option<(u32, Vec<f32>, Vec<f32>)>, // (raw_sr, l, r)
    status_error: Option<String>,
    last_meter_decay: Instant,
}

impl AudioEngine {
    pub fn new(routing: AudioRoutingConfig) -> Self {
        let atomics = Arc::new(SharedAtomics::default());
        let input_ring = Arc::new(StereoRing::new_pow2(16384));
        let virtual_ring = Arc::new(StereoRing::new_pow2(16384));
        let tuner_ring = Arc::new(StereoRing::new_pow2(16384));
        let record_ring = Arc::new(StereoRing::new_pow2(65536));

        let shared_tuner = Arc::new(std::sync::Mutex::new(TunerReading::default()));
        let last_recording_path = Arc::new(std::sync::Mutex::new(None));

        let (worker_tx, worker_rx) = bounded::<WorkerCmd>(32);
        let worker_handle = Self::spawn_background_worker(
            worker_rx,
            Arc::clone(&atomics),
            Arc::clone(&tuner_ring),
            Arc::clone(&record_ring),
            Arc::clone(&shared_tuner),
            Arc::clone(&last_recording_path),
        );

        Self {
            routing,
            atomics,
            input_ring,
            virtual_ring,
            tuner_ring,
            record_ring,
            cmd_tx: None,
            garbage_rx: None,
            worker_tx: Some(worker_tx),
            worker_handle: Some(worker_handle),
            shared_tuner,
            last_recording_path,
            in_stream: None,
            out1_stream: None,
            out2_stream: None,
            backing_name: None,
            backing_volume: 0.75,
            backing_cache: None,
            status_error: None,
            last_meter_decay: Instant::now(),
        }
    }

    fn spawn_background_worker(
        rx: Receiver<WorkerCmd>,
        atomics: Arc<SharedAtomics>,
        tuner_ring: Arc<StereoRing>,
        record_ring: Arc<StereoRing>,
        shared_tuner: Arc<std::sync::Mutex<TunerReading>>,
        last_rec_path: Arc<std::sync::Mutex<Option<String>>>,
    ) -> JoinHandle<()> {
        thread::spawn(move || {
            let mut current_sr = 48000u32;
            let mut tuner = ChromaticTuner::new(current_sr);
            let mut wav_writer: Option<hound::WavWriter<std::io::BufWriter<fs::File>>> = None;

            loop {
                // Procesar comandos de grabación / cierre
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        WorkerCmd::StartRecording(path, sr) => {
                            if let Some(w) = wav_writer.take() {
                                let _ = w.finalize();
                            }
                            record_ring.clear();
                            let spec = hound::WavSpec {
                                channels: 2,
                                sample_rate: sr,
                                bits_per_sample: 32,
                                sample_format: hound::SampleFormat::Float,
                            };
                            if let Some(parent) = path.parent() {
                                let _ = fs::create_dir_all(parent);
                            }
                            match hound::WavWriter::create(&path, spec) {
                                Ok(w) => {
                                    wav_writer = Some(w);
                                    atomics.recorded_frames.store(0, Ordering::Relaxed);
                                    atomics.is_recording.store(true, Ordering::Release);
                                    if let Ok(mut lp) = last_rec_path.lock() {
                                        *lp = Some(path.to_string_lossy().to_string());
                                    }
                                }
                                Err(_) => {
                                    atomics.is_recording.store(false, Ordering::Release);
                                }
                            }
                        }
                        WorkerCmd::StopRecording => {
                            atomics.is_recording.store(false, Ordering::Release);
                            while let Some((l, r)) = record_ring.pop() {
                                if let Some(w) = &mut wav_writer {
                                    let _ = w.write_sample(l);
                                    let _ = w.write_sample(r);
                                }
                            }
                            if let Some(w) = wav_writer.take() {
                                let _ = w.finalize();
                            }
                        }
                        WorkerCmd::Shutdown => {
                            atomics.is_recording.store(false, Ordering::Release);
                            if let Some(w) = wav_writer.take() {
                                let _ = w.finalize();
                            }
                            return;
                        }
                    }
                }

                // Actualizar sample rate del afinador si cambió el dispositivo
                let sr_now = atomics.out1_srate.load(Ordering::Relaxed);
                if sr_now > 0 && sr_now != current_sr {
                    current_sr = sr_now;
                    tuner.set_sample_rate(current_sr);
                }

                // Alimentar afinador cromático fuera del hilo de audio en tiempo real
                let mut fed_tuner = false;
                while let Some((dry, _)) = tuner_ring.pop() {
                    tuner.push_sample(dry);
                    fed_tuner = true;
                }
                if fed_tuner {
                    if let Ok(mut guard) = shared_tuner.lock() {
                        *guard = tuner.reading();
                    }
                }

                // Volcar muestras de grabación a disco
                if let Some(w) = &mut wav_writer {
                    let mut count = 0u64;
                    while let Some((l, r)) = record_ring.pop() {
                        let _ = w.write_sample(l);
                        let _ = w.write_sample(r);
                        count += 1;
                    }
                    if count > 0 {
                        atomics.recorded_frames.fetch_add(count, Ordering::Relaxed);
                    }
                } else {
                    record_ring.clear();
                }

                thread::sleep(Duration::from_millis(12));
            }
        })
    }

    pub fn routing(&self) -> &AudioRoutingConfig {
        &self.routing
    }

    pub fn sample_rate(&self) -> f64 {
        let sr = self.atomics.out1_srate.load(Ordering::Relaxed);
        if sr == 0 {
            48000.0
        } else {
            sr as f64
        }
    }

    /// Inicia o reinicia los flujos de audio con la configuración actual y una cadena inicial `RackChain`.
    pub fn start(&mut self, build_chain_for_sr: impl FnOnce(f64) -> RackChain) {
        self.stop_streams();
        self.status_error = None;
        self.input_ring.clear();
        self.virtual_ring.clear();
        self.tuner_ring.clear();

        let host = cpal::default_host();

        // 1) Localizar Salida Principal (obligatoria para mover el reloj DSP)
        let out1_dev = self
            .routing
            .output_device
            .as_ref()
            .and_then(|wanted| {
                host.output_devices()
                    .ok()?
                    .find(|d| d.name().ok().as_deref() == Some(wanted.as_str()))
            })
            .or_else(|| host.default_output_device());

        let Some(out1_dev) = out1_dev else {
            self.status_error =
                Some("No se encontró ningún dispositivo de salida de audio en Windows.".into());
            return;
        };

        let Ok(out1_sup) = out1_dev.default_output_config() else {
            self.status_error =
                Some("No se pudo obtener la configuración del dispositivo de salida.".into());
            return;
        };

        let out1_sr = out1_sup.sample_rate().0;
        let out1_ch = out1_sup.channels() as usize;
        let out1_fmt = out1_sup.sample_format();
        self.atomics.out1_srate.store(out1_sr, Ordering::Relaxed);

        let target_buf = self.routing.buffer_size;
        let desired_buf = if target_buf >= 32 {
            BufferSize::Fixed(target_buf)
        } else {
            BufferSize::Default
        };

        // 2) Abrir Entrada de Guitarra (si existe y está seleccionada)
        if let Some(in_name) = &self.routing.input_device {
            if !in_name.is_empty() && in_name != "__none__" {
                let in_dev = host
                    .input_devices()
                    .ok()
                    .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(in_name)));
                if let Some(dev) = in_dev {
                    if let Ok(in_sup) = dev.default_input_config() {
                        let in_sr = in_sup.sample_rate().0;
                        let in_ch = in_sup.channels() as usize;
                        let in_fmt = in_sup.sample_format();
                        self.atomics.in_srate.store(in_sr, Ordering::Relaxed);

                        match Self::build_input_stream_with_fallback(
                            &dev,
                            in_sr,
                            in_sup.channels(),
                            in_fmt,
                            desired_buf,
                            Arc::clone(&self.input_ring),
                            in_ch,
                        ) {
                            Ok(st) => {
                                let _ = st.play();
                                self.in_stream = Some(st);
                            }
                            Err(e) => {
                                self.status_error = Some(format!(
                                    "Aviso al abrir entrada '{}': {}",
                                    in_name, e
                                ));
                            }
                        }
                    }
                }
            }
        }

        // 3) Abrir Salida Virtual / Secundaria (ej. VB-Cable para enviar guitarra modulada a otros programas)
        let mut virt_opened = false;
        let out1_actual_name = out1_dev.name().unwrap_or_default();
        if self.routing.virtual_enabled {
            if let Some(virt_name) = &self.routing.virtual_output_device {
                if !virt_name.is_empty() && virt_name != &out1_actual_name {
                    let virt_dev = host.output_devices().ok().and_then(|mut it| {
                        it.find(|d| d.name().ok().as_deref() == Some(virt_name.as_str()))
                    });
                    if let Some(vdev) = virt_dev {
                        if let Ok(vsup) = vdev.default_output_config() {
                            let vsr = vsup.sample_rate().0;
                            let vch = vsup.channels() as usize;
                            let vfmt = vsup.sample_format();
                            self.atomics.out2_srate.store(vsr, Ordering::Relaxed);

                            match Self::build_virtual_output_with_fallback(
                                &vdev,
                                vsr,
                                vsup.channels(),
                                vfmt,
                                desired_buf,
                                Arc::clone(&self.virtual_ring),
                                Arc::clone(&self.atomics),
                                vch,
                                target_buf.max(256) as usize,
                            ) {
                                Ok(vst) => {
                                    let _ = vst.play();
                                    self.out2_stream = Some(vst);
                                    virt_opened = true;
                                }
                                Err(e) => {
                                    self.status_error = Some(format!(
                                        "No se pudo abrir Salida Virtual '{}': {}",
                                        virt_name, e
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        self.atomics
            .virtual_enabled
            .store(virt_opened, Ordering::Release);
        self.atomics.virtual_include_backing.store(
            self.routing.virtual_include_backing,
            Ordering::Release,
        );

        // 4) Construir canales lock-free y cadena DSP a `out1_sr`
        let (cmd_tx, cmd_rx) = bounded::<RtCommand>(512);
        let (garbage_tx, garbage_rx) = bounded::<Box<RackChain>>(32);
        let chain = Box::new(build_chain_for_sr(out1_sr as f64));

        // Re-enviar backing track remuestreado si había uno cargado
        if let Some((raw_sr, ref raw_l, ref raw_r)) = self.backing_cache {
            let (rl, rr) = resample_buffer_stereo(raw_l, raw_r, raw_sr, out1_sr);
            self.atomics
                .backing_len_frames
                .store(rl.len(), Ordering::Relaxed);
            let _ = cmd_tx.try_send(RtCommand::LoadBacking {
                samples_l: rl,
                samples_r: rr,
            });
            let _ = cmd_tx.try_send(RtCommand::SetBackingState {
                playing: self.atomics.backing_playing.load(Ordering::Relaxed),
                looping: self.atomics.backing_loop.load(Ordering::Relaxed),
                volume: self.backing_volume,
            });
        }

        match Self::build_primary_output_with_fallback(
            &out1_dev,
            out1_sr,
            out1_sup.channels(),
            out1_fmt,
            desired_buf,
            chain,
            cmd_rx,
            garbage_tx,
            Arc::clone(&self.input_ring),
            Arc::clone(&self.virtual_ring),
            Arc::clone(&self.tuner_ring),
            Arc::clone(&self.record_ring),
            Arc::clone(&self.atomics),
            out1_ch,
            target_buf.max(128) as usize,
        ) {
            Ok(st) => {
                let _ = st.play();
                self.out1_stream = Some(st);
                self.cmd_tx = Some(cmd_tx);
                self.garbage_rx = Some(garbage_rx);
            }
            Err(e) => {
                self.status_error =
                    Some(format!("Error al iniciar salida principal de audio: {}", e));
            }
        }
    }

    pub fn update_routing(
        &mut self,
        new_routing: AudioRoutingConfig,
        build_chain_for_sr: impl FnOnce(f64) -> RackChain,
    ) {
        self.routing = new_routing;
        self.start(build_chain_for_sr);
    }

    pub fn send_cmd(&mut self, cmd: RtCommand) {
        // Recolectar basura de cadenas antiguas fuera del hilo de audio
        if let Some(rx) = &self.garbage_rx {
            while rx.try_recv().is_ok() {}
        }
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.try_send(cmd);
        }
    }

    pub fn trigger_test_riff(&mut self) {
        let sr = self.sample_rate() as u32;
        let riff = generate_test_riff(sr);
        self.send_cmd(RtCommand::TriggerTestRiff(riff));
    }

    pub fn stop_test_riff(&mut self) {
        self.send_cmd(RtCommand::StopTestRiff);
    }

    pub fn start_recording(&self, dir: &Path) -> PathBuf {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let filename = format!("ToneRack_{}.wav", ts);
        let path = dir.join(filename);
        let sr = self.sample_rate() as u32;
        if let Some(tx) = &self.worker_tx {
            let _ = tx.send(WorkerCmd::StartRecording(path.clone(), sr));
        }
        path
    }

    pub fn stop_recording(&self) {
        if let Some(tx) = &self.worker_tx {
            let _ = tx.send(WorkerCmd::StopRecording);
        }
    }

    pub fn load_backing_wav(&mut self, path: &Path) -> Result<String, String> {
        let mut reader = hound::WavReader::open(path)
            .map_err(|e| format!("No se pudo leer el archivo WAV: {}", e))?;
        let spec = reader.spec();
        let ch = spec.channels.max(1) as usize;
        let raw_sr = spec.sample_rate;

        let floats: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => reader
                .samples::<f32>()
                .map(|s| s.unwrap_or(0.0))
                .collect(),
            hound::SampleFormat::Int => {
                let max_val = ((1i64 << (spec.bits_per_sample.saturating_sub(1))) as f32).max(1.0);
                reader
                    .samples::<i32>()
                    .map(|s| s.unwrap_or(0) as f32 / max_val)
                    .collect()
            }
        };

        let frames = floats.len() / ch;
        let mut raw_l = Vec::with_capacity(frames);
        let mut raw_r = Vec::with_capacity(frames);
        for f in 0..frames {
            let l = floats[f * ch];
            let r = if ch > 1 { floats[f * ch + 1] } else { l };
            raw_l.push(l);
            raw_r.push(r);
        }

        let out_sr = self.sample_rate() as u32;
        let (rl, rr) = resample_buffer_stereo(&raw_l, &raw_r, raw_sr, out_sr);
        let len = rl.len();

        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Backing Track.wav".into());
        self.backing_name = Some(name.clone());
        self.backing_cache = Some((raw_sr, raw_l, raw_r));
        self.atomics.backing_len_frames.store(len, Ordering::Relaxed);
        self.atomics.backing_pos_frames.store(0, Ordering::Relaxed);

        self.send_cmd(RtCommand::LoadBacking {
            samples_l: rl,
            samples_r: rr,
        });
        let looping = self.atomics.backing_loop.load(Ordering::Relaxed);
        self.atomics.backing_playing.store(true, Ordering::Relaxed);
        self.send_cmd(RtCommand::SetBackingState {
            playing: true,
            looping,
            volume: self.backing_volume,
        });
        Ok(name)
    }

    pub fn set_backing_controls(&mut self, playing: bool, looping: bool, volume: f32) {
        self.backing_volume = volume.clamp(0.0, 2.0);
        self.atomics
            .backing_playing
            .store(playing, Ordering::Relaxed);
        self.atomics.backing_loop.store(looping, Ordering::Relaxed);
        self.send_cmd(RtCommand::SetBackingState {
            playing,
            looping,
            volume: self.backing_volume,
        });
    }

    pub fn rewind_backing(&mut self) {
        self.atomics.backing_pos_frames.store(0, Ordering::Relaxed);
        self.send_cmd(RtCommand::SeekBacking(0));
    }

    pub fn clear_clip(&self) {
        self.atomics.clipped.store(false, Ordering::Relaxed);
    }

    pub fn telemetry(&mut self) -> AudioTelemetry {
        if let Some(rx) = &self.garbage_rx {
            while rx.try_recv().is_ok() {}
        }

        let dt = self.last_meter_decay.elapsed().as_secs_f32().min(0.25);
        self.last_meter_decay = Instant::now();
        let decay = (-dt / 0.18).exp();

        let take_decay = |atom: &AtomicU32| -> f32 {
            let cur = f32::from_bits(atom.load(Ordering::Relaxed));
            let next = if cur < 0.00005 { 0.0 } else { cur * decay };
            atom.store(next.to_bits(), Ordering::Relaxed);
            cur
        };

        let in_peak = take_decay(&self.atomics.in_peak);
        let out_peak_l = take_decay(&self.atomics.out_peak_l);
        let out_peak_r = take_decay(&self.atomics.out_peak_r);

        let sr = self.atomics.out1_srate.load(Ordering::Relaxed).max(1);
        let cb_frames = self.atomics.callback_frames.load(Ordering::Relaxed);
        let has_in = self.in_stream.is_some();
        // Latencia estimada ida y vuelta: búfer salida + cola entrada
        let in_queue = if has_in {
            self.input_ring.len() as u32
        } else {
            0
        };
        let total_frames = cb_frames + in_queue.min(cb_frames * 3 + 256);
        let latency_ms = (total_frames as f32 / sr as f32) * 1000.0;

        let rec_frames = self.atomics.recorded_frames.load(Ordering::Relaxed);
        let rec_sec = rec_frames as f32 / sr as f32;

        let b_pos = self.atomics.backing_pos_frames.load(Ordering::Relaxed);
        let b_len = self.atomics.backing_len_frames.load(Ordering::Relaxed);

        let tuner = self
            .shared_tuner
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let last_rec = self
            .last_recording_path
            .lock()
            .map(|g| g.clone())
            .unwrap_or(None);

        AudioTelemetry {
            running: self.out1_stream.is_some(),
            sample_rate: sr,
            active_buffer_frames: cb_frames,
            estimated_latency_ms: latency_ms,
            in_peak,
            out_peak_l,
            out_peak_r,
            clipped: self.atomics.clipped.load(Ordering::Relaxed),
            virtual_active: self.atomics.virtual_enabled.load(Ordering::Relaxed),
            is_recording: self.atomics.is_recording.load(Ordering::Relaxed),
            record_seconds: rec_sec,
            last_recording_path: last_rec,
            test_riff_playing: self.atomics.test_riff_playing.load(Ordering::Relaxed),
            backing_loaded: self.backing_name.clone(),
            backing_playing: self.atomics.backing_playing.load(Ordering::Relaxed),
            backing_loop: self.atomics.backing_loop.load(Ordering::Relaxed),
            backing_pos_sec: b_pos as f32 / sr as f32,
            backing_dur_sec: b_len as f32 / sr as f32,
            tuner,
            status_error: self.status_error.clone(),
        }
    }

    fn stop_streams(&mut self) {
        self.cmd_tx = None;
        self.in_stream = None;
        self.out1_stream = None;
        self.out2_stream = None;
        if let Some(rx) = self.garbage_rx.take() {
            while rx.try_recv().is_ok() {}
        }
    }

    // -----------------------------------------------------------------
    // Constructores de Stream con fallback automático BufferSize::Fixed -> Default
    // -----------------------------------------------------------------
    fn build_input_stream_with_fallback(
        dev: &cpal::Device,
        sr: u32,
        channels: u16,
        fmt: SampleFormat,
        desired_buf: BufferSize,
        ring: Arc<StereoRing>,
        ch_usize: usize,
    ) -> Result<Stream, String> {
        let try_cfg = |bsize: BufferSize| -> Result<Stream, cpal::BuildStreamError> {
            let cfg = StreamConfig {
                channels,
                sample_rate: SampleRate(sr),
                buffer_size: bsize,
            };
            let ring_cl = Arc::clone(&ring);
            let err_fn = |_err| {};
            match fmt {
                SampleFormat::F32 => dev.build_input_stream(
                    &cfg,
                    move |data: &[f32], _| {
                        boost_audio_thread_once();
                        push_interleaved_f32(data, ch_usize, &ring_cl);
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => dev.build_input_stream(
                    &cfg,
                    move |data: &[i16], _| {
                        boost_audio_thread_once();
                        for frame in data.chunks(ch_usize.max(1)) {
                            let l = frame[0] as f32 / 32768.0;
                            let r = if frame.len() > 1 {
                                frame[1] as f32 / 32768.0
                            } else {
                                l
                            };
                            let _ = ring_cl.push(l, r);
                        }
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::U16 => dev.build_input_stream(
                    &cfg,
                    move |data: &[u16], _| {
                        boost_audio_thread_once();
                        for frame in data.chunks(ch_usize.max(1)) {
                            let l = (frame[0] as f32 - 32768.0) / 32768.0;
                            let r = if frame.len() > 1 {
                                (frame[1] as f32 - 32768.0) / 32768.0
                            } else {
                                l
                            };
                            let _ = ring_cl.push(l, r);
                        }
                    },
                    err_fn,
                    None,
                ),
                _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
            }
        };

        match try_cfg(desired_buf) {
            Ok(s) => Ok(s),
            Err(_) if desired_buf != BufferSize::Default => {
                try_cfg(BufferSize::Default).map_err(|e| e.to_string())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_virtual_output_with_fallback(
        dev: &cpal::Device,
        sr: u32,
        channels: u16,
        fmt: SampleFormat,
        desired_buf: BufferSize,
        ring: Arc<StereoRing>,
        atomics: Arc<SharedAtomics>,
        ch_usize: usize,
        target_keep: usize,
    ) -> Result<Stream, String> {
        let try_cfg = |bsize: BufferSize| -> Result<Stream, cpal::BuildStreamError> {
            let cfg = StreamConfig {
                channels,
                sample_rate: SampleRate(sr),
                buffer_size: bsize,
            };
            let ring_cl = Arc::clone(&ring);
            let atom_cl = Arc::clone(&atomics);
            let mut resampler = RingResampler::default();
            let err_fn = |_err| {};

            match fmt {
                SampleFormat::F32 => dev.build_output_stream(
                    &cfg,
                    move |out: &mut [f32], _| {
                        boost_audio_thread_once();
                        let frames = out.len() / ch_usize.max(1);
                        let src_sr = atom_cl.out1_srate.load(Ordering::Relaxed);
                        let max_allow = (target_keep * 3).max(frames * 3 + 256);
                        if ring_cl.len() > max_allow {
                            ring_cl.skip_to_keep((target_keep + frames).max(128));
                        }
                        for frame in out.chunks_mut(ch_usize.max(1)) {
                            let (l, r) = resampler.next_frame(&ring_cl, src_sr, sr);
                            frame[0] = l;
                            if frame.len() > 1 {
                                frame[1] = r;
                                for extra in &mut frame[2..] {
                                    *extra = 0.0;
                                }
                            }
                        }
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => dev.build_output_stream(
                    &cfg,
                    move |out: &mut [i16], _| {
                        boost_audio_thread_once();
                        let frames = out.len() / ch_usize.max(1);
                        let src_sr = atom_cl.out1_srate.load(Ordering::Relaxed);
                        let max_allow = (target_keep * 3).max(frames * 3 + 256);
                        if ring_cl.len() > max_allow {
                            ring_cl.skip_to_keep((target_keep + frames).max(128));
                        }
                        for frame in out.chunks_mut(ch_usize.max(1)) {
                            let (l, r) = resampler.next_frame(&ring_cl, src_sr, sr);
                            frame[0] = (l.clamp(-1.0, 1.0) * 32767.0) as i16;
                            if frame.len() > 1 {
                                frame[1] = (r.clamp(-1.0, 1.0) * 32767.0) as i16;
                                for extra in &mut frame[2..] {
                                    *extra = 0;
                                }
                            }
                        }
                    },
                    err_fn,
                    None,
                ),
                _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
            }
        };

        match try_cfg(desired_buf) {
            Ok(s) => Ok(s),
            Err(_) if desired_buf != BufferSize::Default => {
                try_cfg(BufferSize::Default).map_err(|e| e.to_string())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_primary_output_with_fallback(
        dev: &cpal::Device,
        sr: u32,
        channels: u16,
        fmt: SampleFormat,
        desired_buf: BufferSize,
        initial_chain: Box<RackChain>,
        cmd_rx: Receiver<RtCommand>,
        garbage_tx: Sender<Box<RackChain>>,
        input_ring: Arc<StereoRing>,
        virtual_ring: Arc<StereoRing>,
        tuner_ring: Arc<StereoRing>,
        record_ring: Arc<StereoRing>,
        atomics: Arc<SharedAtomics>,
        ch_usize: usize,
        target_keep: usize,
    ) -> Result<Stream, String> {
        struct PrimaryCallbackState {
            chain: Box<RackChain>,
            cmd_rx: Receiver<RtCommand>,
            garbage_tx: Sender<Box<RackChain>>,
            input_ring: Arc<StereoRing>,
            virtual_ring: Arc<StereoRing>,
            tuner_ring: Arc<StereoRing>,
            record_ring: Arc<StereoRing>,
            atomics: Arc<SharedAtomics>,
            in_resampler: RingResampler,
            out_sr: u32,
            target_keep: usize,
            riff_buf: Vec<f32>,
            riff_pos: usize,
            riff_active: bool,
            back_l: Vec<f32>,
            back_r: Vec<f32>,
            back_pos: usize,
            back_playing: bool,
            back_loop: bool,
            back_vol: f32,
        }

        impl PrimaryCallbackState {
            #[inline]
            fn render_block(&mut self, frames: usize, mut write_sample: impl FnMut(usize, f32, f32)) {
                boost_audio_thread_once();
                self.atomics
                    .callback_frames
                    .store(frames as u32, Ordering::Relaxed);

                // 1) Drenar comandos de control sin bloquear
                while let Ok(cmd) = self.cmd_rx.try_recv() {
                    match cmd {
                        RtCommand::SwapChain(new_chain) => {
                            let old = std::mem::replace(&mut self.chain, new_chain);
                            let _ = self.garbage_tx.try_send(old);
                        }
                        RtCommand::SetHeader {
                            in_sel,
                            in_gain_db,
                            out_vol_db,
                            tuner_mute,
                            bypass_all,
                        } => {
                            self.chain.set_header(
                                in_sel,
                                in_gain_db,
                                out_vol_db,
                                tuner_mute,
                                bypass_all,
                            );
                        }
                        RtCommand::SetBypass { uid, on } => {
                            self.chain.set_bypass(uid, on);
                        }
                        RtCommand::SetParam {
                            uid,
                            param_idx,
                            value,
                        } => {
                            self.chain.set_param(uid, param_idx, value);
                        }
                        RtCommand::TriggerTestRiff(buf) => {
                            self.riff_buf = buf;
                            self.riff_pos = 0;
                            self.riff_active = !self.riff_buf.is_empty();
                            self.atomics
                                .test_riff_playing
                                .store(self.riff_active, Ordering::Relaxed);
                        }
                        RtCommand::StopTestRiff => {
                            self.riff_active = false;
                            self.riff_pos = 0;
                            self.atomics
                                .test_riff_playing
                                .store(false, Ordering::Relaxed);
                        }
                        RtCommand::LoadBacking {
                            samples_l,
                            samples_r,
                        } => {
                            self.back_l = samples_l;
                            self.back_r = samples_r;
                            self.back_pos = 0;
                        }
                        RtCommand::SetBackingState {
                            playing,
                            looping,
                            volume,
                        } => {
                            self.back_playing = playing;
                            self.back_loop = looping;
                            self.back_vol = volume;
                        }
                        RtCommand::SeekBacking(pos) => {
                            self.back_pos = pos.min(self.back_l.len());
                        }
                    }
                }

                // 2) Controlar deriva de reloj en el ring buffer de entrada
                let in_sr = self.atomics.in_srate.load(Ordering::Relaxed);
                let max_in_allow = (self.target_keep * 3).max(frames * 2 + 128);
                if self.input_ring.len() > max_in_allow {
                    self.input_ring
                        .skip_to_keep((self.target_keep + frames).max(96));
                }

                let virt_on = self.atomics.virtual_enabled.load(Ordering::Relaxed);
                let virt_inc_back = self.atomics.virtual_include_backing.load(Ordering::Relaxed);
                let rec_on = self.atomics.is_recording.load(Ordering::Relaxed);

                let mut pk_in = 0.0_f32;
                let mut pk_l = 0.0_f32;
                let mut pk_r = 0.0_f32;
                let mut hit_clip = false;

                // 3) Procesado muestra a muestra por toda la cadena DSP de ToneRack
                for i in 0..frames {
                    let (mut in_l, mut in_r) =
                        self.in_resampler
                            .next_frame(&self.input_ring, in_sr, self.out_sr);

                    if self.riff_active {
                        if self.riff_pos < self.riff_buf.len() {
                            let s = self.riff_buf[self.riff_pos];
                            in_l += s;
                            in_r += s;
                            self.riff_pos += 1;
                        } else {
                            self.riff_active = false;
                            self.atomics
                                .test_riff_playing
                                .store(false, Ordering::Relaxed);
                        }
                    }

                    let (dry, out_l64, out_r64) =
                        self.chain.process_sample(in_l as f64, in_r as f64);
                    let dry_f = dry as f32;
                    let gtr_l = out_l64 as f32;
                    let gtr_r = out_r64 as f32;

                    let _ = self.tuner_ring.push(dry_f, 0.0);

                    // Mezcla opcional con Backing Track
                    let mut bk_l = 0.0_f32;
                    let mut bk_r = 0.0_f32;
                    if self.back_playing && !self.back_l.is_empty() {
                        if self.back_pos < self.back_l.len() {
                            bk_l = self.back_l[self.back_pos] * self.back_vol;
                            bk_r = self.back_r[self.back_pos] * self.back_vol;
                            self.back_pos += 1;
                        } else if self.back_loop {
                            self.back_pos = 0;
                            bk_l = self.back_l[0] * self.back_vol;
                            bk_r = self.back_r[0] * self.back_vol;
                        } else {
                            self.back_playing = false;
                            self.atomics.backing_playing.store(false, Ordering::Relaxed);
                        }
                    }

                    let mon_l = (gtr_l + bk_l).clamp(-1.0, 1.0);
                    let mon_r = (gtr_r + bk_r).clamp(-1.0, 1.0);

                    if virt_on {
                        if virt_inc_back {
                            let _ = self.virtual_ring.push(mon_l, mon_r);
                        } else {
                            let _ = self.virtual_ring.push(gtr_l, gtr_r);
                        }
                    }

                    if rec_on {
                        let _ = self.record_ring.push(mon_l, mon_r);
                    }

                    pk_in = pk_in.max(dry_f.abs());
                    pk_l = pk_l.max(mon_l.abs());
                    pk_r = pk_r.max(mon_r.abs());
                    if gtr_l.abs() >= 0.998 || gtr_r.abs() >= 0.998 {
                        hit_clip = true;
                    }

                    write_sample(i, mon_l, mon_r);
                }

                if self.back_playing {
                    self.atomics
                        .backing_pos_frames
                        .store(self.back_pos, Ordering::Relaxed);
                }

                atomic_max_f32(&self.atomics.in_peak, pk_in);
                atomic_max_f32(&self.atomics.out_peak_l, pk_l);
                atomic_max_f32(&self.atomics.out_peak_r, pk_r);
                if hit_clip {
                    self.atomics.clipped.store(true, Ordering::Relaxed);
                }
            }
        }

        let state = Arc::new(std::sync::Mutex::new(Some(PrimaryCallbackState {
            chain: initial_chain,
            cmd_rx,
            garbage_tx,
            input_ring,
            virtual_ring,
            tuner_ring,
            record_ring,
            atomics,
            in_resampler: RingResampler::default(),
            out_sr: sr,
            target_keep,
            riff_buf: Vec::new(),
            riff_pos: 0,
            riff_active: false,
            back_l: Vec::new(),
            back_r: Vec::new(),
            back_pos: 0,
            back_playing: false,
            back_loop: true,
            back_vol: 0.75,
        })));

        let try_cfg = |bsize: BufferSize| -> Result<Stream, cpal::BuildStreamError> {
            let mut cb_state = state
                .lock()
                .ok()
                .and_then(|mut g| g.take())
                .ok_or(cpal::BuildStreamError::StreamConfigNotSupported)?;

            let cfg = StreamConfig {
                channels,
                sample_rate: SampleRate(sr),
                buffer_size: bsize,
            };
            let err_fn = |_err| {};

            // Si falla build_output_stream con BufferSize::Fixed, necesitamos recuperar cb_state.
            // Como cpal mueve el closure antes de validar, validamos primero si el rango soporta bsize:
            if let BufferSize::Fixed(req) = bsize {
                if let Ok(mut configs) = dev.supported_output_configs() {
                    let supported = configs.any(|c| {
                        c.channels() == channels
                            && c.min_sample_rate().0 <= sr
                            && c.max_sample_rate().0 >= sr
                            && match c.buffer_size() {
                                cpal::SupportedBufferSize::Range { min, max } => {
                                    req >= *min && req <= *max
                                }
                                cpal::SupportedBufferSize::Unknown => true,
                            }
                    });
                    if !supported {
                        if let Ok(mut g) = state.lock() {
                            *g = Some(cb_state);
                        }
                        return Err(cpal::BuildStreamError::StreamConfigNotSupported);
                    }
                }
            }

            match fmt {
                SampleFormat::F32 => dev.build_output_stream(
                    &cfg,
                    move |out: &mut [f32], _| {
                        let ch = ch_usize.max(1);
                        let frames = out.len() / ch;
                        cb_state.render_block(frames, |i, l, r| {
                            let base = i * ch;
                            out[base] = l;
                            if ch > 1 {
                                out[base + 1] = r;
                                for k in 2..ch {
                                    out[base + k] = 0.0;
                                }
                            }
                        });
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => dev.build_output_stream(
                    &cfg,
                    move |out: &mut [i16], _| {
                        let ch = ch_usize.max(1);
                        let frames = out.len() / ch;
                        cb_state.render_block(frames, |i, l, r| {
                            let base = i * ch;
                            out[base] = (l * 32767.0) as i16;
                            if ch > 1 {
                                out[base + 1] = (r * 32767.0) as i16;
                                for k in 2..ch {
                                    out[base + k] = 0;
                                }
                            }
                        });
                    },
                    err_fn,
                    None,
                ),
                _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
            }
        };

        match try_cfg(desired_buf) {
            Ok(s) => Ok(s),
            Err(_) if desired_buf != BufferSize::Default => {
                try_cfg(BufferSize::Default).map_err(|e| e.to_string())
            }
            Err(e) => Err(e.to_string()),
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop_streams();
        if let Some(tx) = self.worker_tx.take() {
            let _ = tx.send(WorkerCmd::Shutdown);
        }
        if let Some(h) = self.worker_handle.take() {
            let _ = h.join();
        }
    }
}

#[inline]
fn push_interleaved_f32(data: &[f32], channels: usize, ring: &StereoRing) {
    let ch = channels.max(1);
    if ch == 1 {
        for &s in data {
            let _ = ring.push(s, s);
        }
    } else {
        for frame in data.chunks(ch) {
            let l = frame[0];
            let r = if frame.len() > 1 { frame[1] } else { l };
            let _ = ring.push(l, r);
        }
    }
}

fn resample_buffer_stereo(l: &[f32], r: &[f32], src_sr: u32, dst_sr: u32) -> (Vec<f32>, Vec<f32>) {
    if src_sr == dst_sr || l.is_empty() || src_sr == 0 || dst_sr == 0 {
        return (l.to_vec(), r.to_vec());
    }
    let ratio = src_sr as f64 / dst_sr as f64;
    let out_len = ((l.len() as f64) / ratio).ceil() as usize;
    let mut ol = Vec::with_capacity(out_len);
    let mut orr = Vec::with_capacity(out_len);
    let max_i = l.len() - 1;
    for k in 0..out_len {
        let pos = (k as f64) * ratio;
        let i0 = (pos.floor() as usize).min(max_i);
        let i1 = (i0 + 1).min(max_i);
        let f = (pos - i0 as f64) as f32;
        ol.push(l[i0] + (l[i1] - l[i0]) * f);
        orr.push(r[i0] + (r[i1] - r[i0]) * f);
    }
    (ol, orr)
}
