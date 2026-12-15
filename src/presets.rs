//! Gestión de presets, compatibilidad 100 % con archivos `.rack` de ToneRack (REAPER)
//! y sintetizador Karplus-Strong integrado para probar los pedales y amplis sin guitarra conectada.

use serde::{Deserialize, Serialize};

use crate::blocks::{find_block_meta, SlotSpec};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RackPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub factory: bool,
    pub in_sel: u8,
    pub in_gain_db: f64,
    pub out_vol_db: f64,
    pub slots: Vec<SlotSpec>,
}

/// Parsea el formato `.rack` original de ToneRack:
/// ```text
/// name: Classic Rock
/// description: Golden Horse empujando un Plexi...
/// chain: noise_gate, golden_horse, brit_plexi, cab_sim, memory_lane, grand_hall
/// set: 1.thr=-65, 2.gain=3, 5.on=0
/// ```
pub fn parse_rack_text(id: &str, text: &str, factory: bool, next_uid: &mut u64) -> Option<RackPreset> {
    let mut name = String::from("Mi Rack");
    let mut description = String::new();
    let mut chain_ids: Vec<String> = Vec::new();
    let mut overrides: Vec<(usize, String, f64)> = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim().trim_start_matches("//@recipe").trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "name" => name = val.to_string(),
            "description" => description = val.to_string(),
            "chain" => {
                for part in val.split(|c: char| c == ',' || c.is_whitespace()) {
                    let pid = part.trim();
                    if !pid.is_empty() {
                        chain_ids.push(pid.to_string());
                    }
                }
            }
            "set" => {
                for item in val.split(',') {
                    let item = item.trim();
                    let Some((lhs, rhs)) = item.split_once('=') else {
                        continue;
                    };
                    let Some((idx_s, param_s)) = lhs.trim().split_once('.') else {
                        continue;
                    };
                    if let (Ok(idx), Ok(num)) = (idx_s.trim().parse::<usize>(), rhs.trim().parse::<f64>()) {
                        overrides.push((idx, param_s.trim().to_string(), num));
                    }
                }
            }
            _ => {}
        }
    }

    if chain_ids.is_empty() {
        return None;
    }

    let mut in_sel: u8 = 0;
    let mut in_gain_db: f64 = 0.0;
    let mut out_vol_db: f64 = 0.0;

    for (idx, param, num) in &overrides {
        if *idx == 0 {
            match param.as_str() {
                "in_sel" => in_sel = (*num as u8).min(2),
                "in_gain" => in_gain_db = num.clamp(-24.0, 24.0),
                "out_vol" => out_vol_db = num.clamp(-48.0, 12.0),
                _ => {}
            }
        }
    }

    let mut slots = Vec::new();
    for (i, bid) in chain_ids.iter().enumerate() {
        let Some(meta) = find_block_meta(bid) else {
            continue;
        };
        let slot_index_1based = i + 1;
        let mut on = true;
        let mut params: Vec<f64> = meta.params.iter().map(|p| p.default).collect();

        for (idx, param, num) in &overrides {
            if *idx == slot_index_1based {
                if param == "on" {
                    on = *num >= 0.5;
                } else if let Some(pos) = meta.params.iter().position(|p| p.id == param) {
                    let pm = &meta.params[pos];
                    params[pos] = num.clamp(pm.min, pm.max);
                }
            }
        }

        *next_uid += 1;
        slots.push(SlotSpec {
            uid: *next_uid,
            block_id: bid.clone(),
            on,
            params,
        });
    }

    Some(RackPreset {
        id: id.to_string(),
        name,
        description,
        factory,
        in_sel,
        in_gain_db,
        out_vol_db,
        slots,
    })
}

/// Exporta el estado actual al formato `.rack` compatible con ToneRack en REAPER.
pub fn to_rack_text(preset: &RackPreset) -> String {
    let mut lines = Vec::new();
    lines.push(format!("name: {}", preset.name));
    if !preset.description.is_empty() {
        lines.push(format!("description: {}", preset.description));
    }
    let chain: Vec<&str> = preset.slots.iter().map(|s| s.block_id.as_str()).collect();
    lines.push(format!("chain: {}", chain.join(", ")));

    let mut sets = Vec::new();
    if preset.in_sel != 0 {
        sets.push(format!("0.in_sel={}", preset.in_sel));
    }
    if preset.in_gain_db.abs() > 0.01 {
        sets.push(format!("0.in_gain={:.1}", preset.in_gain_db));
    }
    if preset.out_vol_db.abs() > 0.01 {
        sets.push(format!("0.out_vol={:.1}", preset.out_vol_db));
    }

    for (i, slot) in preset.slots.iter().enumerate() {
        let idx = i + 1;
        if !slot.on {
            sets.push(format!("{}.on=0", idx));
        }
        if let Some(meta) = find_block_meta(&slot.block_id) {
            for (pi, pm) in meta.params.iter().enumerate() {
                if let Some(&val) = slot.params.get(pi) {
                    if (val - pm.default).abs() > 1e-4 {
                        if (val - val.round()).abs() < 1e-4 {
                            sets.push(format!("{}.{}={:.0}", idx, pm.id, val));
                        } else {
                            sets.push(format!("{}.{}={:.2}", idx, pm.id, val));
                        }
                    }
                }
            }
        }
    }

    if !sets.is_empty() {
        lines.push(format!("set: {}", sets.join(", ")));
    }
    lines.join("\n") + "\n"
}

