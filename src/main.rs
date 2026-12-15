#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod audio;
pub mod blocks;
pub mod blocks_extra;
pub mod dsp;
pub mod presets;
pub mod tuner;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

use crate::audio::{enumerate_devices, smart_default_routing, AudioDeviceList, AudioEngine, AudioRoutingConfig, RtCommand};
use crate::blocks::{catalog, find_block_meta, BlockMeta, RackChain, SlotSpec};
use crate::presets::{factory_presets, parse_rack_text, to_rack_text, RackPreset};

const UI_HTML: &str = include_str!("ui.html");

#[derive(Debug)]
enum UserEvent {
    Ipc(String),
    Tick,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct AppConfig {
    routing: AudioRoutingConfig,
    last_preset_id: String,
}

#[derive(Serialize)]
struct UiStatePayload {
    catalog: Vec<BlockMeta>,
    presets: Vec<RackPreset>,
    active_preset_id: String,
    rack_name: String,
    in_sel: u8,
    in_gain_db: f64,
    out_vol_db: f64,
    tuner_mute: bool,
    bypass_all: bool,
    slots: Vec<SlotSpec>,
    devices: AudioDeviceList,
    routing: AudioRoutingConfig,
    toast: Option<String>,
}

struct AppState {
    presets_dir: PathBuf,
    recordings_dir: PathBuf,
    config_path: PathBuf,
    next_uid: u64,
    presets: Vec<RackPreset>,
    active_preset_id: String,
    rack_name: String,
    in_sel: u8,
    in_gain_db: f64,
    out_vol_db: f64,
    tuner_mute: bool,
    bypass_all: bool,
    slots: Vec<SlotSpec>,
    devices: AudioDeviceList,
    audio: AudioEngine,
}

impl AppState {
    fn new() -> Self {
        let base_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .filter(|p| !p.ends_with("debug") && !p.ends_with("release"))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

        let presets_dir = base_dir.join("Presets");
        let recordings_dir = base_dir.join("Grabaciones");
        let config_path = base_dir.join("tonerack_config.json");
        let _ = fs::create_dir_all(&presets_dir);
        let _ = fs::create_dir_all(&recordings_dir);

        let saved_cfg: Option<AppConfig> = fs::read_to_string(&config_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());

        let routing = saved_cfg
            .as_ref()
            .map(|c| c.routing.clone())
            .unwrap_or_else(smart_default_routing);

        let mut next_uid = 1u64;
        let mut presets = factory_presets(&mut next_uid);
        Self::load_user_presets_into(&presets_dir, &mut presets, &mut next_uid);

        let initial_id = saved_cfg
            .as_ref()
            .map(|c| c.last_preset_id.clone())
            .filter(|id| presets.iter().any(|p| &p.id == id))
            .unwrap_or_else(|| presets[0].id.clone());

        let initial = presets
            .iter()
            .find(|p| p.id == initial_id)
            .cloned()
            .unwrap_or_else(|| presets[0].clone());

        let devices = enumerate_devices();
        let mut audio = AudioEngine::new(routing);

        let slots = initial.slots.clone();
        let in_sel = initial.in_sel;
        let in_gain_db = initial.in_gain_db;
        let out_vol_db = initial.out_vol_db;

        audio.start(|sr| RackChain::build(&slots, in_sel, in_gain_db, out_vol_db, false, sr));

        Self {
            presets_dir,
            recordings_dir,
            config_path,
            next_uid,
            presets,
            active_preset_id: initial.id,
            rack_name: initial.name,
            in_sel,
            in_gain_db,
            out_vol_db,
            tuner_mute: false,
            bypass_all: false,
            slots,
            devices,
            audio,
        }
    }

