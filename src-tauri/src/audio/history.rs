use super::theory::ChordSpec;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const MAX_HISTORY_SNAPSHOTS: usize = 160; // ~5+ minutes of 2-bar snapshots at 76 BPM

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TimeSignature {
    FourFour,
    ThreeFour,
    SixEight,
}

impl Default for TimeSignature {
    fn default() -> Self {
        TimeSignature::FourFour
    }
}

impl TimeSignature {
    pub fn steps_per_bar(self) -> u32 {
        match self {
            TimeSignature::FourFour => 16,
            TimeSignature::ThreeFour | TimeSignature::SixEight => 12,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            TimeSignature::FourFour => "4/4",
            TimeSignature::ThreeFour => "3/4",
            TimeSignature::SixEight => "6/8",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrackSpec {
    pub track_number: u32,
    pub seed: u64,
    pub mood: String,
    pub key_root: String,
    pub mode: String,
    pub chords: Vec<ChordSpec>,
    pub bpm: f32,
    pub swing: f32,
    pub time_signature: TimeSignature,
    pub drum_pattern_id: usize,
    pub guitar_pattern_id: usize,
    pub total_bars: u32,
}

#[derive(Debug, Clone)]
pub struct PhraseSnapshot {
    pub track: TrackSpec,
    pub bar_index: u32,
    pub phrase_seed: u64,
}

/// Circular 5-minute phrase history stack for deterministic Rewind playback.
pub struct RewindHistory {
    entries: VecDeque<PhraseSnapshot>,
}

impl RewindHistory {
    pub fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(MAX_HISTORY_SNAPSHOTS + 4),
        }
    }

    pub fn push(&mut self, snap: PhraseSnapshot) {
        if let Some(last) = self.entries.back() {
            if last.track.track_number == snap.track.track_number && last.bar_index == snap.bar_index {
                return;
            }
        }
        if self.entries.len() >= MAX_HISTORY_SNAPSHOTS {
            self.entries.pop_front();
        }
        self.entries.push_back(snap);
    }

    pub fn pop_rewind(&mut self, steps_back: usize) -> Option<PhraseSnapshot> {
        if self.entries.len() <= 1 {
            return self.entries.front().cloned();
        }
        let drop_count = steps_back.min(self.entries.len().saturating_sub(1));
        for _ in 0..drop_count {
            self.entries.pop_back();
        }
        self.entries.back().cloned()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::theory::voice_lead_progression;

    #[test]
    fn rewind_history_restores_exact_prior_snapshot() {
        let mut hist = RewindHistory::new();
        let chords = voice_lead_progression("D", "minor", &["ii9".into(), "V13".into(), "Imaj9".into(), "vi9".into()]);
        for bar in (0..24).step_by(2) {
            hist.push(PhraseSnapshot {
                track: TrackSpec {
                    track_number: 1,
                    seed: 1000,
                    mood: "jazzy".into(),
                    key_root: "D".into(),
                    mode: "minor".into(),
                    chords: chords.clone(),
                    bpm: 76.0,
                    swing: 0.58,
                    time_signature: TimeSignature::FourFour,
                    drum_pattern_id: 0,
                    guitar_pattern_id: 1,
                    total_bars: 24,
                },
                bar_index: bar,
                phrase_seed: 5000 + bar as u64,
            });
        }
        let restored = hist.pop_rewind(4).expect("Should pop 4 snapshots back");
        assert_eq!(restored.bar_index, 14);
        assert_eq!(restored.phrase_seed, 5014);
    }

    #[test]
    fn time_signatures_map_steps_correctly() {
        assert_eq!(TimeSignature::FourFour.steps_per_bar(), 16);
        assert_eq!(TimeSignature::ThreeFour.steps_per_bar(), 12);
        assert_eq!(TimeSignature::SixEight.steps_per_bar(), 12);
    }
}