/// Las 6 recetas originales incluidas en ToneRack + 6 nuevos presets míticos.
pub fn factory_presets(next_uid: &mut u64) -> Vec<RackPreset> {
    let raw = [
        (
            "01_classic_rock",
            "name: Classic Rock\ndescription: Golden Horse empujando un Plexi, Greenbacks, delay analógico y hall suave.\nchain: noise_gate, golden_horse, brit_plexi, cab_sim, memory_lane, grand_hall\nset: 1.thr=-65, 2.gain=3, 2.output=6, 3.gain=6.5, 3.mid=6.5, 4.type=2, 5.blend=22, 6.mix=14\n",
        ),
        (
            "02_blues_night",
            "name: Blues Night\ndescription: Green Screamer suave en un Black Panel con algo de calor, trémolo opto y reverb de muelles.\nchain: noise_gate, green_screamer, black_panel, cab_sim, opto_trem, spring_63\nset: 2.drive=3, 2.level=6, 3.gain=6, 3.mid=5, 4.type=0, 5.on=0, 6.mix=22\n",
        ),
        (
            "03_modern_metal",
            "name: Modern Metal\ndescription: Green Screamer de booster, Modern Recto apretado, 4x12 V30 y un poco de sala.\nchain: noise_gate, green_screamer, modern_recto, cab_sim, grand_hall\nset: 1.thr=-52, 2.drive=0, 2.tone=6, 2.level=8, 3.gain=7, 3.mid=4, 4.type=3, 4.mic=6, 5.mix=10, 5.size=5\n",
        ),
        (
            "04_fuzz_garage",
            "name: Fuzz Garage\ndescription: Big Pi a tope en un Class-A 30, 2x12 Alnico y eco de cinta con wow.\nchain: big_pi_fuzz, class_a30, cab_sim, tape_echo\nset: 1.sustain=7, 1.tone=4, 2.gain=4, 3.type=1, 4.sustain=40, 4.level=30, 4.wow=4\n",
        ),
        (
            "05_ambient_clean",
            "name: Ambient Clean\ndescription: Dyna Squeeze, Black Panel limpio, Aqua Chorus, Tape Echo y Grand Hall enorme.\nchain: dyna_squeeze, black_panel, cab_sim, aqua_chorus, tape_echo, grand_hall\nset: 2.gain=3, 3.type=0, 4.rate=0.5, 4.mix=40, 5.dtime=480, 5.sustain=45, 5.level=30, 6.size=9, 6.mix=35, 6.pre=40\n",
        ),
        (
            "06_seventies_lead",
            "name: Seventies Lead\ndescription: Round Face, Phase 90 script y Plexi con delay analógico.\nchain: round_face, phase_ninety, brit_plexi, cab_sim, memory_lane\nset: 1.fuzz=6, 2.speed=0.6, 3.gain=5, 3.treble=5, 4.type=2, 5.dtime=380, 5.blend=25\n",
        ),
        (
            "07_eighties_thrash_800",
            "name: 80s Thrash 800\ndescription: Puerta de ruido, Micro Boost, Brit 800 Lead, EQ en V y pantalla 4x12 Greenback.\nchain: noise_gate, clean_boost, brit_800, graphic_eq, cab_pro, plate_verb\nset: 1.thr=-54, 2.boost=6, 2.mode=1, 3.gain=7.5, 3.mid=5, 4.b100=3, 4.b800=-3, 4.b3200=2.5, 5.cab=3, 5.low_cut=85, 6.mix=12\n",
        ),
        (
            "08_djent_5150",
            "name: Modern Djent 5150\ndescription: Gate agresivo, Green Screamer apretando un Redline 5150 y Studio Cab Pro 4x12 Metal.\nchain: noise_gate, green_screamer, fire_5150, cab_pro, digital_delay\nset: 1.thr=-48, 1.rel=35, 2.drive=0.5, 2.tone=7, 2.level=8, 3.gain=6.5, 3.bass=5, 3.mid=5.5, 3.treble=6.5, 4.cab=5, 4.low_cut=105, 5.on=0, 5.mix=22\n",
        ),
        (
            "09_texas_tweed",
            "name: Texas Tweed Blues\ndescription: Studio 1176 + Cobalt Drive sobre Tweed '59 y pantalla 4x10 Bassman con muelles.\nchain: studio_comp, blues_driver, tweed_59, cab_pro, spring_63\nset: 1.blend=60, 2.gain=4.5, 2.level=5.5, 3.gain=6, 3.bass=5, 4.cab=2, 4.mic=5.5, 5.mix=24\n",
        ),
        (
            "10_psyche_vibe",
            "name: Hendrix Psyche Vibe\ndescription: Octa Screamer (apagado para solos) + Psyche Vibe óptico en un Plexi con Tape Echo.\nchain: octa_fuzz, uni_vibe, brit_plexi, cab_pro, tape_echo\nset: 1.on=0, 1.octave=7.5, 2.speed=2.4, 2.intensity=7.5, 3.gain=6.5, 4.cab=3, 5.level=28\n",
        ),
        (
            "11_eighties_jazz_clean",
            "name: 80s Jazz Stereo Clean\ndescription: Compresor FET, Solid Jazz 120 con su chorus estéreo nativo, Crystal Delay y Plate 140.\nchain: studio_comp, jazz_120, cab_pro, digital_delay, plate_verb\nset: 1.input=4.5, 1.blend=70, 2.bright=1, 2.chorus=6, 3.cab=1, 3.air=6, 4.dtime=440, 4.mix=24, 5.mix=22\n",
        ),
        (
            "12_celestial_postrock",
            "name: Celestial Post-Rock\ndescription: Crown Breaker cristalino en Class-A 30, Crystal Delay Ping-Pong y Celestial Shimmer.\nchain: studio_comp, king_breaker, class_a30, cab_pro, digital_delay, shimmer_verb\nset: 1.blend=70, 2.drive=3.5, 3.gain=4, 4.cab=0, 5.dtime=480, 5.feedback=48, 5.mix=35, 6.size=8.5, 6.shimmer=55, 6.mix=42\n",
        ),
    ];

    let mut out = Vec::new();
    for (id, txt) in raw {
        if let Some(p) = parse_rack_text(id, txt, true, next_uid) {
            out.push(p);
        }
    }
    out
}