    fn load_user_presets_into(dir: &Path, list: &mut Vec<RackPreset>, next_uid: &mut u64) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("rack"))
            .collect();
        files.sort();
        for path in files {
            if let Ok(text) = fs::read_to_string(&path) {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "user".into());
                let id = format!("user_{}", stem);
                if let Some(p) = parse_rack_text(&id, &text, false, next_uid) {
                    list.push(p);
                }
            }
        }
    }

    fn save_config(&self) {
        let cfg = AppConfig {
            routing: self.audio.routing().clone(),
            last_preset_id: self.active_preset_id.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&cfg) {
            let _ = fs::write(&self.config_path, json);
        }
    }

    fn rebuild_chain_and_swap(&mut self) {
        let sr = self.audio.sample_rate();
        let mut chain = RackChain::build(
            &self.slots,
            self.in_sel,
            self.in_gain_db,
            self.out_vol_db,
            self.tuner_mute,
            sr,
        );
        chain.bypass_all = self.bypass_all;
        self.audio.send_cmd(RtCommand::SwapChain(Box::new(chain)));
    }

    fn state_payload(&self, toast: Option<String>) -> UiStatePayload {
        UiStatePayload {
            catalog: catalog(),
            presets: self.presets.clone(),
            active_preset_id: self.active_preset_id.clone(),
            rack_name: self.rack_name.clone(),
            in_sel: self.in_sel,
            in_gain_db: self.in_gain_db,
            out_vol_db: self.out_vol_db,
            tuner_mute: self.tuner_mute,
            bypass_all: self.bypass_all,
            slots: self.slots.clone(),
            devices: self.devices.clone(),
            routing: self.audio.routing().clone(),
            toast,
        }
    }

    fn handle_ipc(&mut self, raw: &str) -> Option<UiStatePayload> {
        let Ok(v) = serde_json::from_str::<Value>(raw) else {
            return None;
        };
        let action = v.get("action")?.as_str()?;

        match action {
            "ready" => Some(self.state_payload(None)),

            "set_header" => {
                self.in_sel = v["in_sel"].as_u64().unwrap_or(0) as u8;
                self.in_gain_db = v["in_gain_db"].as_f64().unwrap_or(0.0);
                self.out_vol_db = v["out_vol_db"].as_f64().unwrap_or(0.0);
                self.tuner_mute = v["tuner_mute"].as_bool().unwrap_or(false);
                self.bypass_all = v["bypass_all"].as_bool().unwrap_or(false);
                self.audio.send_cmd(RtCommand::SetHeader {
                    in_sel: self.in_sel,
                    in_gain_db: self.in_gain_db,
                    out_vol_db: self.out_vol_db,
                    tuner_mute: self.tuner_mute,
                    bypass_all: self.bypass_all,
                });
                None
            }

            "set_param" => {
                let uid = v["uid"].as_u64()?;
                let pidx = v["param_idx"].as_u64()? as usize;
                let val = v["value"].as_f64()?;
                if let Some(s) = self.slots.iter_mut().find(|s| s.uid == uid) {
                    if let Some(p) = s.params.get_mut(pidx) {
                        *p = val;
                    }
                }
                self.audio.send_cmd(RtCommand::SetParam {
                    uid,
                    param_idx: pidx,
                    value: val,
                });
                None
            }

            "set_bypass" => {
                let uid = v["uid"].as_u64()?;
                let on = v["on"].as_bool().unwrap_or(true);
                if let Some(s) = self.slots.iter_mut().find(|s| s.uid == uid) {
                    s.on = on;
                }
                self.audio.send_cmd(RtCommand::SetBypass { uid, on });
                None
            }

            "add_block" => {
                let bid = v["block_id"].as_str()?;
                let meta = find_block_meta(bid)?;
                self.next_uid += 1;
                let params = meta.params.iter().map(|p| p.default).collect();
                let spec = SlotSpec {
                    uid: self.next_uid,
                    block_id: bid.to_string(),
                    on: true,
                    params,
                };
                if let Some(pos) = v.get("index").and_then(|x| x.as_u64()) {
                    let idx = (pos as usize).min(self.slots.len());
                    self.slots.insert(idx, spec);
                } else {
                    self.slots.push(spec);
                }
                self.rebuild_chain_and_swap();
                Some(self.state_payload(Some(format!("Añadido: {}", meta.name))))
            }

            "clear_rack" => {
                self.slots.clear();
                self.rack_name = "Rack Vacío".into();
                self.rebuild_chain_and_swap();
                Some(self.state_payload(Some("Rack limpiado. Añade pedales o carga un preset.".into())))
            }

            "remove_slot" => {
                let uid = v["uid"].as_u64()?;
                self.slots.retain(|s| s.uid != uid);
                self.rebuild_chain_and_swap();
                Some(self.state_payload(None))
            }

            "move_slot" => {
                let from = v["from"].as_u64()? as usize;
                let to = v["to"].as_u64()? as usize;
                if from < self.slots.len() && to < self.slots.len() && from != to {
                    let item = self.slots.remove(from);
                    self.slots.insert(to, item);
                    self.rebuild_chain_and_swap();
                }
                Some(self.state_payload(None))
            }

            "load_preset" => {
                let id = v["id"].as_str()?;
                let p = self.presets.iter().find(|p| p.id == id)?.clone();
                self.active_preset_id = p.id;
                self.rack_name = p.name.clone();
                self.in_sel = p.in_sel;
                self.in_gain_db = p.in_gain_db;
                self.out_vol_db = p.out_vol_db;
                self.slots = p.slots;
                self.rebuild_chain_and_swap();
                self.save_config();
                Some(self.state_payload(Some(format!("Preset cargado: {}", p.name))))
            }

            "save_preset" => {
                let name = v["name"].as_str()?.trim().to_string();
                if name.is_empty() {
                    return None;
                }
                let safe: String = name
                    .chars()
                    .map(|c| {
                        if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let filename = format!("{}.rack", safe.trim());
                let id = format!("user_{}", safe.trim());
                let preset = RackPreset {
                    id: id.clone(),
                    name: name.clone(),
                    description: "Preset guardado en ToneRack Standalone".into(),
                    factory: false,
                    in_sel: self.in_sel,
                    in_gain_db: self.in_gain_db,
                    out_vol_db: self.out_vol_db,
                    slots: self.slots.clone(),
                };
                let text = to_rack_text(&preset);
                let path = self.presets_dir.join(&filename);
                if fs::write(&path, text).is_ok() {
                    if let Some(existing) = self.presets.iter_mut().find(|p| p.id == id) {
                        *existing = preset;
                    } else {
                        self.presets.push(preset);
                    }
                    self.active_preset_id = id;
                    self.rack_name = name.clone();
                    self.save_config();
                    return Some(self.state_payload(Some(format!(
                        "Guardado en Presets/{}",
                        filename
                    ))));
                }
                Some(self.state_payload(Some("Error al guardar el preset.".into())))
            }

            "import_rack" => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Recetas ToneRack", &["rack", "jsfx"])
                    .pick_file();
                if let Some(path) = picked {
                    if let Ok(text) = fs::read_to_string(&path) {
                        let stem = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "importado".into());
                        let id = format!("imp_{}", stem);
                        if let Some(p) = parse_rack_text(&id, &text, false, &mut self.next_uid) {
                            self.active_preset_id = p.id.clone();
                            self.rack_name = p.name.clone();
                            self.in_sel = p.in_sel;
                            self.in_gain_db = p.in_gain_db;
                            self.out_vol_db = p.out_vol_db;
                            self.slots = p.slots.clone();
                            if !self.presets.iter().any(|x| x.id == p.id) {
                                self.presets.push(p.clone());
                            }
                            self.rebuild_chain_and_swap();
                            return Some(self.state_payload(Some(format!(
                                "Importado: {}",
                                p.name
                            ))));
                        }
                    }
                    return Some(
                        self.state_payload(Some("No se encontró una receta válida en el archivo.".into())),
                    );
                }
                None
            }

            "refresh_devices" => {
                self.devices = enumerate_devices();
                Some(self.state_payload(None))
            }

            "apply_audio_routing" => {
                if let Ok(routing) =
                    serde_json::from_value::<AudioRoutingConfig>(v["routing"].clone())
                {
                    let slots = self.slots.clone();
                    let (in_sel, in_gain, out_vol, tmute) = (
                        self.in_sel,
                        self.in_gain_db,
                        self.out_vol_db,
                        self.tuner_mute,
                    );
                    self.audio.update_routing(routing, |sr| {
                        RackChain::build(&slots, in_sel, in_gain, out_vol, tmute, sr)
                    });
                    self.save_config();
                    return Some(
                        self.state_payload(Some("Configuración de audio aplicada.".into())),
                    );
                }
                None
            }

            "open_vbcable_help" => {
                #[cfg(target_os = "windows")]
                {
                    let _ = Command::new("cmd")
                        .args(["/C", "start", "", "https://vb-audio.com/Cable/"])
                        .spawn();
                    Some(self.state_payload(Some(
                        "Abriendo VB-Cable (Windows). Tras instalarlo pulsa 'Re-escanear dispositivos'."
                            .into(),
                    )))
                }
                #[cfg(target_os = "macos")]
                {
                    let _ = Command::new("open")
                        .arg("https://existential.audio/blackhole/")
                        .spawn();
                    Some(self.state_payload(Some(
                        "Abriendo BlackHole (macOS). Tras instalar BlackHole 2ch pulsa 'Re-escanear dispositivos'."
                            .into(),
                    )))
                }
                #[cfg(target_os = "linux")]
                {
                    let _ = Command::new("xdg-open")
                        .arg("https://gitlab.freedesktop.org/pipewire/pipewire/-/wikis/Virtual-Devices")
                        .spawn();
                    Some(self.state_payload(Some(
                        "En Linux (PipeWire/PulseAudio) crea un cable virtual con: pactl load-module module-null-sink sink_name=ToneRackVirtual"
                            .into(),
                    )))
                }
            }

            "toggle_test_riff" => {
                let tel = self.audio.telemetry();
                if tel.test_riff_playing {
                    self.audio.stop_test_riff();
                } else {
                    self.audio.trigger_test_riff();
                }
                None
            }

            "toggle_record" => {
                let tel = self.audio.telemetry();
                if tel.is_recording {
                    self.audio.stop_recording();
                    let msg = tel
                        .last_recording_path
                        .map(|p| format!("Grabación guardada en: {}", p))
                        .unwrap_or_else(|| "Grabación guardada en Grabaciones/".into());
                    return Some(self.state_payload(Some(msg)));
                } else {
                    let path = self.audio.start_recording(&self.recordings_dir);
                    return Some(self.state_payload(Some(format!(
                        "Grabando en {}...",
                        path.file_name()
                            .map(|f| f.to_string_lossy().to_string())
                            .unwrap_or_default()
                    ))));
                }
            }

            "load_backing" => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Audio WAV", &["wav"])
                    .pick_file();
                if let Some(path) = picked {
                    match self.audio.load_backing_wav(&path) {
                        Ok(name) => {
                            return Some(
                                self.state_payload(Some(format!("Pista cargada: {}", name))),
                            );
                        }
                        Err(e) => {
                            return Some(self.state_payload(Some(e)));
                        }
                    }
                }
                None
            }

            "set_backing" => {
                let playing = v["playing"].as_bool().unwrap_or(false);
                let looping = v["looping"].as_bool().unwrap_or(true);
                let volume = v["volume"].as_f64().unwrap_or(0.75) as f32;
                self.audio.set_backing_controls(playing, looping, volume);
                None
            }

            "rewind_backing" => {
                self.audio.rewind_backing();
                None
            }

            "clear_clip" => {
                self.audio.clear_clip();
                None
            }

            _ => None,
        }
    }
}

