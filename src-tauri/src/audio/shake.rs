use super::dsp_primitives::{Biquad, FilterKind};
use std::f32::consts::TAU;

pub const MAX_SHAKE_PX: f32 = 30.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ShakeSignal {
    pub weighted_energy: f32,
    pub sub_punch: f32,
    pub mid_subtle: f32,
}

/// 4-band frequency-weighted analyzer favoring deep sub-bass over kick, upper-bass, and subtle mids.
/// Treble above ~1 kHz is strongly rejected so vinyl crackle, rain, and hi-hats cause near-zero shake.
#[derive(Debug, Clone)]
pub struct ShakeAnalyzer {
    sr: f32,
    sub_lp1: Biquad,
    sub_lp2: Biquad,
    kick_bp: Biquad,
    ubass_bp: Biquad,
    mid_bp: Biquad,
    env_sub: f32,
    env_kick: f32,
    env_ubass: f32,
    env_mid: f32,
    base_sub: f32,
    base_kick: f32,
    att_fast: f32,
    rel_sub: f32,
    rel_kick: f32,
    rel_mid: f32,
    base_coeff: f32,
}

impl ShakeAnalyzer {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let mut s = Self {
            sr,
            sub_lp1: Biquad::new(FilterKind::LowPass, sr, 55.0, 0.707, 0.0),
            sub_lp2: Biquad::new(FilterKind::LowPass, sr, 55.0, 0.707, 0.0),
            kick_bp: Biquad::new(FilterKind::BandPass, sr, 75.0, 1.35, 0.0),
            ubass_bp: Biquad::new(FilterKind::BandPass, sr, 138.0, 1.45, 0.0),
            mid_bp: Biquad::new(FilterKind::BandPass, sr, 420.0, 0.85, 0.0),
            env_sub: 0.0,
            env_kick: 0.0,
            env_ubass: 0.0,
            env_mid: 0.0,
            base_sub: 0.0,
            base_kick: 0.0,
            att_fast: 0.0,
            rel_sub: 0.0,
            rel_kick: 0.0,
            rel_mid: 0.0,
            base_coeff: 0.0,
        };
        s.update_coeffs(sr);
        s
    }

    fn update_coeffs(&mut self, sr: f32) {
        self.sr = sr.max(8000.0);
        self.att_fast = 1.0 - (-1.0 / (0.005 * self.sr)).exp();
        self.rel_sub = 1.0 - (-1.0 / (0.110 * self.sr)).exp();
        self.rel_kick = 1.0 - (-1.0 / (0.085 * self.sr)).exp();
        self.rel_mid = 1.0 - (-1.0 / (0.095 * self.sr)).exp();
        self.base_coeff = 1.0 - (-1.0 / (0.280 * self.sr)).exp();
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(8000.0);
        self.sub_lp1.configure(FilterKind::LowPass, sr, 55.0, 0.707, 0.0);
        self.sub_lp2.configure(FilterKind::LowPass, sr, 55.0, 0.707, 0.0);
        self.kick_bp.configure(FilterKind::BandPass, sr, 75.0, 1.35, 0.0);
        self.ubass_bp.configure(FilterKind::BandPass, sr, 138.0, 1.45, 0.0);
        self.mid_bp.configure(FilterKind::BandPass, sr, 420.0, 0.85, 0.0);
        self.update_coeffs(sr);
    }

    pub fn reset(&mut self) {
        self.sub_lp1.reset();
        self.sub_lp2.reset();
        self.kick_bp.reset();
        self.ubass_bp.reset();
        self.mid_bp.reset();
        self.env_sub = 0.0;
        self.env_kick = 0.0;
        self.env_ubass = 0.0;
        self.env_mid = 0.0;
        self.base_sub = 0.0;
        self.base_kick = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, raw_mono: f32) {
        let x = if raw_mono.is_finite() {
            raw_mono.clamp(-2.0, 2.0)
        } else {
            0.0
        };

        // 4th-order low-pass steepens rejection of mids/highs from the sub band.
        let sub = self.sub_lp2.process(self.sub_lp1.process(x)).abs();
        let kick = self.kick_bp.process(x).abs();
        let ubass = self.ubass_bp.process(x).abs();
        let mid = self.mid_bp.process(x).abs();

        let c_sub = if sub > self.env_sub { self.att_fast } else { self.rel_sub };
        let c_kick = if kick > self.env_kick { self.att_fast } else { self.rel_kick };
        let c_ubass = if ubass > self.env_ubass { self.att_fast } else { self.rel_kick };
        let c_mid = if mid > self.env_mid { self.att_fast } else { self.rel_mid };

        self.env_sub += (sub - self.env_sub) * c_sub;
        self.env_kick += (kick - self.env_kick) * c_kick;
        self.env_ubass += (ubass - self.env_ubass) * c_ubass;
        self.env_mid += (mid - self.env_mid) * c_mid;

        self.base_sub += (self.env_sub - self.base_sub) * self.base_coeff;
        self.base_kick += (self.env_kick - self.base_kick) * self.base_coeff;
    }

    pub fn snapshot(&self) -> ShakeSignal {
        // Monotonic weighting: deep sub (1.00) > kick (0.50) > upper-bass (0.18) > mid (0.06).
        let weighted = self.env_sub * 1.00
            + self.env_kick * 0.50
            + self.env_ubass * 0.18
            + self.env_mid * 0.06;

        let sub_onset = (self.env_sub - self.base_sub * 0.72).max(0.0);
        let kick_onset = (self.env_kick - self.base_kick * 0.72).max(0.0);
        let sub_punch = (sub_onset * 2.3 + kick_onset * 1.1 + self.env_sub * 0.95).clamp(0.0, 1.5);
        let mid_subtle = (self.env_mid * 0.35).clamp(0.0, 1.0);

        ShakeSignal {
            weighted_energy: (weighted * 2.6).clamp(0.0, 1.5),
            sub_punch,
            mid_subtle,
        }
    }
}

