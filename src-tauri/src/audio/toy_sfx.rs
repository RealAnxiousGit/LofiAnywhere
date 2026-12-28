use super::drum_sampler::decode_wav_mono_f32;
use super::dsp_primitives::{Biquad, FilterKind};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const EXPLODE_1_WAV: &[u8] = include_bytes!("../../assets/sfx/explode_1.wav");
const EXPLODE_2_WAV: &[u8] = include_bytes!("../../assets/sfx/explode_2.wav");
const STRIKE_1_WAV: &[u8] = include_bytes!("../../assets/sfx/strike_1.wav");
const STRIKE_2_WAV: &[u8] = include_bytes!("../../assets/sfx/strike_2.wav");

#[derive(Clone, Copy)]
struct DecodedClipRef {
    is_strike: bool,
    variant: usize,
}

#[derive(Clone, Copy, Default)]
struct SampleVoice {
    active: bool,
    clip: Option<DecodedClipRef>,
    pos: f64,
    step: f64,
    gain_l: f32,
    gain_r: f32,
    age: u64,
}

struct DecodedClip {
    samples: Vec<f32>,
    src_rate: f32,
}

/// Lock-free state bridge updated by the Vibe frame poller and read on the audio thread.
#[derive(Default)]
pub struct ToySfxControl {
    pub pull_held: AtomicBool,
    pub push_held: AtomicBool,
    pub magnetize_held: AtomicBool,
    pub explode_seq: AtomicU32,
    pub strike_seq: AtomicU32,
}

/// Real Public Domain Explosion & Lightning SFX player plus pure procedural synths
/// for continuous Pull, Push, and Magnetize effects. Zero allocations in audio callback.
pub struct ToySfxSynth {
    sr: f32,
    rng: u64,
    // Pink noise approximation state (Paul Kellet 3-pole)
    pn0: f32,
    pn1: f32,
    pn2: f32,

    // Held envelopes
    pull_env: f32,
    push_env: f32,
    mag_env: f32,

    // Continuous oscillator phases
    pull_p1: f32,
    pull_p2: f32,
    push_sub_p: f32,
    mag_p1: f32,
    mag_p2: f32,
    mag_p3: f32,
    mag_lfo_p: f32,

    // Filters
    pull_noise_lp: Biquad,
    push_noise_bp: Biquad,

    // Embedded Public Domain one-shot sample banks
    explode_clips: [DecodedClip; 2],
    strike_clips: [DecodedClip; 2],
    voices: [SampleVoice; 4],
    voice_clock: u64,
    next_explode_variant: usize,
    next_strike_variant: usize,

    last_explode_seq: u32,
    last_strike_seq: u32,
}

impl ToySfxSynth {
    pub fn new(sr: f32) -> Self {
        let sr = sr.max(8000.0);
        let load = |bytes: &[u8]| -> DecodedClip {
            let (samples, src_rate) = decode_wav_mono_f32(bytes).unwrap_or_else(|_| (Vec::new(), 44100.0));
            DecodedClip { samples, src_rate }
        };
        Self {
            sr,
            rng: 0xD1B5_4A32_D192_ED03,
            pn0: 0.0,
            pn1: 0.0,
            pn2: 0.0,
            pull_env: 0.0,
            push_env: 0.0,
            mag_env: 0.0,
            pull_p1: 0.0,
            pull_p2: 0.0,
            push_sub_p: 0.0,
            mag_p1: 0.0,
            mag_p2: 0.0,
            mag_p3: 0.0,
            mag_lfo_p: 0.0,
            pull_noise_lp: Biquad::new(FilterKind::LowPass, sr, 280.0, 1.4, 0.0),
            push_noise_bp: Biquad::new(FilterKind::BandPass, sr, 540.0, 0.9, 0.0),
            explode_clips: [load(EXPLODE_1_WAV), load(EXPLODE_2_WAV)],
            strike_clips: [load(STRIKE_1_WAV), load(STRIKE_2_WAV)],
            voices: [SampleVoice::default(); 4],
            voice_clock: 0,
            next_explode_variant: 0,
            next_strike_variant: 0,
            last_explode_seq: 0,
            last_strike_seq: 0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        let sr = sr.max(8000.0);
        if (self.sr - sr).abs() < 1.0 {
            return;
        }
        self.sr = sr;
        self.pull_noise_lp.configure(FilterKind::LowPass, sr, 280.0, 1.4, 0.0);
        self.push_noise_bp.configure(FilterKind::BandPass, sr, 540.0, 0.9, 0.0);
    }

    #[inline]
    fn next_rand_unit(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x & 0xFFFF_FFFF) as f32 / u32::MAX as f32
    }

    #[inline]
    fn next_white(&mut self) -> f32 {
        self.next_rand_unit() * 2.0 - 1.0
    }

    #[inline]
    fn next_pink(&mut self) -> f32 {
        let w = self.next_white();
        self.pn0 = 0.99765 * self.pn0 + w * 0.0990460;
        self.pn1 = 0.96300 * self.pn1 + w * 0.2965164;
        self.pn2 = 0.57000 * self.pn2 + w * 1.0526913;
        (self.pn0 + self.pn1 + self.pn2 + w * 0.1848) * 0.22
    }

