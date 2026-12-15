//! Implementación 1:1 de los 20 bloques DSP de ToneRack y su procesador de cadena en estéreo.

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::blocks_extra::{
    extra_catalog, AutoWahDsp, BluesDriverDsp, Brit800Dsp, CabProDsp, CleanBoostDsp,
    DigitalDelayDsp, Fire5150Dsp, GraphicEqDsp, Jazz120Dsp, JetFlangerDsp, KingBreakerDsp,
    MetalZoneDsp, OctaFuzzDsp, OrangeRockDsp, PlateVerbDsp, RotaryCabDsp, ShimmerVerbDsp,
    Sold100Dsp, StudioCompDsp, TrebBoostDsp, Tweed59Dsp, UniVibeDsp,
};
use crate::dsp::{
    tr_db, tr_diode, tr_logpot, tr_tanh, tr_triode, AmpEngine, Ap1, Biquad, DelayLine, Hp1, Lp1,
    Oversampler4x,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IoMode {
    Mono,
    Stereo,
}

#[derive(Clone, Debug, Serialize)]
pub struct ParamMeta {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: &'static str, // "knob" | "enum"
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub fmt: &'static str,
    pub options: &'static [&'static str],
}

#[derive(Clone, Debug, Serialize)]
pub struct UiMeta {
    pub kind: &'static str, // "pedal" | "amp" | "cab"
    pub body: &'static str,
    pub panel: &'static str,
    pub text: &'static str,
    pub grille: &'static str,
    pub knob: u8,
    pub style: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct BlockMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub sub: &'static str,
    pub category: &'static str,
    pub inspired: &'static str,
    pub description: &'static str,
    pub io: IoMode,
    pub ui: UiMeta,
    pub params: Vec<ParamMeta>,
}

fn knob(
    id: &'static str,
    label: &'static str,
    min: f64,
    max: f64,
    default: f64,
    fmt: &'static str,
) -> ParamMeta {
    ParamMeta {
        id,
        label,
        kind: "knob",
        min,
        max,
        default,
        fmt,
        options: &[],
    }
}

fn selector(
    id: &'static str,
    label: &'static str,
    default: usize,
    options: &'static [&'static str],
) -> ParamMeta {
    ParamMeta {
        id,
        label,
        kind: "enum",
        min: 0.0,
        max: (options.len().saturating_sub(1)) as f64,
        default: default as f64,
        fmt: "%s",
        options,
    }
}

