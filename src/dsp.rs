//! Motor DSP común de ToneRack portado 1:1 desde `lib/dsp.jsfx-inc` (precisión f64).
//! Incluye no-linealidades (diodos, triodos), filtros RBJ biquad, filtros 1-polo,
//! sobremuestreo x4, tonestack analítico FMV (Yeh & Smith), líneas de retardo
//! fraccionales y el motor genérico de amplificador a válvulas (1..5 etapas + sag).

use std::f64::consts::PI;

#[inline]
pub fn tr_tanh(x: f64) -> f64 {
    let x = x.clamp(-20.0, 20.0);
    let e = (2.0 * x).exp();
    (e - 1.0) / (e + 1.0)
}

#[inline]
pub fn tr_db(d: f64) -> f64 {
    10.0_f64.powf(d / 20.0)
}

#[inline]
pub fn tr_clamp(x: f64, lo: f64, hi: f64) -> f64 {
    x.clamp(lo, hi)
}

/// Recorte tipo diodo. `k` = dureza (2 = suave opamp, 6+ = duro a masa), `lv` = tensión de codo.
#[inline]
pub fn tr_diode(x: f64, lv: f64, k: f64) -> f64 {
    let v = x / lv;
    lv * v / (1.0 + v.abs().powf(k)).powf(1.0 / k)
}

/// Etapa de válvula (triodo) asimétrica con salida centrada en 0.
#[inline]
pub fn tr_triode(x: f64, bias: f64) -> f64 {
    let mut v = x + bias;
    if v > 0.0 {
        v /= 1.0 + v * 0.6;
    }
    let bias_ref = bias / (1.0 + bias.max(0.0) * 0.6);
    tr_tanh(v) - tr_tanh(bias_ref)
}

/// Curva de potenciómetro logarítmico (audio, tipo A): `k` en 0..1.
#[inline]
pub fn tr_logpot(k: f64) -> f64 {
    ((k * 3.4).exp() - 1.0) / (3.4_f64.exp() - 1.0)
}

// =====================================================================
// Biquad (RBJ), Forma Directa Transpuesta II
// =====================================================================
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    pub z1: f64,
    pub z2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Biquad {
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if !y.is_finite() {
            self.reset();
            return 0.0;
        }
        y
    }

    #[inline]
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn set_lp(&mut self, f: f64, q: f64, sr: f64) {
        let f = f.min(sr * 0.49).max(1.0);
        let w = 2.0 * PI * f / sr;
        let c = w.cos();
        let s = w.sin();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al;
        self.b0 = (1.0 - c) * 0.5 / a0;
        self.b1 = (1.0 - c) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - al) / a0;
    }

    pub fn set_hp(&mut self, f: f64, q: f64, sr: f64) {
        let f = f.min(sr * 0.49).max(1.0);
        let w = 2.0 * PI * f / sr;
        let c = w.cos();
        let s = w.sin();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al;
        self.b0 = (1.0 + c) * 0.5 / a0;
        self.b1 = -(1.0 + c) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - al) / a0;
    }

    pub fn set_bp(&mut self, f: f64, q: f64, sr: f64) {
        let f = f.min(sr * 0.49).max(1.0);
        let w = 2.0 * PI * f / sr;
        let c = w.cos();
        let s = w.sin();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al;
        self.b0 = al / a0;
        self.b1 = 0.0;
        self.b2 = -al / a0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - al) / a0;
    }

    pub fn set_peak(&mut self, f: f64, q: f64, g_db: f64, sr: f64) {
        let f = f.min(sr * 0.49).max(1.0);
        let a_lin = 10.0_f64.powf(g_db / 40.0);
        let w = 2.0 * PI * f / sr;
        let c = w.cos();
        let s = w.sin();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al / a_lin;
        self.b0 = (1.0 + al * a_lin) / a0;
        self.b1 = -2.0 * c / a0;
        self.b2 = (1.0 - al * a_lin) / a0;
        self.a1 = -2.0 * c / a0;
        self.a2 = (1.0 - al / a_lin) / a0;
    }

    pub fn set_ls(&mut self, f: f64, g_db: f64, sr: f64) {
        let f = f.min(sr * 0.49).max(1.0);
        let a_lin = 10.0_f64.powf(g_db / 40.0);
        let sa = 2.0 * a_lin.sqrt();
        let w = 2.0 * PI * f / sr;
        let c = w.cos();
        let s = w.sin();
        let al = s * 0.70710678;
        let a0 = (a_lin + 1.0) + (a_lin - 1.0) * c + sa * al;
        self.b0 = a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * c + sa * al) / a0;
        self.b1 = 2.0 * a_lin * ((a_lin - 1.0) - (a_lin + 1.0) * c) / a0;
        self.b2 = a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * c - sa * al) / a0;
        self.a1 = -2.0 * ((a_lin - 1.0) + (a_lin + 1.0) * c) / a0;
        self.a2 = ((a_lin + 1.0) + (a_lin - 1.0) * c - sa * al) / a0;
    }

    pub fn set_hs(&mut self, f: f64, g_db: f64, sr: f64) {
        let f = f.min(sr * 0.49).max(1.0);
        let a_lin = 10.0_f64.powf(g_db / 40.0);
        let sa = 2.0 * a_lin.sqrt();
        let w = 2.0 * PI * f / sr;
        let c = w.cos();
        let s = w.sin();
        let al = s * 0.70710678;
        let a0 = (a_lin + 1.0) - (a_lin - 1.0) * c + sa * al;
        self.b0 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * c + sa * al) / a0;
        self.b1 = -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * c) / a0;
        self.b2 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * c - sa * al) / a0;
        self.a1 = 2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * c) / a0;
        self.a2 = ((a_lin + 1.0) - (a_lin - 1.0) * c - sa * al) / a0;
    }
}

