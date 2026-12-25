use super::dsp_primitives::{db_to_lin, soft_clip, FilterKind, SmoothedParam, StereoBiquad};
use super::shake::{ShakeAnalyzer, ShakeSignal};
use crate::config::{AppConfig, AudioOutputConfig};
use std::f32::consts::TAU;

pub const VISUALIZER_BINS: usize = 32;
pub const OSCILLOSCOPE_LEN: usize = 128;
pub const OSC_RAW_LEN: usize = 32768;

/// Master DSP chain implementing kick-to-bass sidechain & EQ carve, glue, tape wobble,
/// warmth, 5-band EQ, width/mono, comm attenuation, and optional limiter.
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
    // Master level & communication attenuation controls
    pub master_gain: SmoothedParam,
    pub play_gain: SmoothedParam,
    pub trim_gain: SmoothedParam,
    pub transition_gain: SmoothedParam,
    pub comm_gain: SmoothedParam,
    // Tape wobble delay line (5ms-15ms modulated by 0.3Hz wow + 4.5Hz flutter)
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_pos: usize,
    wow_phase: f32,
    flutter_phase: f32,
    tape_wobble: SmoothedParam,
    warmth: SmoothedParam,
    // Sidechain & kick-to-bass pocket carve
    glue_env: f32,
    bass_sc_env: f32,
    bass_pocket_eq: StereoBiquad,
    bass_pocket_db: f32,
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
    // Visualizer, Oscilloscope & Vibe reactive energy taps
    vis_bins: [f32; VISUALIZER_BINS],
    vis_filters: [f32; VISUALIZER_BINS],
    osc_ring: Vec<f32>,
    osc_pos: usize,
    vibe_rms: f32,
    vibe_kick_energy: f32,
    shake: ShakeAnalyzer,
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
            comm_gain: SmoothedParam::new(1.0, sr, 140.0),
            delay_l: vec![0.0; delay_len],
            delay_r: vec![0.0; delay_len],
            delay_pos: 0,
            wow_phase: 0.0,
            flutter_phase: 0.0,
            tape_wobble: SmoothedParam::new(cfg.tape_wobble, sr, 60.0),
            warmth: SmoothedParam::new(cfg.warmth, sr, 60.0),
            glue_env: 0.0,
            bass_sc_env: 0.0,
            bass_pocket_eq: StereoBiquad::new(FilterKind::Peaking, sr, 74.0, 1.25, 0.0),
            bass_pocket_db: 0.0,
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
            osc_ring: vec![0.0; OSC_RAW_LEN],
            osc_pos: 0,
            vibe_rms: 0.0,
            vibe_kick_energy: 0.0,
            shake: ShakeAnalyzer::new(sr),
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
        self.comm_gain.set_time_ms(sr, 140.0);
        let delay_len = ((sr * 0.040) as usize).max(1024);
        self.delay_l.resize(delay_len, 0.0);
        self.delay_r.resize(delay_len, 0.0);
        self.delay_pos = 0;
        self.bass_pocket_eq
            .configure(FilterKind::Peaking, sr, 74.0, 1.25, self.bass_pocket_db);
        self.master_lpf
            .configure(FilterKind::LowPass, sr, self.master_lpf_hz, 0.72, 0.0);
        self.bridge_lpf
            .configure(FilterKind::LowPass, sr, self.bridge_lpf_hz, 0.70, 0.0);
        self.shake.set_sample_rate(sr);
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

    pub fn set_comm_attenuation(&mut self, target_gain: f32) {
        self.comm_gain.set_target(target_gain.clamp(0.05, 1.0));
    }

    pub fn set_bridge_lpf_target(&mut self, hz: f32) {
        self.bridge_target_hz = hz.clamp(950.0, 18000.0);
    }

    pub fn vibe_energy(&self) -> (f32, f32) {
        (self.vibe_rms.clamp(0.0, 1.0), self.vibe_kick_energy.clamp(0.0, 1.0))
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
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
        let g_comm = self.comm_gain.next();
        let wobble = self.tape_wobble.next();
        let warmth = self.warmth.next();
        let width = self.stereo_width.next();

        // 1. Musical glue sidechain envelope across keys/lead
        let sc_coeff = if kick_sc > self.glue_env {
            1.0 - (-1.0 / (0.010 * self.sr)).exp()
        } else {
            1.0 - (-1.0 / (0.095 * self.sr)).exp()
        };
        self.glue_env += (kick_sc - self.glue_env) * sc_coeff;
        let duck_factor = (1.0 - (self.glue_env * 0.22)).clamp(0.76, 1.0);

        // 2. Fast kick-to-bass sidechain duck + dynamic 74 Hz pocket carve
        let bass_sc_coeff = if kick_sc > self.bass_sc_env {
            1.0 - (-1.0 / (0.0015 * self.sr)).exp()
        } else {
            1.0 - (-1.0 / (0.120 * self.sr)).exp()
        };
        self.bass_sc_env += (kick_sc - self.bass_sc_env) * bass_sc_coeff;
        let bass_duck = (1.0 - self.bass_sc_env * 0.48).clamp(0.48, 1.0);

        self.lpf_tick = self.lpf_tick.wrapping_add(1);
        let target_pocket_db = -(self.bass_sc_env * 6.5).clamp(0.0, 6.5);
        if (self.lpf_tick & 15) == 0 && (self.bass_pocket_db - target_pocket_db).abs() > 0.15 {
            self.bass_pocket_db = target_pocket_db;
            self.bass_pocket_eq
                .configure(FilterKind::Peaking, self.sr, 74.0, 1.25, self.bass_pocket_db);
        }
        let (carved_bass_l, carved_bass_r) = self.bass_pocket_eq.process(bass.0, bass.1);

        let music_l = (piano.0 * g_piano + guitar.0 * g_guitar) * duck_factor
            + carved_bass_l * g_bass * 0.92 * bass_duck
            + drums.0 * g_drums;
        let music_r = (piano.1 * g_piano + guitar.1 * g_guitar) * duck_factor
            + carved_bass_r * g_bass * 0.92 * bass_duck
            + drums.1 * g_drums;

        let peak_m = music_l.abs().max(music_r.abs());
        let glue_comp = if peak_m > 0.72 {
            let over = peak_m - 0.72;
            (0.72 + over / 3.0) / peak_m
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

        // Apply play/pause + comms attenuation to music bed, while keeping typing crisp
        let music_gain = g_play * g_trans * g_comm;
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

        // Smooth reactive Vibe telemetry (~65ms RMS + fast kick energy scaled by active output)
        let rms_coeff = 1.0 - (-1.0 / (0.065 * self.sr)).exp();
        let target_rms = (mono_abs * 3.1).clamp(0.0, 1.0);
        self.vibe_rms += (target_rms - self.vibe_rms) * rms_coeff;
        let target_kick = (self.bass_sc_env * g_play * g_comm).clamp(0.0, 1.0);
        self.vibe_kick_energy += (target_kick - self.vibe_kick_energy) * 0.025;

        // Full-rate raw mono capture ring for variable ms Time Base oscilloscope
        self.osc_ring[self.osc_pos] = mono.clamp(-1.0, 1.0);
        self.osc_pos = (self.osc_pos + 1) % OSC_RAW_LEN;
        self.shake.process_sample(mono);

        (l, r)
    }

    pub fn shake_signal(&self) -> ShakeSignal {
        self.shake.snapshot()
    }

    pub fn visualizer_snapshot(&self) -> [f32; VISUALIZER_BINS] {
        self.vis_bins
    }

    pub fn oscilloscope_snapshot(&self) -> [f32; OSCILLOSCOPE_LEN] {
        self.oscilloscope_snapshot_ms(60.0, 0.0)
    }

    pub fn oscilloscope_snapshot_ms(
        &self,
        window_ms: f32,
        bass_boost: f32,
    ) -> [f32; OSCILLOSCOPE_LEN] {
        snapshot_oscilloscope_ring(&self.osc_ring, self.osc_pos, self.sr, window_ms, bass_boost)
    }
}