/// Genera un riff sintético de guitarra (Karplus-Strong) de ~6.5 segundos para probar el sonido
/// incluso sin guitarra enchufada.
pub fn generate_test_riff(srate: u32) -> Vec<f32> {
    let sr = srate as usize;
    let total = sr * 65 / 10;
    let mut out = vec![0.0_f64; total];

    let mut rng_state: u64 = 0x517C_C1B7_2722_0A95;
    let mut next_rand = || -> f64 {
        rng_state ^= rng_state << 13;
        rng_state ^= rng_state >> 7;
        rng_state ^= rng_state << 17;
        ((rng_state & 0xFFFF_FFFF) as f64 / (u32::MAX as f64)) * 2.0 - 1.0
    };

    let events: &[(f64, &[f64], f64)] = &[
        (0.05, &[82.41, 123.47], 0.9965),          // E5 power chord
        (0.45, &[82.41], 0.992),                   // palm-ish chug
        (0.70, &[98.00, 146.83], 0.9965),          // G5
        (1.15, &[110.00, 164.81], 0.997),          // A5
        (1.75, &[116.54, 174.61], 0.996),          // Bb5
        (2.05, &[110.00, 164.81], 0.9965),         // A5
        (2.55, &[98.00, 146.83], 0.996),           // G5
        (2.95, &[82.41, 123.47, 164.81], 0.9975),  // E5 full
        (4.10, &[329.63], 0.998),                  // High E4 lick
        (4.45, &[392.00], 0.998),                  // G4
        (4.80, &[440.00, 554.37], 0.9985),         // A4 + C#5 double stop
    ];

    for &(t0, freqs, decay) in events {
        let amp = 0.28 / (freqs.len() as f64).sqrt();
        for (fi, &f) in freqs.iter().enumerate() {
            let n = ((srate as f64 / f).round() as usize).max(4);
            let mut buf: Vec<f64> = (0..n).map(|_| next_rand()).collect();
            let strum_offset = fi * (sr / 90);
            let start = (t0 * srate as f64) as usize + strum_offset;
            let len = (sr * 22 / 10).min(total.saturating_sub(start));
            for k in 0..len {
                let idx = k % n;
                let nxt = (k + 1) % n;
                let v = buf[idx];
                buf[idx] = 0.5 * (buf[idx] + buf[nxt]) * decay;
                out[start + k] += v * amp;
            }
        }
    }

    let peak = out
        .iter()
        .fold(0.0_f64, |acc, &x| acc.max(x.abs()))
        .max(1e-6);
    out.into_iter()
        .map(|x| ((x / peak) * 0.38) as f32)
        .collect()
}
