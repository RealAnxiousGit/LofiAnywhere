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
  typing: StemConfig;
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
  comm_attenuation_enabled: boolean;
  comm_attenuation_strength: number;
  comm_apps: string[];
  pause_on_other_media: boolean;
}

export interface KeybindsConfig {
  toggle_overlay: string | null;
  play_pause: string | null;
  rewind: string | null;
  next_track: string | null;
  quick_duck: string | null;
  mute: string | null;
  loop_track: string | null;
}

export interface SessionsConfig {
  output_dir: string;
  default_format: "flac" | "mp3" | "ogg" | "m4a" | string;
  ask_where_to_save: boolean;
}

export interface VibeModeConfig {
  hw_accel: boolean;
  layer: "top" | "desktop" | "screensaver" | string;
  opacity: number;
  time_base_ms: number;
  bloom_intensity: number;
  max_fps: number;
  vsync: boolean;
  scope_color: string | null;
  scope_color_mode: "solid" | "gradient" | string;
  scope_gradient: string[];
  scope_rainbow: boolean;
  scope_punch: number;
  scope_boost: number;
  scope_thickness: number;
  scope_size: number;
  scope_crop: number;
  scope_x_offset: number;
  scope_y_offset: number;
  particle_color_1: string;
  particle_color_2: string;
  particle_speed: number;
  particle_direction: number | null;
  mouse_control: boolean;
  reactive: boolean;
  use_desktop_audio: boolean;
}

export interface AppConfig {
  theme: VibeThemeId;
  glass_window: boolean;
  pin_window: boolean;
  webview_unload_secs: number;
  loop_track: boolean;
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
  rhodes_vibrato: number;
  custom_progression: CustomProgressionConfig;
  audio_output: AudioOutputConfig;
  keybinds: KeybindsConfig;
  sessions: SessionsConfig;
  vibe: VibeModeConfig;
}

export interface PlaybackSnapshot {
  is_playing: boolean;
  is_ducked: boolean;
  is_muted: boolean;
  loop_track: boolean;
  mood: string;
  key_label: string;
  time_signature: string;
  bpm: number;
  swing: number;
  current_chord: string;
  next_chord: string;
  track_number: number;
  bar_index: number;
  total_bars: number;
  phase: string;
  kit_label: string;
  keys_label: string;
  lead_label: string;
  comm_attenuated: boolean;
  paused_by_media: boolean;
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
  vibe_active: boolean;
  recording: boolean;
  count_in_waiting: boolean;
  count_in_beat: number | null;
  recording_secs: number;
}

export interface RecordingStatusPayload {
  recording: boolean;
  count_in_waiting: boolean;
  count_in_beat: number | null;
  elapsed_secs: number;
}

export interface PreparedExportPayload {
  suggested_path: string;
  ask_where_to_save: boolean;
}

export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  release_name: string;
  changelog: string;
  release_url: string;
  asset_name: string;
  download_url: string;
  install_kind: "installer" | "portable_exe" | "portable_zip";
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
