import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppConfig,
  AudioDeviceList,
  AudioEngineStatus,
  AudioOutputConfig,
  InitialStatePayload,
  KeybindsConfig,
  KeystrokeBridgeState,
  KeystrokeConfig,
  KeystrokePreset,
  PlaybackSnapshot,
  PreparedExportPayload,
  RecordingStatusPayload,
  SessionsConfig,
  UpdateInfo,
  VibeModeConfig,
  VibeThemeId,
  WallpaperStatusPayload,
} from "./types";

const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const EQ_PRESETS: Record<string, [number, number, number, number, number]> = {
  flat: [0, 0, 0, 0, 0],
  bass_boost: [4.5, 1.5, -0.5, 0, 0.5],
  late_night: [2, 1, -1.5, -4.5, -7],
  background_focus: [1.5, 0.5, -5, -3.5, -1.5],
};

let previewState: InitialStatePayload = {
  config: {
    theme: "amber",
    glass_window: false,
    pin_window: false,
    webview_unload_secs: 15,
    loop_track: false,
    mood: "jazzy",
    bpm: 76,
    swing: 0.58,
    master_volume: 0.78,
    duck_level: 0.2,
    stems: {
      piano: { enabled: true, volume: 0.75 },
      bass: { enabled: true, volume: 0.75 },
      guitar: { enabled: true, volume: 0.75 },
      drums: { enabled: true, volume: 0.75 },
      vinyl: { enabled: true, volume: 0.45 },
      rain: { enabled: true, volume: 0.42 },
      typing: { enabled: false, volume: 0.70 },
    },
    eq_preset: "flat",
    eq_bands: [0, 0, 0, 0, 0],
    tape_wobble: 0.22,
    warmth: 0.28,
    master_lpf_hz: 9000,
    rhodes_vibrato: 0.32,
    custom_progression: {
      root: "D",
      mode: "minor",
      chords: ["ii9", "V13", "Imaj9", "vi9"],
    },
    audio_output: {
      device_name: null,
      channel_pair: 0,
      sample_rate: null,
      buffer_size: null,
      mono_audio: false,
      basic_limiter: true,
      stereo_width: 1,
      output_trim_db: 0,
      auto_fallback: true,
      comm_attenuation_enabled: true,
      comm_attenuation_strength: 0.7,
      comm_apps: [],
      pause_on_other_media: true,
    },
    keybinds: {
      toggle_overlay: "Shift+Home",
      play_pause: null,
      rewind: null,
      next_track: null,
      quick_duck: null,
      mute: null,
      loop_track: null,
      particle_pull: null,
      particle_push: null,
      particle_explode: null,
      particle_strike: null,
      particle_magnetize: null,
    },
    sessions: {
      output_dir: "C:\\Users\\Music\\LofiAnywhere\\sessions",
      default_format: "flac",
      ask_where_to_save: false,
    },
    vibe: {
      hw_accel: true,
      layer: "top",
      opacity: 0.65,
      time_base_ms: 60,
      bloom_intensity: 0.65,
      max_fps: 60,
      vsync: false,
      scope_color: null,
      scope_color_mode: "solid",
      scope_gradient: ["#E89D48", "#F2635F"],
      saved_gradients: [
        { id: "sample_dusk", name: "Warm Dusk", stops: ["#FF943E", "#B482FF"] },
      ],
      active_gradient_id: null,
      scope_rainbow: false,
      particle_rainbow: false,
      vibe_shifted_colors: false,
      toy_sfx_enabled: true,
      toy_sfx_volume: 0.75,
      scope_punch: 1.0,
      scope_boost: 0.0,
      scope_thickness: 1.0,
      scope_size: 1.0,
      scope_crop: 0.0,
      scope_x_offset: 0.0,
      scope_y_offset: 0.0,
      particle_color_1: "#FF943E",
      particle_color_2: "#5B9BFF",
      particle_speed: 1.0,
      particle_direction: null,
      mouse_control: false,
      screen_shake: false,
      shake_intensity: 0.8,
      shake_sensitivity: 1.0,
      shake_decay: 0.7,
      reactive: false,
      use_desktop_audio: false,
    },
  },
  playback: {
    is_playing: true,
    is_ducked: false,
    is_muted: false,
    loop_track: false,
    mood: "jazzy",
    key_label: "Dm",
    time_signature: "4/4",
    bpm: 76,
    swing: 0.58,
    current_chord: "Em9",
    next_chord: "A13",
    track_number: 1,
    bar_index: 5,
    total_bars: 24,
    phase: "Groove",
    kit_label: "Acoustic Kit",
    keys_label: "Rhodes EP",
    lead_label: "Jazz Guitar",
    comm_attenuated: false,
    paused_by_media: false,
    vibe_seed: "KEY:Dm|MOOD:jazzy|PROG:ii9-V13-Imaj9-vi9|BPM:76|SWING:58|EQ:flat|SEED:849201",
    rewind_depth: 3,
  },
  audio_status: {
    active_device_name: "Speakers (Realtek(R) Audio)",
    is_system_default: true,
    sample_rate: 48000,
    channels: 2,
    channel_pair: 0,
    buffer_size_label: "Auto",
    fallback_warning: null,
  },
  devices: {
    default_device_name: "Speakers (Realtek(R) Audio)",
    devices: [
      {
        name: "Speakers (Realtek(R) Audio)",
        is_default: true,
        max_channels: 2,
        default_sample_rate: 48000,
        supported_sample_rates: [44100, 48000],
        min_buffer_size: 128,
        max_buffer_size: 2048,
      },
      {
        name: "Headphones (USB Audio Interface)",
        is_default: false,
        max_channels: 4,
        default_sample_rate: 48000,
        supported_sample_rates: [44100, 48000, 88200, 96000],
        min_buffer_size: 64,
        max_buffer_size: 2048,
      },
    ],
  },
  vibe_active: false,
  recording: false,
  count_in_waiting: false,
  count_in_beat: null,
  recording_secs: 0,
};

