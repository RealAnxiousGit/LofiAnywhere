use super::dsp_primitives::{Biquad, FilterKind};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::f32::consts::TAU;

#[derive(Default)]
struct PinkState {
    b0: f32,
    b1: f32,
    b2: f32,
    b3: f32,
    b4: f32,
    b5: f32,
    b6: f32,
}

impl PinkState {
    #[inline]
    fn next(&mut self, white: f32) -> f32 {
        self.b0 = 0.99886 * self.b0 + white * 0.0555179;
        self.b1 = 0.99332 * self.b1 + white * 0.0750759;
        self.b2 = 0.96900 * self.b2 + white * 0.1538520;
        self.b3 = 0.86650 * self.b3 + white * 0.3104856;
        self.b4 = 0.55000 * self.b4 + white * 0.5329522;
        self.b5 = -0.7616 * self.b5 - white * 0.0168980;
        let pink = self.b0 + self.b1 + self.b2 + self.b3 + self.b4 + self.b5 + self.b6 + white * 0.5362;
        self.b6 = white * 0.115926;
        pink * 0.11
    }
}

#[derive(Debug, Clone)]
struct Raindrop {
    active: bool,
    env: f32,
    decay: f32,
    pan: f32,
    bpf: Biquad,
}

impl Raindrop {
    fn new(sr: f32) -> Self {
        Self {
            active: false,
            env: 0.0,
            decay: 0.99,
            pan: 0.0,
            bpf: Biquad::new(FilterKind::BandPass, sr, 3200.0, 2.2, 0.0),
        }
    }
}

/// Authentic vinyl stylus crackle and multi-layered stereo window rain ambience.
pub struct AmbienceGen {
    sr: f32,
    rng: ChaCha8Rng,
    pink_l: PinkState,
    pink_r: PinkState,
    // Vinyl stylus hiss + crisp sub-millisecond dust ticks & micro-pops (zero low campfire boom)
    vinyl_hpf_l: Biquad,
    vinyl_hpf_r: Biquad,
    vinyl_lpf_l: Biquad,
    vinyl_lpf_r: Biquad,
    tick_hpf: Biquad,
    pop_bpf: Biquad,
    tick_env: f32,
    tick_pan: f32,
    pop_env: f32,
    pop_pan: f32,
    // Window rain: soft distant air wash + individual stereo raindrop splashes
    rain_wash_lpf_l: Biquad,
    rain_wash_lpf_r: Biquad,
    rain_wash_hpf_l: Biquad,
    rain_wash_hpf_r: Biquad,
    rain_lfo_a: f32,
    rain_lfo_b: f32,
    droplets: Vec<Raindrop>,
}

