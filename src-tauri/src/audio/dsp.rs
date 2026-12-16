use super::dsp_primitives::{db_to_lin, soft_clip, FilterKind, SmoothedParam, StereoBiquad};
use crate::config::{AppConfig, AudioOutputConfig};
use std::f32::consts::TAU;

pub const VISUALIZER_BINS: usize = 32;
pub const OSCILLOSCOPE_LEN: usize = 128;

/// Master DSP chain implementing sidechain glue, tape wobble, warmth, 5-band EQ, width/mono, and optional limiter.
pub struct MasterDsp {
    sr: f32,
    // Stem smoothed gains (50 ms click-free ramps)
    pub piano_gain: SmoothedParam,
    pub bass_gain: SmoothedParam,
    pub guitar_gain: SmoothedParam,
    pub drums_gain: SmoothedParam,
    pub vinyl_gain: SmoothedParam,
    pub rain_gain: SmoothedParam,
    pub typing_gain: SmoothedParam,
    // Master level controls
    pub master_gain: SmoothedParam,
    pub play_gain: SmoothedParam,
    pub trim_gain: SmoothedParam,
    pub transition_gain: SmoothedParam,
    // Tape wobble delay line (5ms-15ms modulated by 0.3Hz wow + 4.5Hz flutter)
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_pos: usize,
    wow_phase: f32,
    flutter_phase: f32,
    tape_wobble: SmoothedParam,
    warmth: SmoothedParam,
    // Sidechain & glue envelope
    glue_env: f32,
    // Master & transition low-pass filters
    master_lpf: StereoBiquad,
    bridge_lpf: StereoBiquad,
    master_lpf_hz: f32,
    bridge_lpf_hz: f32,
    bridge_target_hz: f32,
    lpf_tick: u32,
    // 5-band EQ (60Hz LowShelf, 250Hz, 1kHz, 4kHz Peaking, 12kHz HighShelf)
    eq_bands: [f32; 5],
    eq_filters: [StereoBiquad; 5],
    // Stereo width / Mono / Limiter
    stereo_width: SmoothedParam,
    mono_audio: bool,
    basic_limiter: bool,
    limiter_env: f32,
    // Visualizer & Oscilloscope taps
    vis_bins: [f32; VISUALIZER_BINS],
    vis_filters: [f32; VISUALIZER_BINS],
    osc_ring: [f32; OSCILLOSCOPE_LEN],
    osc_pos: usize,
    osc_downsample: usize,
}

impl MasterDsp {
    pub fn new(sr: f32, cfg: &AppConfig) -> Self {
        let delay_len = ((sr * 0.040) as usize).max(1024);
        let eq_filters = Self::make_eq_filters(sr, &cfg.eq_bands);
        let mut dsp = Self {
            sr,
            piano_gain: SmoothedParam::new(0.0, sr, 50.0),
            bass_gain: SmoothedParam::new(0.0, sr, 50.0),
            guitar_gain: SmoothedParam::new(0.0, sr, 50.0),
            drums_gain: SmoothedParam::new(0.0, sr, 50.0),
            vinyl_gain: SmoothedParam::new(0.0, sr, 50.0),
            rain_gain: SmoothedParam::new(0.0, sr, 50.0),
            typing_gain: SmoothedParam::new(0.0, sr, 40.0),
            master_gain: SmoothedParam::new(cfg.master_volume, sr, 50.0),
            play_gain: SmoothedParam::new(1.0, sr, 45.0),
            trim_gain: SmoothedParam::new(db_to_lin(cfg.audio_output.output_trim_db), sr, 45.0),
            transition_gain: SmoothedParam::new(1.0, sr, 40.0),
            delay_l: vec![0.0; delay_len],
            delay_r: vec![0.0; delay_len],
            delay_pos: 0,
            wow_phase: 0.0,
            flutter_phase: 0.0,
            tape_wobble: SmoothedParam::new(cfg.tape_wobble, sr, 60.0),
            warmth: SmoothedParam::new(cfg.warmth, sr, 60.0),
            glue_env: 0.0,
            master_lpf: StereoBiquad::new(FilterKind::LowPass, sr, cfg.master_lpf_hz, 0.72, 0.0),
            bridge_lpf: StereoBiquad::new(FilterKind::LowPass, sr, 18000.0, 0.70, 0.0),
            master_lpf_hz: cfg.master_lpf_hz,
            bridge_lpf_hz: 18000.0,
            bridge_target_hz: 18000.0,
            lpf_tick: 0,
            eq_bands: cfg.eq_bands,
            eq_filters,
            stereo_width: SmoothedParam::new(cfg.audio_output.stereo_width, sr, 45.0),
            mono_audio: cfg.audio_output.mono_audio,
            basic_limiter: cfg.audio_output.basic_limiter,
            limiter_env: 0.0,
            vis_bins: [0.0; VISUALIZER_BINS],
            vis_filters: [0.0; VISUALIZER_BINS],
            osc_ring: [0.0; OSCILLOSCOPE_LEN],
            osc_pos: 0,
            osc_downsample: 0,
        };
        dsp.apply_config(cfg, false, false);
        dsp
    }