pub fn snapshot_oscilloscope_ring(
    ring: &[f32],
    osc_pos: usize,
    sr: f32,
    window_ms: f32,
    bass_boost: f32,
) -> [f32; OSCILLOSCOPE_LEN] {
    let raw_len = ring.len();
    if raw_len < OSCILLOSCOPE_LEN || sr <= 0.0 {
        return [0.0_f32; OSCILLOSCOPE_LEN];
    }
    let osc_pos = osc_pos % raw_len;
    let win_samples = ((window_ms.clamp(15.0, 180.0) * 0.001) * sr).round() as usize;
    let win_samples = win_samples.clamp(OSCILLOSCOPE_LEN, raw_len / 2);
    let base_start = (osc_pos + raw_len - win_samples) % raw_len;

    // 3-sample smoothed rising zero-crossing trigger avoids vinyl crackle trigger jitter
    let scan = (win_samples / 2).min((0.028 * sr) as usize);
    let mut aligned_start = base_start;
    for back in 1..scan {
        let idx_curr = (base_start + raw_len - back) % raw_len;
        let idx_prev = (idx_curr + raw_len - 1) % raw_len;
        let idx_prev2 = (idx_curr + raw_len - 2) % raw_len;
        let idx_next = (idx_curr + 1) % raw_len;
        let curr_s = (ring[idx_prev] + 2.0 * ring[idx_curr] + ring[idx_next]) * 0.25;
        let prev_s = (ring[idx_prev2] + 2.0 * ring[idx_prev] + ring[idx_curr]) * 0.25;
        if prev_s <= 0.0 && curr_s > 0.0 && (curr_s - prev_s) > 0.0015 {
            aligned_start = idx_curr;
            break;
        }
    }

    let boost = bass_boost.clamp(0.0, 2.0);
    let boosted_buf = if boost > 0.001 {
        let alpha = 1.0 - (-TAU * 120.0 / sr.max(8000.0)).exp();
        let mut lp = 0.0_f32;
        let warmup = 64usize.min(raw_len);
        for w in (1..=warmup).rev() {
            let s = ring[(aligned_start + raw_len - w) % raw_len];
            lp += (s - lp) * alpha;
        }
        let mut buf = Vec::with_capacity(win_samples);
        for rel in 0..win_samples {
            let s = ring[(aligned_start + rel) % raw_len];
            lp += (s - lp) * alpha;
            let val = s + lp * boost * 2.4;
            buf.push(1.5 * (val / 1.5).tanh());
        }
        Some(buf)
    } else {
        None
    };

    let mut out = [0.0_f32; OSCILLOSCOPE_LEN];
    let step = (win_samples - 1) as f32 / (OSCILLOSCOPE_LEN - 1) as f32;
    let half_win = ((step * 0.55).round() as usize).clamp(1, 24);
    let max_idx = (win_samples - 1) as isize;
    let denom = half_win as f32 + 1.0;

    for (i, slot) in out.iter_mut().enumerate() {
        let center = (i as f32 * step).round() as isize;
        let mut sum = 0.0_f32;
        let mut weight_sum = 0.0_f32;
        let hw = half_win as isize;
        for off in -hw..=hw {
            let rel = (center + off).clamp(0, max_idx) as usize;
            let w = 1.0 - (off.unsigned_abs() as f32 / denom);
            let sample = match boosted_buf.as_deref() {
                Some(buf) => buf[rel],
                None => ring[(aligned_start + rel) % raw_len],
            };
            sum += sample * w;
            weight_sum += w;
        }
        *slot = if weight_sum > 0.0 {
            sum / weight_sum
        } else {
            0.0
        };
    }
    out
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

    #[test]
    fn kick_sidechain_ducks_bass_and_carves_low_pocket() {
        let sr = 48000.0;
        let cfg = AppConfig::default();

        let mut dsp_dry = MasterDsp::new(sr, &cfg);
        let mut dsp_sc = MasterDsp::new(sr, &cfg);
        let mut rms_dry = 0.0_f32;
        let mut rms_sc = 0.0_f32;

        // Warm up smoothed stem gains for 300ms then compare pure 78 Hz bass with and without a kick SC envelope
        let mut kick_env = 0.0_f32;
        for i in 0..16000 {
            if i == 13000 {
                kick_env = 0.95;
            }
            let sig = ((i as f32 / sr) * 78.0 * TAU).sin() * 0.7;
            let (dl, _) = dsp_dry.process_frame((0.0, 0.0), (sig, sig), (0.0, 0.0), (0.0, 0.0), 0.0, (0.0, 0.0), (0.0, 0.0), (0.0, 0.0), i);
            let (sl, _) = dsp_sc.process_frame((0.0, 0.0), (sig, sig), (0.0, 0.0), (0.0, 0.0), kick_env, (0.0, 0.0), (0.0, 0.0), (0.0, 0.0), i);
            kick_env *= (-1.0 / (0.12 * sr)).exp();
            if i >= 13150 && i < 15500 {
                rms_dry += dl * dl;
                rms_sc += sl * sl;
            }
        }
        assert!(rms_sc < rms_dry * 0.45, "Expected kick sidechain & 78Hz carve to duck bass clearly: sc={rms_sc} dry={rms_dry}");
    }

    #[test]
    fn oscilloscope_time_base_scales_window_and_stabilizes_phase() {
        let sr = 48000.0;
        let cfg = AppConfig::default();
        let mut dsp = MasterDsp::new(sr, &cfg);
        let freq = 200.0;
        for i in 0..16000 {
            let s = ((i as f32 / sr) * freq * TAU).sin() * 0.6;
            dsp.osc_ring[dsp.osc_pos] = s;
            dsp.osc_pos = (dsp.osc_pos + 1) % OSC_RAW_LEN;
        }

        let short = dsp.oscilloscope_snapshot_ms(15.0, 0.0);
        let long = dsp.oscilloscope_snapshot_ms(120.0, 0.0);

        // Rising zero-crossing trigger aligns start near 0 rising positive
        assert!(short[0] > 0.0 && short[0] < 0.35, "Expected rising crossing near start: {}", short[0]);
        assert!(long[0] > 0.0 && long[0] < 0.35, "Expected rising crossing near start: {}", long[0]);

        let count_crossings = |buf: &[f32]| -> usize {
            buf.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
        };
        assert!(count_crossings(&long) > count_crossings(&short) * 3);
    }

    #[test]
    fn oscilloscope_anti_aliases_high_freq_spikes() {
        let sr = 48000.0;
        let cfg = AppConfig::default();
        let mut clean_dsp = MasterDsp::new(sr, &cfg);
        let mut spiky_dsp = MasterDsp::new(sr, &cfg);
        let freq = 200.0;
        for i in 0..16000 {
            let base = ((i as f32 / sr) * freq * TAU).sin() * 0.45;
            let spike = if i % 97 == 0 {
                0.55
            } else if i % 97 == 1 {
                -0.45
            } else {
                0.0
            };
            clean_dsp.osc_ring[clean_dsp.osc_pos] = base;
            clean_dsp.osc_pos = (clean_dsp.osc_pos + 1) % OSC_RAW_LEN;

            spiky_dsp.osc_ring[spiky_dsp.osc_pos] = (base + spike).clamp(-1.0, 1.0);
            spiky_dsp.osc_pos = (spiky_dsp.osc_pos + 1) % OSC_RAW_LEN;
        }

        let clean = clean_dsp.oscilloscope_snapshot_ms(60.0, 0.0);
        let spiky = spiky_dsp.oscilloscope_snapshot_ms(60.0, 0.0);
        assert!(spiky.iter().all(|v| v.is_finite() && v.abs() <= 1.0));

        // 0.55 raw impulse should be strongly attenuated to follow the smooth 200 Hz contour
        let max_spike_deviation = clean
            .iter()
            .zip(spiky.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_spike_deviation < 0.08,
            "Expected anti-aliasing to suppress 0.55 spikes below 0.08 deviation, got {max_spike_deviation}"
        );
    }

    #[test]
    fn oscilloscope_bass_boost_amplifies_60hz_more_than_1500hz() {
        let sr = 48000.0;
        let cfg = AppConfig::default();
        let mut low_dsp = MasterDsp::new(sr, &cfg);
        let mut high_dsp = MasterDsp::new(sr, &cfg);
        for i in 0..16000 {
            low_dsp.osc_ring[low_dsp.osc_pos] = ((i as f32 / sr) * 60.0 * TAU).sin() * 0.25;
            low_dsp.osc_pos = (low_dsp.osc_pos + 1) % OSC_RAW_LEN;

            high_dsp.osc_ring[high_dsp.osc_pos] = ((i as f32 / sr) * 1500.0 * TAU).sin() * 0.25;
            high_dsp.osc_pos = (high_dsp.osc_pos + 1) % OSC_RAW_LEN;
        }
        let rms = |buf: &[f32]| (buf.iter().map(|v| v * v).sum::<f32>() / buf.len() as f32).sqrt();

        let low_dry = low_dsp.oscilloscope_snapshot_ms(60.0, 0.0);
        let low_boost = low_dsp.oscilloscope_snapshot_ms(60.0, 1.5);
        let high_dry = high_dsp.oscilloscope_snapshot_ms(60.0, 0.0);
        let high_boost = high_dsp.oscilloscope_snapshot_ms(60.0, 1.5);

        assert!(low_boost.iter().all(|v| v.is_finite() && v.abs() <= 1.5));
        assert!(high_boost.iter().all(|v| v.is_finite() && v.abs() <= 1.5));

        let low_gain = rms(&low_boost) / rms(&low_dry).max(1e-5);
        let high_gain = rms(&high_boost) / rms(&high_dry).max(1e-5);
        assert!(
            low_gain > 2.2 && low_gain > high_gain * 1.8,
            "Expected bass boost to lift 60Hz far above 1500Hz: low_gain={low_gain} high_gain={high_gain}"
        );
    }
}
