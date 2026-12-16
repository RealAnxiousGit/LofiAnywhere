use super::history::{TimeSignature, TrackSpec};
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

pub fn phase_for_bar(bar: u32, total_bars: u32, loop_track: bool, bridge_bars_left: Option<u32>) -> TrackPhase {
    if bridge_bars_left.is_some() {
        return TrackPhase::OutroBridge;
    }
    if !loop_track && bar + 2 >= total_bars {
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

/// Builds a procedural TrackSpec rotating drum kits, keys/lead timbres, progressions, and odd/triple meters.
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
        let base_bpm = override_bpm.unwrap_or(cfg.bpm);
        let track_bpm = if track_number <= 1 {
            base_bpm
        } else {
            (base_bpm + rng.gen_range(-3.0..=3.0)).round().clamp(58.0, 96.0)
        };
        (
            (*r).to_string(),
            (*m).to_string(),
            romans,
            track_bpm,
            override_swing.unwrap_or(cfg.swing),
        )
    };

    let time_signature = if track_number <= 1 || cfg.mood == "custom" {
        TimeSignature::FourFour
    } else {
        let roll: f32 = rng.gen();
        if roll < 0.68 {
            TimeSignature::FourFour
        } else if roll < 0.81 {
            TimeSignature::ThreeFour
        } else if roll < 0.90 {
            TimeSignature::SixEight
        } else if roll < 0.96 {
            TimeSignature::FiveFour
        } else {
            TimeSignature::SevenEight
        }
    };

    // Select drum kit and melodic timbres coherently with track mood and seed
    let kit_style = if track_number <= 1 {
        "acoustic".to_string()
    } else {
        let r: f32 = rng.gen();
        match cfg.mood.as_str() {
            "late_night" => {
                if r < 0.50 { "brushed" } else if r < 0.80 { "acoustic" } else { "boombap" }
            }
            "melancholic" => {
                if r < 0.45 { "boombap" } else if r < 0.80 { "acoustic" } else { "brushed" }
            }
            _ => {
                if r < 0.40 { "acoustic" } else if r < 0.72 { "brushed" } else { "boombap" }
            }
        }
        .to_string()
    };

    let keys_timbre = if track_number <= 1 {
        "rhodes".to_string()
    } else {
        match rng.gen_range(0..3) {
            0 => "rhodes",
            1 => "wurlitzer",
            _ => "felt_piano",
        }
        .to_string()
    };

    let lead_timbre = if track_number <= 1 {
        "guitar".to_string()
    } else {
        match rng.gen_range(0..3) {
            0 => "guitar",
            1 => "tape_pad",
            _ => "flute",
        }
        .to_string()
    };

    let chords = voice_lead_progression(&key_root, &mode, &romans);
    let drum_pattern_id = rng.gen_range(0..8);
    let guitar_pattern_id = rng.gen_range(0..6);
    let perc_pattern_id = rng.gen_range(0..6);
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
        time_signature,
        drum_pattern_id,
        guitar_pattern_id,
        perc_pattern_id,
        kit_style,
        keys_timbre,
        lead_timbre,
        total_bars,
    }
}