    fn make_eq_filters(sr: f32, bands: &[f32; 5]) -> [StereoBiquad; 5] {
        [
            StereoBiquad::new(FilterKind::LowShelf, sr, 60.0, 0.75, bands[0]),
            StereoBiquad::new(FilterKind::Peaking, sr, 250.0, 1.0, bands[1]),
            StereoBiquad::new(FilterKind::Peaking, sr, 1000.0, 1.0, bands[2]),
            StereoBiquad::new(FilterKind::Peaking, sr, 4000.0, 1.0, bands[3]),
            StereoBiquad::new(FilterKind::HighShelf, sr, 12000.0, 0.75, bands[4]),
        ]
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        for p in [
            &mut self.piano_gain,
            &mut self.bass_gain,
            &mut self.guitar_gain,
            &mut self.drums_gain,
            &mut self.vinyl_gain,
            &mut self.rain_gain,
            &mut self.typing_gain,
            &mut self.master_gain,
            &mut self.play_gain,
            &mut self.trim_gain,
            &mut self.transition_gain,
            &mut self.tape_wobble,
            &mut self.warmth,
            &mut self.stereo_width,
        ] {
            p.set_time_ms(sr, 50.0);
        }
        let delay_len = ((sr * 0.040) as usize).max(1024);
        self.delay_l.resize(delay_len, 0.0);
        self.delay_r.resize(delay_len, 0.0);
        self.delay_pos = 0;
        self.master_lpf
            .configure(FilterKind::LowPass, sr, self.master_lpf_hz, 0.72, 0.0);
        self.bridge_lpf
            .configure(FilterKind::LowPass, sr, self.bridge_lpf_hz, 0.70, 0.0);
        self.reconfigure_eq();
    }

    fn reconfigure_eq(&mut self) {
        let specs = [
            (FilterKind::LowShelf, 60.0, 0.75),
            (FilterKind::Peaking, 250.0, 1.0),
            (FilterKind::Peaking, 1000.0, 1.0),
            (FilterKind::Peaking, 4000.0, 1.0),
            (FilterKind::HighShelf, 12000.0, 0.75),
        ];
        for (i, (kind, freq, q)) in specs.iter().enumerate() {
            self.eq_filters[i].configure(*kind, self.sr, *freq, *q, self.eq_bands[i]);
        }
    }