fn main() {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy_ipc = event_loop.create_proxy();
    let proxy_tick = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("ToneRack Standalone — Guitar Rig Pro")
        .with_inner_size(LogicalSize::new(1340.0, 840.0))
        .with_min_inner_size(LogicalSize::new(980.0, 620.0))
        .build(&event_loop)
        .expect("No se pudo crear la ventana principal");

    let builder = WebViewBuilder::new()
        .with_html(UI_HTML)
        .with_ipc_handler(move |req| {
            let _ = proxy_ipc.send_event(UserEvent::Ipc(req.body().to_string()));
        });

    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window
            .default_vbox()
            .expect("No se pudo obtener el contenedor GTK de la ventana");
        builder
            .build_gtk(vbox)
            .expect("No se pudo inicializar WebKitGTK")
    };

    #[cfg(not(target_os = "linux"))]
    let webview = builder
        .build(&window)
        .expect("No se pudo inicializar WebView");

    let mut app = AppState::new();

    // Hilo ligero de refresco a ~30 fps para vúmetros y afinador
    thread::spawn(move || loop {
        thread::sleep(Duration::from_millis(33));
        if proxy_tick.send_event(UserEvent::Tick).is_err() {
            break;
        }
    });

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                app.save_config();
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::Ipc(msg)) => {
                if let Some(payload) = app.handle_ipc(&msg) {
                    if let Ok(json) = serde_json::to_string(&payload) {
                        let _ = webview
                            .evaluate_script(&format!("window.__TONERACK_STATE({});", json));
                    }
                }
            }
            Event::UserEvent(UserEvent::Tick) => {
                let tel = app.audio.telemetry();
                if let Ok(json) = serde_json::to_string(&tel) {
                    let _ = webview
                        .evaluate_script(&format!("window.__TONERACK_TELEMETRY({});", json));
                }
            }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::generate_test_riff;
    use crate::tuner::ChromaticTuner;

    #[test]
    fn test_all_20_blocks_and_6_presets_dsp() {
        let sr = 48000.0;
        let dry = generate_test_riff(sr as u32);
        assert!(dry.len() > 100_000);

        // 1) Probar cada uno de los 42 bloques individualmente
        let all_blocks = catalog();
        assert_eq!(all_blocks.len(), 42, "Se esperaban 42 bloques en el catálogo");
        for meta in all_blocks {
            let mut params: Vec<f64> = meta.params.iter().map(|p| p.default).collect();
            if meta.id == "graphic_eq" {
                params[3] = 6.0; // +6 dB en 800 Hz para verificar que el EQ actúa
            }
            let spec = SlotSpec {
                uid: 1,
                block_id: meta.id.to_string(),
                on: true,
                params,
            };
            let mut chain = RackChain::build(&[spec], 0, 0.0, 0.0, false, sr);
            let mut sum_sq = 0.0_f64;
            let mut diff_sq = 0.0_f64;
            let mut peak = 0.0_f64;

            for &s in &dry {
                let x = s as f64;
                let (_, l, r) = chain.process_sample(x, x);
                assert!(l.is_finite() && r.is_finite(), "NaN/Inf en bloque {}", meta.id);
                sum_sq += l * l;
                diff_sq += (l - x) * (l - x);
                peak = peak.max(l.abs()).max(r.abs());
            }
            let rms = (sum_sq / dry.len() as f64).sqrt();
            let diff = (diff_sq / dry.len() as f64).sqrt();
            assert!(rms > 1e-4, "Bloque {} devolvió silencio (rms={})", meta.id, rms);
            assert!(diff > 1e-6, "Bloque {} no modificó la señal", meta.id);
            assert!(peak <= 1.0, "Bloque {} superó 1.0", meta.id);
        }

        // 2) Probar los 12 presets de fábrica completos
        let mut uid = 1;
        let all_presets = factory_presets(&mut uid);
        assert_eq!(all_presets.len(), 12, "Se esperaban 12 presets de fábrica");
        for preset in all_presets {
            let mut chain = RackChain::build(
                &preset.slots,
                preset.in_sel,
                preset.in_gain_db,
                preset.out_vol_db,
                false,
                sr,
            );
            let mut sum_sq = 0.0_f64;
            for &s in &dry {
                let (_, l, r) = chain.process_sample(s as f64, s as f64);
                assert!(l.is_finite() && r.is_finite(), "NaN en preset {}", preset.name);
                sum_sq += l * l;
            }
            let rms = (sum_sq / dry.len() as f64).sqrt();
            assert!(rms > 1e-4, "Preset {} devolvió silencio", preset.name);
        }
    }

    #[test]
    fn test_chromatic_tuner_accuracy() {
        let sr = 48000u32;
        let mut tuner = ChromaticTuner::new(sr);
        // Generar seno puro de cuerda Mi grave (E2 = 82.4069 Hz)
        for i in 0..12000 {
            let s = (2.0 * std::f32::consts::PI * 82.4069 * (i as f32) / (sr as f32)).sin() * 0.5;
            tuner.push_sample(s);
        }
        let rd = tuner.reading();
        assert!(rd.active, "El afinador no detectó E2");
        assert_eq!(rd.note, "E");
        assert_eq!(rd.octave, 2);
        assert!(rd.cents.abs() < 2.0, "Desviación excesiva: {} cents", rd.cents);
    }
}
