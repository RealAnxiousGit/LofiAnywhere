use super::history::TrackSpec;
use super::theory::{mood_progression_bank, voice_lead_progression};
use crate::config::AppConfig;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackPhase {
    Intro,
    Groove,
    Breakdown,
    Variation,
    OutroBridge,
}

impl TrackPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            TrackPhase::Intro => "Intro",
            TrackPhase::Groove => "Groove",
            TrackPhase::Breakdown => "Breakdown",
            TrackPhase::Variation => "Variation",
            TrackPhase::OutroBridge => "Bridge",
        }
    }
}

pub fn phase_for_bar(bar: u32, total_bars: u32, lock_vibe: bool, bridge_bars_left: Option<u32>) -> TrackPhase {
    if bridge_bars_left.is_some() {
        return TrackPhase::OutroBridge;
    }
    if !lock_vibe && bar + 2 >= total_bars {
        return TrackPhase::OutroBridge;
    }
    let bar_in_cycle = bar % total_bars.max(16);
    if bar < 4 {
        TrackPhase::Intro
    } else if bar_in_cycle == 12 || bar_in_cycle == 24 {
        TrackPhase::Breakdown
    } else if bar_in_cycle >= 13 {
        TrackPhase::Variation
    } else {
        TrackPhase::Groove
    }
}

/// Builds a fresh procedural TrackSpec from mood/custom config and deterministic seed.
pub fn build_track_spec(
    track_number: u32,
    seed: u64,
    cfg: &AppConfig,
    override_bpm: Option<f32>,
    override_swing: Option<f32>,
) -> TrackSpec {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let (key_root, mode, romans, bpm, swing) = if cfg.mood == "custom" {
        (
            cfg.custom_progression.root.clone(),
            cfg.custom_progression.mode.clone(),
            cfg.custom_progression.chords.clone(),
            override_bpm.unwrap_or(cfg.bpm),
            override_swing.unwrap_or(cfg.swing),
        )
    } else {
        let bank = mood_progression_bank(&cfg.mood);
        let idx = rng.gen_range(0..bank.len());
        let (r, m, prog) = &bank[idx];
        let romans: Vec<String> = prog.iter().map(|s| (*s).to_string()).collect();
        // Gently nudge BPM within +/-3 BPM of user preference on auto-mixed tracks
        let base_bpm = override_bpm.unwrap_or(cfg.bpm);
        let track_bpm = if track_number <= 1 {
            base_bpm
        } else {
            (base_bpm + rng.gen_range(-2.0..=2.0)).round().clamp(60.0, 94.0)
        };
        (
            (*r).to_string(),
            (*m).to_string(),
            romans,
            track_bpm,
            override_swing.unwrap_or(cfg.swing),
        )
    };

    let chords = voice_lead_progression(&key_root, &mode, &romans);
    let drum_pattern_id = rng.gen_range(0..4);
    let guitar_pattern_id = rng.gen_range(0..4);
    let total_bars = if rng.gen_bool(0.5) { 24 } else { 32 };

    TrackSpec {
        track_number,
        seed,
        mood: cfg.mood.clone(),
        key_root,
        mode,
        chords,
        bpm,
        swing,
        drum_pattern_id,
        guitar_pattern_id,
        total_bars,
    }
}
