use super::drum_sampler::AcousticDrumKit;
use super::history::{PhraseSnapshot, RewindHistory, TimeSignature, TrackSpec};
use super::radio::{build_track_spec, phase_for_bar, TrackPhase};
use super::voices::{GuitarBank, LofiBass, RhodesBank};
use crate::config::AppConfig;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[derive(Debug, Clone)]
enum ScheduledEvent {
    Piano { midi: u8, vel: f32, dur_secs: f32, pan: f32 },
    Bass { midi: u8, vel: f32, dur_secs: f32 },
    Guitar { midi: u8, vel: f32, pan: f32 },
    Kick { vel: f32 },
    Snare { vel: f32, is_rim: bool },
    Hat { vel: f32, open: bool, bright_shift: f32 },
    Ride { vel: f32 },
}

#[derive(Debug, Clone)]
struct QueuedEvent {
    delay_samples: u32,
    event: ScheduledEvent,
}

#[derive(Debug, Clone)]
pub struct PendingTrackChange {
    pub next_mood: Option<String>,
    pub force_new_track: bool,
    pub custom_track: Option<TrackSpec>,
}

/// Sample-accurate procedural lofi sequencer with multi-meter support, Loop Track, and 5-minute Rewind.
pub struct Sequencer {
    sr: f32,
    pub track: TrackSpec,
    pub bar_index: u32,
    step_in_bar: u32,
    samples_until_step: f32,
    phrase_rng: ChaCha8Rng,
    phrase_seed: u64,
    track_counter: u32,
    queue: Vec<QueuedEvent>,
    pub history: RewindHistory,
    pub pending_change: Option<PendingTrackChange>,
    pub bridge_bars_left: Option<u32>,
    pub loop_track: bool,
    pub is_playing: bool,
}

impl Sequencer {
    pub fn new(sr: f32, cfg: &AppConfig) -> Self {
        let initial_seed = 0x4C4F_4649_u64;
        let track = build_track_spec(1, initial_seed, cfg, None, None);
        let phrase_seed = initial_seed ^ 0xA5A5_1234;
        let mut seq = Self {
            sr,
            track,
            bar_index: 0,
            step_in_bar: 0,
            samples_until_step: 0.0,
            phrase_rng: ChaCha8Rng::seed_from_u64(phrase_seed),
            phrase_seed,
            track_counter: 1,
            queue: Vec::with_capacity(64),
            history: RewindHistory::new(),
            pending_change: None,
            bridge_bars_left: None,
            loop_track: cfg.loop_track,
            is_playing: true,
        };
        seq.record_snapshot();
        seq
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
    }

    pub fn current_phase(&self) -> TrackPhase {
        phase_for_bar(
            self.bar_index,
            self.track.total_bars,
            self.loop_track,
            self.bridge_bars_left,
        )
    }

    pub fn current_chord_symbol(&self) -> &str {
        if self.track.chords.is_empty() {
            return "Dm9";
        }
        let idx = (self.bar_index as usize) % self.track.chords.len();
        &self.track.chords[idx].symbol
    }

    pub fn next_chord_symbol(&self) -> &str {
        if self.track.chords.is_empty() {
            return "G13";
        }
        let idx = ((self.bar_index as usize) + 1) % self.track.chords.len();
        &self.track.chords[idx].symbol
    }

    fn record_snapshot(&mut self) {
        if self.bar_index % 2 == 0 {
            self.history.push(PhraseSnapshot {
                track: self.track.clone(),
                bar_index: self.bar_index,
                phrase_seed: self.phrase_seed,
            });
        }
    }

    pub fn request_next_track(&mut self, custom_track: Option<TrackSpec>) {
        self.pending_change = Some(PendingTrackChange {
            next_mood: None,
            force_new_track: true,
            custom_track,
        });
        if self.bridge_bars_left.is_none() {
            self.bridge_bars_left = Some(2);
        }
    }

