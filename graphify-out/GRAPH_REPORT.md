# Graph Report - LofiAnywhere  (2026-12-15)

## Corpus Check
- 63 files · ~55,579 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 3 file(s) not represented in the graph (top: (none) 1, .ico 1, .nsh 1)

## Summary
- 673 nodes · 1357 edges · 19 communities (16 shown, 3 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 51 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Module Cluster 0
- Module Cluster 1
- Module Cluster 2
- Module Cluster 3
- Module Cluster 4
- Module Cluster 5
- Module Cluster 6
- Module Cluster 7
- Module Cluster 8
- Module Cluster 9
- Module Cluster 10
- Module Cluster 11
- Module Cluster 12
- Module Cluster 13
- Module Cluster 14
- Module Cluster 15
- Module Cluster 16
- Module Cluster 18

## God Nodes (most connected - your core abstractions)
1. `AudioHost` - 53 edges
2. `AudioEngine` - 32 edges
3. `Sequencer` - 21 edges
4. `AcousticDrumKit` - 17 edges
5. `Biquad` - 17 edges
6. `MasterDsp` - 16 edges
7. `FilterKind` - 15 edges
8. `compilerOptions` - 15 edges
9. `AppControlState` - 14 edges
10. `DrumId` - 13 edges

## Surprising Connections (you probably didn't know these)
- `build_track_spec()` --calls--> `mood_progression_bank()`  [INFERRED]
  src-tauri/src/audio/radio.rs → src-tauri/src/audio/theory.rs
- `build_track_spec()` --calls--> `voice_lead_progression()`  [INFERRED]
  src-tauri/src/audio/radio.rs → src-tauri/src/audio/theory.rs
- `apply_vibe_seed()` --calls--> `build_track_spec()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/audio/radio.rs
- `set_custom_progression()` --calls--> `build_track_spec()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/audio/radio.rs
- `prepare_session_export()` --calls--> `build_default_export_path()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/audio/recorder.rs

## Import Cycles
- 2-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 2-file cycle: `src-tauri/src/audio/mod.rs -> src-tauri/src/audio/output.rs -> src-tauri/src/audio/mod.rs`
- 2-file cycle: `src-tauri/src/audio/mod.rs -> src-tauri/src/audio/recorder.rs -> src-tauri/src/audio/mod.rs`
- 2-file cycle: `src-tauri/src/audio/dsp.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/dsp.rs`
- 3-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 3-file cycle: `src-tauri/src/audio/mod.rs -> src-tauri/src/config.rs -> src-tauri/src/lib.rs -> src-tauri/src/audio/mod.rs`
- 3-file cycle: `src-tauri/src/commands.rs -> src-tauri/src/config.rs -> src-tauri/src/lib.rs -> src-tauri/src/commands.rs`
- 3-file cycle: `src-tauri/src/config.rs -> src-tauri/src/lib.rs -> src-tauri/src/tray.rs -> src-tauri/src/config.rs`
- 3-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/sequencer.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 3-file cycle: `src-tauri/src/audio/dsp.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs -> src-tauri/src/audio/dsp.rs`
- 3-file cycle: `src-tauri/src/audio/drum_sampler.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs -> src-tauri/src/audio/drum_sampler.rs`
- 3-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/history.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 3-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/output.rs -> src-tauri/src/audio/engine.rs`
- 3-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/voices.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/mod.rs -> src-tauri/src/config.rs -> src-tauri/src/lib.rs -> src-tauri/src/hotkeys.rs -> src-tauri/src/audio/mod.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/history.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/radio.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/voices.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/output.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/radio.rs -> src-tauri/src/audio/history.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`

## Communities (19 total, 3 thin omitted)

### Community 0 - "Module Cluster 0"
Cohesion: 0.06
Nodes (55): react, api, EQ_PRESETS, previewState, App(), formatElapsed(), MainTab, CassetteMark() (+47 more)

### Community 1 - "Module Cluster 1"
Cohesion: 0.05
Nodes (35): AudioEngine, PlaybackSnapshot, renders_five_seconds_finite_audio_with_clean_auto_mix_bridge(), MAX_HISTORY_SNAPSHOTS, PhraseSnapshot, rewind_history_restores_exact_prior_snapshot(), RewindHistory, build_candidate_voicings() (+27 more)

### Community 2 - "Module Cluster 2"
Cohesion: 0.09
Nodes (47): AudioHost, apply_vibe_seed(), cancel_session_export(), finish_session_export(), get_initial_state(), get_playback_snapshot(), get_recording_status(), get_vibe_frame() (+39 more)

### Community 3 - "Module Cluster 3"
Cohesion: 0.06
Nodes (26): dispatch_action(), HotkeyAction, LoopTrack, Mute, NextTrack, PlayPause, QuickDuck, Rewind (+18 more)

### Community 4 - "Module Cluster 4"
Cohesion: 0.07
Nodes (25): TimeSignature, FourFour, SixEight, ThreeFour, TrackSpec, build_track_spec(), phase_for_bar(), TrackPhase (+17 more)

### Community 5 - "Module Cluster 5"
Cohesion: 0.06
Nodes (46): dependencies, @fontsource/ibm-plex-mono@^5.1.1, @fontsource/plus-jakarta-sans@^5.1.1, react@^18.3.1, react-dom@^18.3.1, @tauri-apps/api@^2.2.0, @tauri-apps/plugin-dialog@^2.2.0, @tauri-apps/plugin-global-shortcut@^2.2.0 (+38 more)

### Community 6 - "Module Cluster 6"
Cohesion: 0.07
Nodes (15): AmbienceGen, PinkState, Raindrop, Biquad, soft_clip(), midi_to_freq(), deterministic_key_profile(), EpVoice (+7 more)

### Community 7 - "Module Cluster 7"
Cohesion: 0.07
Nodes (18): apply_basic_limiter(), apply_width_or_mono(), basic_limiter_clamps_hot_signal_and_bypasses_when_off(), MasterDsp, mono_downmix_matches_left_and_right(), OSCILLOSCOPE_LEN, db_to_lin(), FilterKind (+10 more)

### Community 8 - "Module Cluster 8"
Cohesion: 0.08
Nodes (18): AppConfig, AudioOutputConfig, config_file_path(), config_path_lives_in_appdata(), CustomProgressionConfig, default_config_matches_requirements(), default_sessions_dir(), KeybindsConfig (+10 more)

### Community 9 - "Module Cluster 9"
Cohesion: 0.09
Nodes (11): OutputCmd, Rebuild, AudioDeviceInfo, AudioDeviceList, AudioEngineStatus, enumerate_output_devices(), multichannel_interface_routes_to_selected_pair_only(), negotiate_stream_config() (+3 more)

### Community 10 - "Module Cluster 10"
Cohesion: 0.12
Nodes (10): ActiveRecording, build_default_export_path(), encode_flac(), encode_m4a(), encode_mp3(), encode_ogg(), encodes_all_four_formats_with_valid_headers(), export_pcm_to_target() (+2 more)

### Community 11 - "Module Cluster 11"
Cohesion: 0.12
Nodes (16): AcousticDrumKit, all_ten_cc0_drum_samples_decode_and_render_cleanly(), decode_wav_mono_f32(), DrumId, HatClosed1, HatClosed2, HatOpen, HatPedal (+8 more)

### Community 12 - "Module Cluster 12"
Cohesion: 0.11
Nodes (5): KeyEventMsg, HOOK_STATE, HookState, ll_keyboard_proc(), start_keyboard_listener()

### Community 13 - "Module Cluster 13"
Cohesion: 0.08
Nodes (23): app, security, windows, withGlobalTauri, build, beforeBuildCommand, beforeDevCommand, devUrl (+15 more)

### Community 14 - "Module Cluster 14"
Cohesion: 0.12
Nodes (16): compilerOptions, isolatedModules, jsx, lib, module, moduleResolution, noEmit, noFallthroughCasesInSwitch (+8 more)

### Community 15 - "Module Cluster 15"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

## Knowledge Gaps
- **47 isolated node(s):** `lofi-anywhere`, `KickHard`, `KickSoft`, `SnareSnap`, `SnareDusty` (+42 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 227 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `AudioHost` connect `Module Cluster 2` to `Module Cluster 1`, `Module Cluster 3`, `Module Cluster 8`, `Module Cluster 9`, `Module Cluster 10`, `Module Cluster 12`?**
  _High betweenness centrality (0.113) - this node is a cross-community bridge._
- **What connects `lofi-anywhere`, `KickHard`, `KickSoft` to the rest of the system?**
  _47 weakly-connected nodes found - possible missing edges._
- **Should `Module Cluster 0` be split into smaller, more focused modules?**
  _Cohesion score 0.060718252499074414 - nodes in this community are weakly interconnected._
- **Why does `AudioEngine` connect `Module Cluster 1` to `Module Cluster 2`, `Module Cluster 4`, `Module Cluster 6`, `Module Cluster 7`, `Module Cluster 9`, `Module Cluster 11`, `Module Cluster 12`?**
  _High betweenness centrality (0.097) - this node is a cross-community bridge._
- **Should `Module Cluster 1` be split into smaller, more focused modules?**
  _Cohesion score 0.052403846153846155 - nodes in this community are weakly interconnected._
- **Why does `MasterDsp` connect `Module Cluster 7` to `Module Cluster 1`?**
  _High betweenness centrality (0.029) - this node is a cross-community bridge._
- **Should `Module Cluster 2` be split into smaller, more focused modules?**
  _Cohesion score 0.08846153846153847 - nodes in this community are weakly interconnected._