//! 22 bloques DSP adicionales inspirados en los pedales, amplificadores, pafles y efectos
//! más míticos de la historia de la guitarra eléctrica.

use std::f64::consts::PI;

use crate::blocks::{BlockMeta, IoMode, ParamMeta, UiMeta};
use crate::dsp::{
    tr_db, tr_diode, tr_logpot, tr_tanh, tr_triode, AmpEngine, Ap1, Biquad, DelayLine, Hp1, Lp1,
    Oversampler4x,
};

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

/// Metadatos de los 22 bloques míticos adicionales.
pub fn extra_catalog() -> Vec<BlockMeta> {
    vec![
        // ================= DYNAMICS / TONE =================
        BlockMeta {
            id: "studio_comp",
            name: "Studio 1176",
            sub: "FET LIMITER",
            category: "dynamics",
            inspired: "Universal Audio 1176 / Origin Cali76",
            description: "Compresor FET de estudio ultrarrápido con mezcla paralela (Blend) y modo ALL-buttons.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#22252b",
                panel: "",
                text: "#f0f2f5",
                grille: "",
                knob: 2,
                style: 2,
            },
            params: vec![
                knob("input", "INPUT", 0.0, 10.0, 5.0, "%.1f"),
                knob("attack", "ATTACK", 0.1, 20.0, 1.5, "%.1f ms"),
                knob("release", "RELEASE", 50.0, 800.0, 200.0, "%.0f ms"),
                selector("ratio", "RATIO", 0, &["4:1", "8:1", "12:1", "ALL"]),
                knob("blend", "BLEND", 0.0, 100.0, 85.0, "%.0f %%"),
                knob("output", "OUTPUT", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "auto_wah",
            name: "Cry Envelope",
            sub: "ENVELOPE / AUTO-WAH",
            category: "dynamics",
            inspired: "Mu-Tron III / Dunlop Cry Baby",
            description: "Filtro wah resonante controlado por la dinámica de tu púa (UP/DOWN) o modo Wah fijo.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#5d2e8c",
                panel: "",
                text: "#f7ecff",
                grille: "",
                knob: 1,
                style: 0,
            },
            params: vec![
                knob("sens", "SENS", 0.0, 10.0, 6.0, "%.1f"),
                knob("q", "PEAK Q", 1.0, 10.0, 4.5, "%.1f"),
                knob("range", "RANGE", 0.0, 10.0, 6.0, "%.1f"),
                selector("mode", "MODO", 0, &["UP", "DOWN", "WAH FIJO"]),
            ],
        },
        BlockMeta {
            id: "graphic_eq",
            name: "Seven Band EQ",
            sub: "7-BAND GRAPHIC EQ",
            category: "dynamics",
            inspired: "Boss GE-7 / MXR Graphic EQ",
            description: "Ecualizador gráfico de 7 bandas clave de guitarra para recortar medios en metal o realzar solos.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#d9dce2",
                panel: "",
                text: "#181a20",
                grille: "",
                knob: 0,
                style: 2,
            },
            params: vec![
                knob("b100", "100 Hz", -15.0, 15.0, 0.0, "%.1f dB"),
                knob("b200", "200 Hz", -15.0, 15.0, 0.0, "%.1f dB"),
                knob("b400", "400 Hz", -15.0, 15.0, 0.0, "%.1f dB"),
                knob("b800", "800 Hz", -15.0, 15.0, 0.0, "%.1f dB"),
                knob("b1600", "1.6 kHz", -15.0, 15.0, 0.0, "%.1f dB"),
                knob("b3200", "3.2 kHz", -15.0, 15.0, 0.0, "%.1f dB"),
                knob("b6400", "6.4 kHz", -15.0, 15.0, 0.0, "%.1f dB"),
                knob("level", "LEVEL", -15.0, 15.0, 0.0, "%.1f dB"),
            ],
        },
        // ================= DRIVE / BOOST / FUZZ =================
        BlockMeta {
            id: "blues_driver",
            name: "Cobalt Drive",
            sub: "BLUES OVERDRIVE",
            category: "drive",
            inspired: "Boss BD-2 Blues Driver",
            description: "Overdrive JFET ultra-sensible al toque de la púa: desde crunch cristalino hasta fuzz crudo.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#1b4d9e",
                panel: "",
                text: "#f2f6ff",
                grille: "",
                knob: 0,
                style: 0,
            },
            params: vec![
                knob("level", "LEVEL", 0.0, 10.0, 5.0, "%.1f"),
                knob("tone", "TONE", 0.0, 10.0, 5.0, "%.1f"),
                knob("gain", "GAIN", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "clean_boost",
            name: "Micro Boost",
            sub: "CLEAN PREAMP BOOST",
            category: "drive",
            inspired: "MXR Micro Amp / Xotic EP Booster",
            description: "Booster limpio de previo FET (+24 dB) para empujar amplis a válvulas o subir el volumen en solos.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#e8e3d8",
                panel: "",
                text: "#181818",
                grille: "",
                knob: 0,
                style: 0,
            },
            params: vec![
                knob("boost", "BOOST", 0.0, 10.0, 5.0, "%.1f"),
                knob("tone", "TONE", 0.0, 10.0, 5.0, "%.1f"),
                selector("mode", "VOICING", 0, &["WARM", "BRIGHT"]),
            ],
        },
        BlockMeta {
            id: "king_breaker",
            name: "Crown Breaker",
            sub: "BRITISH OVERDRIVE",
            category: "drive",
            inspired: "Marshall Bluesbreaker / King of Tone",
            description: "Overdrive boutique abierto y transparente que respeta los graves con selector OD / DIST.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#5a1b3a",
                panel: "",
                text: "#f5d77f",
                grille: "",
                knob: 3,
                style: 2,
            },
            params: vec![
                knob("drive", "DRIVE", 0.0, 10.0, 5.0, "%.1f"),
                knob("tone", "TONE", 0.0, 10.0, 5.0, "%.1f"),
                knob("volume", "VOLUME", 0.0, 10.0, 5.0, "%.1f"),
                selector("clip", "CLIP", 0, &["OD", "DIST"]),
            ],
        },
        BlockMeta {
            id: "metal_zone",
            name: "Chainsaw HM",
            sub: "EXTREME METAL DIST",
            category: "drive",
            inspired: "Boss MT-2 Metal Zone / HM-2",
            description: "Distorsión extrema con EQ activo de 3 bandas y barrido paramétrico de medios (scoop o chainsaw).",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#18181b",
                panel: "",
                text: "#ff6a1a",
                grille: "",
                knob: 0,
                style: 0,
            },
            params: vec![
                knob("dist", "DIST", 0.0, 10.0, 7.0, "%.1f"),
                knob("low", "LOW", -12.0, 12.0, 3.0, "%.1f dB"),
                knob("mid_freq", "MID FREQ", 200.0, 4000.0, 1000.0, "%.0f Hz"),
                knob("mid", "MID", -12.0, 12.0, -2.0, "%.1f dB"),
                knob("high", "HIGH", -12.0, 12.0, 3.0, "%.1f dB"),
                knob("level", "LEVEL", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "octa_fuzz",
            name: "Octa Screamer",
            sub: "OCTAVE UP FUZZ",
            category: "drive",
            inspired: "Tycobrahe Octavia / Hendrix Octavio",
            description: "Fuzz analógico con rectificador de onda completa que añade una octava aguda salvaje en solos.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#2c7a7b",
                panel: "",
                text: "#f0fff4",
                grille: "",
                knob: 1,
                style: 1,
            },
            params: vec![
                knob("fuzz", "FUZZ", 0.0, 10.0, 7.0, "%.1f"),
                knob("octave", "OCTAVE", 0.0, 10.0, 7.0, "%.1f"),
                knob("tone", "TONE", 0.0, 10.0, 5.0, "%.1f"),
                knob("level", "LEVEL", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "treb_boost",
            name: "Rangemaster '66",
            sub: "TREBLE BOOSTER",
            category: "drive",
            inspired: "Dallas Rangemaster (Germanio)",
            description: "El secreto de Brian May y Tony Iommi: recorta graves turbios y dispara medios-agudos sobre un ampli.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#3d3935",
                panel: "",
                text: "#f0d38c",
                grille: "",
                knob: 3,
                style: 2,
            },
            params: vec![
                knob("boost", "BOOST", 0.0, 10.0, 6.0, "%.1f"),
                selector("range", "RANGO", 0, &["TREBLE", "MID", "FULL"]),
            ],
        },
        // ================= AMPLIFICADORES MÍTICOS =================
        BlockMeta {
            id: "brit_800",
            name: "Brit 800 Lead",
            sub: "MASTER VOLUME  -  100 WATT",
            category: "amp",
            inspired: "Marshall JCM800 2203",
            description: "El estándar del hard rock y thrash de los 80: ataque seco, medios cortantes y ganancia en cascada.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "amp",
                body: "#161514",
                panel: "#cca954",
                text: "#1c1406",
                grille: "",
                knob: 3,
                style: 0,
            },
            params: vec![
                knob("presence", "PRESENCE", 0.0, 10.0, 5.5, "%.1f"),
                knob("bass", "BASS", 0.0, 10.0, 5.5, "%.1f"),
                knob("mid", "MIDDLE", 0.0, 10.0, 6.5, "%.1f"),
                knob("treble", "TREBLE", 0.0, 10.0, 6.0, "%.1f"),
                knob("gain", "PRE-AMP", 0.0, 10.0, 7.0, "%.1f"),
                knob("master", "MASTER", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "tweed_59",
            name: "Tweed '59",
            sub: "VINTAGE TWEED  -  45 WATT",
            category: "amp",
            inspired: "Fender '59 Bassman 5F6-A",
            description: "Calidez orgánica de blues y rock clásico con ruptura dulce y gran compresión natural (sag).",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "amp",
                body: "#9c7a42",
                panel: "#c9ccd1",
                text: "#18181a",
                grille: "",
                knob: 1,
                style: 2,
            },
            params: vec![
                knob("presence", "PRESENCE", 0.0, 10.0, 5.0, "%.1f"),
                knob("bass", "BASS", 0.0, 10.0, 5.5, "%.1f"),
                knob("mid", "MIDDLE", 0.0, 10.0, 6.0, "%.1f"),
                knob("treble", "TREBLE", 0.0, 10.0, 6.0, "%.1f"),
                knob("gain", "VOLUME", 0.0, 10.0, 5.5, "%.1f"),
                knob("master", "MASTER", 0.0, 10.0, 5.5, "%.1f"),
            ],
        },
        BlockMeta {
            id: "fire_5150",
            name: "Redline 5150",
            sub: "ULTRA HI-GAIN  -  120 WATT",
            category: "amp",
            inspired: "Peavey 5150 / EVH 5150 III",
            description: "Bestia de metal moderno de 5 etapas: graves súper definidos para palm-muting y sustain infinito.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "amp",
                body: "#141417",
                panel: "#26282e",
                text: "#f2f4f8",
                grille: "",
                knob: 5,
                style: 3,
            },
            params: vec![
                knob("gain", "PRE GAIN", 0.0, 10.0, 6.5, "%.1f"),
                knob("bass", "LOW", 0.0, 10.0, 5.5, "%.1f"),
                knob("mid", "MID", 0.0, 10.0, 4.5, "%.1f"),
                knob("treble", "HIGH", 0.0, 10.0, 6.5, "%.1f"),
                knob("presence", "PRESENCE", 0.0, 10.0, 6.0, "%.1f"),
                knob("master", "POST GAIN", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "sold_100",
            name: "Hot Rod SLO",
            sub: "BOUTIQUE LEAD  -  100 WATT",
            category: "amp",
            inspired: "Soldano SLO-100",
            description: "Tono lead boutique líquido y lleno de armónicos: el puente entre el rock de los 80 y el hi-gain.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "amp",
                body: "#231926",
                panel: "#d4d8df",
                text: "#17171c",
                grille: "",
                knob: 2,
                style: 0,
            },
            params: vec![
                knob("gain", "OVERDRIVE", 0.0, 10.0, 6.5, "%.1f"),
                knob("bass", "BASS", 0.0, 10.0, 5.5, "%.1f"),
                knob("mid", "MIDDLE", 0.0, 10.0, 6.0, "%.1f"),
                knob("treble", "TREBLE", 0.0, 10.0, 6.0, "%.1f"),
                knob("presence", "PRESENCE", 0.0, 10.0, 5.5, "%.1f"),
                knob("master", "MASTER", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "orange_rock",
            name: "Citrus Rocker",
            sub: "BRITISH CRUSH  -  50 WATT",
            category: "amp",
            inspired: "Orange Rockerverb / OR120",
            description: "Rugido británico denso, oscuro y gordo con medios rugosos ideal para stoner, rock alternativo y doom.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "amp",
                body: "#d96414",
                panel: "#f4efe2",
                text: "#1a140e",
                grille: "",
                knob: 0,
                style: 0,
            },
            params: vec![
                knob("gain", "GAIN", 0.0, 10.0, 6.5, "%.1f"),
                knob("bass", "BASS", 0.0, 10.0, 6.0, "%.1f"),
                knob("mid", "MID", 0.0, 10.0, 6.0, "%.1f"),
                knob("treble", "TREBLE", 0.0, 10.0, 5.5, "%.1f"),
                knob("master", "VOLUME", 0.0, 10.0, 5.0, "%.1f"),
            ],
        },
        BlockMeta {
            id: "jazz_120",
            name: "Solid Jazz 120",
            sub: "STEREO CLEAN  -  120 WATT",
            category: "amp",
            inspired: "Roland JC-120 Jazz Chorus",
            description: "Limpio de estado sólido legendario con brillo cristalino y chorus estéreo dimensional integrado.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "amp",
                body: "#181a1f",
                panel: "#262a33",
                text: "#dce6f5",
                grille: "",
                knob: 2,
                style: 2,
            },
            params: vec![
                selector("bright", "BRIGHT", 1, &["OFF", "ON"]),
                knob("bass", "BASS", 0.0, 10.0, 5.0, "%.1f"),
                knob("mid", "MIDDLE", 0.0, 10.0, 5.0, "%.1f"),
                knob("treble", "TREBLE", 0.0, 10.0, 6.0, "%.1f"),
                knob("chorus", "CHORUS", 0.0, 10.0, 4.5, "%.1f"),
                knob("master", "VOLUME", 0.0, 10.0, 6.0, "%.1f"),
            ],
        },
        // ================= CABINET PRO =================
        BlockMeta {
            id: "cab_pro",
            name: "Studio Cab Pro",
            sub: "6x CABINET + LOW CUT",
            category: "cab",
            inspired: "1x12 Tweed, 2x12 Jazz, 4x10 Bass, 4x12 Green, 4x12 V30 Oversized, 4x12 Metal",
            description: "Pantalla de estudio ampliada con 6 muebles míticos, posición de micro, recorte de subgraves y aire.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "cab",
                body: "#1a1715",
                panel: "",
                text: "#f2e6cc",
                grille: "#2e2925",
                knob: 3,
                style: 0,
            },
            params: vec![
                selector(
                    "cab",
                    "PANTALLA",
                    4,
                    &[
                        "1x12 TWEED",
                        "2x12 JAZZ",
                        "4x10 BASS",
                        "4x12 GREEN",
                        "4x12 V30",
                        "4x12 METAL",
                    ],
                ),
                knob("mic", "MICRO", 0.0, 10.0, 5.0, "%.1f"),
                knob("low_cut", "LOW CUT", 40.0, 160.0, 75.0, "%.0f Hz"),
                knob("air", "AIRE", 0.0, 10.0, 4.0, "%.1f"),
            ],
        },
        // ================= MODULATION =================
        BlockMeta {
            id: "jet_flanger",
            name: "Jet Flanger",
            sub: "ANALOG FLANGER",
            category: "modulation",
            inspired: "MXR M117 / EHX Electric Mistress",
            description: "Flanger analógico estéreo con efecto turbina de avión y realimentación positiva o negativa.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#606670",
                panel: "",
                text: "#101216",
                grille: "",
                knob: 0,
                style: 2,
            },
            params: vec![
                knob("rate", "RATE", 0.05, 5.0, 0.4, "%.2f Hz"),
                knob("depth", "DEPTH", 0.0, 10.0, 7.0, "%.1f"),
                knob("manual", "MANUAL", 0.0, 10.0, 4.0, "%.1f"),
                knob("regen", "REGEN", -90.0, 90.0, 55.0, "%.0f %%"),
                knob("mix", "MIX", 0.0, 100.0, 50.0, "%.0f %%"),
            ],
        },
        BlockMeta {
            id: "uni_vibe",
            name: "Psyche Vibe",
            sub: "OPTICAL VIBE",
            category: "modulation",
            inspired: "Shin-Ei Uni-Vibe (1968)",
            description: "El pulso óptico asimétrico de Hendrix y Gilmour: 4 etapas de fase escalonadas en Chorus o Vibrato.",
            io: IoMode::Mono,
            ui: UiMeta {
                kind: "pedal",
                body: "#23262e",
                panel: "",
                text: "#d4e3ff",
                grille: "",
                knob: 1,
                style: 1,
            },
            params: vec![
                knob("speed", "SPEED", 0.3, 9.0, 2.2, "%.1f Hz"),
                knob("intensity", "INTENSITY", 0.0, 10.0, 7.0, "%.1f"),
                selector("mode", "MODO", 0, &["CHORUS", "VIBRATO"]),
            ],
        },
        BlockMeta {
            id: "rotary_cab",
            name: "Rotary 147",
            sub: "ROTARY SPEAKER",
            category: "modulation",
            inspired: "Leslie 147 / Fender Vibratone",
            description: "Altavoz rotatorio estéreo con efecto Doppler de bocina y tambor, con inercia real Slow/Fast.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#5c3a21",
                panel: "",
                text: "#f7e7ce",
                grille: "",
                knob: 3,
                style: 0,
            },
            params: vec![
                selector("speed", "VELOCIDAD", 0, &["SLOW", "FAST"]),
                knob("rate", "FINE RATE", 0.5, 2.0, 1.0, "%.2fx"),
                knob("depth", "DEPTH", 0.0, 10.0, 7.0, "%.1f"),
                knob("drive", "TUBE DRV", 0.0, 10.0, 3.0, "%.1f"),
            ],
        },
        // ================= DELAY & REVERB =================
        BlockMeta {
            id: "digital_delay",
            name: "Crystal Delay",
            sub: "PING-PONG DIGITAL DELAY",
            category: "time",
            inspired: "Boss DD-3 / TC Electronic 2290",
            description: "Delay digital estéreo cristalino hasta 1200 ms con modo Ping-Pong y filtro de tono en repeticiones.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#eef1f6",
                panel: "",
                text: "#18335c",
                grille: "",
                knob: 0,
                style: 2,
            },
            params: vec![
                knob("dtime", "TIME", 20.0, 1200.0, 420.0, "%.0f ms"),
                knob("feedback", "FEEDBACK", 0.0, 95.0, 38.0, "%.0f %%"),
                knob("mix", "MIX", 0.0, 100.0, 30.0, "%.0f %%"),
                knob("tone", "TONE", 0.0, 10.0, 7.0, "%.1f"),
                selector("mode", "MODO", 1, &["STEREO", "PING-PONG"]),
            ],
        },
        BlockMeta {
            id: "shimmer_verb",
            name: "Celestial Shimmer",
            sub: "OCTAVE AMBIENT REVERB",
            category: "time",
            inspired: "Strymon BigSky / Eventide Shimmer",
            description: "Reverb ambiental infinita con realimentación desplazada una octava arriba (+12 st) para paisajes sonoros.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#1a3b5c",
                panel: "",
                text: "#bde8ff",
                grille: "",
                knob: 2,
                style: 2,
            },
            params: vec![
                knob("size", "DECAY", 0.0, 10.0, 8.0, "%.1f"),
                knob("shimmer", "SHIMMER", 0.0, 100.0, 45.0, "%.0f %%"),
                knob("tone", "TONE", 0.0, 10.0, 6.5, "%.1f"),
                knob("mix", "MIX", 0.0, 100.0, 38.0, "%.0f %%"),
            ],
        },
        BlockMeta {
            id: "plate_verb",
            name: "Studio Plate 140",
            sub: "EMT PLATE REVERB",
            category: "time",
            inspired: "EMT 140 Studio Plate",
            description: "Reverb de placa metálica de estudio: densa, brillante y sedosa, perfecta para solos de guitarra.",
            io: IoMode::Stereo,
            ui: UiMeta {
                kind: "pedal",
                body: "#4c515c",
                panel: "",
                text: "#f4ede0",
                grille: "",
                knob: 2,
                style: 2,
            },
            params: vec![
                knob("decay", "DECAY", 0.0, 10.0, 5.5, "%.1f"),
                knob("pre", "PREDELAY", 0.0, 100.0, 15.0, "%.0f ms"),
                knob("damp", "DAMP", 0.0, 10.0, 4.0, "%.1f"),
                knob("mix", "MIX", 0.0, 100.0, 25.0, "%.0f %%"),
            ],
        },
    ]
}