    pub fn rewind_16_bars(&mut self) -> bool {
        if let Some(snap) = self.history.pop_rewind(4) {
            self.track = snap.track;
            self.bar_index = snap.bar_index;
            self.phrase_seed = snap.phrase_seed;
            self.phrase_rng = ChaCha8Rng::seed_from_u64(snap.phrase_seed);
            self.step_in_bar = 0;
            self.samples_until_step = 0.0;
            self.queue.clear();
            self.bridge_bars_left = None;
            self.pending_change = None;
            true
        } else {
            false
        }
    }

    #[inline]
    pub fn tick_sample(
        &mut self,
        cfg: &AppConfig,
        piano: &mut RhodesBank,
        bass: &mut LofiBass,
        guitar: &mut GuitarBank,
        drums: &mut AcousticDrumKit,
        bridge_lpf_target: &mut f32,
    ) {
        if !self.is_playing {
            return;
        }

        let mut i = 0;
        while i < self.queue.len() {
            if self.queue[i].delay_samples == 0 {
                let ev = self.queue.swap_remove(i).event;
                match ev {
                    ScheduledEvent::Piano { midi, vel, dur_secs, pan } => {
                        piano.trigger(midi, vel, dur_secs, pan);
                    }
                    ScheduledEvent::Bass { midi, vel, dur_secs } => {
                        bass.trigger(midi, vel, dur_secs);
                    }
                    ScheduledEvent::Guitar { midi, vel, pan } => {
                        guitar.pluck(midi, vel, pan);
                    }
                    ScheduledEvent::Kick { vel } => {
                        drums.trigger_kick(vel);
                    }
                    ScheduledEvent::Snare { vel, is_rim } => {
                        drums.trigger_snare(vel, is_rim);
                    }
                    ScheduledEvent::Hat { vel, open, bright_shift } => {
                        drums.trigger_hat(vel, open, bright_shift);
                    }
                    ScheduledEvent::Ride { vel } => {
                        drums.trigger_ride(vel);
                    }
                }
            } else {
                self.queue[i].delay_samples -= 1;
                i += 1;
            }
        }

        if self.samples_until_step <= 0.0 {
            self.schedule_current_step(cfg, bridge_lpf_target);
            self.advance_step(cfg);
        }
        self.samples_until_step -= 1.0;
    }

    pub fn advance_step(&mut self, cfg: &AppConfig) {
        let bpm = self.track.bpm.clamp(58.0, 96.0);
        let sixteenth_secs = 60.0 / bpm / 4.0;
        let swing = self.track.swing.clamp(0.50, 0.65);

        let pair_dur = sixteenth_secs * 2.0;
        let step_secs = if (self.step_in_bar % 2) == 0 {
            pair_dur * swing
        } else {
            pair_dur * (1.0 - swing)
        };
        self.samples_until_step = (step_secs * self.sr).max(64.0);

        let steps_per_bar = self.track.time_signature.steps_per_bar();
        self.step_in_bar += 1;
        if self.step_in_bar >= steps_per_bar {
            self.step_in_bar = 0;
            self.bar_index += 1;

            if let Some(left) = self.bridge_bars_left {
                if left <= 1 {
                    self.bridge_bars_left = None;
                    self.transition_to_next_track(cfg);
                    return;
                } else {
                    self.bridge_bars_left = Some(left - 1);
                }
            } else if self.bar_index >= self.track.total_bars {
                if self.loop_track {
                    // Loop current track seamlessly back to Bar 0 without resetting track identity.
                    self.bar_index = 0;
                    self.phrase_seed = self.track.seed ^ 0xA5A5_1234;
                    self.phrase_rng = ChaCha8Rng::seed_from_u64(self.phrase_seed);
                    self.record_snapshot();
                    return;
                } else {
                    self.transition_to_next_track(cfg);
                    return;
                }
            }

            if self.bar_index % 2 == 0 {
                self.phrase_seed = self.track.seed.wrapping_add((self.bar_index as u64) * 7919);
                self.phrase_rng = ChaCha8Rng::seed_from_u64(self.phrase_seed);
                self.record_snapshot();
            }
        }
    }

    fn transition_to_next_track(&mut self, cfg: &AppConfig) {
        self.track_counter += 1;
        let next_seed = self
            .track
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407 ^ self.track_counter as u64);

