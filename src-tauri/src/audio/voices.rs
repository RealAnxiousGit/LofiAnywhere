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

/// Rhodes-style electric piano with warm fundamental, FM bell tine, resonant LPF, and adjustable vibrato.
pub struct RhodesBank {
    voices: Vec<EpVoice>,
    sr: f32,
    trem_phase: f32,
    vib_phase: f32,
    vibrato: f32,
    age_counter: u64,
}

impl RhodesBank {
    pub fn new(sr: f32) -> Self {
        let voices = (0..12).map(|_| EpVoice::new(sr)).collect();
        Self {
            voices,
            sr,
            trem_phase: 0.0,
            vib_phase: 0.0,
            vibrato: 0.32,
            age_counter: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        for v in &mut self.voices {
            v.lpf.configure(FilterKind::LowPass, sr, 2400.0, 0.85, 0.0);
        }
    }

    pub fn set_vibrato(&mut self, vibrato: f32) {
        self.vibrato = vibrato.clamp(0.0, 1.0);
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
        let vib_rate = 1.1 + self.vibrato * 3.2;
        self.trem_phase = (self.trem_phase + vib_rate / sr) % 1.0;
        self.vib_phase = (self.vib_phase + (3.8 + self.vibrato * 1.4) / sr) % 1.0;

        // Stereo suitcase vibrato/tremolo depth + subtle pitch vibrato scaled by user control
        let trem_depth = 0.03 + self.vibrato * 0.26;
        let trem_l = (1.0 - trem_depth) + trem_depth * (self.trem_phase * TAU).sin();
        let trem_r = (1.0 - trem_depth) + trem_depth * ((self.trem_phase + 0.32) * TAU).sin();
        let pitch_mod = 1.0 + (self.vib_phase * TAU).sin() * (self.vibrato * 0.0042);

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
            let inc = (v.freq * pitch_mod) / sr;
            v.phase = (v.phase + inc) % 1.0;
            v.tine_phase = (v.tine_phase + inc * 2.0) % 1.0;

            let p = v.phase * TAU;
            let fm_index = 0.52 * v.tine_env * v.velocity;
            let body = (p + fm_index * (v.tine_phase * TAU).sin()).sin();
            let tri = 1.0 - 4.0 * (v.phase - 0.5).abs();
            let tine_bell = (p * 3.0).sin() * v.tine_env * 0.13;
            let raw = (body * 0.78 + tri * 0.16 + tine_bell) * v.env;
            let filtered = soft_clip(v.lpf.process(raw), 0.14);

            let l_gain = ((1.0 - v.pan) * 0.5).sqrt();
            let r_gain = ((1.0 + v.pan) * 0.5).sqrt();
            sum_l += filtered * l_gain;
            sum_r += filtered * r_gain;
        }

        (sum_l * trem_l * 0.34, sum_r * trem_r * 0.34)
    }
}