// =====================================================================
// Filtros de 1 polo y pasa-todo
// =====================================================================
#[derive(Clone, Copy, Debug, Default)]
pub struct Lp1 {
    pub a: f64,
    pub z: f64,
}

impl Lp1 {
    pub fn set(&mut self, f: f64, sr: f64) {
        self.a = (-2.0 * PI * f.min(sr * 0.49).max(0.1) / sr).exp();
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        self.z = (1.0 - self.a) * x + self.a * self.z;
        self.z
    }

    pub fn reset(&mut self) {
        self.z = 0.0;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hp1 {
    pub a: f64,
    pub z: f64,
}

impl Hp1 {
    pub fn set(&mut self, f: f64, sr: f64) {
        self.a = (-2.0 * PI * f.min(sr * 0.49).max(0.1) / sr).exp();
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        self.z = (1.0 - self.a) * x + self.a * self.z;
        x - self.z
    }

    pub fn reset(&mut self) {
        self.z = 0.0;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Ap1 {
    pub x1: f64,
    pub y1: f64,
}

impl Ap1 {
    #[inline]
    pub fn process(&mut self, x: f64, k: f64) -> f64 {
        let y = k * x + self.x1 - k * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

// =====================================================================
// Sobremuestreo x4 (cascada Butterworth 6º orden)
// =====================================================================
#[derive(Clone, Copy, Debug, Default)]
pub struct Oversampler4x {
    u1: Biquad,
    u2: Biquad,
    u3: Biquad,
    d1: Biquad,
    d2: Biquad,
    d3: Biquad,
}

impl Oversampler4x {
    pub fn init(&mut self, srate: f64) {
        let sr4 = srate * 4.0;
        let f = (0.38 * srate).min(20000.0);
        self.u1.set_lp(f, 0.5176, sr4);
        self.u2.set_lp(f, 0.7071, sr4);
        self.u3.set_lp(f, 1.9319, sr4);
        self.d1.set_lp(f, 0.5176, sr4);
        self.d2.set_lp(f, 0.7071, sr4);
        self.d3.set_lp(f, 1.9319, sr4);
    }

    #[inline]
    pub fn up(&mut self, x: f64) -> f64 {
        let a = self.u1.process(x);
        let b = self.u2.process(a);
        self.u3.process(b)
    }

    #[inline]
    pub fn down(&mut self, x: f64) -> f64 {
        let a = self.d1.process(x);
        let b = self.d2.process(a);
        self.d3.process(b)
    }

    pub fn reset(&mut self) {
        self.u1.reset();
        self.u2.reset();
        self.u3.reset();
        self.d1.reset();
        self.d2.reset();
        self.d3.reset();
    }
}

// =====================================================================
// Tonestack FMV (Fender / Marshall / Vox) - Yeh & Smith (DAFx 2006)
// =====================================================================
#[derive(Clone, Copy, Debug)]
pub struct ToneStack {
    r1: f64,
    r2: f64,
    r3: f64,
    r4: f64,
    c1: f64,
    c2: f64,
    c3: f64,
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub b3: f64,
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    z1: f64,
    z2: f64,
    z3: f64,
}

impl Default for ToneStack {
    fn default() -> Self {
        Self {
            r1: 250_000.0,
            r2: 1_000_000.0,
            r3: 25_000.0,
            r4: 56_000.0,
            c1: 250e-12,
            c2: 20e-9,
            c3: 20e-9,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            b3: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            z1: 0.0,
            z2: 0.0,
            z3: 0.0,
        }
    }
}

impl ToneStack {
    pub fn set_parts(&mut self, r1: f64, r2: f64, r3: f64, r4: f64, c1: f64, c2: f64, c3: f64) {
        self.r1 = r1;
        self.r2 = r2;
        self.r3 = r3;
        self.r4 = r4;
        self.c1 = c1;
        self.c2 = c2;
        self.c3 = c3;
    }

    pub fn set(&mut self, t: f64, m: f64, l: f64, sr: f64) {
        let (r1, r2, r3, r4, c1, c2, c3) = (
            self.r1, self.r2, self.r3, self.r4, self.c1, self.c2, self.c3,
        );

        let kb1 = t * c1 * r1 + m * c3 * r3 + l * (c1 * r2 + c2 * r2) + (c1 * r3 + c2 * r3);
        let kb2 = t * (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4)
            - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + m * (c1 * c3 * r1 * r3 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4)
            + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
            + (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r3 * r4);
        let kb3 = l * m * (c1 * c2 * c3 * r1 * r2 * r3 + c1 * c2 * c3 * r2 * r3 * r4)
            - m * m * (c1 * c2 * c3 * r1 * r3 * r3 + c1 * c2 * c3 * r3 * r3 * r4)
            + m * (c1 * c2 * c3 * r1 * r3 * r3 + c1 * c2 * c3 * r3 * r3 * r4)
            + t * c1 * c2 * c3 * r1 * r3 * r4
            - t * m * c1 * c2 * c3 * r1 * r3 * r4
            + t * l * c1 * c2 * c3 * r1 * r2 * r4;

        let ka1 = (c1 * r1 + c1 * r3 + c2 * r3 + c2 * r4 + c3 * r4)
            + m * c3 * r3
            + l * (c1 * r2 + c2 * r2);
        let ka2 = m * (c1 * c3 * r1 * r3 - c2 * c3 * r3 * r4 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
            - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * (c1 * c2 * r2 * r4 + c1 * c2 * r1 * r2 + c1 * c3 * r2 * r4 + c2 * c3 * r2 * r4)
            + (c1 * c2 * r1 * r4
                + c1 * c3 * r1 * r4
                + c1 * c2 * r3 * r4
                + c1 * c2 * r1 * r3
                + c1 * c3 * r3 * r4
                + c2 * c3 * r3 * r4);
        let ka3 = l * m * (c1 * c2 * c3 * r1 * r2 * r3 + c1 * c2 * c3 * r2 * r3 * r4)
            - m * m * (c1 * c2 * c3 * r1 * r3 * r3 + c1 * c2 * c3 * r3 * r3 * r4)
            + m * (c1 * c2 * c3 * r3 * r3 * r4 + c1 * c2 * c3 * r1 * r3 * r3
                - c1 * c2 * c3 * r1 * r3 * r4)
            + l * c1 * c2 * c3 * r1 * r2 * r4
            + c1 * c2 * c3 * r1 * r3 * r4;

        let c = 2.0 * sr;
        let c2_ = c * c;
        let c3_ = c2_ * c;
        let n0 = -kb1 * c - kb2 * c2_ - kb3 * c3_;
        let n1 = -kb1 * c + kb2 * c2_ + 3.0 * kb3 * c3_;
        let n2 = kb1 * c + kb2 * c2_ - 3.0 * kb3 * c3_;
        let n3 = kb1 * c - kb2 * c2_ + kb3 * c3_;
        let d0 = -1.0 - ka1 * c - ka2 * c2_ - ka3 * c3_;
        let d1 = -3.0 - ka1 * c + ka2 * c2_ + 3.0 * ka3 * c3_;
        let d2 = -3.0 + ka1 * c + ka2 * c2_ - 3.0 * ka3 * c3_;
        let d3 = -1.0 + ka1 * c - ka2 * c2_ + ka3 * c3_;

        self.b0 = n0 / d0;
        self.b1 = n1 / d0;
        self.b2 = n2 / d0;
        self.b3 = n3 / d0;
        self.a1 = d1 / d0;
        self.a2 = d2 / d0;
        self.a3 = d3 / d0;
    }

    pub fn mag(&self, f: f64, sr: f64) -> f64 {
        let w = 2.0 * PI * f / sr;
        let mut nr = self.b0;
        let mut ni = 0.0;
        let mut dr = 1.0;
        let mut di = 0.0;
        nr += self.b1 * w.cos();
        ni -= self.b1 * w.sin();
        nr += self.b2 * (2.0 * w).cos();
        ni -= self.b2 * (2.0 * w).sin();
        nr += self.b3 * (3.0 * w).cos();
        ni -= self.b3 * (3.0 * w).sin();
        dr += self.a1 * w.cos();
        di -= self.a1 * w.sin();
        dr += self.a2 * (2.0 * w).cos();
        di -= self.a2 * (2.0 * w).sin();
        dr += self.a3 * (3.0 * w).cos();
        di -= self.a3 * (3.0 * w).sin();
        ((nr * nr + ni * ni) / (dr * dr + di * di).max(1e-10)).sqrt()
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y + self.z3;
        self.z3 = self.b3 * x - self.a3 * y;
        if !y.is_finite() {
            self.reset();
            return 0.0;
        }
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
        self.z3 = 0.0;
    }
}

// =====================================================================
// Línea de retardo con lectura fraccional (interpolación lineal)
// =====================================================================
#[derive(Clone, Debug, Default)]
pub struct DelayLine {
    buf: Vec<f64>,
    size: usize,
    wp: usize,
}

impl DelayLine {
    pub fn init(&mut self, maxlen: f64) {
        self.size = (maxlen.ceil() as usize).max(1) + 4;
        self.buf.clear();
        self.buf.resize(self.size, 0.0);
        self.wp = 0;
    }

    pub fn clear(&mut self) {
        self.buf.fill(0.0);
        self.wp = 0;
    }

    #[inline]
    pub fn write(&mut self, x: f64) {
        if self.size == 0 {
            return;
        }
        self.buf[self.wp] = x;
        self.wp += 1;
        if self.wp >= self.size {
            self.wp = 0;
        }
    }

    #[inline]
    pub fn read(&self, d: f64) -> f64 {
        if self.size < 4 {
            return 0.0;
        }
        let max_d = (self.size - 3) as f64;
        let d = d.clamp(1.0, max_d);
        let mut rp = self.wp as f64 - d;
        if rp < 0.0 {
            rp += self.size as f64;
        }
        let i0 = rp.floor() as usize;
        let fr = rp - (i0 as f64);
        let mut i1 = i0 + 1;
        if i1 >= self.size {
            i1 = 0;
        }
        self.buf[i0] * (1.0 - fr) + self.buf[i1] * fr
    }
}

// =====================================================================
// Motor de amplificador genérico (1..5 etapas + tonestack + sag)
// =====================================================================
#[derive(Clone, Debug, Default)]
pub struct AmpEngine {
    st_n: usize,
    st_gmin: f64,
    st_gmax: f64,
    st_bias: f64,
    f_hpin: f64,
    f_lpis: f64,
    f_hpis: f64,
    br_f: f64,
    br_db: f64,
    ts_pos: usize,
    pw_drive: f64,
    pw_sag: f64,
    pw_asym: f64,
    pres_f: f64,
    trim: f64,

    g_st: f64,
    mlin: f64,
    sag_env: f64,
    sag_a: f64,
    ts_norm: f64,

    os: Oversampler4x,
    hpin: Biquad,
    br: Biquad,
    lp: [Lp1; 5],
    hp: [Hp1; 5],
    ts: ToneStack,
    pres: Biquad,
    dc: Hp1,
}

impl AmpEngine {
    pub fn cfg_pre(
        &mut self,
        n: usize,
        gmin: f64,
        gmax: f64,
        bias: f64,
        hp_in: f64,
        lp_is: f64,
        hp_is: f64,
    ) {
        self.st_n = n.clamp(1, 5);
        self.st_gmin = gmin;
        self.st_gmax = gmax;
        self.st_bias = bias;
        self.f_hpin = hp_in;
        self.f_lpis = lp_is;
        self.f_hpis = hp_is;
    }

    pub fn cfg_bright(&mut self, f: f64, db: f64) {
        self.br_f = f;
        self.br_db = db;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cfg_ts(
        &mut self,
        r1: f64,
        r2: f64,
        r3: f64,
        r4: f64,
        c1: f64,
        c2: f64,
        c3: f64,
        pos: usize,
    ) {
        self.ts.set_parts(r1, r2, r3, r4, c1, c2, c3);
        self.ts_pos = pos;
    }

    pub fn cfg_power(&mut self, drive: f64, sag: f64, asym: f64, pres_f: f64, trim_db: f64) {
        self.pw_drive = drive;
        self.pw_sag = sag;
        self.pw_asym = asym;
        self.pres_f = pres_f;
        self.trim = tr_db(trim_db);
    }

    pub fn init(&mut self, srate: f64) {
        let sr4 = srate * 4.0;
        self.os.init(srate);
        self.hpin.set_hp(self.f_hpin, 0.7071, sr4);
        self.br.set_hs(self.br_f, 0.0, sr4);
        for i in 0..5 {
            self.lp[i].set(self.f_lpis, sr4);
            self.hp[i].set(self.f_hpis, sr4);
        }
        self.dc.set(12.0, srate);
        self.sag_env = 0.0;
        self.sag_a = (-1.0 / (0.08 * srate)).exp();

        // Normaliza el tonestack: 0 dB a 1 kHz con los controles a mediodía
        self.ts.set(0.5, 0.5, tr_logpot(0.5), sr4);
        self.ts_norm = 1.0 / self.ts.mag(1000.0, sr4).max(0.01);
    }

    pub fn update(
        &mut self,
        gain: f64,
        bass: f64,
        mid: f64,
        treble: f64,
        presence: f64,
        master: f64,
        srate: f64,
    ) {
        let sr4 = srate * 4.0;
        let gdb = self.st_gmin + (self.st_gmax - self.st_gmin) * gain / 10.0;
        self.g_st = tr_db(gdb / (self.st_n as f64));
        self.br
            .set_hs(self.br_f, self.br_db * (1.0 - gain / 12.0), sr4);
        self.ts
            .set(treble / 10.0, mid / 10.0, tr_logpot(bass / 10.0), sr4);
        self.pres
            .set_hs(self.pres_f, (presence - 5.0) * 1.8, srate);
        self.mlin = 0.04 * 10.0_f64.powf(master * 0.2);
    }

    #[inline]
    fn stage(&self, u: f64) -> f64 {
        -tr_triode(u * self.g_st, self.st_bias)
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let mut y = 0.0;
        for k in 0..4 {
            let mut u = self.os.up(if k == 0 { x * 4.0 } else { 0.0 });
            u = self.hpin.process(u);
            u = self.br.process(u);

            for s in 1..=self.st_n {
                u = self.stage(u);
                let lped = self.lp[s - 1].process(u);
                u = self.hp[s - 1].process(lped);
                if self.ts_pos == s || (s == 5 && self.ts_pos >= 5) {
                    u = self.ts.process(u) * self.ts_norm;
                }
            }

            u = self.os.down(u);
            if k == 0 {
                y = u;
            }
        }

        let e = y.abs();
        self.sag_env = if e > self.sag_env {
            e
        } else {
            e + (self.sag_env - e) * self.sag_a
        };
        let g = self.mlin * self.pw_drive / (1.0 + self.pw_sag * self.sag_env);
        y = tr_tanh(y * g + self.pw_asym) - tr_tanh(self.pw_asym);
        y = self.pres.process(y);
        self.dc.process(y) * self.trim
    }

    pub fn reset(&mut self) {
        self.sag_env = 0.0;
        self.os.reset();
        self.hpin.reset();
        self.br.reset();
        for i in 0..5 {
            self.lp[i].reset();
            self.hp[i].reset();
        }
        self.ts.reset();
        self.pres.reset();
        self.dc.reset();
    }
}