impl AmbienceGen {
    pub fn new(sr: f32) -> Self {
        let droplets = (0..10).map(|_| Raindrop::new(sr)).collect();
        Self {
            sr,
            rng: ChaCha8Rng::seed_from_u64(0x5512_AA99),
            pink_l: PinkState::default(),
            pink_r: PinkState::default(),
            vinyl_hpf_l: Biquad::new(FilterKind::HighPass, sr, 2100.0, 0.7, 0.0),
            vinyl_hpf_r: Biquad::new(FilterKind::HighPass, sr, 2100.0, 0.7, 0.0),
            vinyl_lpf_l: Biquad::new(FilterKind::LowPass, sr, 7600.0, 0.7, 0.0),
            vinyl_lpf_r: Biquad::new(FilterKind::LowPass, sr, 7600.0, 0.7, 0.0),
            tick_hpf: Biquad::new(FilterKind::HighPass, sr, 3600.0, 0.85, 0.0),
            pop_bpf: Biquad::new(FilterKind::BandPass, sr, 2400.0, 1.8, 0.0),
            tick_env: 0.0,
            tick_pan: 0.0,
            pop_env: 0.0,
            pop_pan: 0.0,
            rain_wash_lpf_l: Biquad::new(FilterKind::LowPass, sr, 1850.0, 0.65, 0.0),
            rain_wash_lpf_r: Biquad::new(FilterKind::LowPass, sr, 1780.0, 0.65, 0.0),
            rain_wash_hpf_l: Biquad::new(FilterKind::HighPass, sr, 340.0, 0.7, 0.0),
            rain_wash_hpf_r: Biquad::new(FilterKind::HighPass, sr, 360.0, 0.7, 0.0),
            rain_lfo_a: 0.0,
            rain_lfo_b: 0.37,
            droplets,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.vinyl_hpf_l.configure(FilterKind::HighPass, sr, 2100.0, 0.7, 0.0);
        self.vinyl_hpf_r.configure(FilterKind::HighPass, sr, 2100.0, 0.7, 0.0);
        self.vinyl_lpf_l.configure(FilterKind::LowPass, sr, 7600.0, 0.7, 0.0);
        self.vinyl_lpf_r.configure(FilterKind::LowPass, sr, 7600.0, 0.7, 0.0);
        self.tick_hpf.configure(FilterKind::HighPass, sr, 3600.0, 0.85, 0.0);
        self.pop_bpf.configure(FilterKind::BandPass, sr, 2400.0, 1.8, 0.0);
        self.rain_wash_lpf_l.configure(FilterKind::LowPass, sr, 1850.0, 0.65, 0.0);
        self.rain_wash_lpf_r.configure(FilterKind::LowPass, sr, 1780.0, 0.65, 0.0);
        self.rain_wash_hpf_l.configure(FilterKind::HighPass, sr, 340.0, 0.7, 0.0);
        self.rain_wash_hpf_r.configure(FilterKind::HighPass, sr, 360.0, 0.7, 0.0);
    }

    /// Returns `((vinyl_l, vinyl_r), (rain_l, rain_r))`.
    pub fn next_sample(&mut self, need_vinyl: bool, need_rain: bool) -> ((f32, f32), (f32, f32)) {
        if !need_vinyl && !need_rain {
            return ((0.0, 0.0), (0.0, 0.0));
        }
        let sr = self.sr.max(8000.0);
        let wl: f32 = self.rng.gen_range(-1.0..1.0);
        let wr: f32 = self.rng.gen_range(-1.0..1.0);
        let pl = self.pink_l.next(wl);
        let pr = self.pink_r.next(wr);

        let vinyl = if need_vinyl {
            // Very light high-passed needle surface hiss
            let hiss_l = self.vinyl_lpf_l.process(self.vinyl_hpf_l.process(pl)) * 0.044;
            let hiss_r = self.vinyl_lpf_r.process(self.vinyl_hpf_r.process(pr)) * 0.044;

            // Ultra-short crisp stylus ticks (~5/sec) and rare micro-pops (~0.8/sec)
            let roll: f32 = self.rng.gen();
            if roll < 5.2 / sr {
                self.tick_env = self.rng.gen_range(0.18..0.46);
                self.tick_pan = self.rng.gen_range(-0.45..0.45);
            } else if roll > 1.0 - (0.85 / sr) {
                self.pop_env = self.rng.gen_range(0.28..0.58);
                self.pop_pan = self.rng.gen_range(-0.55..0.55);
                let pop_hz = self.rng.gen_range(1900.0..3400.0);
                self.pop_bpf.configure(FilterKind::BandPass, sr, pop_hz, 2.0, 0.0);
            }

            self.tick_env *= (-1.0 / (0.00045 * sr)).exp();
            self.pop_env *= (-1.0 / (0.0014 * sr)).exp();

            let tick_sig = self.tick_hpf.process(wl * self.tick_env) * 0.42;
            let pop_sig = self.pop_bpf.process(wr * self.pop_env) * 0.44;

            let tl = tick_sig * (1.0 - self.tick_pan * 0.5) + pop_sig * (1.0 - self.pop_pan * 0.5);
            let tr = tick_sig * (1.0 + self.tick_pan * 0.5) + pop_sig * (1.0 + self.pop_pan * 0.5);
            (hiss_l + tl, hiss_r + tr)
        } else {
            (0.0, 0.0)
        };

        let rain = if need_rain {
            self.rain_lfo_a = (self.rain_lfo_a + 0.06 / sr) % 1.0;
            self.rain_lfo_b = (self.rain_lfo_b + 0.095 / sr) % 1.0;
            let swell_l = 0.84 + 0.16 * (self.rain_lfo_a * TAU).sin();
            let swell_r = 0.84 + 0.16 * (self.rain_lfo_b * TAU).sin();

            // Soft distant rain wash (restrained so droplets lead the texture)
            let wash_l = self.rain_wash_lpf_l.process(self.rain_wash_hpf_l.process(pl)) * 0.19 * swell_l;
            let wash_r = self.rain_wash_lpf_r.process(self.rain_wash_hpf_r.process(pr)) * 0.19 * swell_r;

            // Spawn ~42 individual stereo droplets per second across 1.8kHz..6.2kHz
            if self.rng.gen::<f32>() < 42.0 / sr {
                if let Some(d) = self.droplets.iter_mut().find(|d| !d.active) {
                    d.active = true;
                    d.env = self.rng.gen_range(0.14..0.44);
                    let ms = self.rng.gen_range(2.2..6.5);
                    d.decay = (-1.0 / ((ms * 0.001) * sr)).exp();
                    d.pan = self.rng.gen_range(-0.78..0.78);
                    let freq = self.rng.gen_range(1800.0..6200.0);
                    d.bpf.reset();
                    d.bpf.configure(FilterKind::BandPass, sr, freq, 2.3, 0.0);
                }
            }

            let mut drop_l = 0.0;
            let mut drop_r = 0.0;
            for d in &mut self.droplets {
                if !d.active {
                    continue;
                }
                d.env *= d.decay;
                if d.env < 0.002 {
                    d.active = false;
                    continue;
                }
                let sig = d.bpf.process(wl * d.env) * 0.62;
                let lg = ((1.0 - d.pan) * 0.5).sqrt();
                let rg = ((1.0 + d.pan) * 0.5).sqrt();
                drop_l += sig * lg;
                drop_r += sig * rg;
            }

            (wash_l + drop_l, wash_r + drop_r)
        } else {
            (0.0, 0.0)
        };

        (vinyl, rain)
    }
}
