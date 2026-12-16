use super::dsp_primitives::{soft_clip, Biquad, FilterKind};
use super::theory::midi_to_freq;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::f32::consts::TAU;

#[derive(Debug, Clone)]
struct EpVoice {
    active: bool,
    age: u64,
    phase: f32,
    tine_phase: f32,
    freq: f32,
    velocity: f32,
    env: f32,
    tine_env: f32,
    samples_left: u32,
    pan: f32,
    lpf: Biquad,
}

impl EpVoice {
    fn new(sr: f32) -> Self {
        Self {
            active: false,
            age: 0,
            phase: 0.0,
            tine_phase: 0.0,
            freq: 220.0,
            velocity: 0.0,
            env: 0.0,
            tine_env: 0.0,
            samples_left: 0,
            pan: 0.0,
            lpf: Biquad::new(FilterKind::LowPass, sr, 2400.0, 0.85, 0.0),
        }
    }
}

/// Rhodes-style electric piano with warm fundamental, FM bell tine, resonant LPF, and stereo tremolo.
pub struct RhodesBank {
    voices: Vec<EpVoice>,
    sr: f32,
    trem_phase: f32,
    age_counter: u64,
}

impl RhodesBank {
    pub fn new(sr: f32) -> Self {
        let voices = (0..12).map(|_| EpVoice::new(sr)).collect();
        Self {
            voices,
            sr,
            trem_phase: 0.0,
            age_counter: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        for v in &mut self.voices {
            v.lpf.configure(FilterKind::LowPass, sr, 2400.0, 0.85, 0.0);
        }
    }

    pub fn trigger(&mut self, midi: u8, velocity: f32, duration_secs: f32, pan: f32) {
        self.age_counter += 1;
        let idx = self
            .voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.age)
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            });

        let freq = midi_to_freq(midi);
        let vel = velocity.clamp(0.05, 1.0);
        let cutoff = 950.0 + vel * 2100.0;

        let v = &mut self.voices[idx];
        v.active = true;
        v.age = self.age_counter;
        v.phase = 0.0;
        v.tine_phase = 0.0;
        v.freq = freq;
        v.velocity = vel;
        v.env = 0.0;
        v.tine_env = 1.0;
        v.samples_left = ((duration_secs * self.sr) as u32).max(1200);
        v.pan = pan.clamp(-0.6, 0.6);
        v.lpf.reset();
        v.lpf.configure(FilterKind::LowPass, self.sr, cutoff, 0.85, 0.0);
    }

    pub fn next_sample(&mut self) -> (f32, f32) {
        let sr = self.sr.max(8000.0);
        self.trem_phase = (self.trem_phase + 0.85 / sr) % 1.0;
        let trem_l = 0.88 + 0.12 * (self.trem_phase * TAU).sin();
        let trem_r = 0.88 + 0.12 * ((self.trem_phase + 0.28) * TAU).sin();

        let att_coeff = 1.0 - (-1.0 / (0.008 * sr)).exp();
        let rel_coeff = (-1.0 / (0.48 * sr)).exp();
        let sustain_decay = (-1.0 / (2.4 * sr)).exp();
        let tine_decay = (-1.0 / (0.11 * sr)).exp();

        let mut sum_l = 0.0;
        let mut sum_r = 0.0;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            if v.samples_left > 0 {
                v.samples_left -= 1;
                let target = v.velocity;
                if v.env < target * 0.92 && v.samples_left > 1000 {
                    v.env += (target - v.env) * att_coeff;
                } else {
                    v.env *= sustain_decay;
                }
            } else {
                v.env *= rel_coeff;
                if v.env < 0.0004 {
                    v.active = false;
                    continue;
                }
            }

            v.tine_env *= tine_decay;
            let inc = v.freq / sr;
            v.phase = (v.phase + inc) % 1.0;
            v.tine_phase = (v.tine_phase + inc * 2.0) % 1.0;

            let p = v.phase * TAU;
            let fm_index = 0.55 * v.tine_env * v.velocity;
            let body = (p + fm_index * (v.tine_phase * TAU).sin()).sin();
            // Warm second harmonic blend for Rhodes tine body
            let tri = 1.0 - 4.0 * (v.phase - 0.5).abs();
            let tine_bell = (p * 3.0).sin() * v.tine_env * 0.14;
            let raw = (body * 0.78 + tri * 0.16 + tine_bell) * v.env;
            let filtered = soft_clip(v.lpf.process(raw), 0.18);

            let l_gain = ((1.0 - v.pan) * 0.5).sqrt();
            let r_gain = ((1.0 + v.pan) * 0.5).sqrt();
            sum_l += filtered * l_gain;
            sum_r += filtered * r_gain;
        }

        (sum_l * trem_l * 0.34, sum_r * trem_r * 0.34)
    }
}