// =====================================================================
// Implementaciones DSP de los 22 bloques adicionales
// =====================================================================

#[derive(Clone, Debug, Default)]
pub struct StudioCompDsp {
    env: f64,
    in_gain: f64,
    out_gain: f64,
    att: f64,
    rel: f64,
    ratio: f64,
    all_mode: bool,
    blend: f64,
}
impl StudioCompDsp {
    pub fn init(&mut self, _sr: f64) {
        self.env = 0.0;
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.in_gain = tr_db(-6.0 + p[0] * 3.0);
        self.att = (-1.0 / ((p[1] * 0.001).max(0.00005) * sr)).exp();
        self.rel = (-1.0 / ((p[2] * 0.001).max(0.01) * sr)).exp();
        let r_idx = p[3].round() as i32;
        self.ratio = match r_idx {
            0 => 4.0,
            1 => 8.0,
            2 => 12.0,
            _ => 20.0,
        };
        self.all_mode = r_idx >= 3;
        self.blend = p[4] / 100.0;
        self.out_gain = tr_db(-12.0 + p[5] * 2.4);
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let driven = x * self.in_gain;
        let ax = driven.abs();
        self.env = if ax > self.env {
            ax + (self.env - ax) * self.att
        } else {
            ax + (self.env - ax) * self.rel
        };
        let db = 20.0 * self.env.max(1e-6).log10();
        let thr = if self.all_mode { -28.0 } else { -22.0 };
        let gr = if db > thr {
            (db - thr) * (1.0 - 1.0 / self.ratio)
        } else {
            0.0
        };
        let mut wet = driven * tr_db(-gr) * self.out_gain;
        if self.all_mode {
            wet = tr_tanh(wet * 1.45) / 1.45;
        }
        x * (1.0 - self.blend) + wet * self.blend
    }
    pub fn reset(&mut self) {
        self.env = 0.0;
    }
}

