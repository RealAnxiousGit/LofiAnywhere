use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StemConfig {
    pub enabled: bool,
    pub volume: f32,
}

impl Default for StemConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 0.75,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StemsConfig {
    pub piano: StemConfig,
    pub bass: StemConfig,
    pub guitar: StemConfig,
    pub drums: StemConfig,
    pub vinyl: StemConfig,
    pub rain: StemConfig,
    pub typing: StemConfig,
}

impl Default for StemsConfig {
    fn default() -> Self {
        Self {
            piano: StemConfig { enabled: true, volume: 0.75 },
            bass: StemConfig { enabled: true, volume: 0.75 },
            guitar: StemConfig { enabled: true, volume: 0.75 },
            drums: StemConfig { enabled: true, volume: 0.75 },
            vinyl: StemConfig { enabled: true, volume: 0.45 },
            rain: StemConfig { enabled: true, volume: 0.42 },
            typing: StemConfig { enabled: false, volume: 0.70 },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CustomProgressionConfig {
    pub root: String,
    pub mode: String,
    pub chords: Vec<String>,
}

impl Default for CustomProgressionConfig {
    fn default() -> Self {
        Self {
            root: "D".to_string(),
            mode: "minor".to_string(),
            chords: vec![
                "ii9".to_string(),
                "V13".to_string(),
                "Imaj9".to_string(),
                "vi9".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AudioOutputConfig {
    pub device_name: Option<String>,
    pub channel_pair: usize,
    pub sample_rate: Option<u32>,
    pub buffer_size: Option<u32>,
    pub mono_audio: bool,
    pub basic_limiter: bool,
    pub stereo_width: f32,
    pub output_trim_db: f32,
    pub auto_fallback: bool,
    pub comm_attenuation_enabled: bool,
    pub comm_attenuation_strength: f32,
    pub comm_apps: Vec<String>,
    pub pause_on_other_media: bool,
}

impl Default for AudioOutputConfig {
    fn default() -> Self {
        Self {
            device_name: None,
            channel_pair: 0,
            sample_rate: None,
            buffer_size: None,
            mono_audio: false,
            basic_limiter: true,
            stereo_width: 1.0,
            output_trim_db: 0.0,
            auto_fallback: true,
            comm_attenuation_enabled: true,
            comm_attenuation_strength: 0.70,
            comm_apps: Vec::new(),
            pause_on_other_media: true,
        }
    }
}

/// Returns true only when WASAPI device/format parameters require reopening the cpal stream.
pub fn needs_stream_rebuild(prev: &AudioOutputConfig, next: &AudioOutputConfig) -> bool {
    prev.device_name != next.device_name
        || prev.channel_pair != next.channel_pair
        || prev.sample_rate != next.sample_rate
        || prev.buffer_size != next.buffer_size
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct KeybindsConfig {
    pub toggle_overlay: Option<String>,
    pub play_pause: Option<String>,
    pub rewind: Option<String>,
    pub next_track: Option<String>,
    pub quick_duck: Option<String>,
    pub mute: Option<String>,
    #[serde(alias = "lock_vibe")]
    pub loop_track: Option<String>,
    pub particle_pull: Option<String>,
    pub particle_push: Option<String>,
    pub particle_explode: Option<String>,
    pub particle_strike: Option<String>,
    pub particle_magnetize: Option<String>,
}

impl Default for KeybindsConfig {
    fn default() -> Self {
        Self {
            toggle_overlay: Some("Shift+Home".to_string()),
            play_pause: None,
            rewind: None,
            next_track: None,
            quick_duck: None,
            mute: None,
            loop_track: None,
            particle_pull: None,
            particle_push: None,
            particle_explode: None,
            particle_strike: None,
            particle_magnetize: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SessionsConfig {
    pub output_dir: String,
    pub default_format: String,
    pub ask_where_to_save: bool,
}

pub fn default_sessions_dir() -> PathBuf {
    let music = dirs::audio_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Music")))
        .unwrap_or_else(|| PathBuf::from("."));
    music.join("LofiAnywhere").join("sessions")
}

impl Default for SessionsConfig {
    fn default() -> Self {
        Self {
            output_dir: default_sessions_dir().to_string_lossy().into_owned(),
            default_format: "flac".to_string(),
            ask_where_to_save: false,
        }
    }
}

fn default_particle_color_1() -> String {
    "#FF943E".to_string()
}

fn default_particle_color_2() -> String {
    "#5B9BFF".to_string()
}

fn default_particle_speed() -> f32 {
    1.0
}

fn default_bloom_intensity() -> f32 {
    0.65
}

fn default_max_fps() -> u32 {
    60
}

fn default_time_base_ms() -> f32 {
    60.0
}

fn default_scope_color_mode() -> String {
    "solid".to_string()
}

pub fn default_scope_gradient() -> Vec<String> {
    vec!["#E89D48".to_string(), "#F2635F".to_string()]
}

fn default_shake_intensity() -> f32 {
    0.80
}

fn default_shake_decay() -> f32 {
    0.70
}

fn default_unit_scale() -> f32 {
    1.0
}

fn is_valid_hex_color(s: &str) -> bool {
    let bytes = s.trim().as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

pub fn sanitize_scope_gradient(stops: &[String]) -> Vec<String> {
    let cleaned: Vec<String> = stops
        .iter()
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| is_valid_hex_color(s))
        .take(4)
        .collect();
    if cleaned.len() >= 2 {
        cleaned
    } else {
        default_scope_gradient()
    }
}

fn default_toy_sfx_enabled() -> bool {
    true
}

fn default_toy_sfx_volume() -> f32 {
    0.75
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GradientPreset {
    pub id: String,
    pub name: String,
    pub stops: Vec<String>,
}

pub fn sanitize_gradient_presets(presets: &[GradientPreset]) -> Vec<GradientPreset> {
    let mut out = Vec::new();
    for (idx, p) in presets.iter().take(32).enumerate() {
        let mut id = p.id.trim().to_string();
        if id.is_empty() {
            id = format!("grad_{}", idx + 1);
        }
        // Keep IDs unique without overwriting user presets.
        if out.iter().any(|existing: &GradientPreset| existing.id == id) {
            let mut suffix = 2usize;
            while out.iter().any(|e| e.id == format!("{id}_{suffix}")) {
                suffix += 1;
            }
            id = format!("{id}_{suffix}");
        }
        let raw_name = p.name.trim();
        let name: String = if raw_name.is_empty() {
            format!("Custom {}", idx + 1)
        } else {
            raw_name.chars().take(32).collect()
        };
        let stops = sanitize_scope_gradient(&p.stops);
        out.push(GradientPreset { id, name, stops });
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VibeModeConfig {
    pub hw_accel: bool,
    pub layer: String,
    pub opacity: f32,
    #[serde(default = "default_time_base_ms")]
    pub time_base_ms: f32,
    #[serde(default = "default_bloom_intensity")]
    pub bloom_intensity: f32,
    #[serde(default = "default_max_fps")]
    pub max_fps: u32,
    #[serde(default)]
    pub vsync: bool,
    pub scope_color: Option<String>,
    #[serde(default = "default_scope_color_mode")]
    pub scope_color_mode: String,
    #[serde(default = "default_scope_gradient")]
    pub scope_gradient: Vec<String>,
    #[serde(default)]
    pub saved_gradients: Vec<GradientPreset>,
    #[serde(default)]
    pub active_gradient_id: Option<String>,
    #[serde(default)]
    pub scope_rainbow: bool,
    #[serde(default)]
    pub particle_rainbow: bool,
    #[serde(default)]
    pub vibe_shifted_colors: bool,
    #[serde(default = "default_toy_sfx_enabled")]
    pub toy_sfx_enabled: bool,
    #[serde(default = "default_toy_sfx_volume")]
    pub toy_sfx_volume: f32,
    #[serde(default = "default_unit_scale")]
    pub scope_punch: f32,
    #[serde(default)]
    pub scope_boost: f32,
    #[serde(default = "default_unit_scale")]
    pub scope_thickness: f32,
    #[serde(default = "default_unit_scale")]
    pub scope_size: f32,
    #[serde(default)]
    pub scope_crop: f32,
    #[serde(default)]
    pub scope_x_offset: f32,
    #[serde(default)]
    pub scope_y_offset: f32,
    #[serde(default = "default_particle_color_1")]
    pub particle_color_1: String,
    #[serde(default = "default_particle_color_2")]
    pub particle_color_2: String,
    #[serde(default = "default_particle_speed")]
    pub particle_speed: f32,
    #[serde(default)]
    pub particle_direction: Option<f32>,
    #[serde(default)]
    pub mouse_control: bool,
    #[serde(default)]
    pub screen_shake: bool,
    #[serde(default = "default_shake_intensity")]
    pub shake_intensity: f32,
    #[serde(default = "default_unit_scale")]
    pub shake_sensitivity: f32,
    #[serde(default = "default_shake_decay")]
    pub shake_decay: f32,
    #[serde(default)]
    pub reactive: bool,
    #[serde(default)]
    pub use_desktop_audio: bool,
}

impl Default for VibeModeConfig {
    fn default() -> Self {
        Self {
            hw_accel: true,
            layer: "top".to_string(),
            opacity: 0.65,
            time_base_ms: default_time_base_ms(),
            bloom_intensity: default_bloom_intensity(),
            max_fps: default_max_fps(),
            vsync: false,
            scope_color: None,
            scope_color_mode: default_scope_color_mode(),
            scope_gradient: default_scope_gradient(),
            saved_gradients: Vec::new(),
            active_gradient_id: None,
            scope_rainbow: false,
            particle_rainbow: false,
            vibe_shifted_colors: false,
            toy_sfx_enabled: default_toy_sfx_enabled(),
            toy_sfx_volume: default_toy_sfx_volume(),
            scope_punch: 1.0,
            scope_boost: 0.0,
            scope_thickness: 1.0,
            scope_size: 1.0,
            scope_crop: 0.0,
            scope_x_offset: 0.0,
            scope_y_offset: 0.0,
            particle_color_1: default_particle_color_1(),
            particle_color_2: default_particle_color_2(),
            particle_speed: default_particle_speed(),
            particle_direction: None,
            mouse_control: false,
            screen_shake: false,
            shake_intensity: default_shake_intensity(),
            shake_sensitivity: 1.0,
            shake_decay: default_shake_decay(),
            reactive: false,
            use_desktop_audio: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub theme: String,
    pub glass_window: bool,
    pub pin_window: bool,
    pub webview_unload_secs: u64,
    #[serde(alias = "lock_vibe")]
    pub loop_track: bool,
    pub mood: String,
    pub bpm: f32,
    pub swing: f32,
    pub master_volume: f32,
    pub duck_level: f32,
    pub stems: StemsConfig,
    pub eq_preset: String,
    pub eq_bands: [f32; 5],
    pub tape_wobble: f32,
    pub warmth: f32,
    pub master_lpf_hz: f32,
    pub rhodes_vibrato: f32,
    pub custom_progression: CustomProgressionConfig,
    pub audio_output: AudioOutputConfig,
    pub keybinds: KeybindsConfig,
    pub sessions: SessionsConfig,
    pub vibe: VibeModeConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: "amber".to_string(),
            glass_window: false,
            pin_window: false,
            webview_unload_secs: 15,
            loop_track: false,
            mood: "jazzy".to_string(),
            bpm: 76.0,
            swing: 0.58,
            master_volume: 0.78,
            duck_level: 0.20,
            stems: StemsConfig::default(),
            eq_preset: "flat".to_string(),
            eq_bands: [0.0; 5],
            tape_wobble: 0.22,
            warmth: 0.28,
            master_lpf_hz: 9000.0,
            rhodes_vibrato: 0.32,
            custom_progression: CustomProgressionConfig::default(),
            audio_output: AudioOutputConfig::default(),
            keybinds: KeybindsConfig::default(),
            sessions: SessionsConfig::default(),
            vibe: VibeModeConfig::default(),
        }
    }
}

pub fn config_file_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("LofiAnywhere").join("settings.json")
}

pub fn load_config_from_path(path: &Path) -> AppConfig {
    let Ok(raw) = fs::read_to_string(path) else {
        return AppConfig::default();
    };
    let clean = raw.trim_start_matches('\u{FEFF}');
    serde_json::from_str::<AppConfig>(clean).unwrap_or_default()
}

pub fn load_config() -> AppConfig {
    load_config_from_path(&config_file_path())
}

pub fn save_config_to_path(cfg: &AppConfig, path: &Path) -> Result<(), String> {
    static SAVE_LOCK: OnceLock<parking_lot::Mutex<()>> = OnceLock::new();
    let _guard = SAVE_LOCK.get_or_init(|| parking_lot::Mutex::new(())).lock();

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create AppData folder: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|e| format!("Failed to write settings temp file: {e}"))?;
    fs::rename(&tmp_path, path).map_err(|e| format!("Failed to commit settings file: {e}"))?;
    Ok(())
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    save_config_to_path(cfg, &config_file_path())
}

pub fn eq_preset_bands(preset: &str) -> [f32; 5] {
    match preset {
        "bass_boost" => [4.5, 1.5, -0.5, 0.0, 0.5],
        "late_night" => [2.0, 1.0, -1.5, -4.5, -7.0],
        "background_focus" => [1.5, 0.5, -5.0, -3.5, -1.5],
        _ => [0.0, 0.0, 0.0, 0.0, 0.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_matches_requirements() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.keybinds.toggle_overlay.as_deref(), Some("Shift+Home"));
        assert!(cfg.keybinds.play_pause.is_none());
        assert!(cfg.keybinds.rewind.is_none());
        assert!(cfg.keybinds.next_track.is_none());
        assert!(cfg.keybinds.quick_duck.is_none());
        assert!(cfg.keybinds.mute.is_none());
        assert!(cfg.keybinds.loop_track.is_none());
        assert!(!cfg.audio_output.mono_audio);
        assert!(cfg.audio_output.basic_limiter);
        assert!(cfg.audio_output.device_name.is_none());
        assert!(!cfg.stems.typing.enabled);
        assert!(!cfg.sessions.ask_where_to_save);
        assert_eq!(cfg.sessions.default_format, "flac");
        assert!(cfg.vibe.hw_accel);
        assert!(cfg.audio_output.comm_attenuation_enabled);
        assert!((cfg.audio_output.comm_attenuation_strength - 0.70).abs() < 1e-4);
        assert!(cfg.audio_output.pause_on_other_media);
        assert_eq!(cfg.vibe.particle_color_1, "#FF943E");
        assert_eq!(cfg.vibe.particle_color_2, "#5B9BFF");
        assert!((cfg.vibe.particle_speed - 1.0).abs() < 1e-4);
        assert!(!cfg.vibe.reactive);
        assert!(!cfg.vibe.use_desktop_audio);
        assert!((cfg.vibe.bloom_intensity - 0.65).abs() < 1e-4);
        assert!((cfg.vibe.time_base_ms - 60.0).abs() < 1e-4);
        assert!(cfg.vibe.particle_direction.is_none());
        assert_eq!(cfg.vibe.max_fps, 60);
        assert!(!cfg.vibe.vsync);
        assert!(!cfg.vibe.use_desktop_audio);
        assert!(!cfg.glass_window);
        assert!((cfg.stems.piano.volume - 0.75).abs() < 1e-4);
        assert!((cfg.stems.bass.volume - 0.75).abs() < 1e-4);
        assert!((cfg.stems.guitar.volume - 0.75).abs() < 1e-4);
        assert!((cfg.stems.drums.volume - 0.75).abs() < 1e-4);
        assert!((cfg.stems.vinyl.volume - 0.45).abs() < 1e-4);
        assert!((cfg.stems.rain.volume - 0.42).abs() < 1e-4);
    }

    #[test]
    fn vibe_config_backfills_new_fields_from_legacy_json() {
        let raw = r#"{"vibe":{"hw_accel":true,"layer":"top","opacity":0.8}}"#;
        let cfg: AppConfig = serde_json::from_str(raw).unwrap();
        assert!((cfg.vibe.bloom_intensity - 0.65).abs() < 1e-4);
        assert!((cfg.vibe.time_base_ms - 60.0).abs() < 1e-4);
        assert!(cfg.vibe.particle_direction.is_none());
        assert_eq!(cfg.vibe.max_fps, 60);
        assert!(!cfg.vibe.vsync);
        assert!(!cfg.vibe.use_desktop_audio);
        assert!(!cfg.glass_window);
    }

    #[test]
    fn vibe_config_v122_json_deserializes_with_v130_defaults() {
        let raw = r##"{"vibe":{"hw_accel":true,"layer":"screensaver","opacity":0.75,"time_base_ms":80.0,"bloom_intensity":0.9,"max_fps":120,"vsync":true,"scope_color":"#34D399","particle_color_1":"#FF943E","particle_color_2":"#5B9BFF","particle_speed":1.4,"particle_direction":90.0,"reactive":true,"use_desktop_audio":true}}"##;
        let cfg: AppConfig = serde_json::from_str(raw).unwrap();
        assert_eq!(cfg.vibe.scope_color_mode, "solid");
        assert_eq!(cfg.vibe.scope_gradient, vec!["#E89D48", "#F2635F"]);
        assert!(!cfg.vibe.scope_rainbow);
        assert!((cfg.vibe.scope_punch - 1.0).abs() < 1e-4);
        assert!((cfg.vibe.scope_boost - 0.0).abs() < 1e-4);
        assert!((cfg.vibe.scope_thickness - 1.0).abs() < 1e-4);
        assert!((cfg.vibe.scope_size - 1.0).abs() < 1e-4);
        assert!((cfg.vibe.scope_crop - 0.0).abs() < 1e-4);
        assert!((cfg.vibe.scope_x_offset - 0.0).abs() < 1e-4);
        assert!((cfg.vibe.scope_y_offset - 0.0).abs() < 1e-4);
        assert!(!cfg.vibe.mouse_control);
        assert!(!cfg.vibe.screen_shake);
        assert!((cfg.vibe.shake_intensity - 0.80).abs() < 1e-4);
        assert!((cfg.vibe.shake_sensitivity - 1.0).abs() < 1e-4);
        assert!((cfg.vibe.shake_decay - 0.70).abs() < 1e-4);
        assert_eq!(cfg.vibe.layer, "screensaver");
        assert_eq!(cfg.vibe.max_fps, 120);
        assert_eq!(
            sanitize_scope_gradient(&["#112233".into(), "bad".into()]),
            vec!["#E89D48", "#F2635F"]
        );
        assert_eq!(
            sanitize_scope_gradient(&[
                "#112233".into(),
                "#445566".into(),
                "#778899".into(),
                "#aabbcc".into(),
                "#ddeeff".into()
            ]),
            vec!["#112233", "#445566", "#778899", "#AABBCC"]
        );
    }

    #[test]
    fn vibe_config_v130_json_deserializes_with_v140_shake_defaults() {
        let raw = r##"{"vibe":{"hw_accel":true,"layer":"top","opacity":0.7,"scope_rainbow":true,"mouse_control":true}}"##;
        let cfg: AppConfig = serde_json::from_str(raw).unwrap();
        assert!(cfg.vibe.scope_rainbow);
        assert!(cfg.vibe.mouse_control);
        assert!(!cfg.vibe.screen_shake);
        assert!((cfg.vibe.shake_intensity - 0.80).abs() < 1e-4);
        assert!((cfg.vibe.shake_sensitivity - 1.0).abs() < 1e-4);
        assert!((cfg.vibe.shake_decay - 0.70).abs() < 1e-4);
    }

    #[test]
    fn vibe_config_v140_json_deserializes_with_v141_defaults_and_preserves_saved_gradients() {
        let raw = r##"{"vibe":{"hw_accel":true,"layer":"top","opacity":0.7,"screen_shake":true,"shake_intensity":1.5}}"##;
        let cfg: AppConfig = serde_json::from_str(raw).unwrap();
        assert!(cfg.vibe.saved_gradients.is_empty());
        assert!(cfg.vibe.active_gradient_id.is_none());
        assert!(!cfg.vibe.particle_rainbow);
        assert!(!cfg.vibe.vibe_shifted_colors);
        assert!(cfg.vibe.toy_sfx_enabled);
        assert!((cfg.vibe.toy_sfx_volume - 0.75).abs() < 1e-4);
        assert!(cfg.keybinds.particle_pull.is_none());
        assert!(cfg.keybinds.particle_magnetize.is_none());

        let sanitized = sanitize_gradient_presets(&[
            GradientPreset {
                id: "dup".into(),
                name: "Warm Dusk".into(),
                stops: vec!["#ff943e".into(), "#f2635f".into()],
            },
            GradientPreset {
                id: "dup".into(),
                name: "   ".into(),
                stops: vec!["bad".into()],
            },
        ]);
        assert_eq!(sanitized.len(), 2);
        assert_ne!(sanitized[0].id, sanitized[1].id);
        assert_eq!(sanitized[0].stops, vec!["#FF943E", "#F2635F"]);
        assert_eq!(sanitized[1].name, "Custom 2");
        assert_eq!(sanitized[1].stops, default_scope_gradient());

        let test_path = std::env::temp_dir().join("lofianywhere_grad_persist_test.json");
        let _ = fs::remove_file(&test_path);
        let mut with_saved = AppConfig::default();
        with_saved.vibe.saved_gradients = sanitized.clone();
        with_saved.vibe.active_gradient_id = Some(sanitized[0].id.clone());
        save_config_to_path(&with_saved, &test_path).unwrap();
        let reloaded = load_config_from_path(&test_path);
        let _ = fs::remove_file(&test_path);
        assert_eq!(reloaded.vibe.saved_gradients, sanitized);
        assert_eq!(reloaded.vibe.active_gradient_id.as_deref(), Some("dup"));
    }

    #[test]
    fn config_path_lives_in_appdata() {
        let path = config_file_path();
        let text = path.to_string_lossy().to_lowercase();
        assert!(text.contains("lofianywhere"));
        assert!(text.ends_with("settings.json"));
    }

    #[test]
    fn stereo_width_does_not_require_stream_rebuild() {
        let a = AudioOutputConfig::default();
        let mut b = a.clone();
        b.stereo_width = 0.65;
        b.output_trim_db = -2.0;
        b.mono_audio = true;
        b.basic_limiter = false;
        assert!(!needs_stream_rebuild(&a, &b));

        let mut c = a.clone();
        c.device_name = Some("Headphones".to_string());
        assert!(needs_stream_rebuild(&a, &c));
    }

    #[test]
    fn concurrent_save_config_is_race_free() {
        let test_path = std::env::temp_dir().join("lofianywhere_concurrent_cfg_test.json");
        let _ = fs::remove_file(&test_path);
        std::thread::scope(|s| {
            for i in 0..16 {
                let p = &test_path;
                s.spawn(move || {
                    let mut cfg = AppConfig::default();
                    cfg.bpm = 70.0 + i as f32;
                    save_config_to_path(&cfg, p).expect("Concurrent save should succeed cleanly");
                });
            }
        });
        let raw = fs::read_to_string(&test_path).expect("Saved config must be readable");
        let parsed: AppConfig = serde_json::from_str(&raw).expect("Saved config must be valid JSON");
        assert!(parsed.bpm >= 70.0 && parsed.bpm <= 85.0);
        let _ = fs::remove_file(&test_path);
    }

    #[test]
    fn load_config_handles_utf8_bom() {
        let test_path = std::env::temp_dir().join("lofianywhere_bom_cfg_test.json");
        let _ = fs::remove_file(&test_path);
        let mut cfg = AppConfig::default();
        cfg.theme = "cobalt".to_string();
        cfg.bpm = 83.0;
        let json = serde_json::to_string_pretty(&cfg).unwrap();
        let with_bom = format!("\u{FEFF}{json}");
        fs::write(&test_path, with_bom).unwrap();
        let loaded = load_config_from_path(&test_path);
        let _ = fs::remove_file(&test_path);
        assert_eq!(loaded.theme, "cobalt");
        assert!((loaded.bpm - 83.0).abs() < 1e-4);
    }
}