let previewKeystrokeState: KeystrokeBridgeState = {
  version: 1,
  config: {
    ui_theme: "dark_ink",
    animations_enabled: true,
    sounds_enabled: true,
    master_volume: 0.72,
    animation_scale: 1.4,
    animation_opacity: 0.96,
    animation_speed: 1.0,
    animation: { kind: "built_in", id: "glitch_cyber" },
    flip_axis: "vertical",
    sound_preset_id: "texting",
    overlay_font_path: null,
    auto_match_font: true,
    in_box_masking: true,
    screen_recorder_mode: true,
    hide_caret_while_typing: true,
    keystroke_delay_ms: 0,
    overlay_color_rgb: [242, 239, 233],
    combo_enabled: true,
    combo_sounds_enabled: true,
    combo_screen_shake: true,
    combo_placement: "near_caret",
    paste_wave_enabled: true,
    fallback_mode: "mouse_cursor",
    password_mode: "neutral_dot",
    auto_pause_scope: "visuals_only",
    excluded_processes: [],
    pin_popover: true,
    popover_pos: null,
    start_with_windows: false,
    pitch_jitter_pct: 3.0,
    gain_jitter_db: 1.5,
    magnify: { zoom: 2.0, width: 320, height: 120, idle_timeout_secs: 1.2 },
    hotkeys: {
      toggle_animations: { ctrl: true, alt: true, shift: false, vk: 84 },
      toggle_sounds: { ctrl: true, alt: true, shift: false, vk: 83 },
      toggle_popover: { ctrl: true, alt: true, shift: false, vk: 75 },
    },
  },
  sound_presets: [
    { id: "creamy", name: "Creamy", description: "Thocky mechanical switches" },
    { id: "clanky", name: "Clanky", description: "Crisp tactile switches" },
    { id: "texting", name: "Texting", description: "Soft mobile taps" },
  ],
  custom_presets: [
    {
      id: "Custom Pop",
      name: "Custom Pop",
      duration_secs: 0.45,
      keyframes: [
        {
          time_secs: 0.0,
          offset_x: 0,
          offset_y: 12,
          uniform_scale: true,
          scale_x: 0.45,
          scale_y: 0.45,
          rotation_deg: 0,
          tilt_x_deg: 0,
          tilt_y_deg: 0,
          skew_deg: 0,
          opacity: 0,
          blur_px: 0,
          glow_px: 6,
          tint_rgb: [242, 239, 233],
          gradient_rgb: [229, 162, 74],
          gradient_mix: 0,
          easing: "spring_elastic",
          bezier: [0.34, 1.56, 0.64, 1.0],
        },
        {
          time_secs: 0.16,
          offset_x: 0,
          offset_y: 0,
          uniform_scale: true,
          scale_x: 1.15,
          scale_y: 1.15,
          rotation_deg: 0,
          tilt_x_deg: 0,
          tilt_y_deg: 0,
          skew_deg: 0,
          opacity: 1,
          blur_px: 0,
          glow_px: 3,
          tint_rgb: [242, 239, 233],
          gradient_rgb: [229, 162, 74],
          gradient_mix: 0.3,
          easing: "ease_out",
          bezier: [0.0, 0.0, 0.58, 1.0],
        },
        {
          time_secs: 0.45,
          offset_x: 0,
          offset_y: -6,
          uniform_scale: true,
          scale_x: 0.96,
          scale_y: 0.96,
          rotation_deg: 0,
          tilt_x_deg: 0,
          tilt_y_deg: 0,
          skew_deg: 0,
          opacity: 0,
          blur_px: 2,
          glow_px: 0,
          tint_rgb: [242, 239, 233],
          gradient_rgb: [229, 162, 74],
          gradient_mix: 0,
          easing: "bezier",
          bezier: [0.22, 1.0, 0.36, 1.0],
        },
      ],
    },
  ],
  user_fonts: [],
  status: {
    auto_paused: false,
    auto_pause_reason: null,
    magnify_error: null,
    audio_error: null,
    last_caret_source: "text_box",
    overlay_error: null,
    wda_excluded: false,
  },
};

