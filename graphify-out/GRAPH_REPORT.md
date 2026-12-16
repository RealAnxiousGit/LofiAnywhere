# Graph Report - LofiAnywhere  (2026-12-15)

## Corpus Check
- Corpus is ~46,078 words - fits in a single context window. You may not need a graph.

## Summary
- 503 nodes · 992 edges · 17 communities (13 shown, 4 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 39 edges (avg confidence: 0.85)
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
- Module Cluster 16

## God Nodes (most connected - your core abstractions)
1. `AudioHost` - 42 edges
2. `AudioEngine` - 26 edges
3. `Sequencer` - 21 edges
4. `MasterDsp` - 16 edges
5. `compilerOptions` - 15 edges
6. `FilterKind` - 14 edges
7. `Biquad` - 13 edges
8. `build_track_spec()` - 13 edges
9. `DrumKit` - 13 edges
10. `voice_lead_progression()` - 12 edges

## Surprising Connections (you probably didn't know these)
- `apply_vibe_seed()` --calls--> `build_track_spec()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/audio/radio.rs
- `set_custom_progression()` --calls--> `build_track_spec()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/audio/radio.rs
- `apply_vibe_seed()` --calls--> `voice_lead_progression()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/audio/theory.rs
- `apply_vibe_seed()` --calls--> `decode_vibe_seed()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/audio/theory.rs
- `update_keybinds()` --calls--> `sync_hotkeys()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/hotkeys.rs

## Import Cycles
- 2-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 2-file cycle: `src-tauri/src/audio/dsp.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/dsp.rs`
- 2-file cycle: `src-tauri/src/audio/mod.rs -> src-tauri/src/audio/output.rs -> src-tauri/src/audio/mod.rs`
- 3-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 3-file cycle: `src-tauri/src/audio/dsp.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs -> src-tauri/src/audio/dsp.rs`
- 3-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/history.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 3-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/output.rs -> src-tauri/src/audio/engine.rs`
- 3-file cycle: `src-tauri/src/audio/mod.rs -> src-tauri/src/config.rs -> src-tauri/src/lib.rs -> src-tauri/src/audio/mod.rs`
- 3-file cycle: `src-tauri/src/config.rs -> src-tauri/src/lib.rs -> src-tauri/src/tray.rs -> src-tauri/src/config.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/history.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/radio.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/voices.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/theory.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/output.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/dsp.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/output.rs -> src-tauri/src/audio/engine.rs -> src-tauri/src/audio/dsp.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/radio.rs -> src-tauri/src/audio/history.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/sequencer.rs -> src-tauri/src/audio/history.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/engine.rs -> src-tauri/src/audio/history.rs -> src-tauri/src/audio/mod.rs -> src-tauri/src/audio/output.rs -> src-tauri/src/audio/engine.rs`
- 4-file cycle: `src-tauri/src/audio/mod.rs -> src-tauri/src/config.rs -> src-tauri/src/lib.rs -> src-tauri/src/hotkeys.rs -> src-tauri/src/audio/mod.rs`
- 4-file cycle: `src-tauri/src/audio/mod.rs -> src-tauri/src/config.rs -> src-tauri/src/lib.rs -> src-tauri/src/tray.rs -> src-tauri/src/audio/mod.rs`
- 4-file cycle: `src-tauri/src/audio/mod.rs -> src-tauri/src/config.rs -> src-tauri/src/lib.rs -> src-tauri/src/window.rs -> src-tauri/src/audio/mod.rs`

## Communities (17 total, 4 thin omitted)

### Community 0 - "Module Cluster 0"
Cohesion: 0.07
Nodes (50): react, api, EQ_PRESETS, previewState, App(), formatTimer(), MainTab, CassetteMark() (+42 more)

### Community 1 - "Module Cluster 1"
Cohesion: 0.05
Nodes (19): AmbienceGen, PinkState, Biquad, FilterKind, BandPass, HighPass, HighShelf, LowPass (+11 more)

### Community 2 - "Module Cluster 2"
Cohesion: 0.07
Nodes (23): dispatch_action(), HotkeyAction, LockVibe, Mute, NextTrack, PlayPause, QuickDuck, Rewind (+15 more)

### Community 3 - "Module Cluster 3"
Cohesion: 0.07
Nodes (35): PlaybackSnapshot, MAX_HISTORY_SNAPSHOTS, PhraseSnapshot, rewind_history_restores_exact_prior_snapshot(), RewindHistory, TrackSpec, build_track_spec(), build_candidate_voicings() (+27 more)

### Community 4 - "Module Cluster 4"
Cohesion: 0.07
Nodes (11): OutputCmd, Rebuild, AudioDeviceInfo, AudioDeviceList, AudioEngineStatus, enumerate_output_devices(), multichannel_interface_routes_to_selected_pair_only(), negotiate_stream_config() (+3 more)

### Community 5 - "Module Cluster 5"
Cohesion: 0.15
Nodes (29): AudioHost, apply_vibe_seed(), get_initial_state(), get_playback_snapshot(), get_visualizer_frame(), hide_overlay_after_animation(), InitialStatePayload, list_audio_devices() (+21 more)

### Community 6 - "Module Cluster 6"
Cohesion: 0.07
Nodes (38): dependencies, @fontsource/ibm-plex-mono@^5.1.1, @fontsource/plus-jakarta-sans@^5.1.1, react@^18.3.1, react-dom@^18.3.1, @tauri-apps/api@^2.2.0, @tauri-apps/plugin-global-shortcut@^2.2.0, devDependencies (+30 more)

### Community 7 - "Module Cluster 7"
Cohesion: 0.10
Nodes (17): phase_for_bar(), TrackPhase, Breakdown, Groove, Intro, OutroBridge, Variation, PendingTrackChange (+9 more)

### Community 8 - "Module Cluster 8"
Cohesion: 0.10
Nodes (9): apply_basic_limiter(), apply_width_or_mono(), basic_limiter_clamps_hot_signal_and_bypasses_when_off(), MasterDsp, mono_downmix_matches_left_and_right(), db_to_lin(), SmoothedParam, read_interp() (+1 more)

### Community 9 - "Module Cluster 9"
Cohesion: 0.08
Nodes (23): app, security, windows, withGlobalTauri, build, beforeBuildCommand, beforeDevCommand, devUrl (+15 more)

### Community 10 - "Module Cluster 10"
Cohesion: 0.18
Nodes (11): AppConfig, AudioOutputConfig, config_file_path(), config_path_lives_in_appdata(), CustomProgressionConfig, default_config_matches_requirements(), KeybindsConfig, load_config() (+3 more)

### Community 11 - "Module Cluster 11"
Cohesion: 0.12
Nodes (16): compilerOptions, isolatedModules, jsx, lib, module, moduleResolution, noEmit, noFallthroughCasesInSwitch (+8 more)

### Community 13 - "Module Cluster 13"
Cohesion: 0.33
Nodes (5): description, identifier, permissions, $schema, windows

## Knowledge Gaps
- **33 isolated node(s):** `lofi-anywhere`, `LowPass`, `HighPass`, `BandPass`, `LowShelf` (+28 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 177 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **4 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `AudioEngine` connect `Module Cluster 12` to `Module Cluster 1`, `Module Cluster 3`, `Module Cluster 4`, `Module Cluster 5`, `Module Cluster 7`, `Module Cluster 8`?**
  _High betweenness centrality (0.122) - this node is a cross-community bridge._
- **What connects `lofi-anywhere`, `LowPass`, `HighPass` to the rest of the system?**
  _33 weakly-connected nodes found - possible missing edges._
- **Should `Module Cluster 0` be split into smaller, more focused modules?**
  _Cohesion score 0.06993006993006994 - nodes in this community are weakly interconnected._
- **Why does `AudioHost` connect `Module Cluster 5` to `Module Cluster 10`, `Module Cluster 2`, `Module Cluster 4`, `Module Cluster 12`?**
  _High betweenness centrality (0.116) - this node is a cross-community bridge._
- **Should `Module Cluster 1` be split into smaller, more focused modules?**
  _Cohesion score 0.05325814536340852 - nodes in this community are weakly interconnected._
- **Why does `MasterDsp` connect `Module Cluster 8` to `Module Cluster 1`, `Module Cluster 3`, `Module Cluster 12`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._
- **Should `Module Cluster 2` be split into smaller, more focused modules?**
  _Cohesion score 0.07164404223227752 - nodes in this community are weakly interconnected._