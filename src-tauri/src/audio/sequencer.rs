use super::history::{PhraseSnapshot, RewindHistory, TrackSpec};
use super::radio::{build_track_spec, phase_for_bar, TrackPhase};
use super::voices::{DrumKit, GuitarBank, LofiBass, RhodesBank};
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

/// Sample-accurate procedural lofi sequencer with Dilla groove, Auto-Mix bridges, and 5-minute rewind.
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
    pub lock_vibe: bool,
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
            lock_vibe: cfg.lock_vibe,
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
            self.lock_vibe,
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
            // Smooth 2-bar bridge starting on the very next bar downbeat.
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

    /// Advances sequencer by 1 audio sample, firing any due events into the instrument bank.
    #[inline]
    pub fn tick_sample(
        &mut self,
        cfg: &AppConfig,
        piano: &mut RhodesBank,
        bass: &mut LofiBass,
        guitar: &mut GuitarBank,
        drums: &mut DrumKit,
        bridge_lpf_target: &mut f32,
    ) {
        if !self.is_playing {
            return;
        }

        // Dispatch sample-accurate delayed micro-timing events (strum, Dilla snare drag, pickups)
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

    fn advance_step(&mut self, cfg: &AppConfig) {
        let bpm = self.track.bpm.clamp(58.0, 96.0);
        let sixteenth_secs = 60.0 / bpm / 4.0;
        let swing = self.track.swing.clamp(0.50, 0.65);

        // Apply swing ratio on alternating 16th-note pairs (0.50 = straight, 0.62 = heavy swing)
        let pair_dur = sixteenth_secs * 2.0;
        let step_secs = if (self.step_in_bar % 2) == 0 {
            pair_dur * swing
        } else {
            pair_dur * (1.0 - swing)
        };
        self.samples_until_step = (step_secs * self.sr).max(64.0);

        self.step_in_bar += 1;
        if self.step_in_bar >= 16 {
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
            } else if !self.lock_vibe && self.bar_index >= self.track.total_bars {
                self.transition_to_next_track(cfg);
                return;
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
        let bpm = self.track.bpm.clamp(58.0, 96.0);
        let beat_secs = 60.0 / bpm;

        // Smooth bridge low-pass sweep when transitioning between tracks
        *bridge_lpf_target = match phase {
            TrackPhase::OutroBridge => {
                if let Some(left) = self.bridge_bars_left {
                    if left <= 1 { 1500.0 } else { 3200.0 }
                } else {
                    2100.0
                }
            }
            TrackPhase::Intro => 6400.0,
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

        // 1. Rhodes Electric Piano: staggered upward chord roll (12ms-28ms) with upper-extension velocity taper
        let play_chord_on_step = match step {
            0 => true,
            10 if phase == TrackPhase::Variation && self.phrase_rng.gen_bool(0.35) => true,
            _ => false,
        };

        if play_chord_on_step {
            let base_vel = if step == 0 {
                self.phrase_rng.gen_range(0.58..0.72)
            } else {
                self.phrase_rng.gen_range(0.38..0.50)
            };
            let dur = if step == 0 { beat_secs * 3.6 } else { beat_secs * 1.4 };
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
        }

        // 2. Bass: root + fifth + low-velocity beat-4 ghost pickup (lofi-audio-craft rule)
        if phase != TrackPhase::OutroBridge || step == 0 {
            match step {
                0 => {
                    let delay_ms = self.phrase_rng.gen_range(0.0..5.0);
                    let vel = self.phrase_rng.gen_range(0.76..0.88);
                    self.queue.push(QueuedEvent {
                        delay_samples: self.ms_to_samples(delay_ms),
                        event: ScheduledEvent::Bass {
                            midi: chord.bass_root,
                            vel,
                            dur_secs: beat_secs * 1.85,
                        },
                    });
                }
                7 if self.phrase_rng.gen_bool(0.65) => {
                    // Ghost pickup before beat 3
                    self.queue.push(QueuedEvent {
                        delay_samples: 0,
                        event: ScheduledEvent::Bass {
                            midi: chord.bass_root + 5,
                            vel: 0.25,
                            dur_secs: beat_secs * 0.30,
                        },
                    });
                }
                8 if phase != TrackPhase::Intro => {
                    let note = if self.phrase_rng.gen_bool(0.45) {
                        chord.bass_fifth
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
                            dur_secs: beat_secs * 1.4,
                        },
                    });
                }
                15 if phase != TrackPhase::Intro && self.phrase_rng.gen_bool(0.55) => {
                    // Chromatic/scale ghost pickup into next bar root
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
                            dur_secs: beat_secs * 0.28,
                        },
                    });
                }
                _ => {}
            }
        }

        // 3. Clean Jazz Guitar: sparse staggered plucks & color top-note melodies
        if phase != TrackPhase::Intro || step == 6 {
            let pat = self.track.guitar_pattern_id % 4;
            let strum_now = (pat == 0 && step == 6)
                || (pat == 1 && (step == 3 || step == 10))
                || (pat == 2 && step == 12)
                || (pat == 3 && step == 6 && self.bar_index % 2 == 1);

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
            } else if phase == TrackPhase::Variation && (step == 11 || step == 14) && self.phrase_rng.gen_bool(0.45) {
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

        // 4. Dusty Lofi Drums (no 4-on-the-floor; Dilla snare drag +12..22ms; early pickups -5..-10ms)
        if phase == TrackPhase::Breakdown || phase == TrackPhase::OutroBridge {
            // Breakdown / Bridge drops out full drums except light rim pickup at end of bar
            if phase == TrackPhase::Breakdown && (step == 12 || step == 14) && self.phrase_rng.gen_bool(0.65) {
                let delay_ms = self.phrase_rng.gen_range(12.0..18.0);
                self.queue.push(QueuedEvent {
                    delay_samples: self.ms_to_samples(delay_ms),
                    event: ScheduledEvent::Snare { vel: 0.36, is_rim: true },
                });
            }
            return;
        }

        let drum_pat = self.track.drum_pattern_id % 4;
        // Kick pattern (syncopated boom-bap, never 4-on-the-floor)
        let kick_hit = match drum_pat {
            0 => matches!(step, 0 | 6 | 10),
            1 => matches!(step, 0 | 7 | 10),
            2 => matches!(step, 0 | 3 | 10),
            _ => matches!(step, 0 | 6 | 11),
        };
        if kick_hit && (phase != TrackPhase::Intro || step == 0) {
            // Early pickup feel on step 7/11; gentle jitter elsewhere
            let offset_ms = if step == 7 || step == 11 {
                0.0 // already early relative to beat 3/4, keep tight
            } else if step == 0 {
                0.0
            } else {
                self.phrase_rng.gen_range(0.0..5.0)
            };
            let vel = if step == 0 {
                self.phrase_rng.gen_range(0.84..0.96)
            } else {
                self.phrase_rng.gen_range(0.62..0.78)
            };
            self.queue.push(QueuedEvent {
                delay_samples: self.ms_to_samples(offset_ms),
                event: ScheduledEvent::Kick { vel },
            });
        }

        // Snare / Rimshot on beats 2 (step 4) and 4 (step 12) dragged LATE by +12..22ms (Dilla pocket)
        if step == 4 || step == 12 {
            let drag_ms = self.phrase_rng.gen_range(12.0..22.0);
            let is_rim = phase == TrackPhase::Intro || (drum_pat == 2 && step == 4);
            let vel = self.phrase_rng.gen_range(0.68..0.85);
            self.queue.push(QueuedEvent {
                delay_samples: self.ms_to_samples(drag_ms),
                event: ScheduledEvent::Snare { vel, is_rim },
            });
        } else if step == 15 && phase == TrackPhase::Variation && self.phrase_rng.gen_bool(0.32) {
            // Occasional subtle ghost snare fill before next bar
            let delay_ms = self.phrase_rng.gen_range(10.0..16.0);
            self.queue.push(QueuedEvent {
                delay_samples: self.ms_to_samples(delay_ms),
                event: ScheduledEvent::Snare { vel: 0.28, is_rim: true },
            });
        }

        // Drunk Hi-Hats: strong 8th downbeats (0.65-0.80) + ghost offbeats (0.20-0.38) with +/-8ms jitter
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
                // Delay 0..16ms simulates +/-8ms drift relative to +8ms nominal center
                let drift_ms = self.phrase_rng.gen_range(0.0..16.0);
                let open = step == 14 && self.phrase_rng.gen_bool(0.35);
                let bright_shift = self.phrase_rng.gen_range(-1.0..1.0);
                self.queue.push(QueuedEvent {
                    delay_samples: self.ms_to_samples(drift_ms),
                    event: ScheduledEvent::Hat { vel, open, bright_shift },
                });
            }
        }
    }
}