    pub fn apply_config(&mut self, cfg: &AppConfig, ducked: bool, muted: bool) {
        self.piano_gain
            .set_target(if cfg.stems.piano.enabled { cfg.stems.piano.volume } else { 0.0 });
        self.bass_gain
            .set_target(if cfg.stems.bass.enabled { cfg.stems.bass.volume } else { 0.0 });
        self.guitar_gain
            .set_target(if cfg.stems.guitar.enabled { cfg.stems.guitar.volume } else { 0.0 });
        self.drums_gain
            .set_target(if cfg.stems.drums.enabled { cfg.stems.drums.volume } else { 0.0 });
        self.vinyl_gain
            .set_target(if cfg.stems.vinyl.enabled { cfg.stems.vinyl.volume } else { 0.0 });
        self.rain_gain
            .set_target(if cfg.stems.rain.enabled { cfg.stems.rain.volume } else { 0.0 });
        self.typing_gain
            .set_target(if cfg.stems.typing.enabled { cfg.stems.typing.volume } else { 0.0 });

        let target_master = if muted {
            0.0
        } else if ducked {
            cfg.master_volume * cfg.duck_level.clamp(0.05, 0.6)
        } else {
            cfg.master_volume
        };
        self.master_gain.set_target(target_master);
        self.tape_wobble.set_target(cfg.tape_wobble.clamp(0.0, 1.0));
        self.warmth.set_target(cfg.warmth.clamp(0.0, 1.0));

        if (self.master_lpf_hz - cfg.master_lpf_hz).abs() > 1.0 {
            self.master_lpf_hz = cfg.master_lpf_hz.clamp(2200.0, 16000.0);
            self.master_lpf
                .configure(FilterKind::LowPass, self.sr, self.master_lpf_hz, 0.72, 0.0);
        }

        if self.eq_bands != cfg.eq_bands {
            self.eq_bands = cfg.eq_bands;
            self.reconfigure_eq();
        }

        self.apply_audio_output(&cfg.audio_output);
    }

    pub fn apply_audio_output(&mut self, out: &AudioOutputConfig) {
        self.mono_audio = out.mono_audio;
        self.basic_limiter = out.basic_limiter;
        self.stereo_width.set_target(out.stereo_width.clamp(0.0, 1.25));
        self.trim_gain
            .set_target(db_to_lin(out.output_trim_db.clamp(-12.0, 6.0)));
    }

    pub fn set_playing(&mut self, playing: bool) {
        self.play_gain.set_target(if playing { 1.0 } else { 0.0 });
    }

    pub fn set_bridge_lpf_target(&mut self, hz: f32) {
        self.bridge_target_hz = hz.clamp(950.0, 18000.0);
    }

