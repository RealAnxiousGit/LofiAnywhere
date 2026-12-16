use super::dsp_primitives::{soft_clip, Biquad, FilterKind};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumKitStyle {
    Acoustic = 0,
    Brushed = 1,
    BoomBap = 2,
}

impl DrumKitStyle {
    pub fn from_str(s: &str) -> Self {
        match s {
            "brushed" => Self::Brushed,
            "boombap" => Self::BoomBap,
            _ => Self::Acoustic,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Acoustic => "acoustic",
            Self::Brushed => "brushed",
            Self::BoomBap => "boombap",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Acoustic => "Acoustic Kit",
            Self::Brushed => "Brushed Jazz Kit",
            Self::BoomBap => "Boom-Bap Kit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumId {
    KickHard = 0,
    KickSoft = 1,
    SnareSnap = 2,
    SnareDusty = 3,
    Rimshot = 4,
    HatClosed1 = 5,
    HatClosed2 = 6,
    HatOpen = 7,
    HatPedal = 8,
    Ride = 9,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PercId {
    Shaker1 = 0,
    Shaker2 = 1,
    Tambourine = 2,
    TomLow = 3,
    TomMid = 4,
    BongoHi = 5,
    BongoLo = 6,
    Snap = 7,
}

#[derive(Debug, Clone)]
pub(crate) struct SampleBank {
    pub(crate) samples: Vec<Vec<f32>>,
    pub(crate) src_rate: f32,
}

pub(crate) fn decode_wav_mono_f32(bytes: &[u8]) -> Result<(Vec<f32>, f32), &'static str> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid WAV header");
    }
    let mut pos = 12usize;
    let mut sample_rate = 44100.0_f32;
    let mut channels = 1u16;
    let mut bits_per_sample = 16u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
        pos += 8;
        let end = (pos + size).min(bytes.len());
        if id == b"fmt " && end - pos >= 16 {
            channels = u16::from_le_bytes([bytes[pos + 2], bytes[pos + 3]]);
            sample_rate = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as f32;
            bits_per_sample = u16::from_le_bytes([bytes[pos + 14], bytes[pos + 15]]);
        } else if id == b"data" {
            data_slice = Some(&bytes[pos..end]);
            break;
        }
        pos = end + (size & 1);
    }

    let raw = data_slice.ok_or("Missing WAV data chunk")?;
    if bits_per_sample != 16 || channels == 0 {
        return Err("Unsupported WAV PCM format");
    }
    let frame_bytes = (channels as usize) * 2;
    let mut out = Vec::with_capacity(raw.len() / frame_bytes);
    for frame in raw.chunks_exact(frame_bytes) {
        let mut sum = 0.0_f32;
        for c in 0..channels as usize {
            let s = i16::from_le_bytes([frame[c * 2], frame[c * 2 + 1]]) as f32 / 32768.0;
            sum += s;
        }
        out.push(sum / channels as f32);
    }
    Ok((out, sample_rate))
}

fn load_blobs(blobs: &[&[u8]]) -> SampleBank {
    let mut samples = Vec::with_capacity(blobs.len());
    let mut src_rate = 44100.0;
    for blob in blobs {
        let (pcm, sr) = decode_wav_mono_f32(blob).expect("Embedded CC0 WAV must be valid");
        src_rate = sr;
        samples.push(pcm);
    }
    SampleBank { samples, src_rate }
}

struct MultiKitBanks {
    acoustic: SampleBank,
    brushed: SampleBank,
    boombap: SampleBank,
    perc: SampleBank,
}