/// Damped camera-recoil spring integrator bounded strictly inside MAX_SHAKE_PX.
#[derive(Debug, Clone)]
pub struct ShakePhysics {
    pos_x: f32,
    pos_y: f32,
    vel_x: f32,
    vel_y: f32,
    prev_punch: f32,
    angle: f32,
    shimmer_phase: f32,
    rng: u64,
}

impl Default for ShakePhysics {
    fn default() -> Self {
        Self::new()
    }
}

impl ShakePhysics {
    pub fn new() -> Self {
        Self {
            pos_x: 0.0,
            pos_y: 0.0,
            vel_x: 0.0,
            vel_y: 0.0,
            prev_punch: 0.0,
            angle: 0.9,
            shimmer_phase: 0.0,
            rng: 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn reset(&mut self) {
        self.pos_x = 0.0;
        self.pos_y = 0.0;
        self.vel_x = 0.0;
        self.vel_y = 0.0;
        self.prev_punch = 0.0;
    }

    #[inline]
    fn next_rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x & 0xFFFF) as f32) / 65535.0
    }

    pub fn step(
        &mut self,
        sig: ShakeSignal,
        dt: f32,
        intensity: f32,
        sensitivity: f32,
        decay: f32,
    ) -> (f32, f32) {
        let dt = dt.clamp(0.001, 0.05);
        let intensity = intensity.clamp(0.0, 2.0);
        let sens = sensitivity.clamp(0.5, 2.0);
        let decay = decay.clamp(0.5, 2.0);

        let energy = (sig.weighted_energy * sens).clamp(0.0, 2.5);
        let punch = (sig.sub_punch * sens).clamp(0.0, 2.5);
        let mid = (sig.mid_subtle * sens).clamp(0.0, 1.5);

        let gate = 0.015;
        let active = intensity > 0.001 && (energy > gate || punch > gate || mid > gate);

        if active {
            // Heavy directional recoil on rising sub/kick transients.
            let rise = (punch - self.prev_punch).max(0.0);
            if rise > 0.055 {
                let step_angle = 1.65 + self.next_rand() * 2.2;
                self.angle = (self.angle + step_angle) % TAU;
                // Slightly favor vertical punch for grounded camera recoil.
                let dx = self.angle.cos() * 0.82;
                let dy = self.angle.sin() * 1.15;
                let impulse = (rise * 420.0 + energy * 95.0) * intensity;
                self.vel_x += dx * impulse;
                self.vel_y += dy * impulse;
            }

            // Sustained weighted rumble during deep sub drops.
            self.shimmer_phase = (self.shimmer_phase + dt * 27.0) % TAU;
            if energy > 0.04 {
                let sway_mag = ((energy - 0.04).max(0.0) * 140.0) * intensity;
                self.vel_x += (self.shimmer_phase * 0.73).sin() * sway_mag * dt * 10.0;
                self.vel_y += (self.shimmer_phase * 1.13).cos() * sway_mag * dt * 10.0;
            }

            // Subtle high-damped shimmer for midrange instruments (never overrides sub hits).
            if mid > 0.03 {
                let micro = (mid - 0.03).min(0.4) * 32.0 * intensity;
                self.vel_x += (self.shimmer_phase * 1.9).cos() * micro * dt * 8.0;
                self.vel_y += (self.shimmer_phase * 2.3).sin() * micro * dt * 8.0;
            }
        }
        self.prev_punch = self.prev_punch * 0.65 + punch * 0.35;

        // Critically damped spring pulls wallpaper back to exact center.
        let stiffness = 115.0 * decay;
        let damping = 18.5 * decay.sqrt();
        let ax = -stiffness * self.pos_x - damping * self.vel_x;
        let ay = -stiffness * self.pos_y - damping * self.vel_y;
        self.vel_x += ax * dt;
        self.vel_y += ay * dt;
        self.pos_x += self.vel_x * dt;
        self.pos_y += self.vel_y * dt;

        // Soft-clamp strictly inside MAX_SHAKE_PX so overscan borders never expose.
        let mag = self.pos_x.hypot(self.pos_y);
        if mag > 0.0001 {
            let clamped = MAX_SHAKE_PX * (mag / MAX_SHAKE_PX).tanh();
            let scale = clamped / mag;
            self.pos_x *= scale;
            self.pos_y *= scale;
        }

        if !active && self.pos_x.hypot(self.pos_y) < 0.05 && self.vel_x.hypot(self.vel_y) < 0.4 {
            self.pos_x = 0.0;
            self.pos_y = 0.0;
            self.vel_x = 0.0;
            self.vel_y = 0.0;
        }

        (self.pos_x, self.pos_y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure_tone(freq_hz: f32, amp: f32) -> ShakeSignal {
        let sr = 48000.0;
        let mut analyzer = ShakeAnalyzer::new(sr);
        let samples = (sr * 0.35) as usize;
        for i in 0..samples {
            let s = ((i as f32 / sr) * freq_hz * TAU).sin() * amp;
            analyzer.process_sample(s);
        }
        analyzer.snapshot()
    }

    #[test]
    fn shake_frequency_weighting_favors_lower_frequencies() {
        let sub_35 = measure_tone(35.0, 0.5);
        let kick_75 = measure_tone(75.0, 0.5);
        let ubass_140 = measure_tone(140.0, 0.5);
        let mid_400 = measure_tone(400.0, 0.5);
        let hi_4000 = measure_tone(4000.0, 0.5);

        assert!(
            sub_35.weighted_energy > kick_75.weighted_energy,
            "35Hz ({}) must exceed 75Hz ({})",
            sub_35.weighted_energy,
            kick_75.weighted_energy
        );
        assert!(
            kick_75.weighted_energy > ubass_140.weighted_energy,
            "75Hz ({}) must exceed 140Hz ({})",
            kick_75.weighted_energy,
            ubass_140.weighted_energy
        );
        assert!(
            ubass_140.weighted_energy > mid_400.weighted_energy,
            "140Hz ({}) must exceed 400Hz ({})",
            ubass_140.weighted_energy,
            mid_400.weighted_energy
        );
        assert!(
            mid_400.weighted_energy > hi_4000.weighted_energy,
            "400Hz ({}) must exceed 4kHz ({})",
            mid_400.weighted_energy,
            hi_4000.weighted_energy
        );
        assert!(mid_400.mid_subtle > 0.03, "400Hz mid must register subtle shimmer: {}", mid_400.mid_subtle);
        assert!(hi_4000.weighted_energy < 0.05, "4kHz treble should stay near zero: {}", hi_4000.weighted_energy);
    }

    #[test]
    fn shake_physics_stays_within_overscan_bounds_and_settles_to_zero() {
        let mut phys = ShakePhysics::new();
        let mut max_disp = 0.0_f32;
        for step_i in 0..120 {
            let hit = if step_i % 12 == 0 {
                ShakeSignal { weighted_energy: 1.5, sub_punch: 1.5, mid_subtle: 0.4 }
            } else {
                ShakeSignal { weighted_energy: 0.9, sub_punch: 0.4, mid_subtle: 0.2 }
            };
            let (x, y) = phys.step(hit, 1.0 / 120.0, 2.0, 2.0, 0.5);
            assert!(x.is_finite() && y.is_finite());
            let disp = x.hypot(y);
            assert!(disp <= MAX_SHAKE_PX + 1e-3, "Displacement exceeded overscan limit: {disp}");
            max_disp = max_disp.max(disp);
        }
        assert!(max_disp > 10.0, "Expected strong recoil under max sub burst, got {max_disp}");

        // Silence should settle cleanly back to exact (0, 0) with zero residual jitter.
        let mut final_pos = (0.0, 0.0);
        for _ in 0..240 {
            final_pos = phys.step(ShakeSignal::default(), 1.0 / 120.0, 1.0, 1.0, 1.0);
        }
        assert_eq!(final_pos, (0.0, 0.0), "Expected clean zero settle, got {final_pos:?}");
    }
}