/// Catálogo completo de los 42 bloques de ToneRack (20 originales + 22 leyendas adicionales).
pub fn catalog() -> Vec<BlockMeta> {
    let mut all = vec![
        // ================= DYNAMICS =================
        BlockMeta {
            id: "noise_gate",
            name: "Gate Keeper",
            sub: "NOISE GATE",
            category: "dynamics",
            inspired: "ISP Decimator / Boss NS-2",
            description: "Puerta de ruido con histéresis: corta el zumbido cuando no tocas sin comerse las colas.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#3b4049",
                panel: "",
                text: "#ececec",
                grille: "",
                knob: 2,
                style: 0,
            },
            params: vec![
                knob("thr", "UMBRAL", -90.0, -20.0, -60.0, "%.1f dB"),
                knob("rel", "RELEASE", 5.0, 500.0, 80.0, "%.0f ms"),
            ],
        },
        BlockMeta {
            id: "dyna_squeeze",
            name: "Dyna Squeeze",
            sub: "COMPRESSOR",
            category: "dynamics",
            inspired: "MXR Dyna Comp",
            description: "Compresor de pedal tipo OTA: ataque rápido, mucho sustain y el squash clásico del funk y country.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#c4161c",
                panel: "",
                text: "#f7f3ea",
                grille: "",
                knob: 0,
                style: 0,
            },
            params: vec![
                knob("output", "OUTPUT", 0.0, 10.0, 5.0, "%.1f"),
                knob("sens", "SENSITIVITY", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        // ================= DRIVE =================
        BlockMeta {
            id: "green_screamer",
            name: "Green Screamer",
            sub: "OVERDRIVE",
            category: "drive",
            inspired: "Ibanez TS808 Tube Screamer",
            description: "Overdrive con joroba de medios: recorte suave con diodos en realimentación y filtro de 720 Hz.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#2f8f57",
                panel: "",
                text: "#f4f1e1",
                grille: "",
                knob: 0,
                style: 0,
            },
            params: vec![
                knob("drive", "DRIVE", 0.0, 10.0, 5.0, "%.1f"),
                knob("tone", "TONE", 0.0, 10.0, 5.0, "%.1f"),
                knob("level", "LEVEL", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "golden_horse",
            name: "Golden Horse",
            sub: "TRANSPARENT OVERDRIVE",
            category: "drive",
            inspired: "Klon Centaur",
            description: "Overdrive transparente: mezcla señal limpia con una rama saturada por diodos de germanio.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#c9a227",
                panel: "",
                text: "#3b2a10",
                grille: "",
                knob: 0,
                style: 2,
            },
            params: vec![
                knob("gain", "GAIN", 0.0, 10.0, 4.0, "%.1f"),
                knob("treble", "TREBLE", 0.0, 10.0, 5.0, "%.1f"),
                knob("output", "OUTPUT", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "dist_one",
            name: "Dist-One",
            sub: "DISTORTION",
            category: "drive",
            inspired: "Boss DS-1",
            description: "La distorsión naranja clásica: booster a transistor, operacional con diodos a masa y tono con scoop.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#f26b1d",
                panel: "",
                text: "#141414",
                grille: "",
                knob: 0,
                style: 0,
            },
            params: vec![
                knob("level", "LEVEL", 0.0, 10.0, 5.0, "%.1f"),
                knob("tone", "TONE", 0.0, 10.0, 5.0, "%.1f"),
                knob("dist", "DIST", 0.0, 10.0, 6.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "rodent",
            name: "Rodent",
            sub: "DISTORTION",
            category: "drive",
            inspired: "ProCo RAT",
            description: "Distorsión con operacional LM308 de ancho de banda limitado, recorte duro y filtro pasivo inverso.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#1c1c1c",
                panel: "",
                text: "#f2f2f2",
                grille: "",
                knob: 0,
                style: 0,
            },
            params: vec![
                knob("dist", "DISTORTION", 0.0, 10.0, 5.0, "%.1f"),
                knob("filter", "FILTER", 0.0, 10.0, 3.0, "%.1f"),
                knob("volume", "VOLUME", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "big_pi_fuzz",
            name: "Big Pi",
            sub: "FUZZ / SUSTAIN",
            category: "drive",
            inspired: "Electro-Harmonix Big Muff Pi",
            description: "Fuzz de sustain infinito: dos etapas de recorte en cascada y tonestack clásico con valle de medios.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#e9e5da",
                panel: "",
                text: "#c8102e",
                grille: "",
                knob: 0,
                style: 1,
            },
            params: vec![
                knob("volume", "VOLUME", 0.0, 10.0, 5.0, "%.1f"),
                knob("tone", "TONE", 0.0, 10.0, 5.0, "%.1f"),
                knob("sustain", "SUSTAIN", 0.0, 10.0, 6.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "round_face",
            name: "Round Face",
            sub: "GERMANIUM FUZZ",
            category: "drive",
            inspired: "Dallas Arbiter Fuzz Face",
            description: "Fuzz de germanio de dos transistores: asimétrico, cálido y dinámico con el volumen de la guitarra.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#b5121b",
                panel: "",
                text: "#f5f5f5",
                grille: "",
                knob: 2,
                style: 1,
            },
            params: vec![
                knob("volume", "VOLUME", 0.0, 10.0, 5.0, "%.1f"),
                knob("fuzz", "FUZZ", 0.0, 10.0, 7.0, "%.1f"),
            ],
        },
        // ================= AMPS =================
        BlockMeta {
            id: "brit_plexi",
            name: "Brit Plexi 100",
            sub: "SUPER LEAD  -  100 WATT",
            category: "amp",
            inspired: "Marshall 1959 Super Lead \"Plexi\"",
            description: "El rugido británico del rock clásico: 3 etapas de previo, condensador bright y tonestack Marshall.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "amp",
                body: "#1a1816",
                panel: "#d9c07a",
                text: "#2a1f0c",
                grille: "",
                knob: 3,
                style: 0,
            },
            params: vec![
                knob("presence", "PRESENCIA", 0.0, 10.0, 5.0, "%.1f"),
                knob("bass", "GRAVES", 0.0, 10.0, 5.0, "%.1f"),
                knob("mid", "MEDIOS", 0.0, 10.0, 6.0, "%.1f"),
                knob("treble", "AGUDOS", 0.0, 10.0, 6.0, "%.1f"),
                knob("gain", "VOLUMEN", 0.0, 10.0, 6.0, "%.1f"),
                knob("master", "MASTER", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "black_panel",
            name: "Black Panel Twin",
            sub: "BLACKFACE  -  85 WATT",
            category: "amp",
            inspired: "Fender Twin Reverb (blackface)",
            description: "Limpios cristalinos con enorme techo limpio, valle de medios Fender e interruptor Bright.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "amp",
                body: "#141414",
                panel: "#131313",
                text: "#efefef",
                grille: "",
                knob: 4,
                style: 2,
            },
            params: vec![
                knob("gain", "VOLUME", 0.0, 10.0, 4.0, "%.1f"),
                knob("treble", "TREBLE", 0.0, 10.0, 6.0, "%.1f"),
                knob("mid", "MIDDLE", 0.0, 10.0, 4.0, "%.1f"),
                knob("bass", "BASS", 0.0, 10.0, 5.0, "%.1f"),
                selector("bright", "BRIGHT", 1, &["OFF", "ON"]),
                knob("master", "MASTER", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "class_a30",
            name: "Class-A 30",
            sub: "TOP BOOST  -  CLASS A 30W",
            category: "amp",
            inspired: "Vox AC30 Top Boost",
            description: "Brillo chime de Clase A: medios-agudos abiertos, compresión suave y control Cut en potencia.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "amp",
                body: "#191716",
                panel: "#b06a35",
                text: "#1a0e05",
                grille: "",
                knob: 1,
                style: 1,
            },
            params: vec![
                knob("gain", "VOLUME", 0.0, 10.0, 5.0, "%.1f"),
                knob("treble", "TREBLE", 0.0, 10.0, 6.0, "%.1f"),
                knob("bass", "BASS", 0.0, 10.0, 5.0, "%.1f"),
                knob("cut", "CUT", 0.0, 10.0, 4.0, "%.1f"),
                knob("master", "MASTER", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "modern_recto",
            name: "Modern Recto",
            sub: "DUAL RECTIFIED  -  MODERN HI-GAIN",
            category: "amp",
            inspired: "Mesa/Boogie Dual Rectifier (Modern)",
            description: "Alta ganancia moderna: 4 etapas en cascada, graves apretados, placa de diamante y sag de potencia.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "amp",
                body: "#111111",
                panel: "#9fa4aa",
                text: "#101010",
                grille: "",
                knob: 0,
                style: 3,
            },
            params: vec![
                knob("gain", "GAIN", 0.0, 10.0, 6.0, "%.1f"),
                knob("bass", "BASS", 0.0, 10.0, 5.0, "%.1f"),
                knob("mid", "MID", 0.0, 10.0, 4.0, "%.1f"),
                knob("treble", "TREBLE", 0.0, 10.0, 6.0, "%.1f"),
                knob("presence", "PRESENCE", 0.0, 10.0, 5.0, "%.1f"),
                knob("master", "MASTER", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        // ================= CAB =================
        BlockMeta {
            id: "cab_sim",
            name: "Cab Sim",
            sub: "SPEAKER CABINET",
            category: "cab",
            inspired: "Jensen 1x12 Open, Alnico Blue 2x12, Greenback 4x12, Vintage 30 4x12",
            description: "Simulación de pantalla acústica: resonancia de mueble, respuesta de conos y posición del micrófono.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "cab",
                body: "#151413",
                panel: "",
                text: "#f2e6cc",
                grille: "#3b3631",
                knob: 0,
                style: 0,
            },
            params: vec![
                selector(
                    "type",
                    "TIPO",
                    2,
                    &["1x12 OPEN", "2x12 BLUE", "4x12 GREEN", "4x12 V30"],
                ),
                knob("mic", "MICRO", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        // ================= MODULATION =================
        BlockMeta {
            id: "aqua_chorus",
            name: "Aqua Chorus",
            sub: "STEREO CHORUS",
            category: "modulation",
            inspired: "Boss CE-2",
            description: "Chorus analógico BBD cálido: LFO triangular, filtrado dulce y apertura estéreo real.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#6fb7d9",
                panel: "",
                text: "#0b2a3a",
                grille: "",
                knob: 0,
                style: 0,
            },
            params: vec![
                knob("rate", "RATE", 0.1, 6.0, 0.8, "%.2f Hz"),
                knob("depth", "DEPTH", 0.0, 10.0, 5.0, "%.1f"),
                knob("mix", "MIX", 0.0, 100.0, 50.0, "%.0f %%"),
            ],
        },
        BlockMeta {
            id: "opto_trem",
            name: "Opto Tremolo",
            sub: "VINTAGE TREMOLO",
            category: "modulation",
            inspired: "Trémolo óptico Fender 60s",
            description: "Trémolo de fotocélula con pulso asimétrico redondeado, más modos sinusoidal y cuadrado.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#1f2a33",
                panel: "",
                text: "#e6e6e6",
                grille: "",
                knob: 4,
                style: 0,
            },
            params: vec![
                knob("speed", "SPEED", 0.5, 12.0, 5.0, "%.1f Hz"),
                knob("intensity", "INTENSITY", 0.0, 10.0, 6.0, "%.1f"),
                selector("wave", "ONDA", 0, &["OPTO", "SENO", "CUADRADA"]),
            ],
        },
        BlockMeta {
            id: "phase_ninety",
            name: "Phase 90",
            sub: "PHASER",
            category: "modulation",
            inspired: "MXR Phase 90 (Script / Block)",
            description: "Phaser clásico de 4 etapas: modo SCRIPT suave y vintage, modo BLOCK con mayor resonancia.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#f47c20",
                panel: "",
                text: "#141414",
                grille: "",
                knob: 0,
                style: 1,
            },
            params: vec![
                knob("speed", "SPEED", 0.1, 8.0, 0.8, "%.2f Hz"),
                selector("mode", "MODO", 0, &["SCRIPT", "BLOCK"]),
            ],
        },
        // ================= TIME =================
        BlockMeta {
            id: "memory_lane",
            name: "Memory Lane",
            sub: "ANALOG DELAY",
            category: "time",
            inspired: "Electro-Harmonix Deluxe Memory Man",
            description: "Delay analógico BBD: repeticiones cálidas que se degradan con modulación Chorus / Vibrato.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#b9bcc0",
                panel: "",
                text: "#12305a",
                grille: "",
                knob: 0,
                style: 2,
            },
            params: vec![
                knob("dtime", "DELAY", 30.0, 600.0, 320.0, "%.0f ms"),
                knob("feedback", "FEEDBACK", 0.0, 100.0, 40.0, "%.0f %%"),
                knob("blend", "BLEND", 0.0, 100.0, 35.0, "%.0f %%"),
                selector("mod", "MOD", 0, &["OFF", "CHORUS", "VIBRATO"]),
            ],
        },
        BlockMeta {
            id: "tape_echo",
            name: "Tape Echo EP",
            sub: "TAPE ECHO",
            category: "time",
            inspired: "Maestro Echoplex EP-3",
            description: "Eco de cinta magnética con saturación suave, wow & flutter, head-bump en graves y autooscilación.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#4a5a4f",
                panel: "",
                text: "#f0ead6",
                grille: "",
                knob: 1,
                style: 0,
            },
            params: vec![
                knob("dtime", "TIEMPO", 60.0, 750.0, 380.0, "%.0f ms"),
                knob("sustain", "SUSTAIN", 0.0, 100.0, 35.0, "%.0f %%"),
                knob("level", "NIVEL", 0.0, 100.0, 35.0, "%.0f %%"),
                knob("wow", "WOW", 0.0, 10.0, 3.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "spring_63",
            name: "Spring '63",
            sub: "SPRING REVERB",
            category: "time",
            inspired: "Fender 6G15 Reverb Unit (1963)",
            description: "Reverb de tanque de muelles con dispersión pasa-todo ('drip/boing') en estéreo y saturación Dwell.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#d8c8a0",
                panel: "",
                text: "#3a2412",
                grille: "",
                knob: 4,
                style: 0,
            },
            params: vec![
                knob("dwell", "DWELL", 0.0, 10.0, 5.0, "%.1f"),
                knob("mix", "MIX", 0.0, 100.0, 25.0, "%.0f %%"),
                knob("tone", "TONE", 0.0, 10.0, 6.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "grand_hall",
            name: "Grand Hall",
            sub: "HALL REVERB",
            category: "time",
            inspired: "Reverb algorítmica Schroeder-Moorer / Freeverb",
            description: "Reverb amplia en estéreo: 8 filtros peine + 4 pasa-todos por canal con control de predelay.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#2a2f4a",
                panel: "",
                text: "#dfe6ff",
                grille: "",
                knob: 2,
                style: 0,
            },
            params: vec![
                knob("size", "SIZE", 0.0, 10.0, 6.0, "%.1f"),
                knob("damp", "DAMP", 0.0, 10.0, 5.0, "%.1f"),
                knob("pre", "PREDELAY", 0.0, 100.0, 20.0, "%.0f ms"),
                knob("mix", "MIX", 0.0, 100.0, 20.0, "%.0f %%"),
            ],
        },
    ];
    all.extend(extra_catalog());
    // Ordenar por categoría estándar y nombre
    let cat_rank = |c: &str| match c {
        "dynamics" => 0,
        "drive" => 1,
        "amp" => 2,
        "cab" => 3,
        "modulation" => 4,
        "time" => 5,
        _ => 6,
    };
    all.sort_by(|a, b| cat_rank(a.category).cmp(&cat_rank(b.category)).then(a.name.cmp(b.name)));
    all
}

pub fn find_block_meta(id: &str) -> Option<BlockMeta> {
    catalog().into_iter().find(|b| b.id == id)
}

// =====================================================================
// Estructuras DSP individuales de los 20 bloques
// =====================================================================

#[derive(Clone, Debug, Default)]
pub struct NoiseGateDsp {
    env: f64,
    g: f64,
    st: bool,
    lv_open: f64,
    lv_close: f64,
    att_c: f64,
    rel_c: f64,
    env_c: f64,
}
impl NoiseGateDsp {
    fn init(&mut self, _sr: f64) {
        self.reset();
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (thr, rel) = (p[0], p[1]);
        self.lv_open = tr_db(thr);
        self.lv_close = self.lv_open * 0.5;
        self.att_c = 1.0 - (-1.0 / (0.0008 * sr)).exp();
        self.rel_c = 1.0 - (-1.0 / (rel * 0.001 * sr)).exp();
        self.env_c = (-1.0 / (0.012 * sr)).exp();
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let ax = x.abs();
        self.env = if ax > self.env { ax } else { self.env * self.env_c };
        self.st = self.env > self.lv_open || (self.st && self.env > self.lv_close);
        let target = if self.st { 1.0 } else { 0.0 };
        let coeff = if target > self.g { self.att_c } else { self.rel_c };
        self.g += (target - self.g) * coeff;
        x * self.g
    }
    fn reset(&mut self) {
        self.env = 0.0;
        self.g = 0.0;
        self.st = false;
    }
}

#[derive(Clone, Debug, Default)]
pub struct DynaSqueezeDsp {
    env: f64,
    thr: f64,
    slope: f64,
    att: f64,
    rel: f64,
    mk: f64,
    tone: Lp1,
}
impl DynaSqueezeDsp {
    fn init(&mut self, sr: f64) {
        self.env = 0.0;
        self.tone.set(9000.0, sr);
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (output, sens) = (p[0], p[1]);
        self.thr = -12.0 - sens * 3.6;
        self.slope = 1.0 - 1.0 / 6.0;
        self.att = (-1.0 / (0.004 * sr)).exp();
        self.rel = (-1.0 / (0.35 * sr)).exp();
        self.mk = (-self.thr) * self.slope * 0.4 + (output - 5.0) * 2.4;
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let ax = x.abs();
        self.env = if ax > self.env {
            ax + (self.env - ax) * self.att
        } else {
            ax + (self.env - ax) * self.rel
        };
        let db = 20.0 * self.env.max(0.000001).log10();
        let gr = if db > self.thr {
            (db - self.thr) * self.slope
        } else {
            0.0
        };
        self.tone.process(x * tr_db(self.mk - gr))
    }
    fn reset(&mut self) {
        self.env = 0.0;
        self.tone.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct GreenScreamerDsp {
    os: Oversampler4x,
    hpin: Hp1,
    hpc: Hp1,
    lpc: Lp1,
    tone: Lp1,
    gain: f64,
    lvl: f64,
}
impl GreenScreamerDsp {
    fn init(&mut self, sr: f64) {
        self.os.init(sr);
        self.hpin.set(20.0, sr * 4.0);
        self.hpc.set(720.0, sr * 4.0);
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (drive, tone, level) = (p[0], p[1], p[2]);
        let rf = 51_000.0 + 500_000.0 * tr_logpot(drive / 10.0);
        self.gain = rf / 4700.0;
        self.lpc.set(1.0 / (2.0 * PI * rf * 51e-12), sr * 4.0);
        self.tone.set(700.0 * 9.0_f64.powf(tone / 10.0), sr);
        self.lvl = tr_db(-24.0 + level * 3.0);
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = self.hpin.process(u);
            let c = self.lpc.process(self.hpc.process(u) * self.gain);
            u += tr_diode(c, 0.45, 2.2);
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        self.tone.process(y) * self.lvl
    }
    fn reset(&mut self) {
        self.os.reset();
        self.hpin.reset();
        self.hpc.reset();
        self.lpc.reset();
        self.tone.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct GoldenHorseDsp {
    os: Oversampler4x,
    dhp: Hp1,
    dlp: Lp1,
    tre: Biquad,
    gd: f64,
    clean: f64,
    drv: f64,
    vol: f64,
}
impl GoldenHorseDsp {
    fn init(&mut self, sr: f64) {
        let sr4 = sr * 4.0;
        self.os.init(sr);
        self.dhp.set(420.0, sr4);
        self.dlp.set(5200.0, sr4);
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (gain, treble, output) = (p[0], p[1], p[2]);
        let gp = gain / 10.0;
        self.gd = tr_db(8.0 + 34.0 * tr_logpot(gp));
        self.clean = 1.0 - 0.8 * gp;
        self.drv = 0.3 + 0.9 * gp;
        self.tre.set_hs(1800.0, (treble - 5.0) * 2.4, sr);
        self.vol = tr_db(-20.0 + output * 3.2);
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            let c = self.dlp.process(self.dhp.process(u) * self.gd);
            let c = tr_diode(c, 0.3, 1.8);
            u = u * self.clean + c * self.drv;
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        self.tre.process(y) * self.vol
    }
    fn reset(&mut self) {
        self.os.reset();
        self.dhp.reset();
        self.dlp.reset();
        self.tre.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct DistOneDsp {
    os: Oversampler4x,
    inhp: Hp1,
    hpo: Hp1,
    lpo: Lp1,
    tlp: Lp1,
    thp: Hp1,
    g: f64,
    tmix: f64,
    lvl: f64,
}
impl DistOneDsp {
    fn init(&mut self, sr: f64) {
        let sr4 = sr * 4.0;
        self.os.init(sr);
        self.inhp.set(100.0, sr4);
        self.hpo.set(160.0, sr4);
        self.lpo.set(7000.0, sr4);
        self.tlp.set(234.0, sr);
        self.thp.set(1060.0, sr);
    }
    fn update(&mut self, p: &[f64], _sr: f64) {
        let (level, tone, dist) = (p[0], p[1], p[2]);
        self.g = tr_db(16.0 + dist * 3.2);
        self.tmix = tone / 10.0;
        self.lvl = tr_db(-26.0 + level * 3.6);
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = tr_tanh(self.inhp.process(u) * 4.0) * 0.5;
            u = self.lpo.process(self.hpo.process(u) * self.g);
            u = tr_diode(u, 0.6, 7.0);
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        y = self.tlp.process(y) * (1.0 - self.tmix) + self.thp.process(y) * self.tmix * 1.4;
        y * self.lvl * 2.0
    }
    fn reset(&mut self) {
        self.os.reset();
        self.inhp.reset();
        self.hpo.reset();
        self.lpo.reset();
        self.tlp.reset();
        self.thp.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct RodentDsp {
    os: Oversampler4x,
    hpin: Hp1,
    hpa: Hp1,
    hpb: Hp1,
    gbw: Lp1,
    flt: Lp1,
    ga: f64,
    gb: f64,
    vol: f64,
}
impl RodentDsp {
    fn init(&mut self, sr: f64) {
        let sr4 = sr * 4.0;
        self.os.init(sr);
        self.hpin.set(20.0, sr4);
        self.hpa.set(1539.0, sr4);
        self.hpb.set(60.0, sr4);
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (dist, filter, volume) = (p[0], p[1], p[2]);
        let r = 100_000.0 * tr_logpot(dist / 10.0);
        self.ga = r / 47.0;
        self.gb = r / 560.0;
        let g = 1.0 + self.ga;
        self.gbw
            .set((2_000_000.0 / g).clamp(800.0, 20_000.0), sr * 4.0);
        let f_flt = 1.0 / (2.0 * PI * (1500.0 + 100_000.0 * tr_logpot(filter / 10.0)) * 3.3e-9);
        self.flt.set(f_flt, sr);
        self.vol = tr_db(-30.0 + volume * 3.6);
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = self.hpin.process(u);
            u = u + self.hpa.process(u) * self.ga + self.hpb.process(u) * self.gb;
            u = self.gbw.process(u);
            u = tr_diode(u, 4.5, 8.0);
            u = tr_diode(u, 0.6, 6.0);
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        self.flt.process(y) * self.vol
    }
    fn reset(&mut self) {
        self.os.reset();
        self.hpin.reset();
        self.hpa.reset();
        self.hpb.reset();
        self.gbw.reset();
        self.flt.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct BigPiFuzzDsp {
    os: Oversampler4x,
    hpin: Hp1,
    s1hp: Hp1,
    s1lp: Lp1,
    s2hp: Hp1,
    s2lp: Lp1,
    tlp: Lp1,
    thp: Hp1,
    g1: f64,
    g2: f64,
    tmix: f64,
    vol: f64,
}
impl BigPiFuzzDsp {
    fn init(&mut self, sr: f64) {
        let sr4 = sr * 4.0;
        self.os.init(sr);
        self.hpin.set(90.0, sr4);
        self.s1hp.set(110.0, sr4);
        self.s1lp.set(2600.0, sr4);
        self.s2hp.set(110.0, sr4);
        self.s2lp.set(2600.0, sr4);
        self.tlp.set(408.0, sr);
        self.thp.set(1150.0, sr);
    }
    fn update(&mut self, p: &[f64], _sr: f64) {
        let (volume, tone, sustain) = (p[0], p[1], p[2]);
        self.g1 = tr_db(10.0 + sustain * 3.5);
        self.g2 = tr_db(26.0);
        self.tmix = tone / 10.0;
        self.vol = tr_db(-24.0 + volume * 3.6);
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = tr_tanh(self.hpin.process(u) * 3.0);
            let s1 = tr_diode(self.s1hp.process(u) * self.g1, 0.55, 2.5);
            u = self.s1lp.process(s1);
            let s2 = tr_diode(self.s2hp.process(u) * self.g2, 0.55, 2.5);
            u = self.s2lp.process(s2);
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        y = self.tlp.process(y) * (1.0 - self.tmix) + self.thp.process(y) * self.tmix * 1.6;
        y * self.vol * 2.0
    }
    fn reset(&mut self) {
        self.os.reset();
        self.hpin.reset();
        self.s1hp.reset();
        self.s1lp.reset();
        self.s2hp.reset();
        self.s2lp.reset();
        self.tlp.reset();
        self.thp.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct RoundFaceDsp {
    os: Oversampler4x,
    hpin: Hp1,
    lpo: Lp1,
    fat: Biquad,
    dc: Hp1,
    g: f64,
    bias: f64,
    vol: f64,
}
impl RoundFaceDsp {
    fn init(&mut self, sr: f64) {
        let sr4 = sr * 4.0;
        self.os.init(sr);
        self.hpin.set(60.0, sr4);
        self.lpo.set(6000.0, sr4);
        self.fat.set_ls(120.0, 3.0, sr);
        self.dc.set(15.0, sr);
    }
    fn update(&mut self, p: &[f64], _sr: f64) {
        let (volume, fuzz) = (p[0], p[1]);
        self.g = tr_db(14.0 + fuzz * 3.6);
        self.bias = 0.45 - fuzz * 0.02;
        self.vol = tr_db(-26.0 + volume * 3.6);
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = self.hpin.process(u) * self.g;
            u = tr_triode(u, self.bias);
            u = self.lpo.process(u);
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        self.dc.process(self.fat.process(y)) * self.vol
    }
    fn reset(&mut self) {
        self.os.reset();
        self.hpin.reset();
        self.lpo.reset();
        self.fat.reset();
        self.dc.reset();
    }
}

// ---------- Amplificadores ----------
#[derive(Clone, Debug, Default)]
pub struct BritPlexiDsp {
    amp: AmpEngine,
}
impl BritPlexiDsp {
    fn init(&mut self, sr: f64) {
        self.amp.cfg_pre(3, 14.0, 52.0, 0.25, 90.0, 9000.0, 25.0);
        self.amp.cfg_bright(2500.0, 6.0);
        self.amp
            .cfg_ts(220_000.0, 1_000_000.0, 22_000.0, 33_000.0, 470e-12, 22e-9, 22e-9, 3);
        self.amp.cfg_power(1.6, 1.2, 0.08, 3500.0, -4.0);
        self.amp.init(sr);
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (presence, bass, mid, treble, gain, master) = (p[0], p[1], p[2], p[3], p[4], p[5]);
        self.amp.update(gain, bass, mid, treble, presence, master, sr);
    }
}

#[derive(Clone, Debug, Default)]
pub struct BlackPanelDsp {
    amp: AmpEngine,
}
impl BlackPanelDsp {
    fn init(&mut self, sr: f64) {
        self.amp.cfg_pre(2, 0.0, 32.0, 0.12, 60.0, 14000.0, 15.0);
        self.amp.cfg_bright(1800.0, 8.0);
        self.amp
            .cfg_ts(250_000.0, 1_000_000.0, 25_000.0, 56_000.0, 250e-12, 20e-9, 20e-9, 1);
        self.amp.cfg_power(1.0, 0.35, 0.02, 4000.0, -2.0);
        self.amp.init(sr);
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (gain, treble, mid, bass, bright, master) = (p[0], p[1], p[2], p[3], p[4], p[5]);
        self.amp
            .cfg_bright(1800.0, if bright >= 0.5 { 8.0 } else { 0.0 });
        self.amp.update(gain, bass, mid, treble, 5.0, master, sr);
    }
}

#[derive(Clone, Debug, Default)]
pub struct ClassA30Dsp {
    amp: AmpEngine,
}
impl ClassA30Dsp {
    fn init(&mut self, sr: f64) {
        self.amp.cfg_pre(2, 10.0, 44.0, 0.35, 70.0, 12000.0, 20.0);
        self.amp.cfg_bright(3000.0, 4.0);
        self.amp
            .cfg_ts(1_000_000.0, 1_000_000.0, 10_000.0, 100_000.0, 50e-12, 22e-9, 22e-9, 1);
        self.amp.cfg_power(1.3, 0.6, 0.25, 2800.0, -4.0);
        self.amp.init(sr);
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (gain, treble, bass, cut, master) = (p[0], p[1], p[2], p[3], p[4]);
        self.amp
            .update(gain, bass, 5.0, treble, 10.0 - cut, master, sr);
    }
}

#[derive(Clone, Debug, Default)]
pub struct ModernRectoDsp {
    amp: AmpEngine,
}
impl ModernRectoDsp {
    fn init(&mut self, sr: f64) {
        self.amp.cfg_pre(4, 30.0, 72.0, 0.2, 140.0, 7000.0, 40.0);
        self.amp.cfg_bright(3500.0, 3.0);
        self.amp
            .cfg_ts(250_000.0, 250_000.0, 25_000.0, 100_000.0, 250e-12, 100e-9, 47e-9, 4);
        self.amp.cfg_power(1.8, 1.4, 0.05, 3000.0, -5.0);
        self.amp.init(sr);
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (gain, bass, mid, treble, presence, master) = (p[0], p[1], p[2], p[3], p[4], p[5]);
        self.amp.update(gain, bass, mid, treble, presence, master, sr);
    }
}

// ---------- Cab Sim ----------
#[derive(Clone, Debug, Default)]
pub struct CabSimDsp {
    hp: Biquad,
    p1: Biquad,
    p2: Biquad,
    p3: Biquad,
    p4: Biquad,
    lp1: Biquad,
    lp2: Biquad,
}
impl CabSimDsp {
    fn update(&mut self, p: &[f64], sr: f64) {
        let cab_type = p[0].round() as i32;
        let mic = p[1];
        let (hpf, hpq, f1, g1, q1, f2, g2, q2, f3, mut g3, q3, f4, g4, q4, mut lpf) = match cab_type
        {
            0 => (
                75.0, 0.6, 110.0, 2.0, 1.2, 700.0, -2.0, 1.0, 2400.0, 3.0, 1.4, 4200.0, -2.0, 2.0,
                6000.0,
            ),
            1 => (
                85.0, 0.8, 125.0, 2.5, 1.3, 500.0, -2.5, 1.0, 2800.0, 4.0, 1.6, 1200.0, 1.5, 1.0,
                6500.0,
            ),
            2 => (
                70.0, 1.2, 100.0, 4.5, 1.3, 400.0, -3.0, 0.9, 1800.0, 3.0, 1.0, 3200.0, 2.0, 2.0,
                4800.0,
            ),
            _ => (
                70.0, 1.2, 95.0, 4.0, 1.4, 550.0, -4.0, 0.9, 2600.0, 5.0, 1.4, 1300.0, 1.0, 1.0,
                5300.0,
            ),
        };
        lpf *= 0.7 + 0.06 * mic;
        g3 += (mic - 5.0) * 0.6;
        self.hp.set_hp(hpf, hpq, sr);
        self.p1.set_peak(f1, q1, g1, sr);
        self.p2.set_peak(f2, q2, g2, sr);
        self.p3.set_peak(f3, q3, g3, sr);
        self.p4.set_peak(f4, q4, g4, sr);
        self.lp1.set_lp(lpf, 0.5412, sr);
        self.lp2.set_lp(lpf, 1.3066, sr);
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut y = self.hp.process(x);
        y = self.p1.process(y);
        y = self.p2.process(y);
        y = self.p3.process(y);
        y = self.p4.process(y);
        y = self.lp1.process(y);
        self.lp2.process(y)
    }
    fn reset(&mut self) {
        self.hp.reset();
        self.p1.reset();
        self.p2.reset();
        self.p3.reset();
        self.p4.reset();
        self.lp1.reset();
        self.lp2.reset();
    }
}

// ---------- Modulación ----------
#[derive(Clone, Debug, Default)]
pub struct AquaChorusDsp {
    dl: DelayLine,
    lpl: Lp1,
    lpr: Lp1,
    ph: f64,
    inc: f64,
    base: f64,
    dep: f64,
    m: f64,
}
impl AquaChorusDsp {
    fn init(&mut self, sr: f64) {
        self.dl.init(0.03 * sr);
        self.lpl.set(7000.0, sr);
        self.lpr.set(7000.0, sr);
        self.ph = 0.0;
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (rate, depth, mix) = (p[0], p[1], p[2]);
        self.inc = rate / sr;
        self.base = 0.0065 * sr;
        self.dep = depth * 0.0003 * sr;
        self.m = mix / 100.0;
    }
    #[inline]
    fn process(&mut self, l: &mut f64, r: &mut f64) {
        self.dl.write((*l + *r) * 0.5);
        self.ph += self.inc;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
        }
        let tri = (self.ph * 4.0 - 2.0).abs() - 1.0;
        let wl = self.lpl.process(self.dl.read(self.base + self.dep * tri));
        let wr = self.lpr.process(self.dl.read(self.base - self.dep * tri));
        *l = *l * (1.0 - self.m * 0.5) + wl * self.m;
        *r = *r * (1.0 - self.m * 0.5) + wr * self.m;
    }
    fn reset(&mut self) {
        self.dl.clear();
        self.lpl.reset();
        self.lpr.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct OptoTremDsp {
    ph: f64,
    inc: f64,
    depth: f64,
    wv: i32,
    sm: Lp1,
}
impl OptoTremDsp {
    fn init(&mut self, sr: f64) {
        self.ph = 0.0;
        self.sm.set(60.0, sr);
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        self.inc = p[0] / sr;
        self.depth = p[1] / 10.0;
        self.wv = p[2].round() as i32;
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        self.ph += self.inc;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
        }
        let s = (2.0 * PI * self.ph).sin();
        let raw = match self.wv {
            0 => (0.5 + 0.5 * s).max(0.0).powf(1.8),
            1 => 0.5 + 0.5 * s,
            _ => {
                if s > 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
        };
        let lfo = self.sm.process(raw);
        x * (1.0 - self.depth * lfo)
    }
    fn reset(&mut self) {
        self.sm.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct PhaseNinetyDsp {
    ph: f64,
    inc: f64,
    fb: f64,
    last: f64,
    sr: f64,
    a1: Ap1,
    a2: Ap1,
    a3: Ap1,
    a4: Ap1,
}
impl PhaseNinetyDsp {
    fn init(&mut self, sr: f64) {
        self.ph = 0.0;
        self.last = 0.0;
        self.sr = sr;
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        self.sr = sr;
        self.inc = p[0] / sr;
        self.fb = if p[1].round() as i32 == 1 { 0.5 } else { 0.15 };
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        self.ph += self.inc;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
        }
        let lfo = 0.5 - 0.5 * (2.0 * PI * self.ph).cos();
        let f = 180.0 * 14.0_f64.powf(lfo);
        let t = (PI * f.min(self.sr * 0.45) / self.sr).tan();
        let k = (t - 1.0) / (t + 1.0);
        let mut v = x + self.fb * self.last;
        v = self.a1.process(v, k);
        v = self.a2.process(v, k);
        v = self.a3.process(v, k);
        v = self.a4.process(v, k);
        self.last = v;
        (x + v) * 0.5
    }
    fn reset(&mut self) {
        self.last = 0.0;
        self.a1.reset();
        self.a2.reset();
        self.a3.reset();
        self.a4.reset();
    }
}

// ---------- Delay y Reverb ----------
#[derive(Clone, Debug, Default)]
pub struct MemoryLaneDsp {
    dl: DelayLine,
    hp: Hp1,
    lp: Biquad,
    ph: f64,
    dcur: f64,
    sm: f64,
    tgt: f64,
    fbv: f64,
    bl: f64,
    mdep: f64,
    mrate: f64,
}
impl MemoryLaneDsp {
    fn init(&mut self, sr: f64) {
        self.dl.init(0.65 * sr);
        self.hp.set(80.0, sr);
        self.ph = 0.0;
        self.dcur = 0.32 * sr;
        self.sm = 1.0 - (-1.0 / (0.06 * sr)).exp();
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (dtime, feedback, blend, mod_mode) = (p[0], p[1], p[2], p[3].round() as i32);
        self.tgt = dtime * 0.001 * sr;
        self.fbv = feedback / 100.0 * 1.05;
        self.bl = blend / 100.0;
        self.lp
            .set_lp(2800.0 + (600.0 - dtime) * 6.0, 0.7071, sr);
        self.mdep = match mod_mode {
            1 => 0.0012 * sr,
            2 => 0.003 * sr,
            _ => 0.0,
        };
        self.mrate = (if mod_mode == 2 { 5.5 } else { 0.7 }) / sr;
    }
    #[inline]
    fn process(&mut self, l: &mut f64, r: &mut f64) {
        self.dcur += (self.tgt - self.dcur) * self.sm;
        self.ph += self.mrate;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
        }
        let d = self
            .dl
            .read(self.dcur + self.mdep * (2.0 * PI * self.ph).sin());
        let filtered = self.lp.process(self.hp.process(d));
        let fbk = tr_tanh(filtered * self.fbv * 1.2) / 1.2;
        self.dl.write((*l + *r) * 0.5 + fbk);
        *l = *l * (1.0 - self.bl * 0.5) + d * self.bl;
        *r = *r * (1.0 - self.bl * 0.5) + d * self.bl;
    }
    fn reset(&mut self) {
        self.dl.clear();
        self.hp.reset();
        self.lp.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct TapeEchoDsp {
    dl: DelayLine,
    hp: Hp1,
    lp: Biquad,
    bump: Biquad,
    w1: f64,
    w2: f64,
    dcur: f64,
    sm: f64,
    tgt: f64,
    fb: f64,
    lvl: f64,
    wa: f64,
    sr: f64,
}
impl TapeEchoDsp {
    fn init(&mut self, sr: f64) {
        self.sr = sr;
        self.dl.init(0.8 * sr);
        self.hp.set(120.0, sr);
        self.lp.set_lp(4200.0, 0.7071, sr);
        self.bump.set_peak(110.0, 1.0, 2.5, sr);
        self.w1 = 0.0;
        self.w2 = 0.0;
        self.dcur = 0.38 * sr;
        self.sm = 1.0 - (-1.0 / (0.12 * sr)).exp();
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        self.sr = sr;
        self.tgt = p[0] * 0.001 * sr;
        self.fb = p[1] / 100.0 * 1.1;
        self.lvl = p[2] / 100.0;
        self.wa = p[3] / 10.0;
    }
    #[inline]
    fn process(&mut self, l: &mut f64, r: &mut f64) {
        self.dcur += (self.tgt - self.dcur) * self.sm;
        self.w1 += 0.6 / self.sr;
        if self.w1 >= 1.0 {
            self.w1 -= 1.0;
        }
        self.w2 += 6.3 / self.sr;
        if self.w2 >= 1.0 {
            self.w2 -= 1.0;
        }
        let m = 1.0
            + self.wa
                * (0.004 * (2.0 * PI * self.w1).sin() + 0.0012 * (2.0 * PI * self.w2).sin());
        let d = self.dl.read(self.dcur * m);
        let v = (*l + *r) * 0.5 + self.fb * self.lp.process(self.hp.process(d));
        self.dl.write(tr_tanh(v * 1.3) / 1.3);
        let wet = self.bump.process(d) * self.lvl;
        *l += wet;
        *r += wet;
    }
    fn reset(&mut self) {
        self.dl.clear();
        self.hp.reset();
        self.lp.reset();
        self.bump.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct Spring63Dsp {
    dl1: DelayLine,
    dl2: DelayLine,
    hp: Biquad,
    l1: Lp1,
    l2: Lp1,
    outl: Biquad,
    outr: Biquad,
    a: [Ap1; 8],
    c: [Ap1; 8],
    d1: f64,
    d2: f64,
    drive: f64,
    m: f64,
    fb: f64,
}
impl Spring63Dsp {
    fn init(&mut self, sr: f64) {
        self.dl1.init(0.06 * sr);
        self.dl2.init(0.07 * sr);
        self.hp.set_hp(250.0, 0.7071, sr);
        self.l1.set(4500.0, sr);
        self.l2.set(4200.0, sr);
        self.d1 = 0.0371 * sr;
        self.d2 = 0.0419 * sr;
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (dwell, mix, tone) = (p[0], p[1], p[2]);
        self.drive = tr_db(-6.0 + dwell * 2.4);
        self.m = mix / 100.0;
        self.fb = 0.78;
        self.outl.set_lp(2000.0 + tone * 500.0, 0.7071, sr);
        self.outr.set_lp(2000.0 + tone * 500.0, 0.7071, sr);
    }
    #[inline]
    fn process(&mut self, l: &mut f64, r: &mut f64) {
        let inp = tr_tanh(self.hp.process((*l + *r) * 0.5) * self.drive) * 0.5;

        let mut v = inp + self.fb * self.l1.process(self.dl1.read(self.d1));
        for ap in &mut self.a {
            v = ap.process(v, 0.62);
        }
        self.dl1.write(v);

        let mut w = inp + self.fb * self.l2.process(self.dl2.read(self.d2));
        for ap in &mut self.c {
            w = ap.process(w, 0.58);
        }
        self.dl2.write(w);

        *l += self.outl.process(v) * self.m * 1.5;
        *r += self.outr.process(w) * self.m * 1.5;
    }
    fn reset(&mut self) {
        self.dl1.clear();
        self.dl2.clear();
        for ap in &mut self.a {
            ap.reset();
        }
        for ap in &mut self.c {
            ap.reset();
        }
    }
}

#[derive(Clone, Debug, Default)]
struct HallComb {
    buf: Vec<f64>,
    idx: usize,
    filt: f64,
}
impl HallComb {
    fn init(&mut self, n: f64) {
        let sz = (n.floor() as usize).max(1);
        self.buf.clear();
        self.buf.resize(sz, 0.0);
        self.idx = 0;
        self.filt = 0.0;
    }
    #[inline]
    fn process(&mut self, x: f64, fb: f64, d: f64) -> f64 {
        let o = self.buf[self.idx];
        self.filt = o * (1.0 - d) + self.filt * d;
        self.buf[self.idx] = x + self.filt * fb;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        o
    }
    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
        self.filt = 0.0;
    }
}

#[derive(Clone, Debug, Default)]
struct HallAp {
    buf: Vec<f64>,
    idx: usize,
}
impl HallAp {
    fn init(&mut self, n: f64) {
        let sz = (n.floor() as usize).max(1);
        self.buf.clear();
        self.buf.resize(sz, 0.0);
        self.idx = 0;
    }
    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let bo = self.buf[self.idx];
        self.buf[self.idx] = x + bo * 0.5;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        bo - x
    }
    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
    }
}

#[derive(Clone, Debug, Default)]
pub struct GrandHallDsp {
    pd: DelayLine,
    cl: [HallComb; 8],
    cr: [HallComb; 8],
    al: [HallAp; 4],
    ar: [HallAp; 4],
    fb: f64,
    dm: f64,
    pdl: f64,
    m: f64,
}
impl GrandHallDsp {
    fn init(&mut self, sr: f64) {
        let sc = sr / 44100.0;
        self.pd.init(0.11 * sr);
        let cl_lens = [1116.0, 1188.0, 1277.0, 1356.0, 1422.0, 1491.0, 1557.0, 1617.0];
        let cr_lens = [1139.0, 1211.0, 1300.0, 1379.0, 1445.0, 1514.0, 1580.0, 1640.0];
        let al_lens = [556.0, 441.0, 341.0, 225.0];
        let ar_lens = [579.0, 464.0, 364.0, 248.0];
        for i in 0..8 {
            self.cl[i].init(cl_lens[i] * sc);
            self.cr[i].init(cr_lens[i] * sc);
        }
        for i in 0..4 {
            self.al[i].init(al_lens[i] * sc);
            self.ar[i].init(ar_lens[i] * sc);
        }
    }
    fn update(&mut self, p: &[f64], sr: f64) {
        let (size, damp, pre, mix) = (p[0], p[1], p[2], p[3]);
        self.fb = 0.7 + size * 0.028;
        self.dm = damp * 0.04;
        self.pdl = (pre * 0.001 * sr).max(1.0);
        self.m = mix / 100.0;
    }
    #[inline]
    fn process(&mut self, l: &mut f64, r: &mut f64) {
        self.pd.write((*l + *r) * 0.5 * 0.015);
        let inp = self.pd.read(self.pdl);
        let mut ol = 0.0;
        let mut orr = 0.0;
        for i in 0..8 {
            ol += self.cl[i].process(inp, self.fb, self.dm);
            orr += self.cr[i].process(inp, self.fb, self.dm);
        }
        for i in 0..4 {
            ol = self.al[i].process(ol);
            orr = self.ar[i].process(orr);
        }
        *l += ol * 3.0 * self.m;
        *r += orr * 3.0 * self.m;
    }
    fn reset(&mut self) {
        self.pd.clear();
        for c in &mut self.cl {
            c.clear();
        }
        for c in &mut self.cr {
            c.clear();
        }
        for a in &mut self.al {
            a.clear();
        }
        for a in &mut self.ar {
            a.clear();
        }
    }
}

// =====================================================================
// Enum polimórfico sin overhead de trait-objects y clonable
// =====================================================================
#[derive(Clone, Debug)]
pub enum BlockDsp {
    NoiseGate(NoiseGateDsp),
    DynaSqueeze(DynaSqueezeDsp),
    StudioComp(StudioCompDsp),
    AutoWah(AutoWahDsp),
    GraphicEq(Box<GraphicEqDsp>),
    GreenScreamer(GreenScreamerDsp),
    GoldenHorse(GoldenHorseDsp),
    DistOne(DistOneDsp),
    Rodent(RodentDsp),
    BigPiFuzz(BigPiFuzzDsp),
    RoundFace(RoundFaceDsp),
    BluesDriver(BluesDriverDsp),
    CleanBoost(CleanBoostDsp),
    KingBreaker(KingBreakerDsp),
    MetalZone(MetalZoneDsp),
    OctaFuzz(OctaFuzzDsp),
    TrebBoost(TrebBoostDsp),
    BritPlexi(Box<BritPlexiDsp>),
    BlackPanel(Box<BlackPanelDsp>),
    ClassA30(Box<ClassA30Dsp>),
    ModernRecto(Box<ModernRectoDsp>),
    Brit800(Box<Brit800Dsp>),
    Tweed59(Box<Tweed59Dsp>),
    Fire5150(Box<Fire5150Dsp>),
    Sold100(Box<Sold100Dsp>),
    OrangeRock(Box<OrangeRockDsp>),
    Jazz120(Box<Jazz120Dsp>),
    CabSim(CabSimDsp),
    CabPro(Box<CabProDsp>),
    AquaChorus(AquaChorusDsp),
    OptoTrem(OptoTremDsp),
    PhaseNinety(PhaseNinetyDsp),
    JetFlanger(JetFlangerDsp),
    UniVibe(UniVibeDsp),
    RotaryCab(RotaryCabDsp),
    MemoryLane(MemoryLaneDsp),
    TapeEcho(TapeEchoDsp),
    Spring63(Box<Spring63Dsp>),
    GrandHall(Box<GrandHallDsp>),
    DigitalDelay(DigitalDelayDsp),
    ShimmerVerb(Box<ShimmerVerbDsp>),
    PlateVerb(Box<PlateVerbDsp>),
}

impl BlockDsp {
    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "noise_gate" => Self::NoiseGate(NoiseGateDsp::default()),
            "dyna_squeeze" => Self::DynaSqueeze(DynaSqueezeDsp::default()),
            "studio_comp" => Self::StudioComp(StudioCompDsp::default()),
            "auto_wah" => Self::AutoWah(AutoWahDsp::default()),
            "graphic_eq" => Self::GraphicEq(Box::default()),
            "green_screamer" => Self::GreenScreamer(GreenScreamerDsp::default()),
            "golden_horse" => Self::GoldenHorse(GoldenHorseDsp::default()),
            "dist_one" => Self::DistOne(DistOneDsp::default()),
            "rodent" => Self::Rodent(RodentDsp::default()),
            "big_pi_fuzz" => Self::BigPiFuzz(BigPiFuzzDsp::default()),
            "round_face" => Self::RoundFace(RoundFaceDsp::default()),
            "blues_driver" => Self::BluesDriver(BluesDriverDsp::default()),
            "clean_boost" => Self::CleanBoost(CleanBoostDsp::default()),
            "king_breaker" => Self::KingBreaker(KingBreakerDsp::default()),
            "metal_zone" => Self::MetalZone(MetalZoneDsp::default()),
            "octa_fuzz" => Self::OctaFuzz(OctaFuzzDsp::default()),
            "treb_boost" => Self::TrebBoost(TrebBoostDsp::default()),
            "brit_plexi" => Self::BritPlexi(Box::default()),
            "black_panel" => Self::BlackPanel(Box::default()),
            "class_a30" => Self::ClassA30(Box::default()),
            "modern_recto" => Self::ModernRecto(Box::default()),
            "brit_800" => Self::Brit800(Box::default()),
            "tweed_59" => Self::Tweed59(Box::default()),
            "fire_5150" => Self::Fire5150(Box::default()),
            "sold_100" => Self::Sold100(Box::default()),
            "orange_rock" => Self::OrangeRock(Box::default()),
            "jazz_120" => Self::Jazz120(Box::default()),
            "cab_sim" => Self::CabSim(CabSimDsp::default()),
            "cab_pro" => Self::CabPro(Box::default()),
            "aqua_chorus" => Self::AquaChorus(AquaChorusDsp::default()),
            "opto_trem" => Self::OptoTrem(OptoTremDsp::default()),
            "phase_ninety" => Self::PhaseNinety(PhaseNinetyDsp::default()),
            "jet_flanger" => Self::JetFlanger(JetFlangerDsp::default()),
            "uni_vibe" => Self::UniVibe(UniVibeDsp::default()),
            "rotary_cab" => Self::RotaryCab(RotaryCabDsp::default()),
            "memory_lane" => Self::MemoryLane(MemoryLaneDsp::default()),
            "tape_echo" => Self::TapeEcho(TapeEchoDsp::default()),
            "spring_63" => Self::Spring63(Box::default()),
            "grand_hall" => Self::GrandHall(Box::default()),
            "digital_delay" => Self::DigitalDelay(DigitalDelayDsp::default()),
            "shimmer_verb" => Self::ShimmerVerb(Box::default()),
            "plate_verb" => Self::PlateVerb(Box::default()),
            _ => return None,
        })
    }

    pub fn is_stereo(&self) -> bool {
        matches!(
            self,
            Self::Jazz120(_)
                | Self::AquaChorus(_)
                | Self::JetFlanger(_)
                | Self::RotaryCab(_)
                | Self::MemoryLane(_)
                | Self::TapeEcho(_)
                | Self::Spring63(_)
                | Self::GrandHall(_)
                | Self::DigitalDelay(_)
                | Self::ShimmerVerb(_)
                | Self::PlateVerb(_)
        )
    }

    pub fn init(&mut self, sr: f64) {
        match self {
            Self::NoiseGate(d) => d.init(sr),
            Self::DynaSqueeze(d) => d.init(sr),
            Self::StudioComp(d) => d.init(sr),
            Self::AutoWah(d) => d.init(sr),
            Self::GraphicEq(d) => d.init(sr),
            Self::GreenScreamer(d) => d.init(sr),
            Self::GoldenHorse(d) => d.init(sr),
            Self::DistOne(d) => d.init(sr),
            Self::Rodent(d) => d.init(sr),
            Self::BigPiFuzz(d) => d.init(sr),
            Self::RoundFace(d) => d.init(sr),
            Self::BluesDriver(d) => d.init(sr),
            Self::CleanBoost(d) => d.init(sr),
            Self::KingBreaker(d) => d.init(sr),
            Self::MetalZone(d) => d.init(sr),
            Self::OctaFuzz(d) => d.init(sr),
            Self::TrebBoost(d) => d.init(sr),
            Self::BritPlexi(d) => d.init(sr),
            Self::BlackPanel(d) => d.init(sr),
            Self::ClassA30(d) => d.init(sr),
            Self::ModernRecto(d) => d.init(sr),
            Self::Brit800(d) => d.init(sr),
            Self::Tweed59(d) => d.init(sr),
            Self::Fire5150(d) => d.init(sr),
            Self::Sold100(d) => d.init(sr),
            Self::OrangeRock(d) => d.init(sr),
            Self::Jazz120(d) => d.init(sr),
            Self::CabSim(_) => {}
            Self::CabPro(_) => {}
            Self::AquaChorus(d) => d.init(sr),
            Self::OptoTrem(d) => d.init(sr),
            Self::PhaseNinety(d) => d.init(sr),
            Self::JetFlanger(d) => d.init(sr),
            Self::UniVibe(d) => d.init(sr),
            Self::RotaryCab(d) => d.init(sr),
            Self::MemoryLane(d) => d.init(sr),
            Self::TapeEcho(d) => d.init(sr),
            Self::Spring63(d) => d.init(sr),
            Self::GrandHall(d) => d.init(sr),
            Self::DigitalDelay(d) => d.init(sr),
            Self::ShimmerVerb(d) => d.init(sr),
            Self::PlateVerb(d) => d.init(sr),
        }
    }

    pub fn update(&mut self, params: &[f64], sr: f64) {
        match self {
            Self::NoiseGate(d) => d.update(params, sr),
            Self::DynaSqueeze(d) => d.update(params, sr),
            Self::StudioComp(d) => d.update(params, sr),
            Self::AutoWah(d) => d.update(params, sr),
            Self::GraphicEq(d) => d.update(params, sr),
            Self::GreenScreamer(d) => d.update(params, sr),
            Self::GoldenHorse(d) => d.update(params, sr),
            Self::DistOne(d) => d.update(params, sr),
            Self::Rodent(d) => d.update(params, sr),
            Self::BigPiFuzz(d) => d.update(params, sr),
            Self::RoundFace(d) => d.update(params, sr),
            Self::BluesDriver(d) => d.update(params, sr),
            Self::CleanBoost(d) => d.update(params, sr),
            Self::KingBreaker(d) => d.update(params, sr),
            Self::MetalZone(d) => d.update(params, sr),
            Self::OctaFuzz(d) => d.update(params, sr),
            Self::TrebBoost(d) => d.update(params, sr),
            Self::BritPlexi(d) => d.update(params, sr),
            Self::BlackPanel(d) => d.update(params, sr),
            Self::ClassA30(d) => d.update(params, sr),
            Self::ModernRecto(d) => d.update(params, sr),
            Self::Brit800(d) => d.update(params, sr),
            Self::Tweed59(d) => d.update(params, sr),
            Self::Fire5150(d) => d.update(params, sr),
            Self::Sold100(d) => d.update(params, sr),
            Self::OrangeRock(d) => d.update(params, sr),
            Self::Jazz120(d) => d.update(params, sr),
            Self::CabSim(d) => d.update(params, sr),
            Self::CabPro(d) => d.update(params, sr),
            Self::AquaChorus(d) => d.update(params, sr),
            Self::OptoTrem(d) => d.update(params, sr),
            Self::PhaseNinety(d) => d.update(params, sr),
            Self::JetFlanger(d) => d.update(params, sr),
            Self::UniVibe(d) => d.update(params, sr),
            Self::RotaryCab(d) => d.update(params, sr),
            Self::MemoryLane(d) => d.update(params, sr),
            Self::TapeEcho(d) => d.update(params, sr),
            Self::Spring63(d) => d.update(params, sr),
            Self::GrandHall(d) => d.update(params, sr),
            Self::DigitalDelay(d) => d.update(params, sr),
            Self::ShimmerVerb(d) => d.update(params, sr),
            Self::PlateVerb(d) => d.update(params, sr),
        }
    }

    #[inline]
    pub fn process_mono(&mut self, x: f64) -> f64 {
        match self {
            Self::NoiseGate(d) => d.process(x),
            Self::DynaSqueeze(d) => d.process(x),
            Self::StudioComp(d) => d.process(x),
            Self::AutoWah(d) => d.process(x),
            Self::GraphicEq(d) => d.process(x),
            Self::GreenScreamer(d) => d.process(x),
            Self::GoldenHorse(d) => d.process(x),
            Self::DistOne(d) => d.process(x),
            Self::Rodent(d) => d.process(x),
            Self::BigPiFuzz(d) => d.process(x),
            Self::RoundFace(d) => d.process(x),
            Self::BluesDriver(d) => d.process(x),
            Self::CleanBoost(d) => d.process(x),
            Self::KingBreaker(d) => d.process(x),
            Self::MetalZone(d) => d.process(x),
            Self::OctaFuzz(d) => d.process(x),
            Self::TrebBoost(d) => d.process(x),
            Self::BritPlexi(d) => d.amp.process(x),
            Self::BlackPanel(d) => d.amp.process(x),
            Self::ClassA30(d) => d.amp.process(x),
            Self::ModernRecto(d) => d.amp.process(x),
            Self::Brit800(d) => d.amp.process(x),
            Self::Tweed59(d) => d.amp.process(x),
            Self::Fire5150(d) => d.amp.process(x),
            Self::Sold100(d) => d.amp.process(x),
            Self::OrangeRock(d) => d.amp.process(x),
            Self::CabSim(d) => d.process(x),
            Self::CabPro(d) => d.process(x),
            Self::OptoTrem(d) => d.process(x),
            Self::PhaseNinety(d) => d.process(x),
            Self::UniVibe(d) => d.process(x),
            _ => x,
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, l: &mut f64, r: &mut f64) {
        match self {
            Self::Jazz120(d) => d.process(l, r),
            Self::AquaChorus(d) => d.process(l, r),
            Self::JetFlanger(d) => d.process(l, r),
            Self::RotaryCab(d) => d.process(l, r),
            Self::MemoryLane(d) => d.process(l, r),
            Self::TapeEcho(d) => d.process(l, r),
            Self::Spring63(d) => d.process(l, r),
            Self::GrandHall(d) => d.process(l, r),
            Self::DigitalDelay(d) => d.process(l, r),
            Self::ShimmerVerb(d) => d.process(l, r),
            Self::PlateVerb(d) => d.process(l, r),
            _ => {}
        }
    }

    pub fn reset(&mut self) {
        match self {
            Self::NoiseGate(d) => d.reset(),
            Self::DynaSqueeze(d) => d.reset(),
            Self::StudioComp(d) => d.reset(),
            Self::AutoWah(d) => d.reset(),
            Self::GraphicEq(d) => d.reset(),
            Self::GreenScreamer(d) => d.reset(),
            Self::GoldenHorse(d) => d.reset(),
            Self::DistOne(d) => d.reset(),
            Self::Rodent(d) => d.reset(),
            Self::BigPiFuzz(d) => d.reset(),
            Self::RoundFace(d) => d.reset(),
            Self::BluesDriver(d) => d.reset(),
            Self::CleanBoost(d) => d.reset(),
            Self::KingBreaker(d) => d.reset(),
            Self::MetalZone(d) => d.reset(),
            Self::OctaFuzz(d) => d.reset(),
            Self::TrebBoost(d) => d.reset(),
            Self::BritPlexi(d) => d.amp.reset(),
            Self::BlackPanel(d) => d.amp.reset(),
            Self::ClassA30(d) => d.amp.reset(),
            Self::ModernRecto(d) => d.amp.reset(),
            Self::Brit800(d) => d.amp.reset(),
            Self::Tweed59(d) => d.amp.reset(),
            Self::Fire5150(d) => d.amp.reset(),
            Self::Sold100(d) => d.amp.reset(),
            Self::OrangeRock(d) => d.amp.reset(),
            Self::Jazz120(d) => d.reset(),
            Self::CabSim(d) => d.reset(),
            Self::CabPro(d) => d.reset(),
            Self::AquaChorus(d) => d.reset(),
            Self::OptoTrem(d) => d.reset(),
            Self::PhaseNinety(d) => d.reset(),
            Self::JetFlanger(d) => d.reset(),
            Self::UniVibe(d) => d.reset(),
            Self::RotaryCab(d) => d.reset(),
            Self::MemoryLane(d) => d.reset(),
            Self::TapeEcho(d) => d.reset(),
            Self::Spring63(d) => d.reset(),
            Self::GrandHall(d) => d.reset(),
            Self::DigitalDelay(d) => d.reset(),
            Self::ShimmerVerb(d) => d.reset(),
            Self::PlateVerb(d) => d.reset(),
        }
    }
}

// =====================================================================
// Cadena de procesado completa (RackChain) idéntica a generator.lua
// =====================================================================
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SlotSpec {
    pub uid: u64,
    pub block_id: String,
    pub on: bool,
    pub params: Vec<f64>,
}

#[derive(Clone, Debug)]
struct CompiledSlot {
    uid: u64,
    on: bool,
    params: Vec<f64>,
    dsp_l: BlockDsp,
    dsp_r: Option<BlockDsp>,
}

#[derive(Clone, Debug)]
pub struct RackChain {
    srate: f64,
    pub in_sel: u8, // 0 = In 1, 1 = In 2, 2 = L+R
    pub in_gain_db: f64,
    pub out_vol_db: f64,
    pub tuner_mute: bool,
    pub bypass_all: bool,
    in_gain_lin: f64,
    out_vol_lin: f64,
    slots: Vec<CompiledSlot>,
}

impl RackChain {
    pub fn build(
        specs: &[SlotSpec],
        in_sel: u8,
        in_gain_db: f64,
        out_vol_db: f64,
        tuner_mute: bool,
        srate: f64,
    ) -> Self {
        let mut stereo_seen = false;
        let mut slots = Vec::with_capacity(specs.len());

        for sp in specs {
            let Some(meta) = find_block_meta(&sp.block_id) else {
                continue;
            };
            let Some(mut dsp_l) = BlockDsp::from_id(&sp.block_id) else {
                continue;
            };
            let mut params = Vec::with_capacity(meta.params.len());
            for (i, pm) in meta.params.iter().enumerate() {
                let val = sp.params.get(i).copied().unwrap_or(pm.default);
                params.push(val.clamp(pm.min, pm.max));
            }
            dsp_l.init(srate);
            dsp_l.update(&params, srate);

            let is_st = dsp_l.is_stereo();
            let dsp_r = if is_st {
                stereo_seen = true;
                None
            } else if stereo_seen {
                let mut r_copy = dsp_l.clone();
                r_copy.init(srate);
                r_copy.update(&params, srate);
                Some(r_copy)
            } else {
                None
            };

            slots.push(CompiledSlot {
                uid: sp.uid,
                on: sp.on,
                params,
                dsp_l,
                dsp_r,
            });
        }

        Self {
            srate,
            in_sel,
            in_gain_db,
            out_vol_db,
            tuner_mute,
            bypass_all: false,
            in_gain_lin: tr_db(in_gain_db),
            out_vol_lin: tr_db(out_vol_db),
            slots,
        }
    }

    pub fn set_header(
        &mut self,
        in_sel: u8,
        in_gain_db: f64,
        out_vol_db: f64,
        tuner_mute: bool,
        bypass_all: bool,
    ) {
        self.in_sel = in_sel;
        self.in_gain_db = in_gain_db;
        self.out_vol_db = out_vol_db;
        self.tuner_mute = tuner_mute;
        self.bypass_all = bypass_all;
        self.in_gain_lin = tr_db(in_gain_db);
        self.out_vol_lin = tr_db(out_vol_db);
    }

    pub fn set_bypass(&mut self, uid: u64, on: bool) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.uid == uid) {
            if on && !slot.on {
                slot.dsp_l.reset();
                if let Some(r) = &mut slot.dsp_r {
                    r.reset();
                }
            }
            slot.on = on;
        }
    }

    pub fn set_param(&mut self, uid: u64, param_idx: usize, value: f64) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.uid == uid) {
            if let Some(p) = slot.params.get_mut(param_idx) {
                *p = value;
                slot.dsp_l.update(&slot.params, self.srate);
                if let Some(r) = &mut slot.dsp_r {
                    r.update(&slot.params, self.srate);
                }
            }
        }
    }

    /// Procesa una muestra estéreo de entrada `(in_l, in_r)` y devuelve `(dry_mono, out_l, out_r)`.
    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64, f64) {
        let raw_in = match self.in_sel {
            0 => in_l,
            1 => in_r,
            _ => (in_l + in_r) * 0.5,
        };
        let mut tr_x = raw_in * self.in_gain_lin;
        let dry_for_meter = tr_x;

        if self.tuner_mute {
            return (dry_for_meter, 0.0, 0.0);
        }
        if self.bypass_all {
            let out = (tr_x * self.out_vol_lin).clamp(-1.0, 1.0);
            return (dry_for_meter, out, out);
        }

        let mut st = false;
        let mut tr_l = 0.0;
        let mut tr_r = 0.0;

        for slot in &mut self.slots {
            if slot.dsp_l.is_stereo() {
                if !st {
                    tr_l = tr_x;
                    tr_r = tr_x;
                    st = true;
                }
                if slot.on {
                    slot.dsp_l.process_stereo(&mut tr_l, &mut tr_r);
                }
            } else if slot.dsp_r.is_some() {
                if !st {
                    tr_l = tr_x;
                    tr_r = tr_x;
                    st = true;
                }
                if slot.on {
                    tr_l = slot.dsp_l.process_mono(tr_l);
                    if let Some(r_dsp) = &mut slot.dsp_r {
                        tr_r = r_dsp.process_mono(tr_r);
                    }
                }
            } else if slot.on {
                tr_x = slot.dsp_l.process_mono(tr_x);
            }
        }

        if !st {
            tr_l = tr_x;
            tr_r = tr_x;
        }

        let out_l = (tr_l * self.out_vol_lin).clamp(-1.0, 1.0);
        let out_r = (tr_r * self.out_vol_lin).clamp(-1.0, 1.0);
        (dry_for_meter, out_l, out_r)
    }
}