        if let Some(pending) = self.pending_change.take() {
            if let Some(custom) = pending.custom_track {
                self.track = custom;
                self.track.track_number = self.track_counter;
            } else {
                self.track = build_track_spec(self.track_counter, next_seed, cfg, None, None);
            }
        } else {
            self.track = build_track_spec(self.track_counter, next_seed, cfg, None, None);
        }

        self.bar_index = 0;
        self.step_in_bar = 0;
        self.phrase_seed = self.track.seed ^ 0xA5A5_1234;
        self.phrase_rng = ChaCha8Rng::seed_from_u64(self.phrase_seed);
        self.record_snapshot();
    }

    fn ms_to_samples(&self, ms: f32) -> u32 {
        ((ms.max(0.0) * 0.001) * self.sr).round() as u32
    }

    fn schedule_current_step(&mut self, _cfg: &AppConfig, bridge_lpf_target: &mut f32) {
        let step = self.step_in_bar;
        let phase = self.current_phase();
        let meter = self.track.time_signature;
        let bpm = self.track.bpm.clamp(58.0, 96.0);
        let beat_secs = 60.0 / bpm;

        *bridge_lpf_target = match phase {
            TrackPhase::OutroBridge => {
                if let Some(left) = self.bridge_bars_left {
                    if left <= 1 { 1500.0 } else { 3200.0 }
                } else {
                    2100.0
                }
            }
            TrackPhase::Intro => 6600.0,
            _ => 18000.0,
        };

        let chord_idx = if self.track.chords.is_empty() {
            0
        } else {
            (self.bar_index as usize) % self.track.chords.len()
        };
        let chord = self.track.chords[chord_idx].clone();
        let next_chord = if self.track.chords.is_empty() {
            chord.clone()
        } else {
            self.track.chords[(chord_idx + 1) % self.track.chords.len()].clone()
        };

        // 1. Rhodes EP: staggered chord roll + occasional gentle upper-register melody motif
        let sync_chord_step = if meter == TimeSignature::FourFour { 10 } else { 8 };
        let play_chord = step == 0 || (step == sync_chord_step && phase == TrackPhase::Variation && self.phrase_rng.gen_bool(0.35));

        if play_chord {
            let base_vel = if step == 0 {
                self.phrase_rng.gen_range(0.58..0.72)
            } else {
                self.phrase_rng.gen_range(0.38..0.50)
            };
            let dur = if step == 0 {
                beat_secs * if meter == TimeSignature::FourFour { 3.6 } else { 2.7 }
            } else {
                beat_secs * 1.3
            };
            let mut accum_ms = 0.0_f32;
            for (voice_i, &midi) in chord.voicing.iter().enumerate() {
                if voice_i > 0 {
                    accum_ms += self.phrase_rng.gen_range(13.0..26.0);
                }
                let ext_taper = 1.0 - (voice_i as f32 * 0.07);
                let jitter = self.phrase_rng.gen_range(-0.04..0.04);
                let pan = -0.22 + (voice_i as f32) * 0.14;
                self.queue.push(QueuedEvent {
                    delay_samples: self.ms_to_samples(accum_ms),
                    event: ScheduledEvent::Piano {
                        midi,
                        vel: (base_vel * ext_taper + jitter).clamp(0.22, 0.88),
                        dur_secs: dur,
                        pan,
                    },
                });
            }
        } else if phase == TrackPhase::Variation && (step == 6 || step == 10 || step == 14) && self.phrase_rng.gen_bool(0.28) {
            // Subtle Rhodes color melody note drawn from active jazz extension
            let idx = self.phrase_rng.gen_range(1..chord.voicing.len().max(2));
            if let Some(&note) = chord.voicing.get(idx) {
                let delay_ms = self.phrase_rng.gen_range(4.0..12.0);
                let vel = self.phrase_rng.gen_range(0.32..0.46);
                self.queue.push(QueuedEvent {
                    delay_samples: self.ms_to_samples(delay_ms),
                    event: ScheduledEvent::Piano {
                        midi: note + 12,
                        vel,
                        dur_secs: beat_secs * 0.85,
                        pan: 0.16,
                    },
                });
            }
        }

        // 2. Plucked Bass: root, fifth, octave walkups, and beat-4 ghost pickups
        if phase != TrackPhase::OutroBridge || step == 0 {
            let mid_step = if meter == TimeSignature::FourFour { 8 } else { 6 };
            let last_step = meter.steps_per_bar() - 1;
            if step == 0 {
                let delay_ms = self.phrase_rng.gen_range(0.0..5.0);
                let vel = self.phrase_rng.gen_range(0.76..0.88);
                self.queue.push(QueuedEvent {
                    delay_samples: self.ms_to_samples(delay_ms),
                    event: ScheduledEvent::Bass {
                        midi: chord.bass_root,
                        vel,
                        dur_secs: beat_secs * 1.75,
                    },
                });
            } else if step == mid_step - 1 && self.phrase_rng.gen_bool(0.60) {
                self.queue.push(QueuedEvent {
                    delay_samples: 0,
                    event: ScheduledEvent::Bass {
                        midi: chord.bass_root + 5,
                        vel: 0.25,
                        dur_secs: beat_secs * 0.28,
                    },
                });
            } else if step == mid_step && phase != TrackPhase::Intro {
                let note = if self.phrase_rng.gen_bool(0.45) {
                    chord.bass_fifth
                } else if phase == TrackPhase::Variation && self.phrase_rng.gen_bool(0.3) {
                    chord.bass_root + 12
                } else {
                    chord.bass_root
                };
                let delay_ms = self.phrase_rng.gen_range(0.0..7.0);
                let vel = self.phrase_rng.gen_range(0.58..0.72);
                self.queue.push(QueuedEvent {
                    delay_samples: self.ms_to_samples(delay_ms),
                    event: ScheduledEvent::Bass {
                        midi: note,
                        vel,
                        dur_secs: beat_secs * 1.25,
                    },
                });
            } else if step == last_step && phase != TrackPhase::Intro && self.phrase_rng.gen_bool(0.55) {
                let approach = if next_chord.bass_root > 37 {
                    next_chord.bass_root - 1
                } else {
                    next_chord.bass_root + 2
                };
                self.queue.push(QueuedEvent {
                    delay_samples: 0,
                    event: ScheduledEvent::Bass {
                        midi: approach,
                        vel: 0.25,
                        dur_secs: beat_secs * 0.26,
                    },
                });
            }
        }

        // 3. Clean Jazz Guitar: 6 pattern styles adapted cleanly for 4/4, 3/4, and 6/8
        if phase != TrackPhase::Intro || step == 6 {
            let pat = self.track.guitar_pattern_id % 6;
            let strum_now = match meter {
                TimeSignature::FourFour => {
                    (pat == 0 && step == 6)
                        || (pat == 1 && (step == 3 || step == 10))
                        || (pat == 2 && step == 12)
                        || (pat == 3 && step == 6 && self.bar_index % 2 == 1)
                        || (pat == 4 && (step == 2 || step == 11))
                        || (pat == 5 && (step == 6 || step == 14))
                }
                _ => (pat % 2 == 0 && step == 4) || (pat % 2 == 1 && (step == 3 || step == 9)),
            };

            if strum_now && self.phrase_rng.gen_bool(0.75) {
                let mut accum_ms = 8.0_f32;
                let note_count = if phase == TrackPhase::Variation { 3 } else { 2 };
                for (i, &midi) in chord.voicing.iter().skip(1).take(note_count).enumerate() {
                    if i > 0 {
                        accum_ms += self.phrase_rng.gen_range(18.0..30.0);
                    }
                    self.queue.push(QueuedEvent {
                        delay_samples: self.ms_to_samples(accum_ms),
                        event: ScheduledEvent::Guitar {
                            midi: midi + if i == 2 { 12 } else { 0 },
                            vel: self.phrase_rng.gen_range(0.42..0.62) * (1.0 - i as f32 * 0.09),
                            pan: 0.22 - i as f32 * 0.12,
                        },
                    });
                }
            } else if phase == TrackPhase::Variation && step + 2 == meter.steps_per_bar() && self.phrase_rng.gen_bool(0.42) {
                if let Some(&top) = chord.voicing.last() {
                    let delay_ms = self.phrase_rng.gen_range(2.0..11.0);
                    let vel = self.phrase_rng.gen_range(0.35..0.52);
                    self.queue.push(QueuedEvent {
                        delay_samples: self.ms_to_samples(delay_ms),
                        event: ScheduledEvent::Guitar {
                            midi: top + 12,
                            vel,
                            pan: 0.28,
                        },
                    });
                }
            }
        }

        // 4. Acoustic Lofi Drum Kit (multi-meter & 8 distinct grooves, Dilla snare drag, zero 808 distortion)
        if phase == TrackPhase::Breakdown || phase == TrackPhase::OutroBridge {
            if phase == TrackPhase::Breakdown && (step + 4 == meter.steps_per_bar() || step + 2 == meter.steps_per_bar()) && self.phrase_rng.gen_bool(0.60) {
                let delay_ms = self.phrase_rng.gen_range(12.0..18.0);
                self.queue.push(QueuedEvent {
                    delay_samples: self.ms_to_samples(delay_ms),
                    event: ScheduledEvent::Snare { vel: 0.36, is_rim: true },
                });
            }
            return;
        }

        let pat = self.track.drum_pattern_id % 8;
        match meter {
            TimeSignature::ThreeFour => {
                // 3/4 Jazz Waltz (12 steps = three beats x 4 sixteenths): kick on 1, ride on 1-2-3, rimshot on 2 & 3
                if step == 0 || (step == 10 && self.phrase_rng.gen_bool(0.35)) {
                    self.queue.push(QueuedEvent {
                        delay_samples: 0,
                        event: ScheduledEvent::Kick { vel: if step == 0 { 0.86 } else { 0.56 } },
                    });
                }
                if step == 4 || (step == 8 && phase != TrackPhase::Intro) {
                    let drag = self.phrase_rng.gen_range(12.0..20.0);
                    self.queue.push(QueuedEvent {
                        delay_samples: self.ms_to_samples(drag),
                        event: ScheduledEvent::Snare {
                            vel: if step == 4 { 0.72 } else { 0.45 },
                            is_rim: step == 8 || phase == TrackPhase::Intro,
                        },
                    });
                }
                if step % 4 == 0 || step == 6 {
                    let drift = self.phrase_rng.gen_range(0.0..10.0);
                    if step % 4 == 0 {
                        self.queue.push(QueuedEvent {
                            delay_samples: self.ms_to_samples(drift),
                            event: ScheduledEvent::Ride { vel: if step == 0 { 0.68 } else { 0.52 } },
                        });
                    } else {
                        self.queue.push(QueuedEvent {
                            delay_samples: self.ms_to_samples(drift),
                            event: ScheduledEvent::Hat { vel: 0.32, open: false, bright_shift: -0.2 },
                        });
                    }
                }
            }
            TimeSignature::SixEight => {
                // 6/8 Lofi Sway (12 steps = two dotted-quarter pulses: beat 1 at 0, beat 2 at 6)
                if step == 0 || (step == 10 && self.phrase_rng.gen_bool(0.45)) || (step == 4 && pat % 2 == 1) {
                    self.queue.push(QueuedEvent {
                        delay_samples: 0,
                        event: ScheduledEvent::Kick { vel: if step == 0 { 0.88 } else { 0.62 } },
                    });
                }
                if step == 6 {
                    let drag = self.phrase_rng.gen_range(12.0..21.0);
                    self.queue.push(QueuedEvent {
                        delay_samples: self.ms_to_samples(drag),
                        event: ScheduledEvent::Snare { vel: 0.78, is_rim: phase == TrackPhase::Intro },
                    });
                }
                if step % 2 == 0 {
                    let drift = self.phrase_rng.gen_range(0.0..12.0);
                    let vel = if step == 0 || step == 6 { 0.70 } else { 0.30 };
                    self.queue.push(QueuedEvent {
                        delay_samples: self.ms_to_samples(drift),
                        event: ScheduledEvent::Hat {
                            vel,
                            open: step == 10 && self.phrase_rng.gen_bool(0.30),
                            bright_shift: self.phrase_rng.gen_range(-0.6..0.6),
                        },
                    });
                }
            }
            TimeSignature::FourFour => {
                let kick_hit = match pat {
                    0 => matches!(step, 0 | 6 | 10),
                    1 => matches!(step, 0 | 7 | 10),
                    2 => matches!(step, 0 | 3 | 10),
                    3 => matches!(step, 0 | 6 | 11),
                    4 => matches!(step, 0 | 10 | 14),
                    5 => matches!(step, 0 | 3 | 7 | 10),
                    6 => matches!(step, 0 | 8 | 11),
                    _ => matches!(step, 0 | 6 | 9),
                };
                if kick_hit && (phase != TrackPhase::Intro || step == 0) {
                    let offset_ms = if step == 0 || step == 7 || step == 11 {
                        0.0
                    } else {
                        self.phrase_rng.gen_range(0.0..5.0)
                    };
                    let vel = if step == 0 {
                        self.phrase_rng.gen_range(0.84..0.95)
                    } else {
                        self.phrase_rng.gen_range(0.60..0.76)
                    };
                    self.queue.push(QueuedEvent {
                        delay_samples: self.ms_to_samples(offset_ms),
                        event: ScheduledEvent::Kick { vel },
                    });
                }

                if step == 4 || step == 12 {
                    let drag_ms = self.phrase_rng.gen_range(12.0..22.0);
                    let is_rim = phase == TrackPhase::Intro || (pat == 2 && step == 4) || (pat == 6 && step == 4);
                    let vel = self.phrase_rng.gen_range(0.72..0.88);
                    self.queue.push(QueuedEvent {
                        delay_samples: self.ms_to_samples(drag_ms),
                        event: ScheduledEvent::Snare { vel, is_rim },
                    });
                } else if (step == 15 || (pat >= 4 && step == 9)) && phase == TrackPhase::Variation && self.phrase_rng.gen_bool(0.34) {
                    let delay_ms = self.phrase_rng.gen_range(10.0..16.0);
                    self.queue.push(QueuedEvent {
                        delay_samples: self.ms_to_samples(delay_ms),
                        event: ScheduledEvent::Snare { vel: 0.28, is_rim: true },
                    });
                }

                if phase != TrackPhase::Intro || (step % 4 == 0) {
                    let is_down_8th = step % 2 == 0;
                    let play_hat = is_down_8th || (phase == TrackPhase::Variation && self.phrase_rng.gen_bool(0.45));
                    if play_hat {
                        let is_quarter = step % 4 == 0;
                        let vel = if is_quarter {
                            self.phrase_rng.gen_range(0.65..0.80)
                        } else if is_down_8th {
                            self.phrase_rng.gen_range(0.28..0.44)
                        } else {
                            self.phrase_rng.gen_range(0.20..0.34)
                        };
                        let drift_ms = self.phrase_rng.gen_range(0.0..16.0);
                        let open = step == 14 && self.phrase_rng.gen_bool(0.35);
                        let bright_shift = self.phrase_rng.gen_range(-1.0..1.0);
                        if pat == 7 && is_quarter && self.phrase_rng.gen_bool(0.4) {
                            self.queue.push(QueuedEvent {
                                delay_samples: self.ms_to_samples(drift_ms),
                                event: ScheduledEvent::Ride { vel: vel * 0.85 },
                            });
                        } else {
                            self.queue.push(QueuedEvent {
                                delay_samples: self.ms_to_samples(drift_ms),
                                event: ScheduledEvent::Hat { vel, open, bright_shift },
                            });
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_track_wraps_seamlessly_to_bar_zero_on_same_track() {
        let mut cfg = AppConfig::default();
        cfg.loop_track = true;
        let mut seq = Sequencer::new(48000.0, &cfg);
        let original_seed = seq.track.seed;
        let original_num = seq.track.track_number;
        seq.bar_index = seq.track.total_bars - 1;
        seq.step_in_bar = seq.track.time_signature.steps_per_bar() - 1;

        seq.advance_step(&cfg);
        assert_eq!(seq.bar_index, 0);
        assert_eq!(seq.track.seed, original_seed);
        assert_eq!(seq.track.track_number, original_num);
    }
}