/// Warm filtered sub-bass with smooth pitch glide and LPF pluck envelope.
pub struct LofiBass {
    sr: f32,
    phase: f32,
    freq: f32,
    target_freq: f32,
    env: f32,
    filter_env: f32,
    samples_left: u32,
    velocity: f32,
    lpf: Biquad,
    filter_tick: u32,
}

impl LofiBass {
    pub fn new(sr: f32) -> Self {
        Self {
            sr,
            phase: 0.0,
            freq: 55.0,
            target_freq: 55.0,
            env: 0.0,
            filter_env: 0.0,
            samples_left: 0,
            velocity: 0.0,
            lpf: Biquad::new(FilterKind::LowPass, sr, 280.0, 1.1, 0.0),
            filter_tick: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.lpf.configure(FilterKind::LowPass, sr, 280.0, 1.1, 0.0);
    }

    pub fn trigger(&mut self, midi: u8, velocity: f32, duration_secs: f32) {
        self.target_freq = midi_to_freq(midi);
        if self.env < 0.01 {
            self.freq = self.target_freq;
        }
        self.velocity = velocity.clamp(0.1, 1.0);
        self.samples_left = ((duration_secs * self.sr) as u32).max(600);
        self.filter_env = 1.0;
    }

    pub fn next_sample(&mut self) -> (f32, f32) {
        let sr = self.sr.max(8000.0);
        let glide = 1.0 - (-1.0 / (0.016 * sr)).exp();
        self.freq += (self.target_freq - self.freq) * glide;

        let att = 1.0 - (-1.0 / (0.006 * sr)).exp();
        let rel = (-1.0 / (0.14 * sr)).exp();
        let sustain_decay = (-1.0 / (0.95 * sr)).exp();

        if self.samples_left > 0 {
            self.samples_left -= 1;
            if self.env < self.velocity * 0.9 {
                self.env += (self.velocity - self.env) * att;
            } else {
                self.env *= sustain_decay;
            }
        } else {
            self.env *= rel;
        }

        if self.env < 0.0003 {
            return (0.0, 0.0);
        }

        self.filter_env *= (-1.0 / (0.11 * sr)).exp();
        self.filter_tick = self.filter_tick.wrapping_add(1);
        if (self.filter_tick & 15) == 0 {
            let fc = 150.0 + self.filter_env * (480.0 * self.velocity);
            self.lpf.configure(FilterKind::LowPass, sr, fc, 1.05, 0.0);
        }

        self.phase = (self.phase + self.freq / sr) % 1.0;
        let sine = (self.phase * TAU).sin();
        let tri = 1.0 - 4.0 * (self.phase - 0.5).abs();
        let raw = (sine * 0.78 + tri * 0.22) * self.env;
        let out = soft_clip(self.lpf.process(raw), 0.22) * 0.52;
        (out, out)
    }
}

#[derive(Debug, Clone)]
struct KsString {
    active: bool,
    buf: Vec<f32>,
    write_pos: usize,
    len: usize,
    prev_sample: f32,
    energy: f32,
    pan: f32,
    lpf: Biquad,
}

impl KsString {
    fn new(sr: f32) -> Self {
        Self {
            active: false,
            buf: vec![0.0; 2048],
            write_pos: 0,
            len: 200,
            prev_sample: 0.0,
            energy: 0.0,
            pan: 0.0,
            lpf: Biquad::new(FilterKind::LowPass, sr, 2400.0, 0.75, 0.0),
        }
    }
}

/// Karplus-Strong clean jazz guitar bank with subtle stereo spring ambience.
pub struct GuitarBank {
    strings: Vec<KsString>,
    sr: f32,
    rng: ChaCha8Rng,
    verb_buf_l: Vec<f32>,
    verb_buf_r: Vec<f32>,
    verb_pos: usize,
}

impl GuitarBank {
    pub fn new(sr: f32) -> Self {
        let strings = (0..6).map(|_| KsString::new(sr)).collect();
        let verb_len = ((sr * 0.085) as usize).max(512);
        Self {
            strings,
            sr,
            rng: ChaCha8Rng::seed_from_u64(0x9E37_79B9),
            verb_buf_l: vec![0.0; verb_len],
            verb_buf_r: vec![0.0; verb_len],
            verb_pos: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        let max_len = ((sr / 50.0) as usize).max(2048);
        for s in &mut self.strings {
            s.buf.resize(max_len, 0.0);
            s.lpf.configure(FilterKind::LowPass, sr, 2400.0, 0.75, 0.0);
        }
        let verb_len = ((sr * 0.085) as usize).max(512);
        self.verb_buf_l.resize(verb_len, 0.0);
        self.verb_buf_r.resize(verb_len, 0.0);
        self.verb_pos = 0;
    }

    pub fn pluck(&mut self, midi: u8, velocity: f32, pan: f32) {
        let freq = midi_to_freq(midi).clamp(65.0, 1400.0);
        let delay_len = ((self.sr / freq).round() as usize).clamp(16, self.strings[0].buf.len() - 1);
        let idx = self
            .strings
            .iter()
            .position(|s| !s.active)
            .unwrap_or_else(|| {
                self.strings
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| a.energy.total_cmp(&b.energy))
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            });

        let vel = velocity.clamp(0.1, 1.0);
        let s = &mut self.strings[idx];
        s.active = true;
        s.len = delay_len;
        s.write_pos = 0;
        s.prev_sample = 0.0;
        s.energy = vel;
        s.pan = pan.clamp(-0.65, 0.65);
        s.lpf.reset();
        s.lpf.configure(FilterKind::LowPass, self.sr, 1300.0 + vel * 1500.0, 0.78, 0.0);

        // Warm low-passed pick burst inside the string buffer.
        let mut lp = 0.0_f32;
        for i in 0..delay_len {
            let n: f32 = self.rng.gen_range(-1.0..1.0);
            lp = lp * 0.62 + n * 0.38;
            s.buf[i] = lp * vel;
        }
    }