    #[inline]
    fn tri(phase: f32) -> f32 {
        let t = phase / TAU;
        4.0 * (t - (t + 0.5).floor()).abs() - 1.0
    }

    fn trigger_clip(&mut self, is_strike: bool) {
        let variant = if is_strike {
            let v = self.next_strike_variant % 2;
            self.next_strike_variant = self.next_strike_variant.wrapping_add(1);
            v
        } else {
            let v = self.next_explode_variant % 2;
            self.next_explode_variant = self.next_explode_variant.wrapping_add(1);
            v
        };
        let src_rate = {
            let clip_ref = if is_strike {
                &self.strike_clips[variant]
            } else {
                &self.explode_clips[variant]
            };
            if clip_ref.samples.is_empty() {
                return;
            }
            clip_ref.src_rate
        };
        // Subtle pitch variation (0.95..1.05x) and gentle stereo spread (+-0.12)
        let pitch = 0.95 + self.next_rand_unit() * 0.10;
        let pan = (self.next_rand_unit() * 2.0 - 1.0) * 0.12;
        let step = (src_rate as f64 / self.sr as f64) * pitch as f64;
        let gain = if is_strike { 0.92 } else { 0.95 };
        let gain_l = gain * (1.0 - pan * 0.5);
        let gain_r = gain * (1.0 + pan * 0.5);

        // Pick first idle voice, or steal the oldest voice cleanly.
        let mut slot = 0usize;
        let mut oldest_age = u64::MAX;
        for (i, v) in self.voices.iter().enumerate() {
            if !v.active {
                slot = i;
                break;
            }
            if v.age < oldest_age {
                oldest_age = v.age;
                slot = i;
            }
        }
        self.voice_clock = self.voice_clock.wrapping_add(1);
        self.voices[slot] = SampleVoice {
            active: true,
            clip: Some(DecodedClipRef { is_strike, variant }),
            pos: 0.0,
            step,
            gain_l,
            gain_r,
            age: self.voice_clock,
        };
    }

    #[inline]
    pub fn sync_control(&mut self, ctrl: &ToySfxControl) -> (bool, bool, bool) {
        let e_seq = ctrl.explode_seq.load(Ordering::Acquire);
        if e_seq != self.last_explode_seq {
            self.last_explode_seq = e_seq;
            self.trigger_clip(false);
        }
        let s_seq = ctrl.strike_seq.load(Ordering::Acquire);
        if s_seq != self.last_strike_seq {
            self.last_strike_seq = s_seq;
            self.trigger_clip(true);
        }
        (
            ctrl.pull_held.load(Ordering::Acquire),
            ctrl.push_held.load(Ordering::Acquire),
            ctrl.magnetize_held.load(Ordering::Acquire),
        )
    }

    #[inline]
    pub fn next_sample(&mut self, pull_held: bool, push_held: bool, mag_held: bool) -> (f32, f32) {
        let dt = 1.0 / self.sr;

        let pull_c = if pull_held {
            1.0 - (-dt / 0.080).exp()
        } else {
            1.0 - (-dt / 0.160).exp()
        };
        self.pull_env += ((if pull_held { 1.0 } else { 0.0 }) - self.pull_env) * pull_c;

        let push_c = if push_held {
            1.0 - (-dt / 0.060).exp()
        } else {
            1.0 - (-dt / 0.140).exp()
        };
        self.push_env += ((if push_held { 1.0 } else { 0.0 }) - self.push_env) * push_c;

        let mag_c = if mag_held {
            1.0 - (-dt / 0.070).exp()
        } else {
            1.0 - (-dt / 0.160).exp()
        };
        self.mag_env += ((if mag_held { 1.0 } else { 0.0 }) - self.mag_env) * mag_c;

        let any_voice = self.voices.iter().any(|v| v.active);
        let active = self.pull_env > 0.0005
            || self.push_env > 0.0005
            || self.mag_env > 0.0005
            || any_voice;
        if !active {
            return (0.0, 0.0);
        }

        let mut l = 0.0_f32;
        let mut r = 0.0_f32;

        if self.pull_env > 0.0005 || self.push_env > 0.0005 {
            let white = self.next_white();
            let pink = self.next_pink();

            if self.pull_env > 0.0005 {
                self.pull_p1 = (self.pull_p1 + TAU * 95.0 * dt) % TAU;
                self.pull_p2 = (self.pull_p2 + TAU * 142.5 * dt) % TAU;
                let hum = self.pull_p1.sin() * 0.24 + Self::tri(self.pull_p2) * 0.11;
                let air = self.pull_noise_lp.process(pink) * 0.28;
                let sig = (hum + air) * self.pull_env;
                l += sig * 0.96;
                r += sig * 1.04;
            }

            if self.push_env > 0.0005 {
                self.push_sub_p = (self.push_sub_p + TAU * 68.0 * dt) % TAU;
                let wind = self.push_noise_bp.process(white * 0.55 + pink * 0.45) * 0.34;
                let sub = self.push_sub_p.sin() * 0.18;
                let sig = (wind + sub) * self.push_env;
                l += sig * 1.03;
                r += sig * 0.97;
            }
        }

        if self.mag_env > 0.0005 {
            self.mag_p1 = (self.mag_p1 + TAU * 220.0 * dt) % TAU;
            self.mag_p2 = (self.mag_p2 + TAU * 330.0 * dt) % TAU;
            self.mag_p3 = (self.mag_p3 + TAU * 660.0 * dt) % TAU;
            self.mag_lfo_p = (self.mag_lfo_p + TAU * 4.5 * dt) % TAU;
            let shimmer =
                self.mag_p1.sin() * 0.14 + self.mag_p2.sin() * 0.09 + self.mag_p3.sin() * 0.045;
            let pan = self.mag_lfo_p.sin() * 0.45;
            let sig = shimmer * self.mag_env;
            l += sig * (1.0 - pan * 0.55);
            r += sig * (1.0 + pan * 0.55);
        }

        // Mix active polyphonic one-shot sample voices with linear interpolation.
        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            let Some(cref) = v.clip else {
                v.active = false;
                continue;
            };
            let samples = if cref.is_strike {
                &self.strike_clips[cref.variant].samples
            } else {
                &self.explode_clips[cref.variant].samples
            };
            let idx = v.pos as usize;
            if idx >= samples.len() {
                v.active = false;
                continue;
            }
            let frac = (v.pos - idx as f64) as f32;
            let s0 = samples[idx];
            let s1 = if idx + 1 < samples.len() { samples[idx + 1] } else { 0.0 };
            let samp = s0 + (s1 - s0) * frac;
            l += samp * v.gain_l;
            r += samp * v.gain_r;
            v.pos += v.step;
        }