/// Warm plucked upright / fingered electric lofi bass with clean harmonic body and zero harshness.
pub struct LofiBass {
    sr: f32,
    phase: f32,
    freq: f32,
    target_freq: f32,
    env: f32,
    pluck_env: f32,
    thump_env: f32,
    samples_left: u32,
    velocity: f32,
    lpf: Biquad,
    hpf: Biquad,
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
            pluck_env: 0.0,
            thump_env: 0.0,
            samples_left: 0,
            velocity: 0.0,
            lpf: Biquad::new(FilterKind::LowPass, sr, 240.0, 0.85, 0.0),
            hpf: Biquad::new(FilterKind::HighPass, sr, 34.0, 0.7, 0.0),
            filter_tick: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.lpf.configure(FilterKind::LowPass, sr, 240.0, 0.85, 0.0);
        self.hpf.configure(FilterKind::HighPass, sr, 34.0, 0.7, 0.0);
    }

    pub fn trigger(&mut self, midi: u8, velocity: f32, duration_secs: f32) {
        self.target_freq = midi_to_freq(midi);
        if self.env < 0.015 {
            self.freq = self.target_freq;
        }
        self.velocity = velocity.clamp(0.1, 1.0);
        self.samples_left = ((duration_secs * self.sr) as u32).max(600);
        self.pluck_env = 1.0;
        self.thump_env = 1.0;
    }

    pub fn next_sample(&mut self) -> (f32, f32) {
        let sr = self.sr.max(8000.0);
        let glide = 1.0 - (-1.0 / (0.018 * sr)).exp();
        self.freq += (self.target_freq - self.freq) * glide;

        let att = 1.0 - (-1.0 / (0.007 * sr)).exp();
        let rel = (-1.0 / (0.16 * sr)).exp();
        let sustain_decay = (-1.0 / (0.85 * sr)).exp();

        if self.samples_left > 0 {
            self.samples_left -= 1;
            if self.env < self.velocity * 0.92 {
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

        self.pluck_env *= (-1.0 / (0.095 * sr)).exp();
        self.thump_env *= (-1.0 / (0.018 * sr)).exp();
        self.filter_tick = self.filter_tick.wrapping_add(1);
        if (self.filter_tick & 15) == 0 {
            let fc = 155.0 + self.pluck_env * (340.0 * self.velocity);
            self.lpf.configure(FilterKind::LowPass, sr, fc, 0.82, 0.0);
        }

        self.phase = (self.phase + self.freq / sr) % 1.0;
        let p = self.phase * TAU;
        // Plucked upright/fingered electric bass harmonic profile (clean warmth, no fuzz clipping)
        let h1 = p.sin() * 0.74;
        let h2 = (p * 2.0).sin() * (0.16 + 0.16 * self.pluck_env);
        let h3 = (p * 3.0).sin() * (0.09 * self.pluck_env);
        let finger_thump = (p * 1.5).sin() * self.thump_env * 0.10;
        let raw = (h1 + h2 + h3 + finger_thump) * self.env;
        let clean = self.hpf.process(self.lpf.process(raw));
        let out = soft_clip(clean, 0.06) * 0.56;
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

        let vlen = self.verb_buf_l.len().max(1);
        let tap_l = self.verb_buf_l[self.verb_pos];
        let tap_r = self.verb_buf_r[(self.verb_pos + vlen / 3) % vlen];
        self.verb_buf_l[self.verb_pos] = dry_l * 0.45 + tap_r * 0.34;
        self.verb_buf_r[self.verb_pos] = dry_r * 0.45 + tap_l * 0.34;
        self.verb_pos = (self.verb_pos + 1) % vlen;

        ((dry_l + tap_l * 0.30) * 0.42, (dry_r + tap_r * 0.30) * 0.42)
    }
}

#[derive(Debug, Clone)]
struct KeyVoice {
    active: bool,
    age: u64,
    body_phase: f32,
    body_freq: f32,
    env: f32,
    crunch_env: f32,
    decay_coeff: f32,
    crunch_decay: f32,
    gain: f32,
    pan: f32,
    noise_seed: u32,
    crunch_bpf: Biquad,
}

impl KeyVoice {
    fn new(sr: f32) -> Self {
        Self {
            active: false,
            age: 0,
            body_phase: 0.0,
            body_freq: 360.0,
            env: 0.0,
            crunch_env: 0.0,
            decay_coeff: 0.99,
            crunch_decay: 0.98,
            gain: 0.0,
            pan: 0.0,
            noise_seed: 1,
            crunch_bpf: Biquad::new(FilterKind::BandPass, sr, 2400.0, 1.5, 0.0),
        }
    }
}

/// Deterministic per-key mechanical keyboard sound synthesizer (unique voice per VK, never random).
pub struct TypingSynth {
    voices: Vec<KeyVoice>,
    sr: f32,
    age_counter: u64,
}

pub fn deterministic_key_profile(vk_code: u16) -> (f32, f32, f32, f32) {
    let h = (vk_code as u32).wrapping_mul(2654435761);
    let unit_a = ((h >> 16) & 0xFF) as f32 / 255.0;
    let unit_b = ((h >> 8) & 0xFF) as f32 / 255.0;

    // Physical QWERTY left-to-right stereo pan
    let pan = match vk_code {
        0x09 | 0x14 | 0xA0 | 0xA2 | 0x51 | 0x41 | 0x5A | 0x31 | 0x32 | 0x57 | 0x53 | 0x58 => -0.34,
        0x45 | 0x44 | 0x43 | 0x33 | 0x34 | 0x52 | 0x46 | 0x56 => -0.15,
        0x54 | 0x47 | 0x42 | 0x35 | 0x36 | 0x59 | 0x48 | 0x4E | 0x20 => 0.0,
        0x55 | 0x4A | 0x4D | 0x37 | 0x38 | 0x49 | 0x4B | 0xBC => 0.16,
        0x4F | 0x4C | 0xBE | 0x50 | 0xBA | 0xDE | 0x0D | 0x08 | 0xA1 | 0xA3 => 0.34,
        _ => (unit_a - 0.5) * 0.5,
    };

    // Spacebar = deep hollow thock; Enter/Backspace/Tab/Shift = wider medium clack; standard keys = deterministic pitch
    match vk_code {
        0x20 => (185.0, 1180.0, 0.025, pan),
        0x0D | 0x08 | 0x09 | 0xA0 | 0xA1 | 0x10 => (
            245.0 + unit_a * 65.0,
            1680.0 + unit_b * 520.0,
            0.020,
            pan,
        ),
        _ => (
            310.0 + unit_a * 175.0,
            2050.0 + unit_b * 1650.0,
            0.014 + unit_a * 0.005,
            pan,
        ),
    }
}

impl TypingSynth {
    pub fn new(sr: f32) -> Self {
        Self {
            voices: (0..8).map(|_| KeyVoice::new(sr)).collect(),
            sr,
            age_counter: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
    }

    pub fn trigger(&mut self, vk_code: u16, is_key_up: bool) {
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

        let (body_hz, crunch_hz, decay_secs, pan) = deterministic_key_profile(vk_code);
        let sr = self.sr.max(8000.0);
        let v = &mut self.voices[idx];
        v.active = true;
        v.age = self.age_counter;
        v.body_phase = 0.0;
        v.body_freq = if is_key_up { body_hz * 1.18 } else { body_hz };
        v.env = 1.0;
        v.crunch_env = 1.0;
        let d = if is_key_up { decay_secs * 0.62 } else { decay_secs };
        v.decay_coeff = (-1.0 / (d * sr)).exp();
        v.crunch_decay = (-1.0 / ((d * 0.45) * sr)).exp();
        v.gain = if is_key_up { 0.24 } else { 0.56 };
        v.pan = pan;
        v.noise_seed = (vk_code as u32).wrapping_mul(1664525).wrapping_add(1013904223) | 1;
        v.crunch_bpf.reset();
        v.crunch_bpf.configure(
            FilterKind::BandPass,
            sr,
            if is_key_up { crunch_hz * 1.15 } else { crunch_hz },
            1.45,
            0.0,
        );
    }

    pub fn next_sample(&mut self) -> (f32, f32) {
        let sr = self.sr.max(8000.0);
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            v.env *= v.decay_coeff;
            v.crunch_env *= v.crunch_decay;
            if v.env < 0.001 {
                v.active = false;
                continue;
            }

            // Deterministic xorshift noise for tactile keycap crunch
            v.noise_seed ^= v.noise_seed << 13;
            v.noise_seed ^= v.noise_seed >> 17;
            v.noise_seed ^= v.noise_seed << 5;
            let white = ((v.noise_seed & 0xFFFF) as f32 / 32768.0) - 1.0;

            v.body_phase = (v.body_phase + v.body_freq / sr) % 1.0;
            let body = (v.body_phase * TAU).sin() * v.env * 0.48;
            let crunch = v.crunch_bpf.process(white) * v.crunch_env * 0.92;
            let sig = soft_clip((body + crunch) * v.gain, 0.12);

            let l_gain = ((1.0 - v.pan) * 0.5).sqrt();
            let r_gain = ((1.0 + v.pan) * 0.5).sqrt();
            sum_l += sig * l_gain;
            sum_r += sig * r_gain;
        }

        (sum_l, sum_r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_synth_is_deterministic_and_unique_per_key() {
        let (f_space, _c_space, _, _) = deterministic_key_profile(0x20);
        let (f_a, c_a, _, pan_a) = deterministic_key_profile(0x41);
        let (f_p, c_p, _, pan_p) = deterministic_key_profile(0x50);
        assert!(f_space < f_a, "Spacebar should have deeper pitch than A");
        assert!((f_a - f_p).abs() > 1.0 || (c_a - c_p).abs() > 1.0);
        assert!(pan_a < 0.0 && pan_p > 0.0);

        let mut s1 = TypingSynth::new(48000.0);
        let mut s2 = TypingSynth::new(48000.0);
        s1.trigger(0x4B, false);
        s2.trigger(0x4B, false);
        for _ in 0..400 {
            let a = s1.next_sample();
            let b = s2.next_sample();
            assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
        }
    }
}
