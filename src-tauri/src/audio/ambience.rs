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

/// Independent procedural vinyl crackle and stereo distant rain ambience.
pub struct AmbienceGen {
    sr: f32,
    rng: ChaCha8Rng,
    pink_l: PinkState,
    pink_r: PinkState,
    // Vinyl crackle
    vinyl_lpf_l: Biquad,
    vinyl_lpf_r: Biquad,
    pop_bpf: Biquad,
    pop_env: f32,
    pop_pan: f32,
    dust_env: f32,
    // Rain
    rain_lpf_l: Biquad,
    rain_lpf_r: Biquad,
    rain_hpf_l: Biquad,
    rain_hpf_r: Biquad,
    rain_lfo_a: f32,
    rain_lfo_b: f32,
}

impl AmbienceGen {
    pub fn new(sr: f32) -> Self {
        Self {
            sr,
            rng: ChaCha8Rng::seed_from_u64(0x5512_AA99),
            pink_l: PinkState::default(),
            pink_r: PinkState::default(),
            vinyl_lpf_l: Biquad::new(FilterKind::LowPass, sr, 3200.0, 0.7, 0.0),
            vinyl_lpf_r: Biquad::new(FilterKind::LowPass, sr, 3200.0, 0.7, 0.0),
            pop_bpf: Biquad::new(FilterKind::BandPass, sr, 2800.0, 1.4, 0.0),
            pop_env: 0.0,
            pop_pan: 0.0,
            dust_env: 0.0,
            rain_lpf_l: Biquad::new(FilterKind::LowPass, sr, 2400.0, 0.65, 0.0),
            rain_lpf_r: Biquad::new(FilterKind::LowPass, sr, 2250.0, 0.65, 0.0),
            rain_hpf_l: Biquad::new(FilterKind::HighPass, sr, 260.0, 0.7, 0.0),
            rain_hpf_r: Biquad::new(FilterKind::HighPass, sr, 290.0, 0.7, 0.0),
            rain_lfo_a: 0.0,
            rain_lfo_b: 0.35,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.vinyl_lpf_l.configure(FilterKind::LowPass, sr, 3200.0, 0.7, 0.0);
        self.vinyl_lpf_r.configure(FilterKind::LowPass, sr, 3200.0, 0.7, 0.0);
        self.pop_bpf.configure(FilterKind::BandPass, sr, 2800.0, 1.4, 0.0);
        self.rain_lpf_l.configure(FilterKind::LowPass, sr, 2400.0, 0.65, 0.0);
        self.rain_lpf_r.configure(FilterKind::LowPass, sr, 2250.0, 0.65, 0.0);
        self.rain_hpf_l.configure(FilterKind::HighPass, sr, 260.0, 0.7, 0.0);
        self.rain_hpf_r.configure(FilterKind::HighPass, sr, 290.0, 0.7, 0.0);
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
            // Sporadic dust tick (~5-8 times per second) & rarer warm vinyl pop (~1.2/sec)
            let roll: f32 = self.rng.gen();
            if roll < 5.5 / sr {
                self.dust_env = self.rng.gen_range(0.08..0.22);
            } else if roll > 1.0 - (1.4 / sr) {
                self.pop_env = self.rng.gen_range(0.25..0.55);
                self.pop_pan = self.rng.gen_range(-0.65..0.65);
            }

            self.dust_env *= (-1.0 / (0.0028 * sr)).exp();
            self.pop_env *= (-1.0 / (0.0065 * sr)).exp();

            let pop_sig = self.pop_bpf.process(wl * self.pop_env + wr * self.dust_env);
            let bed_l = self.vinyl_lpf_l.process(pl) * 0.095;
            let bed_r = self.vinyl_lpf_r.process(pr) * 0.095;
            (
                bed_l + pop_sig * (1.0 - self.pop_pan * 0.5) * 0.45,
                bed_r + pop_sig * (1.0 + self.pop_pan * 0.5) * 0.45,
            )
        } else {
            (0.0, 0.0)
        };

        let rain = if need_rain {
            self.rain_lfo_a = (self.rain_lfo_a + 0.09 / sr) % 1.0;
            self.rain_lfo_b = (self.rain_lfo_b + 0.14 / sr) % 1.0;
            let swell_l = 0.78 + 0.22 * (self.rain_lfo_a * TAU).sin();
            let swell_r = 0.78 + 0.22 * (self.rain_lfo_b * TAU).sin();
            let rl = self.rain_lpf_l.process(self.rain_hpf_l.process(pl)) * 0.30 * swell_l;
            let rr = self.rain_lpf_r.process(self.rain_hpf_r.process(pr)) * 0.30 * swell_r;
            (rl, rr)
        } else {
            (0.0, 0.0)
        };

        (vinyl, rain)
    }
}