        (l.clamp(-1.35, 1.35), r.clamp(-1.35, 1.35))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak_energy(frames: &[(f32, f32)]) -> f32 {
        frames
            .iter()
            .map(|(l, r)| l.abs().max(r.abs()))
            .fold(0.0_f32, f32::max)
    }

    #[test]
    fn idle_synth_is_silent_and_all_embedded_wavs_decode() {
        let mut s = ToySfxSynth::new(48000.0);
        for c in &s.explode_clips {
            assert!(c.samples.len() > 20000, "explode clip unexpectedly short");
        }
        for c in &s.strike_clips {
            assert!(c.samples.len() > 40000, "strike clip unexpectedly short");
        }
        for _ in 0..512 {
            assert_eq!(s.next_sample(false, false, false), (0.0, 0.0));
        }
    }

    #[test]
    fn all_five_toys_render_finite_audible_audio_with_polyphony() {
        let sr = 48000.0;
        let samples = 4800; // 100 ms

        for (label, pull, push, mag) in [
            ("pull", true, false, false),
            ("push", false, true, false),
            ("magnetize", false, false, true),
        ] {
            let mut s = ToySfxSynth::new(sr);
            let mut out = Vec::with_capacity(samples);
            for _ in 0..samples {
                let f = s.next_sample(pull, push, mag);
                assert!(f.0.is_finite() && f.1.is_finite(), "{label} non-finite");
                out.push(f);
            }
            assert!(peak_energy(&out) > 0.05, "{label} too quiet");
        }

        // Real Explode WAV: immediate impact + sustained tail past 500ms + polyphonic overlap
        let ctrl = ToySfxControl::default();
        ctrl.explode_seq.store(1, Ordering::Release);
        let mut se = ToySfxSynth::new(sr);
        let (p1, p2, p3) = se.sync_control(&ctrl);
        let mut out_e = Vec::with_capacity(32000);
        for i in 0..32000 {
            if i == 8000 {
                ctrl.strike_seq.store(1, Ordering::Release);
                let _ = se.sync_control(&ctrl);
            }
            let f = se.next_sample(p1, p2, p3);
            assert!(f.0.is_finite() && f.1.is_finite());
            out_e.push(f);
        }
        assert!(peak_energy(&out_e[..4800]) > 0.45, "real explode impact too quiet");
        assert!(peak_energy(&out_e[24000..]) > 0.05, "overlapping tail missing");

        // Real Strike WAV (both variants)
        let mut ss = ToySfxSynth::new(sr);
        let ctrl_s = ToySfxControl::default();
        for seq in 1..=2 {
            ctrl_s.strike_seq.store(seq, Ordering::Release);
            let (q1, q2, q3) = ss.sync_control(&ctrl_s);
            let mut out_s = Vec::with_capacity(36000);
            for _ in 0..36000 {
                let f = ss.next_sample(q1, q2, q3);
                assert!(f.0.is_finite() && f.1.is_finite());
                out_s.push(f);
            }
            assert!(peak_energy(&out_s[..4800]) > 0.45, "strike variant {seq} impact too quiet");
            assert!(peak_energy(&out_s[24000..]) > 0.04, "strike variant {seq} tail too short");
        }
    }
}