impl MultiKitBanks {
    fn load() -> Self {
        let acoustic = load_blobs(&[
            include_bytes!("../../assets/drums/acoustic/kick_hard.wav"),
            include_bytes!("../../assets/drums/acoustic/kick_soft.wav"),
            include_bytes!("../../assets/drums/acoustic/snare_snap.wav"),
            include_bytes!("../../assets/drums/acoustic/snare_dusty.wav"),
            include_bytes!("../../assets/drums/acoustic/rimshot.wav"),
            include_bytes!("../../assets/drums/acoustic/hat_closed_1.wav"),
            include_bytes!("../../assets/drums/acoustic/hat_closed_2.wav"),
            include_bytes!("../../assets/drums/acoustic/hat_open.wav"),
            include_bytes!("../../assets/drums/acoustic/hat_pedal.wav"),
            include_bytes!("../../assets/drums/acoustic/ride.wav"),
        ]);

        let brushed = load_blobs(&[
            include_bytes!("../../assets/drums/brushed/kick.wav"),
            include_bytes!("../../assets/drums/brushed/kick.wav"),
            include_bytes!("../../assets/drums/brushed/snare_brush_tap.wav"),
            include_bytes!("../../assets/drums/brushed/snare_brush_swish.wav"),
            include_bytes!("../../assets/drums/brushed/snare_brush_tap.wav"),
            include_bytes!("../../assets/drums/brushed/hat_closed.wav"),
            include_bytes!("../../assets/drums/brushed/hat_closed.wav"),
            include_bytes!("../../assets/drums/brushed/hat_open.wav"),
            include_bytes!("../../assets/drums/brushed/hat_closed.wav"),
            include_bytes!("../../assets/drums/brushed/ride.wav"),
        ]);

        let boombap = load_blobs(&[
            include_bytes!("../../assets/drums/boombap/kick_fat.wav"),
            include_bytes!("../../assets/drums/boombap/kick_punch.wav"),
            include_bytes!("../../assets/drums/boombap/snare_crack.wav"),
            include_bytes!("../../assets/drums/boombap/snare_clap.wav"),
            include_bytes!("../../assets/drums/acoustic/rimshot.wav"),
            include_bytes!("../../assets/drums/boombap/hat_tight_1.wav"),
            include_bytes!("../../assets/drums/boombap/hat_tight_2.wav"),
            include_bytes!("../../assets/drums/boombap/hat_open.wav"),
            include_bytes!("../../assets/drums/boombap/hat_tight_2.wav"),
            include_bytes!("../../assets/drums/acoustic/ride.wav"),
        ]);

        let perc = load_blobs(&[
            include_bytes!("../../assets/drums/perc/shaker_1.wav"),
            include_bytes!("../../assets/drums/perc/shaker_2.wav"),
            include_bytes!("../../assets/drums/perc/tambourine.wav"),
            include_bytes!("../../assets/drums/perc/tom_low.wav"),
            include_bytes!("../../assets/drums/perc/tom_mid.wav"),
            include_bytes!("../../assets/drums/perc/bongo_hi.wav"),
            include_bytes!("../../assets/drums/perc/bongo_lo.wav"),
            include_bytes!("../../assets/drums/perc/snap.wav"),
        ]);

        Self {
            acoustic,
            brushed,
            boombap,
            perc,
        }
    }

    fn kit_bank(&self, kit: DrumKitStyle) -> &SampleBank {
        match kit {
            DrumKitStyle::Acoustic => &self.acoustic,
            DrumKitStyle::Brushed => &self.brushed,
            DrumKitStyle::BoomBap => &self.boombap,
        }
    }
}

#[derive(Debug, Clone)]
struct DrumVoice {
    active: bool,
    age: u64,
    is_perc: bool,
    kit: DrumKitStyle,
    sample_idx: usize,
    pos: f32,
    rate_step: f32,
    gain: f32,
    pan: f32,
    choke_gain: f32,
    choking: bool,
    is_open_hat: bool,
    is_kick: bool,
    transient_env: f32,
    kick_sub_phase: f32,
    kick_sub_env: f32,
    kick_pitch_env: f32,
    tone_lpf: Biquad,
    transient_bpf: Biquad,
}

impl DrumVoice {
    fn new(sr: f32) -> Self {
        Self {
            active: false,
            age: 0,
            is_perc: false,
            kit: DrumKitStyle::Acoustic,
            sample_idx: 0,
            pos: 0.0,
            rate_step: 1.0,
            gain: 1.0,
            pan: 0.0,
            choke_gain: 1.0,
            choking: false,
            is_open_hat: false,
            is_kick: false,
            transient_env: 0.0,
            kick_sub_phase: 0.0,
            kick_sub_env: 0.0,
            kick_pitch_env: 0.0,
            tone_lpf: Biquad::new(FilterKind::LowPass, sr, 9000.0, 0.7, 0.0),
            transient_bpf: Biquad::new(FilterKind::BandPass, sr, 1950.0, 1.15, 0.0),
        }
    }
}

/// Polyphonic acoustic, brushed, and boom-bap lofi drum sampler with kick transient attack shaping.
pub struct AcousticDrumKit {
    banks: MultiKitBanks,
    active_kit: DrumKitStyle,
    voices: Vec<DrumVoice>,
    sr: f32,
    rng: ChaCha8Rng,
    age_counter: u64,
    kick_sc_env: f32,
    bus_lpf_l: Biquad,
    bus_lpf_r: Biquad,
}