    #[inline]
    pub fn process_frame(
        &mut self,
        piano: (f32, f32),
        bass: (f32, f32),
        guitar: (f32, f32),
        drums: (f32, f32),
        kick_sc: f32,
        vinyl: (f32, f32),
        rain: (f32, f32),
        typing: (f32, f32),
        vis_sample_idx: usize,
    ) -> (f32, f32) {
        let g_piano = self.piano_gain.next();
        let g_bass = self.bass_gain.next();
        let g_guitar = self.guitar_gain.next();
        let g_drums = self.drums_gain.next();
        let g_vinyl = self.vinyl_gain.next();
        let g_rain = self.rain_gain.next();
        let g_typing = self.typing_gain.next();
        let g_master = self.master_gain.next();
        let g_play = self.play_gain.next();
        let g_trim = self.trim_gain.next();
        let g_trans = self.transition_gain.next();
        let wobble = self.tape_wobble.next();
        let warmth = self.warmth.next();
        let width = self.stereo_width.next();

        let sc_coeff = if kick_sc > self.glue_env {
            1.0 - (-1.0 / (0.025 * self.sr)).exp()
        } else {
            1.0 - (-1.0 / (0.080 * self.sr)).exp()
        };
        self.glue_env += (kick_sc - self.glue_env) * sc_coeff;
        let duck_factor = (1.0 - (self.glue_env * 0.22)).clamp(0.74, 1.0);

        let music_l = (piano.0 * g_piano + guitar.0 * g_guitar + bass.0 * g_bass * 0.94) * duck_factor
            + drums.0 * g_drums;
        let music_r = (piano.1 * g_piano + guitar.1 * g_guitar + bass.1 * g_bass * 0.94) * duck_factor
            + drums.1 * g_drums;

        let peak_m = music_l.abs().max(music_r.abs());
        let glue_comp = if peak_m > 0.70 {
            let over = peak_m - 0.70;
            (0.70 + over / 3.0) / peak_m
        } else {
            1.0
        };

        let mut l = music_l * glue_comp + vinyl.0 * g_vinyl + rain.0 * g_rain;
        let mut r = music_r * glue_comp + vinyl.1 * g_vinyl + rain.1 * g_rain;

        let dlen = self.delay_l.len().max(16);
        self.delay_l[self.delay_pos] = l;
        self.delay_r[self.delay_pos] = r;

        self.wow_phase = (self.wow_phase + 0.3 / self.sr) % 1.0;
        self.flutter_phase = (self.flutter_phase + 4.5 / self.sr) % 1.0;

        if wobble > 0.005 {
            let mod_depth_samples = (0.0008 + wobble * 0.0011) * self.sr;
            let lfo_l = (self.wow_phase * TAU).sin() * 0.72 + (self.flutter_phase * TAU).sin() * 0.28;
            let lfo_r = ((self.wow_phase + 0.04) * TAU).sin() * 0.72
                + ((self.flutter_phase + 0.11) * TAU).sin() * 0.28;
            let nominal = 0.010 * self.sr;
            l = read_interp(&self.delay_l, self.delay_pos, nominal + lfo_l * mod_depth_samples, dlen);
            r = read_interp(&self.delay_r, self.delay_pos, nominal + lfo_r * mod_depth_samples, dlen);
        }
        self.delay_pos = (self.delay_pos + 1) % dlen;

        l = soft_clip(l, warmth * 0.65);
        r = soft_clip(r, warmth * 0.65);

        self.lpf_tick = self.lpf_tick.wrapping_add(1);
        if (self.lpf_tick & 31) == 0 && (self.bridge_lpf_hz - self.bridge_target_hz).abs() > 4.0 {
            self.bridge_lpf_hz += (self.bridge_target_hz - self.bridge_lpf_hz) * 0.018;
            self.bridge_lpf
                .configure(FilterKind::LowPass, self.sr, self.bridge_lpf_hz, 0.70, 0.0);
        }
        (l, r) = self.master_lpf.process(l, r);
        (l, r) = self.bridge_lpf.process(l, r);

        for eq in &mut self.eq_filters {
            (l, r) = eq.process(l, r);
        }

        // Apply play/pause fade to the musical bed, then mix keyboard typing sounds cleanly so typing still works when paused
        let music_gain = g_play * g_trans;
        l = (l * music_gain + typing.0 * g_typing) * g_master * g_trim;
        r = (r * music_gain + typing.1 * g_typing) * g_master * g_trim;

        (l, r) = apply_width_or_mono(l, r, width, self.mono_audio);
        (l, r) = apply_basic_limiter(l, r, self.basic_limiter, &mut self.limiter_env, self.sr);

        let mono = (l + r) * 0.5;
        let mono_abs = mono.abs();
        let bin = vis_sample_idx & (VISUALIZER_BINS - 1);
        self.vis_filters[bin] = self.vis_filters[bin] * 0.85 + mono_abs * 0.15;
        let peak = (self.vis_filters[bin] * 2.4).clamp(0.0, 1.0);
        if peak > self.vis_bins[bin] {
            self.vis_bins[bin] = peak;
        } else {
            self.vis_bins[bin] *= 0.9992;
        }

        // Downsampled 128-point oscilloscope waveform (~6kHz capture rate = ~21ms window)
        self.osc_downsample = self.osc_downsample.wrapping_add(1);
        if (self.osc_downsample & 7) == 0 {
            self.osc_ring[self.osc_pos] = mono.clamp(-1.0, 1.0);
            self.osc_pos = (self.osc_pos + 1) % OSCILLOSCOPE_LEN;
        }

        (l, r)
    }

