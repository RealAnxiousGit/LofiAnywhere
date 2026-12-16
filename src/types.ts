export type VibeThemeId = "amber" | "vermilion" | "emerald" | "cobalt" | "violet";

export interface StemConfig {
  enabled: boolean;
  volume: number;
}

export interface StemsConfig {
  piano: StemConfig;
  bass: StemConfig;
  guitar: StemConfig;
  drums: StemConfig;
  vinyl: StemConfig;
  rain: StemConfig;
}

export interface CustomProgressionConfig {
  root: string;
  mode: string;
  chords: string[];
}

export interface AudioOutputConfig {
  device_name: string | null;
  channel_pair: number;
  sample_rate: number | null;
  buffer_size: number | null;
  mono_audio: boolean;
  basic_limiter: boolean;
  stereo_width: number;
  output_trim_db: number;
  auto_fallback: boolean;
}

export interface KeybindsConfig {
  toggle_overlay: string | null;
  play_pause: string | null;
  rewind: string | null;
  next_track: string | null;
  quick_duck: string | null;
  mute: string | null;
  lock_vibe: string | null;
}

export interface AppConfig {
  theme: VibeThemeId;
  pin_window: boolean;
  webview_unload_secs: number;
  lock_vibe: boolean;
  mood: string;
  bpm: number;
  swing: number;
  master_volume: number;
  duck_level: number;
  stems: StemsConfig;
  eq_preset: string;
  eq_bands: [number, number, number, number, number];
  tape_wobble: number;
  warmth: number;
  master_lpf_hz: number;
  custom_progression: CustomProgressionConfig;
  audio_output: AudioOutputConfig;
  keybinds: KeybindsConfig;
  session_timer_mins: number;
}

export interface PlaybackSnapshot {
  is_playing: boolean;
  is_ducked: boolean;
  is_muted: boolean;
  lock_vibe: boolean;
  mood: string;
  key_label: string;
  bpm: number;
  swing: number;
  current_chord: string;
  next_chord: string;
  track_number: number;
  bar_index: number;
  total_bars: number;
  phase: string;
  vibe_seed: string;
  rewind_depth: number;
}

export interface AudioDeviceInfo {
  name: string;
  is_default: boolean;
  max_channels: number;
  default_sample_rate: number;
  supported_sample_rates: number[];
  min_buffer_size: number | null;
  max_buffer_size: number | null;
}

export interface AudioDeviceList {
  default_device_name: string | null;
  devices: AudioDeviceInfo[];
}

export interface AudioEngineStatus {
  active_device_name: string;
  is_system_default: boolean;
  sample_rate: number;
  channels: number;
  channel_pair: number;
  buffer_size_label: string;
  fallback_warning: string | null;
}

export interface InitialStatePayload {
  config: AppConfig;
  playback: PlaybackSnapshot;
  audio_status: AudioEngineStatus;
  devices: AudioDeviceList;
}

export interface ThemeMeta {
  id: VibeThemeId;
  label: string;
  accent: string;
  surface: string;
}

export const VIBE_THEMES: ThemeMeta[] = [
  { id: "amber", label: "Phosphor Amber", accent: "#E89D48", surface: "#1C1E23" },
  { id: "vermilion", label: "Tokyo Vermilion", accent: "#F2635F", surface: "#201A1D" },
  { id: "emerald", label: "CRT Emerald", accent: "#34D399", surface: "#17211D" },
  { id: "cobalt", label: "Midnight Cobalt", accent: "#5B9BFF", surface: "#191E29" },
  { id: "violet", label: "Cassette Violet", accent: "#B482FF", surface: "#1D1926" },
];