    pub fn next_sample(&mut self) -> (f32, f32) {
        let mut dry_l = 0.0;
        let mut dry_r = 0.0;

        for s in &mut self.strings {
            if !s.active {
                continue;
            }
            let cur = s.buf[s.write_pos];
            let avg = 0.5 * (cur + s.prev_sample) * 0.9935;
            s.prev_sample = cur;
            s.buf[s.write_pos] = avg;
            s.write_pos = (s.write_pos + 1) % s.len;
            s.energy = s.energy * 0.9994 + cur.abs() * 0.0006;

            if s.energy < 0.0005 {
                s.active = false;
                continue;
            }
            let out = s.lpf.process(cur);
            let l_gain = ((1.0 - s.pan) * 0.5).sqrt();
            let r_gain = ((1.0 + s.pan) * 0.5).sqrt();
            dry_l += out * l_gain;
            dry_r += out * r_gain;
        }

        // Compact stereo spring/slap tail so jazz guitar sits in a warm room.
        let vlen = self.verb_buf_l.len().max(1);
        let tap_l = self.verb_buf_l[self.verb_pos];
        let tap_r = self.verb_buf_r[(self.verb_pos + vlen / 3) % vlen];
        self.verb_buf_l[self.verb_pos] = dry_l * 0.45 + tap_r * 0.34;
        self.verb_buf_r[self.verb_pos] = dry_r * 0.45 + tap_l * 0.34;
        self.verb_pos = (self.verb_pos + 1) % vlen;

        ((dry_l + tap_l * 0.30) * 0.42, (dry_r + tap_r * 0.30) * 0.42)
    }
}

/// Dusty lofi drum kit with pitch-enveloped kick, bandpass snare/rim, metallic drunk hats, and bus LPF.
pub struct DrumKit {
    sr: f32,
    rng: ChaCha8Rng,
    // Kick state
    kick_env: f32,
    kick_click_env: f32,
    kick_phase: f32,
    kick_pitch_env: f32,
    kick_vel: f32,
    kick_click_lpf: Biquad,
    // Snare / Rim state
    snare_env: f32,
    snare_tone_env: f32,
    snare_phase: f32,
    snare_vel: f32,
    snare_is_rim: bool,
    snare_bpf: Biquad,
    // Hi-hat state
    hat_env: f32,
    hat_decay_coeff: f32,
    hat_vel: f32,
    hat_phases: [f32; 6],
    hat_hpf: Biquad,
    hat_lpf: Biquad,
    // Shared drum bus roll-off (7.8kHz per lofi-audio-craft)
    bus_lpf_l: Biquad,
    bus_lpf_r: Biquad,
}

impl DrumKit {
    pub fn new(sr: f32) -> Self {
        Self {
            sr,
            rng: ChaCha8Rng::seed_from_u64(0xD111_A808),
            kick_env: 0.0,
            kick_click_env: 0.0,
            kick_phase: 0.0,
            kick_pitch_env: 0.0,
            kick_vel: 0.0,
            kick_click_lpf: Biquad::new(FilterKind::LowPass, sr, 2400.0, 0.8, 0.0),
            snare_env: 0.0,
            snare_tone_env: 0.0,
            snare_phase: 0.0,
            snare_vel: 0.0,
            snare_is_rim: false,
            snare_bpf: Biquad::new(FilterKind::BandPass, sr, 2100.0, 1.3, 0.0),
            hat_env: 0.0,
            hat_decay_coeff: 0.999,
            hat_vel: 0.0,
            hat_phases: [0.0; 6],
            hat_hpf: Biquad::new(FilterKind::HighPass, sr, 5400.0, 0.8, 0.0),
            hat_lpf: Biquad::new(FilterKind::LowPass, sr, 9200.0, 0.7, 0.0),
            bus_lpf_l: Biquad::new(FilterKind::LowPass, sr, 7800.0, 0.72, 0.0),
            bus_lpf_r: Biquad::new(FilterKind::LowPass, sr, 7800.0, 0.72, 0.0),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.kick_click_lpf.configure(FilterKind::LowPass, sr, 2400.0, 0.8, 0.0);
        self.snare_bpf.configure(FilterKind::BandPass, sr, 2100.0, 1.3, 0.0);
        self.hat_hpf.configure(FilterKind::HighPass, sr, 5400.0, 0.8, 0.0);
        self.hat_lpf.configure(FilterKind::LowPass, sr, 9200.0, 0.7, 0.0);
        self.bus_lpf_l.configure(FilterKind::LowPass, sr, 7800.0, 0.72, 0.0);
        self.bus_lpf_r.configure(FilterKind::LowPass, sr, 7800.0, 0.72, 0.0);
    }

    pub fn trigger_kick(&mut self, velocity: f32) {
        self.kick_vel = velocity.clamp(0.1, 1.0);
        self.kick_env = 1.0;
        self.kick_click_env = 1.0;
        self.kick_pitch_env = 1.0;
        self.kick_phase = 0.0;
    }

    pub fn trigger_snare(&mut self, velocity: f32, is_rim: bool) {
        self.snare_vel = velocity.clamp(0.1, 1.0);
        self.snare_env = 1.0;
        self.snare_tone_env = 1.0;
        self.snare_phase = 0.0;
        self.snare_is_rim = is_rim;
        let center = if is_rim {
            self.rng.gen_range(1450.0..2050.0)
        } else {
            self.rng.gen_range(1800.0..2900.0)
        };
        self.snare_bpf.configure(FilterKind::BandPass, self.sr, center, 1.25, 0.0);
    }

    pub fn trigger_hat(&mut self, velocity: f32, open: bool, bright_shift: f32) {
        self.hat_vel = velocity.clamp(0.08, 1.0);
        self.hat_env = 1.0;
        let decay_ms = if open {
            self.rng.gen_range(155.0..235.0)
        } else {
            self.rng.gen_range(26.0..52.0)
        };
        self.hat_decay_coeff = (-1.0 / (self.sr * (decay_ms * 0.001))).exp();
        let lpf_hz = (7400.0 + bright_shift * 1400.0).clamp(5800.0, 9600.0);
        self.hat_lpf.configure(FilterKind::LowPass, self.sr, lpf_hz, 0.75, 0.0);
    }

    /// Returns `(left, right, kick_sidechain_env)`.
    pub fn next_sample(&mut self) -> (f32, f32, f32) {
        let sr = self.sr.max(8000.0);

        // Kick: pitch-enveloped sine + 15ms filtered noise click
        let mut kick_out = 0.0;
        let kick_sc = self.kick_env * self.kick_vel;
        if self.kick_env > 0.0005 {
            self.kick_pitch_env *= (-1.0 / (0.042 * sr)).exp();
            self.kick_env *= (-1.0 / (0.19 * sr)).exp();
            self.kick_click_env *= (-1.0 / (0.015 * sr)).exp();

            let freq = 46.0 + 92.0 * self.kick_pitch_env;
            self.kick_phase = (self.kick_phase + freq / sr) % 1.0;
            let body = (self.kick_phase * TAU).sin() * self.kick_env;
            let noise: f32 = self.rng.gen_range(-1.0..1.0);
            let click = self.kick_click_lpf.process(noise) * self.kick_click_env * 0.35;
            kick_out = soft_clip((body + click) * self.kick_vel * 0.92, 0.30);
        }

        // Snare / Rimshot: short woody body + bandpass-filtered noise tail (1.2-3.5kHz)
        let mut snare_out = 0.0;
        if self.snare_env > 0.0005 {
            let noise_decay = if self.snare_is_rim { 0.045 } else { 0.115 };
            self.snare_env *= (-1.0 / (noise_decay * sr)).exp();
            self.snare_tone_env *= (-1.0 / (0.048 * sr)).exp();

            let body_freq = if self.snare_is_rim {
                320.0 + 95.0 * self.snare_tone_env
            } else {
                165.0 + 55.0 * self.snare_tone_env
            };
            self.snare_phase = (self.snare_phase + body_freq / sr) % 1.0;
            let tone = (self.snare_phase * TAU).sin() * self.snare_tone_env * 0.48;
            let noise: f32 = self.rng.gen_range(-1.0..1.0);
            let bp_noise = self.snare_bpf.process(noise) * self.snare_env * if self.snare_is_rim { 0.52 } else { 0.92 };
            snare_out = soft_clip((tone + bp_noise) * self.snare_vel * 0.72, 0.25);
        }

        // Hi-Hat: 6 inharmonic metallic partials + high-passed noise through LPF
        let mut hat_out = 0.0;
        if self.hat_env > 0.0005 {
            self.hat_env *= self.hat_decay_coeff;
            const RATIOS: [f32; 6] = [263.0, 400.0, 421.0, 474.0, 587.0, 845.0];
            let mut metal = 0.0;
            for (i, r) in RATIOS.iter().enumerate() {
                self.hat_phases[i] = (self.hat_phases[i] + r / sr) % 1.0;
                metal += if self.hat_phases[i] < 0.5 { 1.0 } else { -1.0 };
            }
            metal /= 6.0;
            let noise: f32 = self.rng.gen_range(-1.0..1.0);
            let combined = self.hat_hpf.process(metal * 0.42 + noise * 0.58);
            hat_out = self.hat_lpf.process(combined) * self.hat_env * self.hat_vel * 0.36;
        }

        // Slight natural pan placement: kick center, snare slight right, hat slight left.
        let raw_l = kick_out + snare_out * 0.94 + hat_out * 1.12;
        let raw_r = kick_out + snare_out * 1.06 + hat_out * 0.88;

        (
            self.bus_lpf_l.process(raw_l),
            self.bus_lpf_r.process(raw_r),
            kick_sc,
        )
    }
}