impl AcousticDrumKit {
    pub fn new(sr: f32) -> Self {
        let voices = (0..16).map(|_| DrumVoice::new(sr)).collect();
        Self {
            banks: MultiKitBanks::load(),
            active_kit: DrumKitStyle::Acoustic,
            voices,
            sr,
            rng: ChaCha8Rng::seed_from_u64(0xACE1_D407),
            age_counter: 0,
            kick_sc_env: 0.0,
            bus_lpf_l: Biquad::new(FilterKind::LowPass, sr, 9800.0, 0.70, 0.0),
            bus_lpf_r: Biquad::new(FilterKind::LowPass, sr, 9800.0, 0.70, 0.0),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.bus_lpf_l.configure(FilterKind::LowPass, sr, 9800.0, 0.70, 0.0);
        self.bus_lpf_r.configure(FilterKind::LowPass, sr, 9800.0, 0.70, 0.0);
    }

    pub fn set_kit(&mut self, kit: DrumKitStyle) {
        self.active_kit = kit;
    }

    pub fn trigger_kick(&mut self, velocity: f32) {
        let vel = velocity.clamp(0.1, 1.0);
        let id = if vel >= 0.70 { DrumId::KickHard } else { DrumId::KickSoft };
        self.kick_sc_env = self.kick_sc_env.max(vel);
        let pitch_var = self.rng.gen_range(0.985..1.015);
        self.spawn_voice(
            false,
            id as usize,
            vel * 1.22,
            0.0,
            pitch_var,
            6800.0 + vel * 2400.0,
            false,
            true,
        );
    }

    pub fn trigger_snare(&mut self, velocity: f32, is_rim: bool) {
        let vel = velocity.clamp(0.1, 1.0);
        let id = if is_rim {
            DrumId::Rimshot
        } else if vel >= 0.72 {
            DrumId::SnareSnap
        } else {
            DrumId::SnareDusty
        };
        let pitch_var = self.rng.gen_range(0.98..1.02);
        let cutoff = if is_rim { 7800.0 } else { 7400.0 + vel * 2600.0 };
        self.spawn_voice(false, id as usize, vel * 0.94, 0.06, pitch_var, cutoff, false, false);
    }

    pub fn trigger_hat(&mut self, velocity: f32, open: bool, bright_shift: f32) {
        let vel = velocity.clamp(0.08, 1.0);
        if !open {
            // Closed or pedal hat chokes ringing open hi-hats cleanly over ~15ms.
            for v in &mut self.voices {
                if v.active && v.is_open_hat {
                    v.choking = true;
                }
            }
        }
        let id = if open {
            DrumId::HatOpen
        } else if vel < 0.30 && self.rng.gen_bool(0.35) {
            DrumId::HatPedal
        } else if self.rng.gen_bool(0.5) {
            DrumId::HatClosed1
        } else {
            DrumId::HatClosed2
        };
        let pitch_var = self.rng.gen_range(0.97..1.03);
        let cutoff = (7800.0 + bright_shift * 1400.0 + vel * 1200.0).clamp(5800.0, 11000.0);
        self.spawn_voice(false, id as usize, vel * 0.66, -0.14, pitch_var, cutoff, open, false);
    }

    pub fn trigger_ride(&mut self, velocity: f32) {
        let vel = velocity.clamp(0.1, 1.0);
        let pitch_var = self.rng.gen_range(0.985..1.015);
        self.spawn_voice(false, DrumId::Ride as usize, vel * 0.56, 0.18, pitch_var, 8800.0, false, false);
    }

    pub fn trigger_perc(&mut self, id: PercId, velocity: f32, pan: f32) {
        let vel = velocity.clamp(0.08, 1.0);
        let pitch_var = self.rng.gen_range(0.97..1.03);
        let cutoff = match id {
            PercId::TomLow | PercId::BongoLo => 3800.0,
            PercId::TomMid | PercId::BongoHi => 5400.0,
            _ => 8600.0,
        };
        self.spawn_voice(true, id as usize, vel * 0.64, pan, pitch_var, cutoff, false, false);
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_voice(
        &mut self,
        is_perc: bool,
        sample_idx: usize,
        gain: f32,
        pan: f32,
        pitch_scale: f32,
        lpf_hz: f32,
        is_open_hat: bool,
        is_kick: bool,
    ) {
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

        let src_rate = if is_perc {
            self.banks.perc.src_rate
        } else {
            self.banks.kit_bank(self.active_kit).src_rate
        };
        let step = (src_rate / self.sr.max(8000.0)) * pitch_scale;
        let v = &mut self.voices[idx];
        v.active = true;
        v.age = self.age_counter;
        v.is_perc = is_perc;
        v.kit = self.active_kit;
        v.sample_idx = sample_idx;
        v.pos = 0.0;
        v.rate_step = step;
        v.gain = gain;
        v.pan = pan.clamp(-0.6, 0.6);
        v.choke_gain = 1.0;
        v.choking = false;
        v.is_open_hat = is_open_hat;
        v.is_kick = is_kick;
        v.transient_env = if is_kick { 1.0 } else { 0.0 };
        v.kick_sub_phase = 0.0;
        v.kick_sub_env = if is_kick { 1.0 } else { 0.0 };
        v.kick_pitch_env = if is_kick { 1.0 } else { 0.0 };
        v.tone_lpf.reset();
        v.tone_lpf.configure(FilterKind::LowPass, self.sr, lpf_hz, 0.72, 0.0);
        if is_kick {
            v.transient_bpf.reset();
            v.transient_bpf.configure(FilterKind::BandPass, self.sr, 1950.0, 1.15, 0.0);
        }
    }

    /// Returns `(left, right, kick_sidechain_env)`.
    pub fn next_sample(&mut self) -> (f32, f32, f32) {
        let sr = self.sr.max(8000.0);
        let sc = self.kick_sc_env;
        self.kick_sc_env *= (-1.0 / (0.12 * sr)).exp();

        let choke_decay = (-1.0 / (0.015 * sr)).exp();
        let transient_decay = (-1.0 / (0.013 * sr)).exp();
        let kick_pitch_decay = (-1.0 / (0.055 * sr)).exp();
        let kick_sub_decay = (-1.0 / (0.095 * sr)).exp();
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let bank = if v.is_perc {
                &self.banks.perc
            } else {
                self.banks.kit_bank(v.kit)
            };
            let buf = &bank.samples[v.sample_idx];
            let i0 = v.pos as usize;
            if i0 + 1 >= buf.len() {
                v.active = false;
                continue;
            }
            let frac = v.pos - i0 as f32;
            let raw = buf[i0] * (1.0 - frac) + buf[i0 + 1] * frac;
            v.pos += v.rate_step;

            if v.choking {
                v.choke_gain *= choke_decay;
                if v.choke_gain < 0.002 {
                    v.active = false;
                    continue;
                }
            }

            let mut shaped = v.tone_lpf.process(raw);
            if v.is_kick {
                // Warm pitched sub chest thump (118Hz -> 52Hz) plus beater knock transient
                let sub_hz = 52.0 + 66.0 * v.kick_pitch_env;
                v.kick_sub_phase = (v.kick_sub_phase + sub_hz / sr) % 1.0;
                let kit_sub_gain = match v.kit {
                    DrumKitStyle::BoomBap => 0.26,
                    DrumKitStyle::Acoustic => 0.20,
                    DrumKitStyle::Brushed => 0.13,
                };
                let sub_body = (v.kick_sub_phase * TAU).sin() * v.kick_sub_env * kit_sub_gain;
                v.kick_pitch_env *= kick_pitch_decay;
                v.kick_sub_env *= kick_sub_decay;

                let click = v.transient_bpf.process(raw) * 1.65 * v.transient_env;
                let punch_mult = 1.0 + v.transient_env * 0.72;
                shaped = soft_clip(shaped * punch_mult + click + sub_body, 0.12);
                v.transient_env *= transient_decay;
            }
            shaped *= v.gain * v.choke_gain;

            let l_gain = ((1.0 - v.pan) * 0.5).sqrt();
            let r_gain = ((1.0 + v.pan) * 0.5).sqrt();
            sum_l += shaped * l_gain;
            sum_r += shaped * r_gain;
        }

        (
            self.bus_lpf_l.process(sum_l) * 1.18,
            self.bus_lpf_r.process(sum_r) * 1.18,
            sc,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_kits_and_percussion_decode_and_render_cleanly() {
        let mut kit = AcousticDrumKit::new(48000.0);
        for bank in [&kit.banks.acoustic, &kit.banks.brushed, &kit.banks.boombap, &kit.banks.perc] {
            for (i, s) in bank.samples.iter().enumerate() {
                assert!(s.len() > 2000, "Drum/perc sample {i} unexpectedly short: {}", s.len());
                let peak = s.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
                assert!(peak > 0.05 && peak <= 1.0, "Sample {i} invalid peak: {peak}");
            }
        }

        for style in [DrumKitStyle::Acoustic, DrumKitStyle::Brushed, DrumKitStyle::BoomBap] {
            kit.set_kit(style);
            kit.trigger_kick(0.92);
            kit.trigger_snare(0.85, false);
            kit.trigger_hat(0.7, false, 0.0);
            kit.trigger_ride(0.6);
            kit.trigger_perc(PercId::Shaker1, 0.6, 0.25);

            let mut max_out = 0.0_f32;
            let mut max_sc = 0.0_f32;
            for _ in 0..8000 {
                let (l, r, sc) = kit.next_sample();
                assert!(l.is_finite() && r.is_finite() && sc.is_finite());
                max_out = max_out.max(l.abs().max(r.abs()));
                max_sc = max_sc.max(sc);
            }
            assert!(max_out > 0.05 && max_out < 2.2);
            assert!(max_sc > 0.8);
        }
    }
}