    pub fn visualizer_snapshot(&self) -> [f32; VISUALIZER_BINS] {
        self.vis_bins
    }

    pub fn oscilloscope_snapshot(&self) -> [f32; OSCILLOSCOPE_LEN] {
        let mut out = [0.0_f32; OSCILLOSCOPE_LEN];
        for i in 0..OSCILLOSCOPE_LEN {
            out[i] = self.osc_ring[(self.osc_pos + i) % OSCILLOSCOPE_LEN];
        }
        out
    }
}

#[inline]
fn read_interp(buf: &[f32], write_pos: usize, delay_samples: f32, len: usize) -> f32 {
    let clamped = delay_samples.clamp(1.0, (len - 2) as f32);
    let idx_floor = clamped.floor() as usize;
    let frac = clamped - idx_floor as f32;
    let i0 = (write_pos + len - idx_floor) % len;
    let i1 = (write_pos + len - idx_floor - 1) % len;
    buf[i0] * (1.0 - frac) + buf[i1] * frac
}

#[inline]
pub fn apply_width_or_mono(l: f32, r: f32, width: f32, mono_audio: bool) -> (f32, f32) {
    if mono_audio {
        let m = 0.5 * (l + r);
        (m, m)
    } else {
        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r) * width;
        (mid + side, mid - side)
    }
}

#[inline]
pub fn apply_basic_limiter(
    mut l: f32,
    mut r: f32,
    enabled: bool,
    env: &mut f32,
    sr: f32,
) -> (f32, f32) {
    if !l.is_finite() {
        l = 0.0;
    }
    if !r.is_finite() {
        r = 0.0;
    }
    if !enabled {
        return (l, r);
    }

    const CEILING: f32 = 0.944;
    let peak = l.abs().max(r.abs());
    let coeff = if peak > *env {
        1.0 - (-1.0 / (0.001 * sr.max(8000.0))).exp()
    } else {
        1.0 - (-1.0 / (0.060 * sr.max(8000.0))).exp()
    };
    *env += (peak - *env) * coeff;

    if *env > CEILING {
        let g = CEILING / *env;
        l *= g;
        r *= g;
    }
    (l.clamp(-0.98, 0.98), r.clamp(-0.98, 0.98))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothed_gain_ramp_is_click_free() {
        let sr = 48000.0;
        let mut p = SmoothedParam::new(0.0, sr, 50.0);
        p.set_target(1.0);
        let mut prev = p.next();
        let mut max_step = 0.0_f32;
        for _ in 0..4800 {
            let cur = p.next();
            max_step = max_step.max((cur - prev).abs());
            prev = cur;
        }
        assert!(max_step < 0.002, "Step delta too large: {max_step}");
        assert!(prev > 0.85, "Gain did not reach target smoothly: {prev}");
    }

    #[test]
    fn mono_downmix_matches_left_and_right() {
        let (l, r) = apply_width_or_mono(0.8, 0.2, 1.0, true);
        assert!((l - 0.5).abs() < 1e-6);
        assert!((r - 0.5).abs() < 1e-6);
        assert!((l - r).abs() < 1e-6);
    }

    #[test]
    fn basic_limiter_clamps_hot_signal_and_bypasses_when_off() {
        let mut env = 0.0;
        let sr = 48000.0;
        let mut limited = (0.0, 0.0);
        for _ in 0..300 {
            limited = apply_basic_limiter(2.0, -2.0, true, &mut env, sr);
        }
        assert!(limited.0.abs() <= 0.98 && limited.1.abs() <= 0.98);

        let mut env_off = 0.0;
        let bypassed = apply_basic_limiter(2.0, -2.0, false, &mut env_off, sr);
        assert!((bypassed.0 - 2.0).abs() < 1e-6);
        assert!((bypassed.1 + 2.0).abs() < 1e-6);
    }
}
