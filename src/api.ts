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
  PlaybackSnapshot,
  PreparedExportPayload,
  RecordingStatusPayload,
  SessionsConfig,
  VibeModeConfig,
  VibeThemeId,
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
    pin_window: false,
    webview_unload_secs: 15,
    loop_track: false,
    mood: "jazzy",
    bpm: 76,
    swing: 0.58,
    master_volume: 0.78,
    duck_level: 0.2,
    stems: {
      piano: { enabled: true, volume: 0.78 },
      bass: { enabled: true, volume: 0.76 },
      guitar: { enabled: true, volume: 0.56 },
      drums: { enabled: true, volume: 0.74 },
      vinyl: { enabled: true, volume: 0.34 },
      rain: { enabled: true, volume: 0.24 },
      typing: { enabled: false, volume: 0.52 },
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
    },
    keybinds: {
      toggle_overlay: "Shift+Home",
      play_pause: null,
      rewind: null,
      next_track: null,
      quick_duck: null,
      mute: null,
      loop_track: null,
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
  recording_secs: 0,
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
    webviewUnloadSecs: number
  ): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.theme = theme;
      previewState.config.pin_window = pinWindow;
      previewState.config.webview_unload_secs = webviewUnloadSecs;
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("update_appearance", {
      theme,
      pinWindow,
      webviewUnloadSecs,
    });
  },

  async toggleVibe(enable: boolean): Promise<boolean> {
    if (!isTauri()) {
      previewState.vibe_active = enable;
      return enable;
    }
    return invoke<boolean>("toggle_vibe", { enable });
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
      return { recording: true, elapsed_secs: 0 };
    }
    return invoke<RecordingStatusPayload>("start_session_recording");
  },

  async getRecordingStatus(): Promise<RecordingStatusPayload> {
    if (!isTauri()) {
      return { recording: previewState.recording, elapsed_secs: previewState.recording_secs };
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

  async listenEvent<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
    if (!isTauri()) return () => {};
    return listen<T>(event, (e) => cb(e.payload));
  },
};