#[derive(Clone, Debug, Default)]
pub struct AutoWahDsp {
    env: f64,
    att: f64,
    rel: f64,
    sens: f64,
    q: f64,
    range: f64,
    mode: i32,
    sr: f64,
    bp: Biquad,
}
impl AutoWahDsp {
    pub fn init(&mut self, sr: f64) {
        self.sr = sr;
        self.env = 0.0;
        self.att = (-1.0 / (0.005 * sr)).exp();
        self.rel = (-1.0 / (0.14 * sr)).exp();
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.sr = sr;
        self.sens = 0.5 + p[0] * 1.2;
        self.q = p[1].clamp(1.0, 10.0);
        self.range = p[2] / 10.0;
        self.mode = p[3].round() as i32;
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let ax = x.abs();
        self.env = if ax > self.env {
            ax + (self.env - ax) * self.att
        } else {
            ax + (self.env - ax) * self.rel
        };
        let mod_v = (self.env * self.sens * 4.0).clamp(0.0, 1.0);
        let pos = match self.mode {
            0 => (mod_v * (0.35 + 0.65 * self.range)).clamp(0.0, 1.0),
            1 => ((1.0 - mod_v) * (0.35 + 0.65 * self.range)).clamp(0.0, 1.0),
            _ => self.range,
        };
        let freq = 280.0 * 10.0_f64.powf(pos);
        self.bp.set_bp(freq.min(3400.0), self.q, self.sr);
        let w = self.bp.process(x) * (1.2 + self.q * 0.12);
        x * 0.25 + w * 0.85
    }
    pub fn reset(&mut self) {
        self.env = 0.0;
        self.bp.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct GraphicEqDsp {
    bands: [Biquad; 7],
    lvl: f64,
}
impl GraphicEqDsp {
    pub fn init(&mut self, _sr: f64) {
        self.lvl = 1.0;
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        let freqs = [100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0];
        for i in 0..7 {
            self.bands[i].set_peak(freqs[i], 1.4, p[i], sr);
        }
        self.lvl = tr_db(p[7]);
    }
    #[inline]
    pub fn process(&mut self, mut x: f64) -> f64 {
        for b in &mut self.bands {
            x = b.process(x);
        }
        x * self.lvl
    }
    pub fn reset(&mut self) {
        for b in &mut self.bands {
            b.reset();
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct BluesDriverDsp {
    os: Oversampler4x,
    hpin: Hp1,
    lp1: Lp1,
    tone: Biquad,
    g1: f64,
    g2: f64,
    lvl: f64,
}
impl BluesDriverDsp {
    pub fn init(&mut self, sr: f64) {
        let sr4 = sr * 4.0;
        self.os.init(sr);
        self.hpin.set(85.0, sr4);
        self.lp1.set(6800.0, sr4);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        let (level, tone, gain) = (p[0], p[1], p[2]);
        self.g1 = tr_db(6.0 + gain * 2.2);
        self.g2 = tr_db(4.0 + gain * 2.0);
        self.tone.set_hs(1600.0, (tone - 5.0) * 2.4, sr);
        self.lvl = tr_db(-22.0 + level * 3.0);
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = self.hpin.process(u);
            u = tr_triode(u * self.g1, 0.22);
            u = self.lp1.process(u);
            u = tr_diode(u * self.g2, 0.55, 2.8);
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        self.tone.process(y) * self.lvl
    }
    pub fn reset(&mut self) {
        self.os.reset();
        self.hpin.reset();
        self.lp1.reset();
        self.tone.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct CleanBoostDsp {
    os: Oversampler4x,
    tone: Biquad,
    voice: Biquad,
    g: f64,
}
impl CleanBoostDsp {
    pub fn init(&mut self, sr: f64) {
        self.os.init(sr);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.g = tr_db(p[0] * 2.4);
        self.tone.set_hs(2400.0, (p[1] - 5.0) * 1.6, sr);
        if p[2].round() as i32 == 1 {
            self.voice.set_hs(3200.0, 3.5, sr);
        } else {
            self.voice.set_ls(180.0, 2.5, sr);
        }
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = tr_triode(u * self.g * 0.45, 0.08) * 2.2;
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        self.voice.process(self.tone.process(y))
    }
    pub fn reset(&mut self) {
        self.os.reset();
        self.tone.reset();
        self.voice.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct KingBreakerDsp {
    os: Oversampler4x,
    hpin: Hp1,
    lpo: Lp1,
    tone: Lp1,
    g: f64,
    vol: f64,
    hard: bool,
}
impl KingBreakerDsp {
    pub fn init(&mut self, sr: f64) {
        let sr4 = sr * 4.0;
        self.os.init(sr);
        self.hpin.set(60.0, sr4);
        self.lpo.set(6200.0, sr4);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        let (drive, tone, volume, clip) = (p[0], p[1], p[2], p[3]);
        self.g = tr_db(8.0 + 30.0 * tr_logpot(drive / 10.0));
        self.tone.set(1100.0 * 8.0_f64.powf(tone / 10.0), sr);
        self.vol = tr_db(-22.0 + volume * 3.2);
        self.hard = clip >= 0.5;
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = self.hpin.process(u) * self.g;
            u = if self.hard {
                tr_diode(u, 0.55, 6.0)
            } else {
                tr_diode(u, 0.65, 2.0)
            };
            u = self.lpo.process(u);
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        self.tone.process(y) * self.vol
    }
    pub fn reset(&mut self) {
        self.os.reset();
        self.hpin.reset();
        self.lpo.reset();
        self.tone.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct MetalZoneDsp {
    os: Oversampler4x,
    hpin: Hp1,
    s1lp: Lp1,
    s2lp: Lp1,
    low: Biquad,
    mid: Biquad,
    high: Biquad,
    g: f64,
    lvl: f64,
}
impl MetalZoneDsp {
    pub fn init(&mut self, sr: f64) {
        let sr4 = sr * 4.0;
        self.os.init(sr);
        self.hpin.set(140.0, sr4);
        self.s1lp.set(5500.0, sr4);
        self.s2lp.set(4800.0, sr4);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.g = tr_db(22.0 + p[0] * 3.8);
        self.low.set_ls(120.0, p[1], sr);
        self.mid.set_peak(p[2], 1.2, p[3], sr);
        self.high.set_hs(3500.0, p[4], sr);
        self.lvl = tr_db(-26.0 + p[5] * 3.4);
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = self.hpin.process(u) * self.g;
            u = self.s1lp.process(tr_diode(u, 0.5, 7.0));
            u = self.s2lp.process(tr_diode(u * 3.2, 0.55, 6.0));
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        let eq = self.high.process(self.mid.process(self.low.process(y)));
        eq * self.lvl
    }
    pub fn reset(&mut self) {
        self.os.reset();
        self.hpin.reset();
        self.s1lp.reset();
        self.s2lp.reset();
        self.low.reset();
        self.mid.reset();
        self.high.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct OctaFuzzDsp {
    os: Oversampler4x,
    hpin: Hp1,
    dc_oct: Hp1,
    tone: Lp1,
    g: f64,
    oct: f64,
    lvl: f64,
}
impl OctaFuzzDsp {
    pub fn init(&mut self, sr: f64) {
        let sr4 = sr * 4.0;
        self.os.init(sr);
        self.hpin.set(110.0, sr4);
        self.dc_oct.set(45.0, sr4);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.g = tr_db(16.0 + p[0] * 3.2);
        self.oct = p[1] / 10.0;
        self.tone.set(900.0 * 9.0_f64.powf(p[2] / 10.0), sr);
        self.lvl = tr_db(-24.0 + p[3] * 3.4);
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = self.hpin.process(u) * self.g;
            let fuzz = tr_triode(u, 0.35);
            let rect = self.dc_oct.process(fuzz.abs() * 1.8);
            u = fuzz * (1.0 - self.oct * 0.45) + rect * self.oct;
            u = tr_diode(u, 0.7, 4.0);
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        self.tone.process(y) * self.lvl
    }
    pub fn reset(&mut self) {
        self.os.reset();
        self.hpin.reset();
        self.dc_oct.reset();
        self.tone.reset();
    }
}

#[derive(Clone, Debug, Default)]
pub struct TrebBoostDsp {
    os: Oversampler4x,
    hp: Hp1,
    g: f64,
}
impl TrebBoostDsp {
    pub fn init(&mut self, sr: f64) {
        self.os.init(sr);
        self.hp.set(680.0, sr * 4.0);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.g = tr_db(4.0 + p[0] * 2.2);
        let f = match p[1].round() as i32 {
            0 => 680.0,
            1 => 320.0,
            _ => 90.0,
        };
        self.hp.set(f, sr * 4.0);
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = self.hp.process(u) * self.g;
            u = tr_triode(u, 0.32);
            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }
        y
    }
    pub fn reset(&mut self) {
        self.os.reset();
        self.hp.reset();
    }
}

// ---------- 6 Amplificadores Míticos Adicionales ----------
#[derive(Clone, Debug, Default)]
pub struct Brit800Dsp {
    pub amp: AmpEngine,
}
impl Brit800Dsp {
    pub fn init(&mut self, sr: f64) {
        self.amp.cfg_pre(3, 22.0, 60.0, 0.22, 120.0, 8200.0, 35.0);
        self.amp.cfg_bright(2800.0, 5.0);
        self.amp
            .cfg_ts(220_000.0, 1_000_000.0, 22_000.0, 33_000.0, 470e-12, 22e-9, 22e-9, 3);
        self.amp.cfg_power(1.7, 0.9, 0.06, 3200.0, -4.5);
        self.amp.init(sr);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.amp.update(p[4], p[1], p[2], p[3], p[0], p[5], sr);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Tweed59Dsp {
    pub amp: AmpEngine,
}
impl Tweed59Dsp {
    pub fn init(&mut self, sr: f64) {
        self.amp.cfg_pre(3, 8.0, 42.0, 0.28, 55.0, 7500.0, 18.0);
        self.amp.cfg_bright(2000.0, 3.5);
        self.amp
            .cfg_ts(250_000.0, 1_000_000.0, 25_000.0, 56_000.0, 250e-12, 20e-9, 20e-9, 2);
        self.amp.cfg_power(1.5, 1.5, 0.14, 3600.0, -3.0);
        self.amp.init(sr);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.amp.update(p[4], p[1], p[2], p[3], p[0], p[5], sr);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Fire5150Dsp {
    pub amp: AmpEngine,
}
impl Fire5150Dsp {
    pub fn init(&mut self, sr: f64) {
        self.amp.cfg_pre(5, 34.0, 78.0, 0.18, 160.0, 6800.0, 45.0);
        self.amp.cfg_bright(3600.0, 3.5);
        self.amp
            .cfg_ts(250_000.0, 500_000.0, 25_000.0, 39_000.0, 470e-12, 22e-9, 22e-9, 4);
        self.amp.cfg_power(1.9, 0.85, 0.04, 3400.0, -6.0);
        self.amp.init(sr);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.amp.update(p[0], p[1], p[2], p[3], p[4], p[5], sr);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Sold100Dsp {
    pub amp: AmpEngine,
}
impl Sold100Dsp {
    pub fn init(&mut self, sr: f64) {
        self.amp.cfg_pre(4, 26.0, 68.0, 0.28, 110.0, 7800.0, 30.0);
        self.amp.cfg_bright(3000.0, 4.0);
        self.amp
            .cfg_ts(250_000.0, 1_000_000.0, 25_000.0, 47_000.0, 470e-12, 22e-9, 22e-9, 4);
        self.amp.cfg_power(1.6, 1.0, 0.07, 3300.0, -5.0);
        self.amp.init(sr);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.amp.update(p[0], p[1], p[2], p[3], p[4], p[5], sr);
    }
}

#[derive(Clone, Debug, Default)]
pub struct OrangeRockDsp {
    pub amp: AmpEngine,
}
impl OrangeRockDsp {
    pub fn init(&mut self, sr: f64) {
        self.amp.cfg_pre(4, 22.0, 64.0, 0.32, 80.0, 6200.0, 28.0);
        self.amp.cfg_bright(2400.0, 2.0);
        self.amp
            .cfg_ts(250_000.0, 500_000.0, 25_000.0, 56_000.0, 470e-12, 47e-9, 22e-9, 3);
        self.amp.cfg_power(1.7, 1.35, 0.12, 2600.0, -5.0);
        self.amp.init(sr);
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.amp.update(p[0], p[1], p[2], p[3], 4.5, p[4], sr);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Jazz120Dsp {
    hp: Biquad,
    bright: Biquad,
    bass: Biquad,
    mid: Biquad,
    treble: Biquad,
    dl: DelayLine,
    ph: f64,
    inc: f64,
    base: f64,
    dep: f64,
    ch_mix: f64,
    vol: f64,
}
impl Jazz120Dsp {
    pub fn init(&mut self, sr: f64) {
        self.hp.set_hp(55.0, 0.7071, sr);
        self.dl.init(0.025 * sr);
        self.ph = 0.0;
        self.inc = 0.55 / sr;
        self.base = 0.007 * sr;
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        let br = if p[0] >= 0.5 { 6.5 } else { 0.0 };
        self.bright.set_hs(2800.0, br, sr);
        self.bass.set_ls(140.0, (p[1] - 5.0) * 2.2, sr);
        self.mid.set_peak(700.0, 0.9, (p[2] - 5.0) * 2.0, sr);
        self.treble.set_hs(3200.0, (p[3] - 5.0) * 2.2, sr);
        self.dep = (p[4] / 10.0) * 0.0028 * sr;
        self.ch_mix = (p[4] / 10.0).min(1.0);
        self.vol = tr_db(-12.0 + p[5] * 2.2);
    }
    #[inline]
    pub fn process(&mut self, l: &mut f64, r: &mut f64) {
        let mono = (*l + *r) * 0.5;
        let mut x = self.hp.process(mono);
        x = self.bright.process(x);
        x = self.treble.process(self.mid.process(self.bass.process(x)));
        // Límite suave de estado sólido con enorme techo limpio
        x = tr_tanh(x * 0.75) * 1.33;

        self.dl.write(x);
        self.ph += self.inc;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
        }
        let lfo = (2.0 * PI * self.ph).sin();
        let wet = self.dl.read(self.base + self.dep * lfo);
        // Arquitectura JC-120 real: un cono seco, otro cono modulado
        *l = x * self.vol;
        *r = (x * (1.0 - self.ch_mix * 0.7) + wet * self.ch_mix * 0.85) * self.vol;
    }
    pub fn reset(&mut self) {
        self.dl.clear();
        self.hp.reset();
        self.bright.reset();
        self.bass.reset();
        self.mid.reset();
        self.treble.reset();
    }
}

// ---------- Studio Cab Pro ----------
#[derive(Clone, Debug, Default)]
pub struct CabProDsp {
    hp: Biquad,
    p1: Biquad,
    p2: Biquad,
    p3: Biquad,
    p4: Biquad,
    air: Biquad,
    lp1: Biquad,
    lp2: Biquad,
}
impl CabProDsp {
    pub fn update(&mut self, p: &[f64], sr: f64) {
        let cab = p[0].round() as i32;
        let mic = p[1];
        let low_cut = p[2];
        let air_val = p[3];
        let (f1, g1, q1, f2, g2, q2, f3, mut g3, q3, f4, g4, q4, mut lpf) = match cab {
            0 => (115.0, 2.5, 1.1, 680.0, -1.8, 1.0, 2300.0, 3.2, 1.3, 4100.0, -2.5, 1.8, 5600.0), // 1x12 Tweed
            1 => (105.0, 1.5, 1.0, 520.0, -1.5, 0.9, 3100.0, 2.5, 1.2, 5200.0, 2.0, 1.4, 7600.0),  // 2x12 Jazz
            2 => (95.0, 3.5, 1.2, 480.0, -2.5, 1.0, 2100.0, 3.5, 1.2, 3600.0, 1.0, 1.6, 5400.0),   // 4x10 Bassman
            3 => (100.0, 4.5, 1.3, 400.0, -3.0, 0.9, 1800.0, 3.2, 1.0, 3200.0, 2.0, 2.0, 4800.0),  // 4x12 Green
            4 => (95.0, 4.0, 1.4, 550.0, -4.0, 0.9, 2600.0, 5.0, 1.4, 1300.0, 1.2, 1.0, 5300.0),   // 4x12 V30
            _ => (90.0, 4.5, 1.5, 480.0, -4.5, 1.0, 2900.0, 4.8, 1.5, 4200.0, -2.5, 2.2, 5100.0),  // 4x12 Metal
        };
        lpf *= 0.72 + 0.058 * mic;
        g3 += (mic - 5.0) * 0.65;
        self.hp.set_hp(low_cut, 0.9, sr);
        self.p1.set_peak(f1, q1, g1, sr);
        self.p2.set_peak(f2, q2, g2, sr);
        self.p3.set_peak(f3, q3, g3, sr);
        self.p4.set_peak(f4, q4, g4, sr);
        self.air.set_hs(3800.0, (air_val - 4.0) * 0.9, sr);
        self.lp1.set_lp(lpf, 0.5412, sr);
        self.lp2.set_lp(lpf, 1.3066, sr);
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut y = self.hp.process(x);
        y = self.p1.process(y);
        y = self.p2.process(y);
        y = self.p3.process(y);
        y = self.p4.process(y);
        y = self.air.process(y);
        y = self.lp1.process(y);
        self.lp2.process(y)
    }
    pub fn reset(&mut self) {
        self.hp.reset();
        self.p1.reset();
        self.p2.reset();
        self.p3.reset();
        self.p4.reset();
        self.air.reset();
        self.lp1.reset();
        self.lp2.reset();
    }
}

// ---------- Modulación Extra ----------
#[derive(Clone, Debug, Default)]
pub struct JetFlangerDsp {
    dl_l: DelayLine,
    dl_r: DelayLine,
    ph: f64,
    inc: f64,
    base: f64,
    dep: f64,
    fb: f64,
    mix: f64,
    last_l: f64,
    last_r: f64,
}
impl JetFlangerDsp {
    pub fn init(&mut self, sr: f64) {
        self.dl_l.init(0.02 * sr);
        self.dl_r.init(0.02 * sr);
        self.ph = 0.0;
        self.last_l = 0.0;
        self.last_r = 0.0;
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.inc = p[0] / sr;
        self.dep = (p[1] / 10.0) * 0.004 * sr;
        self.base = (0.0006 + (p[2] / 10.0) * 0.0045) * sr;
        self.fb = (p[3] / 100.0).clamp(-0.92, 0.92);
        self.mix = p[4] / 100.0;
    }
    #[inline]
    pub fn process(&mut self, l: &mut f64, r: &mut f64) {
        self.ph += self.inc;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
        }
        let s1 = 0.5 + 0.5 * (2.0 * PI * self.ph).sin();
        let s2 = 0.5 + 0.5 * (2.0 * PI * self.ph + 0.45).sin();
        let d1 = (self.base + self.dep * s1).max(1.0);
        let d2 = (self.base + self.dep * s2).max(1.0);

        let wl = self.dl_l.read(d1);
        let wr = self.dl_r.read(d2);
        self.dl_l.write(tr_tanh((*l + wl * self.fb) * 1.1) / 1.1);
        self.dl_r.write(tr_tanh((*r + wr * self.fb) * 1.1) / 1.1);
        self.last_l = wl;
        self.last_r = wr;
        *l = *l * (1.0 - self.mix * 0.5) + wl * self.mix;
        *r = *r * (1.0 - self.mix * 0.5) + wr * self.mix;
    }
    pub fn reset(&mut self) {
        self.dl_l.clear();
        self.dl_r.clear();
        self.last_l = 0.0;
        self.last_r = 0.0;
    }
}

#[derive(Clone, Debug, Default)]
pub struct UniVibeDsp {
    ph: f64,
    inc: f64,
    depth: f64,
    vibrato: bool,
    sr: f64,
    ap: [Ap1; 4],
}
impl UniVibeDsp {
    pub fn init(&mut self, sr: f64) {
        self.sr = sr;
        self.ph = 0.0;
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.sr = sr;
        self.inc = p[0] / sr;
        self.depth = p[1] / 10.0;
        self.vibrato = p[2] >= 0.5;
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        self.ph += self.inc;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
        }
        // Curva asimétrica de lámpara incandescente + fotocélula CdS
        let raw = 0.5 - 0.5 * (2.0 * PI * self.ph).cos();
        let lamp = raw.powf(1.65) * self.depth;
        let bases = [120.0, 310.0, 720.0, 1750.0];
        let mut v = x;
        for i in 0..4 {
            let f = (bases[i] * (1.0 + lamp * 5.2)).min(self.sr * 0.44);
            let t = (PI * f / self.sr).tan();
            let k = (t - 1.0) / (t + 1.0);
            v = self.ap[i].process(v, k);
        }
        if self.vibrato {
            v
        } else {
            (x + v) * 0.55
        }
    }
    pub fn reset(&mut self) {
        for a in &mut self.ap {
            a.reset();
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RotaryCabDsp {
    dl_l: DelayLine,
    dl_r: DelayLine,
    lp_drum: Biquad,
    hp_horn: Biquad,
    ph_horn: f64,
    ph_drum: f64,
    cur_hz: f64,
    tgt_hz: f64,
    ramp_c: f64,
    depth: f64,
    drive: f64,
    sr: f64,
}
impl RotaryCabDsp {
    pub fn init(&mut self, sr: f64) {
        self.sr = sr;
        self.dl_l.init(0.02 * sr);
        self.dl_r.init(0.02 * sr);
        self.lp_drum.set_lp(800.0, 0.7071, sr);
        self.hp_horn.set_hp(800.0, 0.7071, sr);
        self.cur_hz = 0.85;
        self.tgt_hz = 0.85;
        self.ramp_c = 1.0 - (-1.0 / (1.4 * sr)).exp();
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.sr = sr;
        let fast = p[0] >= 0.5;
        self.tgt_hz = (if fast { 6.2 } else { 0.85 }) * p[1];
        self.depth = p[2] / 10.0;
        self.drive = tr_db(p[3] * 1.6);
    }
    #[inline]
    pub fn process(&mut self, l: &mut f64, r: &mut f64) {
        let mono = tr_tanh(((*l + *r) * 0.5) * self.drive);
        self.cur_hz += (self.tgt_hz - self.cur_hz) * self.ramp_c;
        self.ph_horn += self.cur_hz / self.sr;
        if self.ph_horn >= 1.0 {
            self.ph_horn -= 1.0;
        }
        self.ph_drum += (self.cur_hz * 0.72) / self.sr;
        if self.ph_drum >= 1.0 {
            self.ph_drum -= 1.0;
        }

        let drum = self.lp_drum.process(mono);
        let horn = self.hp_horn.process(mono);

        self.dl_l.write(horn);
        self.dl_r.write(horn);
        let s_l = (2.0 * PI * self.ph_horn).sin();
        let s_r = (2.0 * PI * self.ph_horn + PI).sin();
        let base = 0.003 * self.sr;
        let dop = 0.0014 * self.sr * self.depth;
        let hl = self.dl_l.read(base + dop * s_l) * (1.0 - 0.38 * self.depth * (0.5 - 0.5 * s_l));
        let hr = self.dl_r.read(base + dop * s_r) * (1.0 - 0.38 * self.depth * (0.5 - 0.5 * s_r));

        let ds = (2.0 * PI * self.ph_drum).sin();
        let dl = drum * (1.0 + 0.22 * self.depth * ds);
        let dr = drum * (1.0 - 0.22 * self.depth * ds);

        *l = dl + hl;
        *r = dr + hr;
    }
    pub fn reset(&mut self) {
        self.dl_l.clear();
        self.dl_r.clear();
        self.lp_drum.reset();
        self.hp_horn.reset();
    }
}

// ---------- Delay & Reverb Extra ----------
#[derive(Clone, Debug, Default)]
pub struct DigitalDelayDsp {
    dl_l: DelayLine,
    dl_r: DelayLine,
    lp_l: Lp1,
    lp_r: Lp1,
    dcur: f64,
    tgt: f64,
    sm: f64,
    fb: f64,
    mix: f64,
    ping_pong: bool,
}
impl DigitalDelayDsp {
    pub fn init(&mut self, sr: f64) {
        self.dl_l.init(1.25 * sr);
        self.dl_r.init(1.25 * sr);
        self.dcur = 0.42 * sr;
        self.sm = 1.0 - (-1.0 / (0.05 * sr)).exp();
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.tgt = p[0] * 0.001 * sr;
        self.fb = (p[1] / 100.0).min(0.95);
        self.mix = p[2] / 100.0;
        let fc = 1200.0 + p[3] * 1400.0;
        self.lp_l.set(fc, sr);
        self.lp_r.set(fc, sr);
        self.ping_pong = p[4] >= 0.5;
    }
    #[inline]
    pub fn process(&mut self, l: &mut f64, r: &mut f64) {
        self.dcur += (self.tgt - self.dcur) * self.sm;
        let tap_l = self.lp_l.process(self.dl_l.read(self.dcur));
        let tap_r = self.lp_r.process(self.dl_r.read(self.dcur));
        if self.ping_pong {
            self.dl_l.write((*l + *r) * 0.5 + tap_r * self.fb);
            self.dl_r.write(tap_l * self.fb);
        } else {
            self.dl_l.write(*l + tap_l * self.fb);
            self.dl_r.write(*r + tap_r * self.fb);
        }
        *l = *l * (1.0 - self.mix * 0.45) + tap_l * self.mix;
        *r = *r * (1.0 - self.mix * 0.45) + tap_r * self.mix;
    }
    pub fn reset(&mut self) {
        self.dl_l.clear();
        self.dl_r.clear();
        self.lp_l.reset();
        self.lp_r.reset();
    }
}

#[derive(Clone, Debug, Default)]
struct SimpleComb {
    buf: Vec<f64>,
    idx: usize,
    filt: f64,
}
impl SimpleComb {
    fn init(&mut self, n: f64) {
        let sz = (n.floor() as usize).max(1);
        self.buf.clear();
        self.buf.resize(sz, 0.0);
        self.idx = 0;
        self.filt = 0.0;
    }
    #[inline]
    fn process(&mut self, x: f64, fb: f64, damp: f64) -> f64 {
        let o = self.buf[self.idx];
        self.filt = o * (1.0 - damp) + self.filt * damp;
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
struct SimpleAp {
    buf: Vec<f64>,
    idx: usize,
}
impl SimpleAp {
    fn init(&mut self, n: f64) {
        let sz = (n.floor() as usize).max(1);
        self.buf.clear();
        self.buf.resize(sz, 0.0);
        self.idx = 0;
    }
    #[inline]
    fn process(&mut self, x: f64, k: f64) -> f64 {
        let bo = self.buf[self.idx];
        self.buf[self.idx] = x + bo * k;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        bo - x * k
    }
    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
    }
}

#[derive(Clone, Debug, Default)]
pub struct ShimmerVerbDsp {
    cl: [SimpleComb; 4],
    cr: [SimpleComb; 4],
    al: [SimpleAp; 2],
    ar: [SimpleAp; 2],
    pitch_dl: DelayLine,
    pitch_ph: f64,
    pitch_win: f64,
    lp_l: Lp1,
    lp_r: Lp1,
    fb: f64,
    shimmer: f64,
    mix: f64,
    last_oct: f64,
}
impl ShimmerVerbDsp {
    pub fn init(&mut self, sr: f64) {
        let sc = sr / 44100.0;
        let ll = [1327.0, 1543.0, 1789.0, 2053.0];
        let lr = [1361.0, 1583.0, 1823.0, 2089.0];
        for i in 0..4 {
            self.cl[i].init(ll[i] * sc);
            self.cr[i].init(lr[i] * sc);
        }
        self.al[0].init(431.0 * sc);
        self.al[1].init(277.0 * sc);
        self.ar[0].init(449.0 * sc);
        self.ar[1].init(293.0 * sc);
        self.pitch_win = 0.055 * sr;
        self.pitch_dl.init(self.pitch_win + 64.0);
        self.pitch_ph = 0.0;
        self.last_oct = 0.0;
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.fb = 0.72 + p[0] * 0.025;
        self.shimmer = (p[1] / 100.0) * 0.55;
        let fc = 1800.0 + p[2] * 900.0;
        self.lp_l.set(fc, sr);
        self.lp_r.set(fc, sr);
        self.mix = p[3] / 100.0;
    }
    #[inline]
    pub fn process(&mut self, l: &mut f64, r: &mut f64) {
        let inp = (*l + *r) * 0.5 * 0.14 + self.last_oct * self.shimmer;
        let mut ol = 0.0;
        let mut orr = 0.0;
        for i in 0..4 {
            ol += self.cl[i].process(inp, self.fb, 0.22);
            orr += self.cr[i].process(inp, self.fb, 0.22);
        }
        ol = self.al[0].process(ol, 0.55);
        ol = self.al[1].process(ol, 0.55);
        orr = self.ar[0].process(orr, 0.55);
        orr = self.ar[1].process(orr, 0.55);

        // Desplazador granular +1 octava (doble velocidad con doble ventana Hann)
        let wet_mono = (ol + orr) * 0.5;
        self.pitch_dl.write(wet_mono);
        self.pitch_ph += 1.0 / self.pitch_win;
        if self.pitch_ph >= 1.0 {
            self.pitch_ph -= 1.0;
        }
        let ph2 = (self.pitch_ph + 0.5) % 1.0;
        let d1 = (1.0 - self.pitch_ph) * self.pitch_win + 2.0;
        let d2 = (1.0 - ph2) * self.pitch_win + 2.0;
        let w1 = 0.5 - 0.5 * (2.0 * PI * self.pitch_ph).cos();
        let w2 = 0.5 - 0.5 * (2.0 * PI * ph2).cos();
        self.last_oct = tr_tanh(self.pitch_dl.read(d1) * w1 + self.pitch_dl.read(d2) * w2);

        let fl = self.lp_l.process(ol) * self.mix * 1.4;
        let fr = self.lp_r.process(orr) * self.mix * 1.4;
        *l += fl;
        *r += fr;
    }
    pub fn reset(&mut self) {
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
        self.pitch_dl.clear();
        self.last_oct = 0.0;
    }
}

#[derive(Clone, Debug, Default)]
pub struct PlateVerbDsp {
    pd: DelayLine,
    hp: Hp1,
    diff: [SimpleAp; 4],
    cl: [SimpleComb; 6],
    cr: [SimpleComb; 6],
    fb: f64,
    damp: f64,
    pdl: f64,
    mix: f64,
}
impl PlateVerbDsp {
    pub fn init(&mut self, sr: f64) {
        let sc = sr / 44100.0;
        self.pd.init(0.11 * sr);
        self.hp.set(180.0, sr);
        let dlens = [142.0, 107.0, 379.0, 277.0];
        for i in 0..4 {
            self.diff[i].init(dlens[i] * sc);
        }
        let ll = [907.0, 1019.0, 1153.0, 1279.0, 1399.0, 1523.0];
        let lr = [929.0, 1039.0, 1171.0, 1297.0, 1427.0, 1549.0];
        for i in 0..6 {
            self.cl[i].init(ll[i] * sc);
            self.cr[i].init(lr[i] * sc);
        }
    }
    pub fn update(&mut self, p: &[f64], sr: f64) {
        self.fb = 0.68 + p[0] * 0.028;
        self.pdl = (p[1] * 0.001 * sr).max(1.0);
        self.damp = p[2] * 0.055;
        self.mix = p[3] / 100.0;
    }
    #[inline]
    pub fn process(&mut self, l: &mut f64, r: &mut f64) {
        let x = self.hp.process((*l + *r) * 0.5) * 0.05;
        self.pd.write(x);
        let mut inp = self.pd.read(self.pdl);
        for d in &mut self.diff {
            inp = d.process(inp, 0.62);
        }
        let mut ol = 0.0;
        let mut orr = 0.0;
        for i in 0..6 {
            ol += self.cl[i].process(inp, self.fb, self.damp);
            orr += self.cr[i].process(inp, self.fb, self.damp);
        }
        *l += ol * 1.9 * self.mix;
        *r += orr * 1.9 * self.mix;
    }
    pub fn reset(&mut self) {
        self.pd.clear();
        self.hp.reset();
        for d in &mut self.diff {
            d.clear();
        }
        for c in &mut self.cl {
            c.clear();
        }
        for c in &mut self.cr {
            c.clear();
        }
    }
}
