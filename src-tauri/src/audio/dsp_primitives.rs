use std::f32::consts::PI;

/// Exponential smoothing parameter to keep gain and filter transitions click-free.
#[derive(Debug, Clone)]
pub struct SmoothedParam {
    current: f32,
    target: f32,
    coeff: f32,
}

impl SmoothedParam {
    pub fn new(initial: f32, sample_rate: f32, time_ms: f32) -> Self {
        let mut p = Self {
            current: initial,
            target: initial,
            coeff: 0.0,
        };
        p.set_time_ms(sample_rate, time_ms);
        p
    }

    pub fn set_time_ms(&mut self, sample_rate: f32, time_ms: f32) {
        let samples = (sample_rate.max(8000.0) * (time_ms.max(1.0) * 0.001)).max(1.0);
        self.coeff = (-1.0 / samples).exp();
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn snap(&mut self, val: f32) {
        self.current = val;
        self.target = val;
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        self.current = self.target + self.coeff * (self.current - self.target);
        self.current
    }

    #[inline]
    pub fn current(&self) -> f32 {
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    LowPass,
    HighPass,
    BandPass,
    LowShelf,
    HighShelf,
    Peaking,
}

/// Robert Bristow-Johnson Audio EQ Cookbook biquad filter.
#[derive(Debug, Clone)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    pub fn new(kind: FilterKind, sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) -> Self {
        let mut f = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        };
        f.configure(kind, sample_rate, freq_hz, q, gain_db);
        f
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    pub fn configure(&mut self, kind: FilterKind, sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) {
        let sr = sample_rate.max(8000.0);
        let fc = freq_hz.clamp(20.0, sr * 0.45);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let q_safe = q.max(0.1);
        let alpha = sin_w0 / (2.0 * q_safe);

        let (b0, b1, b2, a0, a1, a2) = match kind {
            FilterKind::LowPass => {
                let b1 = 1.0 - cos_w0;
                let b0 = b1 * 0.5;
                (b0, b1, b0, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha)
            }
            FilterKind::HighPass => {
                let b1 = -(1.0 + cos_w0);
                let b0 = (1.0 + cos_w0) * 0.5;
                (b0, b1, b0, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha)
            }
            FilterKind::BandPass => {
                (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha)
            }
            FilterKind::LowShelf => {
                let a_amp = 10.0_f32.powf(gain_db / 40.0);
                let beta = 2.0 * a_amp.sqrt() * alpha;
                (
                    a_amp * ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + beta),
                    2.0 * a_amp * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0),
                    a_amp * ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - beta),
                    (a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + beta,
                    -2.0 * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0),
                    (a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - beta,
                )
            }
            FilterKind::HighShelf => {
                let a_amp = 10.0_f32.powf(gain_db / 40.0);
                let beta = 2.0 * a_amp.sqrt() * alpha;
                (
                    a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + beta),
                    -2.0 * a_amp * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0),
                    a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - beta),
                    (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + beta,
                    2.0 * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0),
                    (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - beta,
                )
            }
            FilterKind::Peaking => {
                let a_amp = 10.0_f32.powf(gain_db / 40.0);
                (
                    1.0 + alpha * a_amp,
                    -2.0 * cos_w0,
                    1.0 - alpha * a_amp,
                    1.0 + alpha / a_amp,
                    -2.0 * cos_w0,
                    1.0 - alpha / a_amp,
                )
            }
        };

        let inv_a0 = 1.0 / a0;
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        // Flush denormals to zero so CPU stays low during silent tails.
        self.y1 = if y.abs() < 1e-20 { 0.0 } else { y };
        self.y1
    }
}

#[derive(Debug, Clone)]
pub struct StereoBiquad {
    pub left: Biquad,
    pub right: Biquad,
}

impl StereoBiquad {
    pub fn new(kind: FilterKind, sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) -> Self {
        Self {
            left: Biquad::new(kind, sample_rate, freq_hz, q, gain_db),
            right: Biquad::new(kind, sample_rate, freq_hz, q, gain_db),
        }
    }

    pub fn configure(&mut self, kind: FilterKind, sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) {
        self.left.configure(kind, sample_rate, freq_hz, q, gain_db);
        self.right.configure(kind, sample_rate, freq_hz, q, gain_db);
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        (self.left.process(l), self.right.process(r))
    }
}

#[inline]
pub fn soft_clip(x: f32, drive: f32) -> f32 {
    if drive <= 0.01 {
        return x;
    }
    let d = 1.0 + drive * 2.5;
    (x * d).tanh() / d.tanh()
}

#[inline]
pub fn db_to_lin(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}
