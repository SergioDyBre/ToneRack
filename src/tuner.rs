//! Afinador cromático de guitarra de alta precisión (algoritmo YIN / diferencia cuadrática
//! acumulativa con interpolación parabólica), capaz de detectar desde Si0/Do1 (bajos/7 cuerdas)
//! hasta trastes altos de guitarra eléctrica (50 Hz .. 1100 Hz).

use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct TunerReading {
    pub active: bool,
    pub freq_hz: f32,
    pub note: String,
    pub octave: i32,
    pub cents: f32, // -50.0 .. +50.0
}

pub struct ChromaticTuner {
    buf: Vec<f32>,
    write_pos: usize,
    samples_since_eval: usize,
    eval_interval: usize,
    srate: f32,
    last: TunerReading,
    smooth_freq: f32,
}

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

impl ChromaticTuner {
    pub fn new(srate: u32) -> Self {
        let sr = srate.max(8000) as usize;
        // Ventana de ~85 ms (4096 muestras a 48 kHz) para captar graves (Mi2 = 82.4 Hz, Drop C = 65.4 Hz)
        let win = 4096;
        Self {
            buf: vec![0.0; win],
            write_pos: 0,
            samples_since_eval: 0,
            eval_interval: sr / 20, // 20 Hz de refresco de detección
            srate: srate as f32,
            last: TunerReading::default(),
            smooth_freq: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, srate: u32) {
        self.srate = srate.max(8000) as f32;
        self.eval_interval = (srate as usize / 20).max(512);
        self.buf.fill(0.0);
        self.write_pos = 0;
        self.samples_since_eval = 0;
    }

    #[inline]
    pub fn push_sample(&mut self, x: f32) {
        self.buf[self.write_pos] = x;
        self.write_pos += 1;
        if self.write_pos >= self.buf.len() {
            self.write_pos = 0;
        }
        self.samples_since_eval += 1;
        if self.samples_since_eval >= self.eval_interval {
            self.samples_since_eval = 0;
            self.evaluate();
        }
    }

    pub fn reading(&self) -> TunerReading {
        self.last.clone()
    }

    fn evaluate(&mut self) {
        let n = self.buf.len();
        // Reconstruir ventana lineal ordenada
        let mut w = Vec::with_capacity(n);
        w.extend_from_slice(&self.buf[self.write_pos..]);
        w.extend_from_slice(&self.buf[..self.write_pos]);

        // Comprobar nivel RMS mínimo (evitar ruido de fondo)
        let energy: f32 = w.iter().map(|&v| v * v).sum::<f32>() / (n as f32);
        if energy < 0.000015 {
            self.last.active = false;
            self.smooth_freq = 0.0;
            return;
        }

        // YIN sobre ventana mitad W = n/2 (2048 muestras)
        let half = n / 2;
        let min_tau = ((self.srate / 1100.0) as usize).max(4);
        let max_tau = ((self.srate / 52.0) as usize).min(half - 2);
        if min_tau >= max_tau {
            return;
        }

        let mut cmndf = vec![1.0_f32; max_tau + 2];
        let mut running_sum = 0.0_f32;

        // Submuestreo de paso 2 en la suma interna para mantener < 0.15 ms de CPU
        for tau in 1..=max_tau + 1 {
            let mut diff = 0.0_f32;
            let mut i = 0;
            while i < half {
                let d = w[i] - w[i + tau];
                diff += d * d;
                i += 2;
            }
            running_sum += diff;
            if running_sum > 1e-9 {
                cmndf[tau] = diff * (tau as f32) / running_sum;
            } else {
                cmndf[tau] = 1.0;
            }
        }

        // Buscar primer mínimo por debajo del umbral YIN (0.14)
        let threshold = 0.14_f32;
        let mut best_tau = 0usize;
        let mut tau = min_tau;
        while tau <= max_tau {
            if cmndf[tau] < threshold {
                while tau + 1 <= max_tau && cmndf[tau + 1] < cmndf[tau] {
                    tau += 1;
                }
                best_tau = tau;
                break;
            }
            tau += 1;
        }

        // Si no cruza 0.14, buscar el mínimo global si es suficientemente claro (< 0.28)
        if best_tau == 0 {
            let mut min_val = 1.0_f32;
            let mut min_idx = 0usize;
            for (t, &val) in cmndf.iter().enumerate().take(max_tau + 1).skip(min_tau) {
                if val < min_val {
                    min_val = val;
                    min_idx = t;
                }
            }
            if min_val < 0.28 {
                best_tau = min_idx;
            }
        }

        if best_tau == 0 {
            self.last.active = false;
            return;
        }

        // Interpolación parabólica sobre la función de diferencia exacta (sin sesgo de cmndf)
        let exact_diff = |t: usize| -> f32 {
            let mut sum = 0.0_f32;
            for i in 0..half {
                let d = w[i] - w[i + t];
                sum += d * d;
            }
            sum
        };
        let y0 = exact_diff(best_tau - 1);
        let y1 = exact_diff(best_tau);
        let y2 = exact_diff(best_tau + 1);
        let denom = 2.0 * (y0 + y2 - 2.0 * y1);
        let delta = if denom.abs() > 1e-7 {
            ((y0 - y2) / denom).clamp(-1.0, 1.0)
        } else {
            0.0
        };

        let refined_tau = (best_tau as f32) + delta;
        let raw_freq = self.srate / refined_tau;
        if !(50.0..=1150.0).contains(&raw_freq) {
            self.last.active = false;
            return;
        }

        // Suavizado ligero si estamos en la misma nota aproximada
        let freq = if self.smooth_freq > 0.0 && (raw_freq / self.smooth_freq - 1.0).abs() < 0.04 {
            self.smooth_freq * 0.55 + raw_freq * 0.45
        } else {
            raw_freq
        };
        self.smooth_freq = freq;

        // Conversión a nota MIDI (A4 = 440 Hz -> MIDI 69)
        let midi_f = 69.0 + 12.0 * (freq / 440.0).log2();
        let midi_round = midi_f.round() as i32;
        let cents = ((midi_f - midi_round as f32) * 100.0).clamp(-50.0, 50.0);
        let note_idx = midi_round.rem_euclid(12) as usize;
        let octave = (midi_round / 12) - 1;

        self.last = TunerReading {
            active: true,
            freq_hz: freq,
            note: NOTE_NAMES[note_idx].to_string(),
            octave,
            cents,
        };
    }
}