export const api = {
  async getInitialState(): Promise<InitialStatePayload> {
    if (!isTauri()) return structuredClone(previewState);
    return invoke<InitialStatePayload>("get_initial_state");
  },

  async getPlaybackSnapshot(): Promise<PlaybackSnapshot> {
    if (!isTauri()) return structuredClone(previewState.playback);
    return invoke<PlaybackSnapshot>("get_playback_snapshot");
  },

  async getVisualizerFrame(): Promise<number[]> {
    if (!isTauri()) {
      const t = performance.now() * 0.0025;
      return Array.from({ length: 32 }, (_, i) =>
        previewState.playback.is_playing
          ? Math.max(0.08, Math.min(0.92, 0.35 + 0.32 * Math.sin(t + i * 0.38) + 0.16 * Math.cos(t * 1.7 + i)))
          : 0.04
      );
    }
    return invoke<number[]>("get_visualizer_frame");
  },

  async togglePlay(): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.playback.is_playing = !previewState.playback.is_playing;
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("toggle_play");
  },

  async nextTrack(): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.playback.track_number += 1;
      previewState.playback.bar_index = 1;
      previewState.playback.phase = "Bridge";
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("next_track");
  },

  async rewindPhrase(): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.playback.bar_index = Math.max(1, previewState.playback.bar_index - 4);
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("rewind_phrase");
  },

  async setLoopTrack(looped: boolean): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.config.loop_track = looped;
      previewState.playback.loop_track = looped;
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("set_loop_track", { looped });
  },

  async setMood(mood: string): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.config.mood = mood;
      previewState.playback.mood = mood;
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("set_mood", { mood });
  },

  async setBpm(bpm: number): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.config.bpm = bpm;
      previewState.playback.bpm = bpm;
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("set_bpm", { bpm });
  },

  async setSwing(swing: number): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.config.swing = swing;
      previewState.playback.swing = swing;
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("set_swing", { swing });
  },

  async setMasterVolume(volume: number): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.master_volume = volume;
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("set_master_volume", { volume });
  },

  async toggleDuck(): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.playback.is_ducked = !previewState.playback.is_ducked;
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("toggle_duck");
  },

  async toggleMute(): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.playback.is_muted = !previewState.playback.is_muted;
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("toggle_mute");
  },

  async setStem(stem: string, enabled: boolean, volume: number): Promise<AppConfig> {
    if (!isTauri()) {
      const key = stem as keyof AppConfig["stems"];
      if (previewState.config.stems[key]) {
        previewState.config.stems[key] = { enabled, volume };
      }
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("set_stem", { stem, enabled, volume });
  },

  async setStemsEnabled(enabledMap: Record<string, boolean>): Promise<AppConfig> {
    if (!isTauri()) {
      for (const [k, val] of Object.entries(enabledMap)) {
        const key = k as keyof AppConfig["stems"];
        if (previewState.config.stems[key]) {
          previewState.config.stems[key].enabled = val;
        }
      }
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("set_stems_enabled", { enabledMap });
  },

  async setEqPreset(preset: string): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.eq_preset = preset;
      if (EQ_PRESETS[preset]) previewState.config.eq_bands = [...EQ_PRESETS[preset]];
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("set_eq_preset", { preset });
  },

  async setEqBand(index: number, gainDb: number): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.eq_bands[index] = gainDb;
      previewState.config.eq_preset = "custom";
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("set_eq_band", { index, gainDb });
  },

  async setDspParams(
    tapeWobble: number,
    warmth: number,
    masterLpfHz: number,
    rhodesVibrato: number
  ): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.tape_wobble = tapeWobble;
      previewState.config.warmth = warmth;
      previewState.config.master_lpf_hz = masterLpfHz;
      previewState.config.rhodes_vibrato = rhodesVibrato;
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("set_dsp_params", {
      tapeWobble,
      warmth,
      masterLpfHz,
      rhodesVibrato,
    });
  },

  async setCustomProgression(root: string, mode: string, chords: string[]): Promise<InitialStatePayload> {
    if (!isTauri()) {
      previewState.config.mood = "custom";
      previewState.config.custom_progression = { root, mode, chords };
      previewState.playback.mood = "custom";
      return structuredClone(previewState);
    }
    return invoke<InitialStatePayload>("set_custom_progression", { root, mode, chords });
  },

  async applyVibeSeed(seedStr: string): Promise<InitialStatePayload> {
    if (!isTauri()) {
      if (!seedStr.includes("KEY:") && !seedStr.includes("PROG:")) {
        throw new Error("Invalid vibe seed format. Expected KEY:...|PROG:...");
      }
      return structuredClone(previewState);
    }
    return invoke<InitialStatePayload>("apply_vibe_seed", { seedStr });
  },

  async listAudioDevices(): Promise<[AudioDeviceList, AudioEngineStatus]> {
    if (!isTauri()) return [structuredClone(previewState.devices), structuredClone(previewState.audio_status)];
    return invoke<[AudioDeviceList, AudioEngineStatus]>("list_audio_devices");
  },

  async updateAudioOutput(outputCfg: AudioOutputConfig): Promise<[AppConfig, AudioEngineStatus, AudioDeviceList]> {
    if (!isTauri()) {
      previewState.config.audio_output = outputCfg;
      previewState.audio_status = {
        active_device_name: outputCfg.device_name ?? previewState.devices.default_device_name ?? "System Default",
        is_system_default: outputCfg.device_name === null,
        sample_rate: outputCfg.sample_rate ?? 48000,
        channels: outputCfg.device_name?.includes("Interface") ? 4 : 2,
        channel_pair: outputCfg.channel_pair,
        buffer_size_label: outputCfg.buffer_size ? `${outputCfg.buffer_size} smp` : "Auto",
        fallback_warning: null,
      };
      return [
        structuredClone(previewState.config),
        structuredClone(previewState.audio_status),
        structuredClone(previewState.devices),
      ];
    }
    return invoke<[AppConfig, AudioEngineStatus, AudioDeviceList]>("update_audio_output", { outputCfg });
  },

  async updateKeybinds(keybinds: KeybindsConfig): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.keybinds = keybinds;
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("update_keybinds", { keybinds });
  },

  async setRecordingKeybind(recording: boolean): Promise<void> {
    if (!isTauri()) return;
    return invoke("set_recording_keybind", { recording });
  },

  async updateAppearance(
    theme: VibeThemeId,
    pinWindow: boolean,
    webviewUnloadSecs: number,
    glassWindow: boolean
  ): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.theme = theme;
      previewState.config.pin_window = pinWindow;
      previewState.config.webview_unload_secs = webviewUnloadSecs;
      previewState.config.glass_window = glassWindow;
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("update_appearance", {
      theme,
      pinWindow,
      webviewUnloadSecs,
      glassWindow,
    });
  },

  async toggleVibe(enable: boolean): Promise<boolean> {
    if (!isTauri()) {
      previewState.vibe_active = enable;
      return enable;
    }
    return invoke<boolean>("toggle_vibe", { enable });
  },

  async exitScreensaver(): Promise<void> {
    if (!isTauri()) {
      previewState.config.vibe.layer = "top";
      return;
    }
    return invoke("exit_screensaver");
  },

  async updateVibeSettings(vibeCfg: VibeModeConfig): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.vibe = vibeCfg;
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("update_vibe_settings", { vibeCfg });
  },

  async updateSessionsConfig(sessions: SessionsConfig): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.sessions = sessions;
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("update_sessions_config", { sessions });
  },

  async pickSessionsFolder(currentDir: string): Promise<string | null> {
    if (!isTauri()) return currentDir;
    await invoke("set_recording_keybind", { recording: true });
    try {
      const chosen = await open({
        directory: true,
        defaultPath: currentDir,
        title: "Choose Default Sessions Folder",
      });
      return typeof chosen === "string" ? chosen : null;
    } finally {
      await invoke("set_recording_keybind", { recording: false });
    }
  },

  async startSessionRecording(): Promise<RecordingStatusPayload> {
    if (!isTauri()) {
      previewState.recording = true;
      previewState.recording_secs = 0;
      return { recording: true, count_in_waiting: false, count_in_beat: null, elapsed_secs: 0 };
    }
    return invoke<RecordingStatusPayload>("start_session_recording");
  },

  async cancelRecordingCountIn(): Promise<RecordingStatusPayload> {
    if (!isTauri()) {
      previewState.recording = false;
      previewState.recording_secs = 0;
      return { recording: false, count_in_waiting: false, count_in_beat: null, elapsed_secs: 0 };
    }
    return invoke<RecordingStatusPayload>("cancel_recording_count_in");
  },

  async getRecordingStatus(): Promise<RecordingStatusPayload> {
    if (!isTauri()) {
      return {
        recording: previewState.recording,
        count_in_waiting: false,
        count_in_beat: null,
        elapsed_secs: previewState.recording_secs,
      };
    }
    return invoke<RecordingStatusPayload>("get_recording_status");
  },

  async prepareSessionExport(): Promise<PreparedExportPayload> {
    if (!isTauri()) {
      previewState.recording = false;
      return {
        suggested_path: `${previewState.config.sessions.output_dir}\\Untitled Session 2026-12-15 22-45-00.${previewState.config.sessions.default_format}`,
        ask_where_to_save: previewState.config.sessions.ask_where_to_save,
      };
    }
    return invoke<PreparedExportPayload>("prepare_session_export");
  },

  async pickSaveSessionPath(suggestedPath: string): Promise<string | null> {
    if (!isTauri()) return suggestedPath;
    await invoke("set_recording_keybind", { recording: true });
    try {
      const chosen = await save({
        title: "Export Recorded Session",
        defaultPath: suggestedPath,
        filters: [
          { name: "FLAC Lossless", extensions: ["flac"] },
          { name: "MP3 Audio", extensions: ["mp3"] },
          { name: "OGG Vorbis", extensions: ["ogg"] },
          { name: "M4A AAC", extensions: ["m4a"] },
        ],
      });
      return chosen;
    } finally {
      await invoke("set_recording_keybind", { recording: false });
    }
  },

  async finishSessionExport(targetPath: string): Promise<string> {
    if (!isTauri()) return targetPath;
    return invoke<string>("finish_session_export", { targetPath });
  },

  async cancelSessionExport(): Promise<void> {
    if (!isTauri()) return;
    return invoke("cancel_session_export");
  },

  async revealInExplorer(path: string): Promise<void> {
    if (!isTauri()) return;
    return invoke("reveal_in_explorer", { path });
  },

  async requestClose(): Promise<void> {
    if (!isTauri()) return;
    return invoke("request_close");
  },

  async hideOverlayAfterAnimation(): Promise<void> {
    if (!isTauri()) return;
    return invoke("hide_overlay_after_animation");
  },

  async quitApp(): Promise<void> {
    if (!isTauri()) return;
    return invoke("quit_app");
  },

  async getUpdateStatus(): Promise<UpdateInfo | null> {
    if (!isTauri()) {
      if (typeof window !== "undefined" && new URLSearchParams(window.location.search).get("mockUpdate") === "1") {
        return {
          current_version: "1.2.0",
          latest_version: "1.3.0",
          release_name: "LofiAnywhere v1.3.0",
          changelog: [
            "## What's New",
            "- Smooth **Catmull-Rom oscilloscope** curves with feathered beam glow",
            "- Crystal-clear **Glass Window** pane mode under `Settings > Interface`",
            "- Added **Automatic Updater** with in-app changelog and one-click restart",
            "### Audio & Stability",
            "- Rebalanced default stem levels for headphones and desktop speakers",
            "- Fixed Screensaver hotkey capture and custom color rendering",
          ].join("\n"),
          release_url: "https://github.com/RealAnxiousGit/LofiAnywhere/releases/tag/v1.3.0",
          asset_name: "LofiAnywhere.exe",
          download_url: "https://github.com/RealAnxiousGit/LofiAnywhere/releases/download/v1.3.0/LofiAnywhere.exe",
          install_kind: "portable_exe",
        };
      }
      return null;
    }
    return invoke<UpdateInfo | null>("get_update_status");
  },

  async installUpdate(): Promise<void> {
    if (!isTauri()) return;
    return invoke("install_update");
  },

  async getWallpaperStatus(): Promise<WallpaperStatusPayload> {
    if (!isTauri()) {
      const mockMissing =
        typeof window !== "undefined" &&
        new URLSearchParams(window.location.search).get("previewWpeBanner") === "1";
      return {
        source: mockMissing ? "static_wallpaper" : "wallpaper_engine",
        hooked: !mockMissing,
        wpe_detected: !mockMissing,
        launching: false,
        message: mockMissing ? "Using Windows Wallpaper" : "Hooked: Wallpaper Engine",
      };
    }
    return invoke<WallpaperStatusPayload>("get_wallpaper_status");
  },

  async scanWallpaperEngine(): Promise<WallpaperStatusPayload> {
    if (!isTauri()) {
      return {
        source: "static_wallpaper",
        hooked: false,
        wpe_detected: false,
        launching: false,
        message: "Wallpaper Engine not detected.",
      };
    }
    return invoke<WallpaperStatusPayload>("scan_wallpaper_engine");
  },

  async launchWallpaperEngine(): Promise<void> {
    if (!isTauri()) return;
    return invoke("launch_wallpaper_engine");
  },

  async getKeystrokeAvailable(): Promise<boolean> {
    if (!isTauri()) {
      return (
        typeof window !== "undefined" &&
        new URLSearchParams(window.location.search).get("previewKeystroke") === "1"
      );
    }
    return invoke<boolean>("get_keystroke_available");
  },

  async getKeystrokeState(): Promise<KeystrokeBridgeState> {
    if (!isTauri()) return structuredClone(previewKeystrokeState);
    return invoke<KeystrokeBridgeState>("get_keystroke_state");
  },

  async setKeystrokeConfig(config: KeystrokeConfig): Promise<KeystrokeBridgeState> {
    if (!isTauri()) {
      previewKeystrokeState = { ...previewKeystrokeState, config: structuredClone(config) };
      return structuredClone(previewKeystrokeState);
    }
    return invoke<KeystrokeBridgeState>("set_keystroke_config", { config });
  },

  async saveKeystrokePreset(
    preset: KeystrokePreset,
    select: boolean
  ): Promise<KeystrokeBridgeState> {
    if (!isTauri()) {
      const next = previewKeystrokeState.custom_presets.filter((p) => p.id !== preset.id);
      next.push(structuredClone(preset));
      previewKeystrokeState = {
        ...previewKeystrokeState,
        custom_presets: next,
        config: select
          ? { ...previewKeystrokeState.config, animation: { kind: "custom", id: preset.id } }
          : previewKeystrokeState.config,
      };
      return structuredClone(previewKeystrokeState);
    }
    return invoke<KeystrokeBridgeState>("save_keystroke_preset", { preset, select });
  },

  async deleteKeystrokePreset(id: string): Promise<KeystrokeBridgeState> {
    if (!isTauri()) {
      previewKeystrokeState = {
        ...previewKeystrokeState,
        custom_presets: previewKeystrokeState.custom_presets.filter((p) => p.id !== id),
      };
      return structuredClone(previewKeystrokeState);
    }
    return invoke<KeystrokeBridgeState>("delete_keystroke_preset", { id });
  },

  async keystrokeAction(
    action: "test_sound" | "open_editor" | "open_folder" | "snap_to_tray" | "set_startup" | "quit",
    enabled?: boolean
  ): Promise<KeystrokeBridgeState | null> {
    if (!isTauri()) return structuredClone(previewKeystrokeState);
    return invoke<KeystrokeBridgeState | null>("keystroke_action", { action, enabled });
  },

  async pickKeystrokeFont(): Promise<string | null> {
    if (!isTauri()) return null;
    const picked = await open({
      multiple: false,
      filters: [{ name: "TrueType / OpenType Fonts", extensions: ["ttf", "otf"] }],
    });
    return typeof picked === "string" ? picked : null;
  },

  async importKeystrokePresetJson(): Promise<KeystrokePreset | null> {
    if (!isTauri()) return null;
    const picked = await open({
      multiple: false,
      filters: [{ name: "Keystroke Animation", extensions: ["json"] }],
    });
    if (typeof picked !== "string") return null;
    const raw = await invoke<string>("read_keystroke_preset_file", { path: picked });
    return JSON.parse(raw) as KeystrokePreset;
  },

  async exportKeystrokePresetJson(preset: KeystrokePreset): Promise<boolean> {
    if (!isTauri()) return false;
    const target = await save({
      defaultPath: `${preset.name || "Custom Preset"}.json`,
      filters: [{ name: "Keystroke Animation", extensions: ["json"] }],
    });
    if (!target) return false;
    await invoke("write_keystroke_preset_file", {
      path: target,
      content: JSON.stringify(preset, null, 2),
    });
    return true;
  },

  async listenEvent<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
    if (!isTauri()) return () => {};
    return listen<T>(event, (e) => cb(e.payload));
  },
};
