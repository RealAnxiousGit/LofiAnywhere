import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppConfig,
  AudioDeviceList,
  AudioEngineStatus,
  AudioOutputConfig,
  InitialStatePayload,
  KeybindsConfig,
  PlaybackSnapshot,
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

// Browser preview state used only when running Vite outside the Tauri desktop shell.
let previewState: InitialStatePayload = {
  config: {
    theme: "amber",
    pin_window: false,
    webview_unload_secs: 15,
    lock_vibe: false,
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
      rain: { enabled: true, volume: 0.22 },
    },
    eq_preset: "flat",
    eq_bands: [0, 0, 0, 0, 0],
    tape_wobble: 0.22,
    warmth: 0.28,
    master_lpf_hz: 9000,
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
      lock_vibe: null,
    },
    session_timer_mins: 25,
  },
  playback: {
    is_playing: true,
    is_ducked: false,
    is_muted: false,
    lock_vibe: false,
    mood: "jazzy",
    key_label: "Dm",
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

  async setLockVibe(locked: boolean): Promise<PlaybackSnapshot> {
    if (!isTauri()) {
      previewState.config.lock_vibe = locked;
      previewState.playback.lock_vibe = locked;
      return structuredClone(previewState.playback);
    }
    return invoke<PlaybackSnapshot>("set_lock_vibe", { locked });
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

  async setDspParams(tapeWobble: number, warmth: number, masterLpfHz: number): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.tape_wobble = tapeWobble;
      previewState.config.warmth = warmth;
      previewState.config.master_lpf_hz = masterLpfHz;
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("set_dsp_params", { tapeWobble, warmth, masterLpfHz });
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
    sessionTimerMins: number
  ): Promise<AppConfig> {
    if (!isTauri()) {
      previewState.config.theme = theme;
      previewState.config.pin_window = pinWindow;
      previewState.config.webview_unload_secs = webviewUnloadSecs;
      previewState.config.session_timer_mins = sessionTimerMins;
      return structuredClone(previewState.config);
    }
    return invoke<AppConfig>("update_appearance", {
      theme,
      pinWindow,
      webviewUnloadSecs,
      sessionTimerMins,
    });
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
