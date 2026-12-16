use super::drum_sampler::decode_wav_mono_f32;
use super::dsp_primitives::{soft_clip, Biquad, FilterKind};
use super::theory::midi_to_freq;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeysTimbre {
    Rhodes,
    Wurlitzer,
    FeltPiano,
}

impl KeysTimbre {
    pub fn from_str(s: &str) -> Self {
        match s {
            "wurlitzer" => Self::Wurlitzer,
            "felt_piano" => Self::FeltPiano,
            _ => Self::Rhodes,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rhodes => "rhodes",
            Self::Wurlitzer => "wurlitzer",
            Self::FeltPiano => "felt_piano",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Rhodes => "Rhodes EP",
            Self::Wurlitzer => "Wurlitzer",
            Self::FeltPiano => "Felt Piano",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadTimbre {
    JazzGuitar,
    WarmTapePad,
    MutedFlute,
}

impl LeadTimbre {
    pub fn from_str(s: &str) -> Self {
        match s {
            "tape_pad" => Self::WarmTapePad,
            "flute" => Self::MutedFlute,
            _ => Self::JazzGuitar,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::JazzGuitar => "guitar",
            Self::WarmTapePad => "tape_pad",
            Self::MutedFlute => "flute",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::JazzGuitar => "Jazz Guitar",
            Self::WarmTapePad => "Warm Pad",
            Self::MutedFlute => "Muted Flute",
        }
    }
}

#[derive(Debug, Clone)]
struct EpVoice {
    active: bool,
    age: u64,
    phase: f32,
    phase_b: f32,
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
            phase_b: 0.17,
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

/// Multi-timbre keys instrument rotating between Rhodes EP, Wurlitzer Reed EP, and Felt Upright Piano.
pub struct RhodesBank {
    voices: Vec<EpVoice>,
    sr: f32,
    trem_phase: f32,
    vib_phase: f32,
    vibrato: f32,
    timbre: KeysTimbre,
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
            timbre: KeysTimbre::Rhodes,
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

    pub fn set_timbre(&mut self, timbre: KeysTimbre) {
        self.timbre = timbre;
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
        let cutoff = match self.timbre {
            KeysTimbre::Rhodes => 950.0 + vel * 2100.0,
            KeysTimbre::Wurlitzer => 1150.0 + vel * 2300.0,
            KeysTimbre::FeltPiano => 820.0 + vel * 1550.0,
        };

        let v = &mut self.voices[idx];
        v.active = true;
        v.age = self.age_counter;
        v.phase = 0.0;
        v.phase_b = 0.17;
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

        let vib_scale = if self.timbre == KeysTimbre::FeltPiano {
            0.35
        } else {
            1.0
        };
        let trem_depth = (0.03 + self.vibrato * 0.26) * vib_scale;
        let trem_l = (1.0 - trem_depth) + trem_depth * (self.trem_phase * TAU).sin();
        let trem_r = (1.0 - trem_depth) + trem_depth * ((self.trem_phase + 0.32) * TAU).sin();
        let pitch_mod = 1.0 + (self.vib_phase * TAU).sin() * (self.vibrato * 0.0042 * vib_scale);

        let att_coeff = match self.timbre {
            KeysTimbre::FeltPiano => 1.0 - (-1.0 / (0.015 * sr)).exp(),
            _ => 1.0 - (-1.0 / (0.008 * sr)).exp(),
        };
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
            let detune_mult = match self.timbre {
                KeysTimbre::Rhodes => 1.0022,
                KeysTimbre::Wurlitzer => 0.9982,
                KeysTimbre::FeltPiano => 1.0018,
            };
            v.phase = (v.phase + inc) % 1.0;
            v.phase_b = (v.phase_b + inc * detune_mult) % 1.0;
            v.tine_phase = (v.tine_phase + inc * 2.0) % 1.0;
            let p = v.phase * TAU;
            let pb = v.phase_b * TAU;

            let raw = match self.timbre {
                KeysTimbre::Rhodes => {
                    let fm_index = (0.48 + 0.34 * v.velocity) * v.tine_env;
                    let body_a = (p + fm_index * (v.tine_phase * TAU).sin()).sin();
                    let body_b = pb.sin();
                    let tri = 1.0 - 4.0 * (v.phase - 0.5).abs();
                    let tine_bell = ((p * 3.0).sin() * 0.14 + (p * 4.0).sin() * 0.06) * v.tine_env;
                    let bark = soft_clip(body_a * 0.62 + body_b * 0.24 + tri * 0.16 + tine_bell, 0.20);
                    bark * v.env
                }
                KeysTimbre::Wurlitzer => {
                    // Chewy reed harmonics with asymmetric preamp bite and dual reed width
                    let bark = (0.35 + 0.65 * v.tine_env) * v.velocity;
                    let fund = p.sin() * 0.58 + pb.sin() * 0.20;
                    let odd3 = (p * 3.0).sin() * 0.24 * bark;
                    let even2 = (p * 2.0).sin() * 0.14 * bark;
                    let reed_bite = (p * 5.0).sin() * 0.08 * v.tine_env;
                    (soft_clip(fund + even2 + odd3 + reed_bite + 0.04, 0.24) - 0.04) * v.env
                }
                KeysTimbre::FeltPiano => {
                    // Warm felt-damped dual unison strings + acoustic hammer thump
                    let h1 = p.sin() * 0.52 + pb.sin() * 0.24;
                    let h2 = (p * 2.0).sin() * 0.24;
                    let h3 = (p * 3.0).sin() * (0.11 + 0.08 * v.tine_env);
                    let h4 = (p * 4.0).sin() * 0.055 * v.tine_env;
                    let hammer = ((p * 0.5).sin() * 0.13 + (p * 1.5).sin() * 0.06) * v.tine_env;
                    (h1 + h2 + h3 + h4 + hammer) * v.env
                }
            };

            let filtered = soft_clip(v.lpf.process(raw), 0.14);
            let l_gain = ((1.0 - v.pan) * 0.5).sqrt();
            let r_gain = ((1.0 + v.pan) * 0.5).sqrt();
            sum_l += filtered * l_gain;
            sum_r += filtered * r_gain;
        }

        (sum_l * trem_l * 0.31, sum_r * trem_r * 0.31)
    }
}

/// Warm plucked upright / fingered electric lofi bass with clean harmonic body and zero harshness.
pub struct LofiBass {
    sr: f32,
    phase: f32,
    sub_phase: f32,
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
            sub_phase: 0.0,
            freq: 55.0,
            target_freq: 55.0,
            env: 0.0,
            pluck_env: 0.0,
            thump_env: 0.0,
            samples_left: 0,
            velocity: 0.0,
            lpf: Biquad::new(FilterKind::LowPass, sr, 240.0, 0.85, 0.0),
            hpf: Biquad::new(FilterKind::HighPass, sr, 28.0, 0.7, 0.0),
            filter_tick: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.lpf.configure(FilterKind::LowPass, sr, 240.0, 0.85, 0.0);
        self.hpf.configure(FilterKind::HighPass, sr, 28.0, 0.7, 0.0);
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
        let sub_hz = if self.freq > 78.0 { self.freq * 0.5 } else { self.freq };
        self.sub_phase = (self.sub_phase + sub_hz / sr) % 1.0;
        let p = self.phase * TAU;
        // Phase-locked clean sub-bass + asymmetric tape-warmed harmonics for small speakers
        let h1 = p.sin() * 0.64;
        let sub_osc = (self.sub_phase * TAU).sin() * 0.42;
        let h2 = (p * 2.0).sin() * (0.18 + 0.16 * self.pluck_env);
        let h3 = (p * 3.0).sin() * (0.11 * self.pluck_env);
        let finger_thump = (p * 1.5).sin() * self.thump_env * 0.10;
        let upper_warmth = soft_clip(h2 + h3 + 0.04, 0.22) - 0.04;
        let raw = (h1 + sub_osc + upper_warmth + finger_thump) * self.env;
        let clean = self.hpf.process(self.lpf.process(raw));
        let out = soft_clip(clean, 0.09) * 0.49;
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

#[derive(Debug, Clone)]
struct SynthLeadVoice {
    active: bool,
    age: u64,
    elapsed: u32,
    phase_a: f32,
    phase_b: f32,
    phase_c: f32,
    freq: f32,
    env: f32,
    samples_left: u32,
    pan: f32,
    lpf: Biquad,
}

impl SynthLeadVoice {
    fn new(sr: f32) -> Self {
        Self {
            active: false,
            age: 0,
            elapsed: 0,
            phase_a: 0.0,
            phase_b: 0.0,
            phase_c: 0.0,
            freq: 440.0,
            env: 0.0,
            samples_left: 0,
            pan: 0.0,
            lpf: Biquad::new(FilterKind::LowPass, sr, 1800.0, 0.75, 0.0),
        }
    }
}

/// Multi-timbre lead/pluck bank rotating between Jazz Guitar, Warm Tape Pad, and Muted Flute.
pub struct GuitarBank {
    strings: Vec<KsString>,
    synth_voices: Vec<SynthLeadVoice>,
    timbre: LeadTimbre,
    sr: f32,
    rng: ChaCha8Rng,
    age_counter: u64,
    lfo_phase: f32,
    breath_seed: u32,
    breath_lp: f32,
    verb_a_l: Vec<f32>,
    verb_a_r: Vec<f32>,
    verb_a_pos: usize,
    verb_b_l: Vec<f32>,
    verb_b_r: Vec<f32>,
    verb_b_pos: usize,
    verb_damp_l: f32,
    verb_damp_r: f32,
}

impl GuitarBank {
    pub fn new(sr: f32) -> Self {
        let strings = (0..6).map(|_| KsString::new(sr)).collect();
        let synth_voices = (0..6).map(|_| SynthLeadVoice::new(sr)).collect();
        let verb_a_len = ((sr * 0.067) as usize).max(400);
        let verb_b_len = ((sr * 0.113) as usize).max(600);
        Self {
            strings,
            synth_voices,
            timbre: LeadTimbre::JazzGuitar,
            sr,
            rng: ChaCha8Rng::seed_from_u64(0x9E37_79B9),
            age_counter: 0,
            lfo_phase: 0.0,
            breath_seed: 0x1357_2468,
            breath_lp: 0.0,
            verb_a_l: vec![0.0; verb_a_len],
            verb_a_r: vec![0.0; verb_a_len],
            verb_a_pos: 0,
            verb_b_l: vec![0.0; verb_b_len],
            verb_b_r: vec![0.0; verb_b_len],
            verb_b_pos: 0,
            verb_damp_l: 0.0,
            verb_damp_r: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        let max_len = ((sr / 50.0) as usize).max(2048);
        for s in &mut self.strings {
            s.buf.resize(max_len, 0.0);
            s.lpf.configure(FilterKind::LowPass, sr, 2400.0, 0.75, 0.0);
        }
        for v in &mut self.synth_voices {
            v.lpf.configure(FilterKind::LowPass, sr, 1800.0, 0.75, 0.0);
        }
        let verb_a_len = ((sr * 0.067) as usize).max(400);
        let verb_b_len = ((sr * 0.113) as usize).max(600);
        self.verb_a_l.resize(verb_a_len, 0.0);
        self.verb_a_r.resize(verb_a_len, 0.0);
        self.verb_b_l.resize(verb_b_len, 0.0);
        self.verb_b_r.resize(verb_b_len, 0.0);
        self.verb_a_pos = 0;
        self.verb_b_pos = 0;
    }

    pub fn set_timbre(&mut self, timbre: LeadTimbre) {
        self.timbre = timbre;
    }

    pub fn pluck(&mut self, midi: u8, velocity: f32, pan: f32) {
        let vel = velocity.clamp(0.1, 1.0);
        match self.timbre {
            LeadTimbre::JazzGuitar => self.trigger_ks(midi, vel, pan),
            LeadTimbre::WarmTapePad | LeadTimbre::MutedFlute => self.trigger_synth(midi, vel, pan),
        }
    }

    fn trigger_ks(&mut self, midi: u8, vel: f32, pan: f32) {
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

    fn trigger_synth(&mut self, midi: u8, vel: f32, pan: f32) {
        self.age_counter += 1;
        let idx = self
            .synth_voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or_else(|| {
                self.synth_voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.age)
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            });
        let v = &mut self.synth_voices[idx];
        v.active = true;
        v.age = self.age_counter;
        v.elapsed = 0;
        v.phase_a = 0.0;
        v.phase_b = 0.25;
        v.phase_c = 0.62;
        v.freq = midi_to_freq(midi).clamp(110.0, 1400.0);
        v.env = 0.0;
        let hold = if self.timbre == LeadTimbre::WarmTapePad { 1.45 } else { 0.62 };
        v.samples_left = (hold * self.sr) as u32;
        v.pan = pan.clamp(-0.65, 0.65);
        v.lpf.reset();
        let cutoff = if self.timbre == LeadTimbre::WarmTapePad {
            980.0 + vel * 820.0
        } else {
            1350.0 + vel * 950.0
        };
        v.lpf.configure(FilterKind::LowPass, self.sr, cutoff, 0.76, 0.0);
    }

    pub fn next_sample(&mut self) -> (f32, f32) {
        let sr = self.sr.max(8000.0);
        self.lfo_phase = (self.lfo_phase + 4.4 / sr) % 1.0;
        let vib = (self.lfo_phase * TAU).sin();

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

        let is_pad = self.timbre == LeadTimbre::WarmTapePad;
        let att_c = 1.0 - (-1.0 / (if is_pad { 0.24 } else { 0.055 } * sr)).exp();
        let rel_c = (-1.0 / (if is_pad { 0.65 } else { 0.28 } * sr)).exp();

        self.breath_seed ^= self.breath_seed << 13;
        self.breath_seed ^= self.breath_seed >> 17;
        self.breath_seed ^= self.breath_seed << 5;
        let breath_noise = ((self.breath_seed & 0xFFFF) as f32 / 32768.0) - 1.0;
        self.breath_lp = self.breath_lp * 0.72 + breath_noise * 0.28;

        for v in &mut self.synth_voices {
            if !v.active {
                continue;
            }
            v.elapsed = v.elapsed.saturating_add(1);
            if v.samples_left > 0 {
                v.samples_left -= 1;
                v.env += (0.54 - v.env) * att_c;
            } else {
                v.env *= rel_c;
                if v.env < 0.0004 {
                    v.active = false;
                    continue;
                }
            }

            let raw = if is_pad {
                // 3-oscillator detuned chorus pad (-6c, 0c, +6c) with warm shimmer
                let inc_b = (v.freq * (1.0 + vib * 0.0018)) / sr;
                let inc_a = inc_b * 0.9965;
                let inc_c = inc_b * 1.0035;
                v.phase_a = (v.phase_a + inc_a) % 1.0;
                v.phase_b = (v.phase_b + inc_b) % 1.0;
                v.phase_c = (v.phase_c + inc_c) % 1.0;
                let tri_a = 1.0 - 4.0 * (v.phase_a - 0.5).abs();
                let tri_b = 1.0 - 4.0 * (v.phase_b - 0.5).abs();
                let tri_c = 1.0 - 4.0 * (v.phase_c - 0.5).abs();
                let shimmer = (v.phase_b * 2.0 * TAU).sin() * 0.16 + (v.phase_a * 1.5 * TAU).sin() * 0.14;
                soft_clip(v.lpf.process((tri_a * 0.34 + tri_b * 0.36 + tri_c * 0.34 + shimmer) * v.env), 0.10) * 0.68
            } else {
                // Delayed vibrato onset + filtered breath air
                let vib_ramp = ((v.elapsed as f32 / sr) / 0.20).min(1.0);
                let inc = (v.freq * (1.0 + vib * 0.0052 * vib_ramp)) / sr;
                v.phase_a = (v.phase_a + inc) % 1.0;
                let p = v.phase_a * TAU;
                let flute_wave = p.sin() * 0.78 + (p * 2.0).sin() * 0.14 + self.breath_lp * 0.055;
                soft_clip(v.lpf.process(flute_wave * v.env), 0.08) * 0.74
            };

            let l_gain = ((1.0 - v.pan) * 0.5).sqrt();
            let r_gain = ((1.0 + v.pan) * 0.5).sqrt();
            dry_l += raw * l_gain;
            dry_r += raw * r_gain;
        }

        // Dual-tap damped stereo diffusion tail (67ms + 113ms cross-feedback)
        let alen = self.verb_a_l.len().max(1);
        let blen = self.verb_b_l.len().max(1);
        let tap_a_l = self.verb_a_l[self.verb_a_pos];
        let tap_a_r = self.verb_a_r[self.verb_a_pos];
        let tap_b_l = self.verb_b_l[self.verb_b_pos];
        let tap_b_r = self.verb_b_r[self.verb_b_pos];
        self.verb_damp_l = self.verb_damp_l * 0.58 + (tap_a_r * 0.52 + tap_b_r * 0.48) * 0.42;
        self.verb_damp_r = self.verb_damp_r * 0.58 + (tap_a_l * 0.52 + tap_b_l * 0.48) * 0.42;
        self.verb_a_l[self.verb_a_pos] = dry_l * 0.36 + self.verb_damp_l * 0.38;
        self.verb_a_r[self.verb_a_pos] = dry_r * 0.36 + self.verb_damp_r * 0.38;
        self.verb_b_l[self.verb_b_pos] = dry_l * 0.28 - self.verb_damp_l * 0.32;
        self.verb_b_r[self.verb_b_pos] = dry_r * 0.28 - self.verb_damp_r * 0.32;
        self.verb_a_pos = (self.verb_a_pos + 1) % alen;
        self.verb_b_pos = (self.verb_b_pos + 1) % blen;

        let wet_l = tap_a_l * 0.18 + tap_b_l * 0.16;
        let wet_r = tap_a_r * 0.18 + tap_b_r * 0.16;
        ((dry_l + wet_l) * 0.42, (dry_r + wet_r) * 0.42)
    }
}

struct TypingSampleBank {
    down: [Vec<f32>; 6],
    up: [Vec<f32>; 3],
    space_down: Vec<f32>,
    enter_down: Vec<f32>,
    backspace_down: Vec<f32>,
    mod_down: Vec<f32>,
    src_rate: f32,
}

impl TypingSampleBank {
    fn load() -> Self {
        let decode = |blob: &[u8]| decode_wav_mono_f32(blob).expect("Embedded MIT typing WAV must be valid");
        let (d0, sr) = decode(include_bytes!("../../assets/typing/key_down_1.wav"));
        let (d1, _) = decode(include_bytes!("../../assets/typing/key_down_2.wav"));
        let (d2, _) = decode(include_bytes!("../../assets/typing/key_down_3.wav"));
        let (d3, _) = decode(include_bytes!("../../assets/typing/key_down_4.wav"));
        let (d4, _) = decode(include_bytes!("../../assets/typing/key_down_5.wav"));
        let (d5, _) = decode(include_bytes!("../../assets/typing/key_down_6.wav"));
        let (u0, _) = decode(include_bytes!("../../assets/typing/key_up_1.wav"));
        let (u1, _) = decode(include_bytes!("../../assets/typing/key_up_2.wav"));
        let (u2, _) = decode(include_bytes!("../../assets/typing/key_up_3.wav"));
        let (sp, _) = decode(include_bytes!("../../assets/typing/space_down.wav"));
        let (en, _) = decode(include_bytes!("../../assets/typing/enter_down.wav"));
        let (bs, _) = decode(include_bytes!("../../assets/typing/backspace_down.wav"));
        let (md, _) = decode(include_bytes!("../../assets/typing/mod_down.wav"));
        Self {
            down: [d0, d1, d2, d3, d4, d5],
            up: [u0, u1, u2],
            space_down: sp,
            enter_down: en,
            backspace_down: bs,
            mod_down: md,
            src_rate: sr,
        }
    }
}

#[derive(Debug, Clone)]
enum KeySlot {
    Down(usize),
    Up(usize),
    Space,
    Enter,
    Backspace,
    Modifier,
}

#[derive(Debug, Clone)]
struct KeyVoice {
    active: bool,
    age: u64,
    slot: KeySlot,
    pos: f32,
    rate_step: f32,
    gain: f32,
    pan: f32,
    tone_lpf: Biquad,
}

impl KeyVoice {
    fn new(sr: f32) -> Self {
        Self {
            active: false,
            age: 0,
            slot: KeySlot::Down(0),
            pos: 0.0,
            rate_step: 1.0,
            gain: 0.0,
            pan: 0.0,
            tone_lpf: Biquad::new(FilterKind::LowPass, sr, 3600.0, 0.70, 0.0),
        }
    }
}

/// Deterministic real mechanical keyboard sound sampler (unique sound per key, never random).
pub struct TypingSynth {
    bank: TypingSampleBank,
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

    // Returns (pitch_scale, lpf_cutoff_hz, gain_mult, stereo_pan)
    match vk_code {
        0x20 => (0.94, 2900.0, 0.72, pan),
        0x0D | 0x08 => (0.97 + unit_a * 0.04, 3300.0 + unit_b * 350.0, 0.68, pan),
        0x09 | 0x10 | 0x11 | 0x12 | 0x14 | 0xA0..=0xA5 => (0.96 + unit_a * 0.06, 3200.0, 0.62, pan),
        _ => (
            0.94 + unit_a * 0.12,
            3100.0 + unit_b * 1350.0,
            0.64,
            pan,
        ),
    }
}

impl TypingSynth {
    pub fn new(sr: f32) -> Self {
        Self {
            bank: TypingSampleBank::load(),
            voices: (0..10).map(|_| KeyVoice::new(sr)).collect(),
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

        let (pitch_scale, lpf_hz, gain_mult, pan) = deterministic_key_profile(vk_code);
        let h = (vk_code as u32).wrapping_mul(2654435761);
        let slot = if is_key_up {
            match vk_code {
                0x20 => KeySlot::Up(1),
                0x0D => KeySlot::Up(2),
                _ => KeySlot::Up(((h >> 4) as usize) % 3),
            }
        } else {
            match vk_code {
                0x20 => KeySlot::Space,
                0x0D => KeySlot::Enter,
                0x08 => KeySlot::Backspace,
                0x09 | 0x10 | 0x11 | 0x12 | 0x14 | 0xA0..=0xA5 => KeySlot::Modifier,
                _ => KeySlot::Down(((h >> 12) as usize) % 6),
            }
        };

        let sr = self.sr.max(8000.0);
        let rate_step = (self.bank.src_rate / sr) * pitch_scale * if is_key_up { 1.05 } else { 1.0 };
        let v = &mut self.voices[idx];
        v.active = true;
        v.age = self.age_counter;
        v.slot = slot;
        v.pos = 0.0;
        v.rate_step = rate_step;
        v.gain = if is_key_up { gain_mult * 0.36 } else { gain_mult };
        v.pan = pan;
        v.tone_lpf.reset();
        v.tone_lpf.configure(FilterKind::LowPass, sr, lpf_hz, 0.70, 0.0);
    }

    pub fn next_sample(&mut self) -> (f32, f32) {
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let buf: &[f32] = match v.slot {
                KeySlot::Down(i) => &self.bank.down[i],
                KeySlot::Up(i) => &self.bank.up[i],
                KeySlot::Space => &self.bank.space_down,
                KeySlot::Enter => &self.bank.enter_down,
                KeySlot::Backspace => &self.bank.backspace_down,
                KeySlot::Modifier => &self.bank.mod_down,
            };
            let i0 = v.pos as usize;
            if i0 + 1 >= buf.len() {
                v.active = false;
                continue;
            }
            let frac = v.pos - i0 as f32;
            let raw = buf[i0] * (1.0 - frac) + buf[i0 + 1] * frac;
            v.pos += v.rate_step;

            let sig = soft_clip(v.tone_lpf.process(raw) * v.gain, 0.10);
            let l_gain = ((1.0 - v.pan) * 0.5).sqrt();
            let r_gain = ((1.0 + v.pan) * 0.5).sqrt();
            sum_l += sig * l_gain;
            sum_r += sig * r_gain;
        }

        (sum_l * 1.35, sum_r * 1.35)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_synth_is_deterministic_and_unique_per_key() {
        let (p_space, lpf_space, _, _) = deterministic_key_profile(0x20);
        let (p_a, lpf_a, _, pan_a) = deterministic_key_profile(0x41);
        let (p_p, lpf_p, _, pan_p) = deterministic_key_profile(0x50);
        assert!(p_space <= p_a && lpf_space < lpf_a, "Spacebar should sound deeper than A");
        assert!((p_a - p_p).abs() > 0.005 || (lpf_a - lpf_p).abs() > 5.0);
        assert!(pan_a < 0.0 && pan_p > 0.0);

        let mut s1 = TypingSynth::new(48000.0);
        let mut s2 = TypingSynth::new(48000.0);
        s1.trigger(0x4B, false);
        s2.trigger(0x4B, false);
        let mut peak = 0.0_f32;
        for _ in 0..800 {
            let a = s1.next_sample();
            let b = s2.next_sample();
            assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
            peak = peak.max(a.0.abs().max(a.1.abs()));
        }
        assert!(peak > 0.05, "Sampled key trigger produced unexpected silence: {peak}");
    }

    #[test]
    fn bass_keys_and_synths_render_audible_bounded_audio() {
        let mut bass = LofiBass::new(48000.0);
        bass.trigger(45, 0.9, 0.5);
        let mut bass_peak = 0.0_f32;
        for _ in 0..4000 {
            let (l, r) = bass.next_sample();
            assert!(l.is_finite() && r.is_finite());
            bass_peak = bass_peak.max(l.abs().max(r.abs()));
        }
        assert!(bass_peak > 0.10 && bass_peak < 1.2, "Bass peak out of range: {bass_peak}");

        let mut keys = RhodesBank::new(48000.0);
        for timbre in [KeysTimbre::Rhodes, KeysTimbre::Wurlitzer, KeysTimbre::FeltPiano] {
            keys.set_timbre(timbre);
            keys.trigger(60, 0.85, 0.4, 0.0);
            let mut k_peak = 0.0_f32;
            for _ in 0..4000 {
                let (l, r) = keys.next_sample();
                assert!(l.is_finite() && r.is_finite());
                k_peak = k_peak.max(l.abs().max(r.abs()));
            }
            assert!(k_peak > 0.08 && k_peak < 1.2, "Keys {timbre:?} peak out of range: {k_peak}");
        }

        let mut lead = GuitarBank::new(48000.0);
        for timbre in [LeadTimbre::JazzGuitar, LeadTimbre::WarmTapePad, LeadTimbre::MutedFlute] {
            lead.set_timbre(timbre);
            lead.pluck(67, 0.8, 0.1);
            let mut l_peak = 0.0_f32;
            for _ in 0..6000 {
                let (l, r) = lead.next_sample();
                assert!(l.is_finite() && r.is_finite());
                l_peak = l_peak.max(l.abs().max(r.abs()));
            }
            assert!(l_peak > 0.03 && l_peak < 1.2, "Lead {timbre:?} peak out of range: {l_peak}");
        }
    }
}
