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
  particle_pull: string | null;
  particle_push: string | null;
  particle_explode: string | null;
  particle_strike: string | null;
  particle_magnetize: string | null;
}

export interface GradientPreset {
  id: string;
  name: string;
  stops: string[];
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
  saved_gradients: GradientPreset[];
  active_gradient_id: string | null;
  scope_rainbow: boolean;
  particle_rainbow: boolean;
  vibe_shifted_colors: boolean;
  toy_sfx_enabled: boolean;
  toy_sfx_volume: number;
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
  screen_shake: boolean;
  shake_intensity: number;
  shake_sensitivity: number;
  shake_decay: number;
  reactive: boolean;
  use_desktop_audio: boolean;
}

export interface WallpaperStatusPayload {
  source: "wallpaper_engine" | "static_wallpaper" | "none" | string;
  hooked: boolean;
  wpe_detected: boolean;
  launching: boolean;
  message: string;
}

export type KeystrokeBuiltInPreset =
  | "pop"
  | "bubble"
  | "spring"
  | "blur"
  | "zoom"
  | "slide"
  | "flip"
  | "magnify"
  | "typewriter_stamp"
  | "glitch_cyber"
  | "shockwave_ripple"
  | "gravity_drop"
  | "neon_glow_pulse";

export const KEYSTROKE_BUILTIN_PRESETS: { id: KeystrokeBuiltInPreset; label: string }[] = [
  { id: "pop", label: "Pop" },
  { id: "bubble", label: "Bubble" },
  { id: "spring", label: "Spring" },
  { id: "blur", label: "Blur" },
  { id: "zoom", label: "Zoom" },
  { id: "slide", label: "Slide" },
  { id: "flip", label: "Flip (3D)" },
  { id: "magnify", label: "Magnify (Loupe)" },
  { id: "typewriter_stamp", label: "Typewriter Stamp" },
  { id: "glitch_cyber", label: "Glitch / Cyber" },
  { id: "shockwave_ripple", label: "Shockwave / Ripple" },
  { id: "gravity_drop", label: "Gravity Drop" },
  { id: "neon_glow_pulse", label: "Neon Glow Pulse" },
];

export type KeystrokeEasingMode =
  | "linear"
  | "bezier"
  | "ease_in"
  | "ease_out"
  | "ease_in_out"
  | "spring_elastic"
  | "step";

export const KEYSTROKE_EASINGS: { id: KeystrokeEasingMode; label: string }[] = [
  { id: "linear", label: "Linear" },
  { id: "bezier", label: "Bezier (Custom)" },
  { id: "ease_in", label: "Ease In" },
  { id: "ease_out", label: "Ease Out" },
  { id: "ease_in_out", label: "Ease In-Out" },
  { id: "spring_elastic", label: "Spring / Elastic" },
  { id: "step", label: "Step" },
];

export interface KeystrokeKeyframe {
  time_secs: number;
  offset_x: number;
  offset_y: number;
  uniform_scale: boolean;
  scale_x: number;
  scale_y: number;
  rotation_deg: number;
  tilt_x_deg: number;
  tilt_y_deg: number;
  skew_deg: number;
  opacity: number;
  blur_px: number;
  glow_px: number;
  tint_rgb: [number, number, number];
  gradient_rgb: [number, number, number];
  gradient_mix: number;
  easing: KeystrokeEasingMode;
  bezier: [number, number, number, number];
}

export interface KeystrokePreset {
  id: string;
  name: string;
  duration_secs: number;
  keyframes: KeystrokeKeyframe[];
}

export interface KeystrokeHotkeyChord {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  vk: number;
}

export interface KeystrokeConfig {
  ui_theme: "light_paper" | "dark_ink";
  animations_enabled: boolean;
  sounds_enabled: boolean;
  master_volume: number;
  animation_scale: number;
  animation_opacity: number;
  animation_speed: number;
  animation:
    | { kind: "built_in"; id: KeystrokeBuiltInPreset }
    | { kind: "custom"; id: string };
  flip_axis: "horizontal" | "vertical";
  sound_preset_id: string;
  overlay_font_path: string | null;
  auto_match_font: boolean;
  in_box_masking: boolean;
  screen_recorder_mode: boolean;
  hide_caret_while_typing: boolean;
  keystroke_delay_ms: number;
  overlay_color_rgb: [number, number, number];
  combo_enabled: boolean;
  combo_sounds_enabled: boolean;
  combo_screen_shake: boolean;
  combo_placement: "near_caret" | "corner_hud";
  paste_wave_enabled: boolean;
  fallback_mode: "mouse_cursor" | "bottom_center_anchor" | "suppress";
  password_mode: "neutral_dot" | "pause";
  auto_pause_scope: "visuals_only" | "visuals_and_sounds" | "disabled";
  excluded_processes: string[];
  pin_popover: boolean;
  popover_pos: [number, number] | null;
  start_with_windows: boolean;
  pitch_jitter_pct: number;
  gain_jitter_db: number;
  magnify: {
    zoom: number;
    width: number;
    height: number;
    idle_timeout_secs: number;
  };
  hotkeys: {
    toggle_animations: KeystrokeHotkeyChord;
    toggle_sounds: KeystrokeHotkeyChord;
    toggle_popover: KeystrokeHotkeyChord;
  };
}

export interface KeystrokeSoundPreset {
  id: string;
  name: string;
  description: string;
}

export interface KeystrokeUserFont {
  name: string;
  path: string;
}

export interface KeystrokeStatus {
  auto_paused: boolean;
  auto_pause_reason: string | null;
  magnify_error: string | null;
  audio_error: string | null;
  last_caret_source: string;
  overlay_error: string | null;
  wda_excluded: boolean;
}

export interface KeystrokeBridgeState {
  version: number;
  config: KeystrokeConfig;
  sound_presets: KeystrokeSoundPreset[];
  custom_presets: KeystrokePreset[];
  user_fonts: KeystrokeUserFont[];
  status: KeystrokeStatus;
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
