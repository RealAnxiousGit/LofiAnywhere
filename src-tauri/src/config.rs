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
            piano: StemConfig { enabled: true, volume: 0.78 },
            bass: StemConfig { enabled: true, volume: 0.76 },
            guitar: StemConfig { enabled: true, volume: 0.56 },
            drums: StemConfig { enabled: true, volume: 0.74 },
            vinyl: StemConfig { enabled: true, volume: 0.34 },
            rain: StemConfig { enabled: true, volume: 0.24 },
            typing: StemConfig { enabled: false, volume: 0.52 },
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VibeModeConfig {
    pub hw_accel: bool,
    pub layer: String,
    pub opacity: f32,
}

impl Default for VibeModeConfig {
    fn default() -> Self {
        Self {
            hw_accel: true,
            layer: "top".to_string(),
            opacity: 0.65,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub theme: String,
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

pub fn load_config() -> AppConfig {
    let path = config_file_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    serde_json::from_str::<AppConfig>(&raw).unwrap_or_default()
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
}
