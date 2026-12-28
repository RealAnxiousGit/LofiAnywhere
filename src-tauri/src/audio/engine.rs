use super::ambience::AmbienceGen;
use super::drum_sampler::{AcousticDrumKit, DrumKitStyle};
use super::dsp::{MasterDsp, OSCILLOSCOPE_LEN, VISUALIZER_BINS};
use super::history::TrackSpec;
use super::radio::build_track_spec;
use super::sequencer::{CountInState, Sequencer};
use super::theory::{encode_vibe_seed, VibeSeed};
use super::toy_sfx::{ToySfxControl, ToySfxSynth};
use super::voices::{GuitarBank, KeysTimbre, LeadTimbre, LofiBass, RhodesBank, TypingSynth};
use crate::config::AppConfig;
use chrono::Local;
use crossbeam_channel::{Receiver, Sender};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackSnapshot {
    pub is_playing: bool,
    pub is_ducked: bool,
    pub is_muted: bool,
    pub loop_track: bool,
    pub mood: String,
    pub key_label: String,
    pub time_signature: String,
    pub bpm: f32,
    pub swing: f32,
    pub current_chord: String,
    pub next_chord: String,
    pub track_number: u32,
    pub bar_index: u32,
    pub total_bars: u32,
    pub phase: String,
    pub kit_label: String,
    pub keys_label: String,
    pub lead_label: String,
    pub comm_attenuated: bool,
    pub paused_by_media: bool,
    pub vibe_seed: String,
    pub rewind_depth: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VibeMusicContext {
    pub mood: String,
    pub key_root: String,
    pub mode: String,
    pub track_number: u32,
    pub chord_tension: f32,
    pub flow_progress: f32,
    pub phase: String,
}

#[derive(Debug, Clone, Copy)]
pub struct KeyEventMsg {
    pub vk_code: u16,
    pub is_key_up: bool,
}

/// Complete self-contained procedural audio engine rendered on the real-time audio thread.
pub struct AudioEngine {
    sr: f32,
    piano: RhodesBank,
    bass: LofiBass,
    guitar: GuitarBank,
    drums: AcousticDrumKit,
    ambience: AmbienceGen,
    typing: TypingSynth,
    toy_sfx: ToySfxSynth,
    pub toy_sfx_ctrl: Arc<ToySfxControl>,
    key_rx: Receiver<KeyEventMsg>,
    recorder_tx: Option<Sender<[f32; 2]>>,
    pending_recorder_tx: Option<Sender<[f32; 2]>>,
    pending_started_ms: Option<Arc<AtomicI64>>,
    pub dsp: MasterDsp,
    pub seq: Sequencer,
    pub cfg: AppConfig,
    pub is_ducked: bool,
    pub is_muted: bool,
    pub comm_attenuated: bool,
    pub paused_by_media: bool,
    sample_counter: usize,
    bridge_lpf_target: f32,
}

impl AudioEngine {
    pub fn new(sr: f32, cfg: AppConfig, key_rx: Receiver<KeyEventMsg>) -> Self {
        let mut piano = RhodesBank::new(sr);
        piano.set_vibrato(cfg.rhodes_vibrato);
        let bass = LofiBass::new(sr);
        let guitar = GuitarBank::new(sr);
        let drums = AcousticDrumKit::new(sr);
        let ambience = AmbienceGen::new(sr);
        let typing = TypingSynth::new(sr);
        let toy_sfx = ToySfxSynth::new(sr);
        let toy_sfx_ctrl = Arc::new(ToySfxControl::default());
        let dsp = MasterDsp::new(sr, &cfg);
        let seq = Sequencer::new(sr, &cfg);
        Self {
            sr,
            piano,
            bass,
            guitar,
            drums,
            ambience,
            typing,
            toy_sfx,
            toy_sfx_ctrl,
            key_rx,
            recorder_tx: None,
            pending_recorder_tx: None,
            pending_started_ms: None,
            dsp,
            seq,
            cfg,
            is_ducked: false,
            is_muted: false,
            comm_attenuated: false,
            paused_by_media: false,
            sample_counter: 0,
            bridge_lpf_target: 18000.0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        if (self.sr - sr).abs() < 1.0 {
            return;
        }
        self.sr = sr;
        self.piano.set_sample_rate(sr);
        self.bass.set_sample_rate(sr);
        self.guitar.set_sample_rate(sr);
        self.drums.set_sample_rate(sr);
        self.ambience.set_sample_rate(sr);
        self.typing.set_sample_rate(sr);
        self.toy_sfx.set_sample_rate(sr);
        self.dsp.set_sample_rate(sr);
        self.seq.set_sample_rate(sr);
    }

    pub fn set_recorder_tap(&mut self, tx: Option<Sender<[f32; 2]>>) {
        self.recorder_tx = tx;
        if self.recorder_tx.is_none() {
            self.pending_recorder_tx = None;
            self.pending_started_ms = None;
            self.seq.cancel_count_in();
        }
    }

    pub fn arm_recording_count_in(&mut self, tx: Sender<[f32; 2]>, started_ms: Arc<AtomicI64>) {
        if !self.seq.is_playing {
            self.set_playing(true);
            self.paused_by_media = false;
        }
        self.recorder_tx = None;
        self.pending_recorder_tx = Some(tx);
        self.pending_started_ms = Some(started_ms);
        self.seq.arm_count_in();
    }

    pub fn cancel_recording_count_in(&mut self) {
        self.pending_recorder_tx = None;
        self.pending_started_ms = None;
        self.seq.cancel_count_in();
    }

    pub fn recording_count_in_status(&self) -> (bool, bool, Option<u32>) {
        let recording = self.recorder_tx.is_some();
        match self.seq.count_in {
            CountInState::Idle => (recording, false, None),
            CountInState::WaitingForBar => (false, true, None),
            CountInState::Counting { beat_number } => (false, false, Some(beat_number)),
            CountInState::ArmOnNextDownbeat => (false, false, Some(1)),
        }
    }

    pub fn set_comm_attenuation(&mut self, ducked: bool, target_gain: f32) {
        self.comm_attenuated = ducked;
        self.dsp.set_comm_attenuation(target_gain);
    }

    pub fn sync_config(&mut self, cfg: AppConfig) {
        self.seq.loop_track = cfg.loop_track;
        self.seq.track.bpm = cfg.bpm;
        self.seq.track.swing = cfg.swing;
        self.piano.set_vibrato(cfg.rhodes_vibrato);
        self.dsp.apply_config(&cfg, self.is_ducked, self.is_muted);
        self.cfg = cfg;
    }

    pub fn toggle_play(&mut self) -> bool {
        self.seq.is_playing = !self.seq.is_playing;
        self.paused_by_media = false;
        self.dsp.set_playing(self.seq.is_playing);
        self.seq.is_playing
    }

    pub fn set_playing(&mut self, playing: bool) {
        self.seq.is_playing = playing;
        self.paused_by_media = false;
        self.dsp.set_playing(playing);
    }

    pub fn toggle_duck(&mut self) -> bool {
        self.is_ducked = !self.is_ducked;
        self.dsp.apply_config(&self.cfg, self.is_ducked, self.is_muted);
        self.is_ducked
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.is_muted = !self.is_muted;
        self.dsp.apply_config(&self.cfg, self.is_ducked, self.is_muted);
        self.is_muted
    }

    pub fn next_track(&mut self, custom_track: Option<TrackSpec>) {
        self.seq.request_next_track(custom_track);
    }

    pub fn switch_mood(&mut self, mood: &str) {
        self.cfg.mood = mood.to_string();
        let next_seed = self.seq.track.seed.wrapping_add(31337);
        let preview = build_track_spec(self.seq.track.track_number + 1, next_seed, &self.cfg, None, None);
        self.seq.request_next_track(Some(preview));
    }

    pub fn rewind(&mut self) -> bool {
        self.seq.rewind_16_bars()
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        let t = &self.seq.track;
        let key_label = if t.mode.eq_ignore_ascii_case("minor") {
            format!("{}m", t.key_root)
        } else {
            format!("{} {}", t.key_root, t.mode)
        };
        let romans: Vec<String> = t.chords.iter().map(|c| c.roman.clone()).collect();
        let vibe_seed = encode_vibe_seed(&VibeSeed {
            key_root: t.key_root.clone(),
            mode: t.mode.clone(),
            mood: t.mood.clone(),
            chords: romans,
            bpm: t.bpm,
            swing: t.swing,
            eq_preset: self.cfg.eq_preset.clone(),
            seed: t.seed,
        });

        PlaybackSnapshot {
            is_playing: self.seq.is_playing,
            is_ducked: self.is_ducked,
            is_muted: self.is_muted,
            loop_track: self.seq.loop_track,
            mood: t.mood.clone(),
            key_label,
            time_signature: t.time_signature.as_str().to_string(),
            bpm: t.bpm,
            swing: t.swing,
            current_chord: self.seq.current_chord_symbol().to_string(),
            next_chord: self.seq.next_chord_symbol().to_string(),
            track_number: t.track_number,
            bar_index: self.seq.bar_index + 1,
            total_bars: t.total_bars,
            phase: self.seq.current_phase().as_str().to_string(),
            kit_label: DrumKitStyle::from_str(&t.kit_style).display_label().to_string(),
            keys_label: KeysTimbre::from_str(&t.keys_timbre).display_label().to_string(),
            lead_label: LeadTimbre::from_str(&t.lead_timbre).display_label().to_string(),
            comm_attenuated: self.comm_attenuated,
            paused_by_media: self.paused_by_media,
            vibe_seed,
            rewind_depth: self.seq.history.len(),
        }
    }

    pub fn visualizer_frame(&self) -> [f32; VISUALIZER_BINS] {
        self.dsp.visualizer_snapshot()
    }

    pub fn is_audible(&self) -> bool {
        self.seq.is_playing && !self.is_muted
    }

    pub fn oscilloscope_frame_ms(&self, window_ms: f32, bass_boost: f32) -> [f32; OSCILLOSCOPE_LEN] {
        self.dsp.oscilloscope_snapshot_ms(window_ms, bass_boost)
    }

    pub fn vibe_energy(&self) -> (f32, f32) {
        self.dsp.vibe_energy()
    }

    pub fn shake_signal(&self) -> super::shake::ShakeSignal {
        self.dsp.shake_signal()
    }

    pub fn vibe_music_context(&self) -> VibeMusicContext {
        let t = &self.seq.track;
        let chord = self.seq.current_chord_symbol();
        let lower = chord.to_ascii_lowercase();
        let chord_tension = if lower.contains("alt")
            || lower.contains("dim")
            || lower.contains("b9")
            || lower.contains("#9")
            || lower.contains("13")
        {
            0.88
        } else if lower.contains('7') && !lower.contains("maj") {
            0.66
        } else if lower.contains("m9") || lower.contains("min") || lower.contains('m') {
            0.40
        } else {
            0.16
        };
        let flow_progress = (self.seq.bar_index as f32 / t.total_bars.max(1) as f32).clamp(0.0, 1.0);
        VibeMusicContext {
            mood: t.mood.clone(),
            key_root: t.key_root.clone(),
            mode: t.mode.clone(),
            track_number: t.track_number,
            chord_tension,
            flow_progress,
            phase: self.seq.current_phase().as_str().to_string(),
        }
    }

    #[inline]
    pub fn render_stereo_frame(&mut self) -> (f32, f32) {
        // Drain pending keyboard typing events cleanly on the audio thread
        while let Ok(ev) = self.key_rx.try_recv() {
            if self.cfg.stems.typing.enabled {
                self.typing.trigger(ev.vk_code, ev.is_key_up);
            }
        }

        self.seq.tick_sample(
            &self.cfg,
            &mut self.piano,
            &mut self.bass,
            &mut self.guitar,
            &mut self.drums,
            &mut self.bridge_lpf_target,
        );
        if self.seq.take_recorder_arm_triggered() {
            if let Some(tx) = self.pending_recorder_tx.take() {
                self.recorder_tx = Some(tx);
                if let Some(ms_slot) = self.pending_started_ms.take() {
                    ms_slot.store(Local::now().timestamp_millis(), Ordering::Release);
                }
            }
        }
        self.dsp.set_bridge_lpf_target(self.bridge_lpf_target);

        let piano = if self.cfg.stems.piano.enabled || self.dsp.piano_gain.current() > 0.001 {
            self.piano.next_sample()
        } else {
            (0.0, 0.0)
        };
        let bass = if self.cfg.stems.bass.enabled || self.dsp.bass_gain.current() > 0.001 {
            self.bass.next_sample()
        } else {
            (0.0, 0.0)
        };
        let guitar = if self.cfg.stems.guitar.enabled || self.dsp.guitar_gain.current() > 0.001 {
            self.guitar.next_sample()
        } else {
            (0.0, 0.0)
        };
        let (dl, dr, kick_sc) =
            if self.cfg.stems.drums.enabled || self.dsp.drums_gain.current() > 0.001 {
                self.drums.next_sample()
            } else {
                (0.0, 0.0, 0.0)
            };

        let need_vinyl = self.cfg.stems.vinyl.enabled || self.dsp.vinyl_gain.current() > 0.001;
        let need_rain = self.cfg.stems.rain.enabled || self.dsp.rain_gain.current() > 0.001;
        let (vinyl, rain) = if self.seq.is_playing || self.dsp.play_gain.current() > 0.001 {
            self.ambience.next_sample(need_vinyl, need_rain)
        } else {
            ((0.0, 0.0), (0.0, 0.0))
        };

        let typing = if self.cfg.stems.typing.enabled || self.dsp.typing_gain.current() > 0.001 {
            self.typing.next_sample()
        } else {
            (0.0, 0.0)
        };

        let out = self.dsp.process_frame(
            piano,
            bass,
            guitar,
            (dl, dr),
            kick_sc,
            vinyl,
            rain,
            typing,
            self.sample_counter,
        );
        let (pull_h, push_h, mag_h) = self.toy_sfx.sync_control(&self.toy_sfx_ctrl);
        let (tx_l, tx_r) = self.toy_sfx.next_sample(pull_h, push_h, mag_h);
        let final_out = if (tx_l != 0.0 || tx_r != 0.0) && self.cfg.vibe.toy_sfx_enabled && !self.is_muted {
            let gain = self.cfg.vibe.toy_sfx_volume.clamp(0.0, 1.0)
                * self.cfg.master_volume.clamp(0.0, 1.0)
                * 1.15;
            (
                (out.0 + tx_l * gain).tanh(),
                (out.1 + tx_r * gain).tanh(),
            )
        } else {
            out
        };
        if let Some(ref tx) = self.recorder_tx {
            let _ = tx.try_send([out.0, out.1]);
        }
        self.sample_counter = self.sample_counter.wrapping_add(1);
        final_out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::unbounded;

    #[test]
    fn renders_five_seconds_finite_audio_with_clean_auto_mix_bridge() {
        let cfg = AppConfig::default();
        let (_tx, rx) = unbounded();
        let mut eng = AudioEngine::new(48000.0, cfg, rx);
        let mut peak = 0.0_f32;
        let mut non_zero = 0usize;

        for i in 0..(48000 * 5) {
            if i == 48000 * 2 {
                eng.next_track(None);
            }
            let (l, r) = eng.render_stereo_frame();
            assert!(l.is_finite() && r.is_finite(), "Non-finite sample at {i}");
            let m = l.abs().max(r.abs());
            peak = peak.max(m);
            if m > 0.001 {
                non_zero += 1;
            }
        }

        assert!(non_zero > 50000, "Rendered audio was unexpectedly silent ({non_zero} active samples)");
        assert!(peak <= 0.99, "Basic limiter allowed clipping peak {peak}");
    }

    #[test]
    fn shake_with_real_lofi_audio_engine_distinguishes_beats_from_ambience() {
        let measure_peak_shake = |mutate: fn(&mut AppConfig)| -> f32 {
            let mut cfg = AppConfig::default();
            cfg.master_volume = 0.85;
            cfg.stems.typing.enabled = false;
            mutate(&mut cfg);
            let (_tx, rx) = unbounded();
            let mut eng = AudioEngine::new(48000.0, cfg, rx);
            let mut max_weighted = 0.0_f32;
            for i in 0..(48000 * 6) {
                let _ = eng.render_stereo_frame();
                if i % 256 == 0 {
                    let sig = eng.shake_signal();
                    max_weighted = max_weighted.max(sig.weighted_energy);
                }
            }
            max_weighted
        };

        let full_beat = measure_peak_shake(|_| {});
        let ambience_only = measure_peak_shake(|c| {
            c.stems.piano.enabled = false;
            c.stems.bass.enabled = false;
            c.stems.guitar.enabled = false;
            c.stems.drums.enabled = false;
            c.stems.vinyl.enabled = true;
            c.stems.rain.enabled = true;
        });
        let keys_only = measure_peak_shake(|c| {
            c.stems.piano.enabled = true;
            c.stems.bass.enabled = false;
            c.stems.guitar.enabled = false;
            c.stems.drums.enabled = false;
            c.stems.vinyl.enabled = false;
            c.stems.rain.enabled = false;
        });

        assert!(
            full_beat > ambience_only * 2.5,
            "Full beat ({full_beat}) must shake far harder than vinyl+rain ({ambience_only})"
        );
        assert!(
            full_beat > keys_only,
            "Full beat ({full_beat}) must exceed keys-only ({keys_only})"
        );
        assert!(
            ambience_only < 0.25,
            "Vinyl+rain ambience must stay calm, got {ambience_only}"
        );
    }
}
