use crate::audio::dsp::VISUALIZER_BINS;
use crate::audio::engine::PlaybackSnapshot;
use crate::audio::output::{AudioDeviceList, AudioEngineStatus};
use crate::audio::radio::build_track_spec;
use crate::audio::recorder::{build_default_export_path, export_pcm_to_target, ActiveRecording};
use crate::audio::theory::{decode_vibe_seed, voice_lead_progression};
use crate::audio::AudioHost;
use crate::config::{
    eq_preset_bands, sanitize_gradient_presets, sanitize_scope_gradient, AppConfig,
    AudioOutputConfig, KeybindsConfig, SessionsConfig, VibeModeConfig,
};
use crate::hotkeys::sync_hotkeys;
use crate::keystroke_bridge::{
    read_preset_json, send_bridge_cmd, write_preset_json, KeystrokeBridgeState,
};
use crate::notify::{reveal_file_in_explorer, show_saved_notification};
use crate::updater::{
    download_and_stage_update, spawn_updater_helper, UpdateInfo, UpdateState,
};
use crate::vibe::{exit_screensaver_to_top, refresh_vibe_window, toggle_vibe_mode};
use crate::vibe_toys::{has_any_toy_bind, VibeToysState};
use crate::wallpaper_shake::{WallpaperShakeState, WallpaperStatusPayload};
use crate::window::{
    apply_glass_window, finalize_hide_overlay, quit_application, request_close_overlay,
    AppControlState,
};
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct PendingSessionExport {
    pub pcm_path: PathBuf,
    pub sample_rate: u32,
}

pub struct PendingExportState(pub Mutex<Option<PendingSessionExport>>);

#[derive(Debug, Clone, Serialize)]
pub struct InitialStatePayload {
    pub config: AppConfig,
    pub playback: PlaybackSnapshot,
    pub audio_status: AudioEngineStatus,
    pub devices: AudioDeviceList,
    pub vibe_active: bool,
    pub recording: bool,
    pub count_in_waiting: bool,
    pub count_in_beat: Option<u32>,
    pub recording_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecordingStatusPayload {
    pub recording: bool,
    pub count_in_waiting: bool,
    pub count_in_beat: Option<u32>,
    pub elapsed_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreparedExportPayload {
    pub suggested_path: String,
    pub ask_where_to_save: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct VibeFramePayload {
    pub wave: Vec<f32>,
    pub theme: String,
    pub hw_accel: bool,
    pub layer: String,
    pub opacity: f32,
    pub time_base_ms: f32,
    pub bloom_intensity: f32,
    pub max_fps: u32,
    pub vsync: bool,
    pub is_playing: bool,
    pub scope_color: Option<String>,
    pub scope_color_mode: String,
    pub scope_gradient: Vec<String>,
    pub scope_rainbow: bool,
    pub particle_rainbow: bool,
    pub vibe_shifted_colors: bool,
    pub use_desktop_audio: bool,
    pub scope_punch: f32,
    pub scope_boost: f32,
    pub scope_thickness: f32,
    pub scope_size: f32,
    pub scope_crop: f32,
    pub scope_x_offset: f32,
    pub scope_y_offset: f32,
    pub particle_color_1: String,
    pub particle_color_2: String,
    pub particle_speed: f32,
    pub particle_direction: Option<f32>,
    pub mouse_control: bool,
    pub cursor_x: Option<f32>,
    pub cursor_y: Option<f32>,
    pub screen_shake: bool,
    pub shake_x: f32,
    pub shake_y: f32,
    pub reactive: bool,
    pub audio_energy: f32,
    pub kick_energy: f32,
    pub pull_active: bool,
    pub push_active: bool,
    pub magnetize_active: bool,
    pub explode_seq: u32,
    pub strike_seq: u32,
    pub mood: String,
    pub key_root: String,
    pub mode: String,
    pub track_number: u32,
    pub chord_tension: f32,
    pub flow_progress: f32,
    pub phase: String,
}

fn read_recording_status(audio: &AudioHost) -> RecordingStatusPayload {
    let rec_guard = audio.recording.lock();
    let (active_rec, waiting, beat) = audio.engine.lock().recording_count_in_status();
    let elapsed_secs = match rec_guard.as_ref() {
        Some(r) if active_rec => r.elapsed_secs(),
        _ => 0,
    };
    RecordingStatusPayload {
        recording: rec_guard.is_some() && active_rec,
        count_in_waiting: waiting,
        count_in_beat: beat,
        elapsed_secs,
    }
}

#[tauri::command]
pub fn get_initial_state(
    audio: State<'_, AudioHost>,
    ctrl: State<'_, AppControlState>,
) -> InitialStatePayload {
    let rec = read_recording_status(&audio);
    InitialStatePayload {
        config: audio.config.lock().clone(),
        playback: audio.snapshot(),
        audio_status: audio.output_status(),
        devices: audio.cached_devices(),
        vibe_active: ctrl.vibe_active.load(Ordering::Acquire),
        recording: rec.recording,
        count_in_waiting: rec.count_in_waiting,
        count_in_beat: rec.count_in_beat,
        recording_secs: rec.elapsed_secs,
    }
}

#[tauri::command]
pub fn get_playback_snapshot(audio: State<'_, AudioHost>) -> PlaybackSnapshot {
    audio.snapshot()
}

#[tauri::command]
pub fn get_visualizer_frame(audio: State<'_, AudioHost>) -> Vec<f32> {
    let bins: [f32; VISUALIZER_BINS] = audio.visualizer_frame();
    bins.to_vec()
}

#[tauri::command]
pub async fn get_vibe_frame(app: AppHandle, audio: State<'_, AudioHost>) -> Result<VibeFramePayload, String> {
    let cfg = audio.config.lock().clone();
    let time_base_ms = cfg.vibe.time_base_ms.clamp(15.0, 180.0);
    let scope_boost = cfg.vibe.scope_boost.clamp(0.0, 2.0);
    let (wave, audio_energy, kick_energy, is_playing) = if cfg.vibe.use_desktop_audio {
        let w = audio.desktop_oscilloscope_frame_ms(time_base_ms, scope_boost);
        let (e, k) = audio.desktop_vibe_energy();
        (w, e, k, true)
    } else {
        audio.vibe_audio_snapshot(time_base_ms, scope_boost)
    };
    let ctrl = app.state::<AppControlState>();
    let vibe_active = ctrl.vibe_active.load(Ordering::Acquire);
    let recording_kb = ctrl.is_recording_keybind.load(Ordering::Acquire);
    let toy = app
        .state::<VibeToysState>()
        .poll_and_update(&cfg.keybinds, vibe_active, recording_kb);
    audio.update_toy_sfx(&toy);
    if toy.explode_fired {
        app.state::<WallpaperShakeState>().inject_explode_impulse();
    }
    if toy.strike_fired {
        app.state::<WallpaperShakeState>().inject_strike_impulse();
    }
    let need_cursor = cfg.vibe.mouse_control || has_any_toy_bind(&cfg.keybinds);
    let cursor = if need_cursor {
        crate::vibe::normalized_vibe_cursor(&app)
    } else {
        None
    };
    let music_ctx = audio.vibe_music_context();
    let (shake_x, shake_y) = if cfg.vibe.screen_shake {
        app.state::<WallpaperShakeState>().current_offset()
    } else {
        (0.0, 0.0)
    };
    let scope_color_mode = if cfg.vibe.scope_color_mode == "gradient" {
        "gradient".to_string()
    } else {
        "solid".to_string()
    };
    Ok(VibeFramePayload {
        wave: wave.to_vec(),
        theme: cfg.theme,
        hw_accel: cfg.vibe.hw_accel,
        layer: cfg.vibe.layer,
        opacity: cfg.vibe.opacity,
        time_base_ms,
        bloom_intensity: cfg.vibe.bloom_intensity.clamp(0.0, 1.5),
        max_fps: match cfg.vibe.max_fps {
            0 | 30 | 60 | 90 | 120 => cfg.vibe.max_fps,
            _ => 60,
        },
        vsync: cfg.vibe.vsync,
        is_playing,
        scope_color: cfg.vibe.scope_color,
        scope_color_mode,
        scope_gradient: sanitize_scope_gradient(&cfg.vibe.scope_gradient),
        scope_rainbow: cfg.vibe.scope_rainbow,
        particle_rainbow: cfg.vibe.particle_rainbow,
        vibe_shifted_colors: cfg.vibe.vibe_shifted_colors,
        use_desktop_audio: cfg.vibe.use_desktop_audio,
        scope_punch: cfg.vibe.scope_punch.clamp(0.5, 3.0),
        scope_boost,
        scope_thickness: cfg.vibe.scope_thickness.clamp(0.4, 3.0),
        scope_size: cfg.vibe.scope_size.clamp(0.25, 1.75),
        scope_crop: cfg.vibe.scope_crop.clamp(0.0, 0.80),
        scope_x_offset: cfg.vibe.scope_x_offset.clamp(-0.50, 0.50),
        scope_y_offset: cfg.vibe.scope_y_offset.clamp(-0.50, 0.50),
        particle_color_1: cfg.vibe.particle_color_1,
        particle_color_2: cfg.vibe.particle_color_2,
        particle_speed: cfg.vibe.particle_speed.clamp(0.3, 10.0),
        particle_direction: cfg.vibe.particle_direction.map(|d| d.rem_euclid(360.0)),
        mouse_control: cfg.vibe.mouse_control,
        cursor_x: cursor.map(|c| c.0),
        cursor_y: cursor.map(|c| c.1),
        screen_shake: cfg.vibe.screen_shake,
        shake_x,
        shake_y,
        reactive: cfg.vibe.reactive,
        audio_energy,
        kick_energy,
        pull_active: toy.pull_active,
        push_active: toy.push_active,
        magnetize_active: toy.magnetize_active,
        explode_seq: toy.explode_seq,
        strike_seq: toy.strike_seq,
        mood: music_ctx.mood,
        key_root: music_ctx.key_root,
        mode: music_ctx.mode,
        track_number: music_ctx.track_number,
        chord_tension: music_ctx.chord_tension,
        flow_progress: music_ctx.flow_progress,
        phase: music_ctx.phase,
    })
}

#[tauri::command]
pub fn toggle_play(audio: State<'_, AudioHost>) -> PlaybackSnapshot {
    audio.engine.lock().toggle_play();
    audio.snapshot()
}

#[tauri::command]
pub fn next_track(audio: State<'_, AudioHost>) -> PlaybackSnapshot {
    audio.engine.lock().next_track(None);
    audio.snapshot()
}

#[tauri::command]
pub fn rewind_phrase(audio: State<'_, AudioHost>) -> PlaybackSnapshot {
    audio.engine.lock().rewind();
    audio.snapshot()
}

#[tauri::command]
pub fn set_loop_track(audio: State<'_, AudioHost>, looped: bool) -> PlaybackSnapshot {
    audio.update_config_and_sync(|c| c.loop_track = looped);
    audio.snapshot()
}

#[tauri::command]
pub fn set_mood(audio: State<'_, AudioHost>, mood: String) -> PlaybackSnapshot {
    let cfg = audio.update_config_and_sync(|c| c.mood = mood.clone());
    let mut eng = audio.engine.lock();
    eng.cfg = cfg;
    eng.switch_mood(&mood);
    eng.snapshot()
}

#[tauri::command]
pub fn set_bpm(audio: State<'_, AudioHost>, bpm: f32) -> PlaybackSnapshot {
    audio.update_config_and_sync(|c| c.bpm = bpm.clamp(58.0, 96.0));
    audio.snapshot()
}

#[tauri::command]
pub fn set_swing(audio: State<'_, AudioHost>, swing: f32) -> PlaybackSnapshot {
    audio.update_config_and_sync(|c| c.swing = swing.clamp(0.50, 0.65));
    audio.snapshot()
}

#[tauri::command]
pub fn set_master_volume(audio: State<'_, AudioHost>, volume: f32) -> AppConfig {
    audio.update_config_and_sync(|c| c.master_volume = volume.clamp(0.0, 1.0))
}

#[tauri::command]
pub fn toggle_duck(audio: State<'_, AudioHost>) -> PlaybackSnapshot {
    audio.engine.lock().toggle_duck();
    audio.snapshot()
}

#[tauri::command]
pub fn toggle_mute(audio: State<'_, AudioHost>) -> PlaybackSnapshot {
    audio.engine.lock().toggle_mute();
    audio.snapshot()
}

#[tauri::command]
pub fn set_stem(
    audio: State<'_, AudioHost>,
    stem: String,
    enabled: bool,
    volume: f32,
) -> AppConfig {
    let vol = volume.clamp(0.0, 1.0);
    audio.update_config_and_sync(|c| {
        let target = match stem.as_str() {
            "piano" => &mut c.stems.piano,
            "bass" => &mut c.stems.bass,
            "guitar" => &mut c.stems.guitar,
            "drums" => &mut c.stems.drums,
            "vinyl" => &mut c.stems.vinyl,
            "rain" => &mut c.stems.rain,
            "typing" => &mut c.stems.typing,
            _ => return,
        };
        target.enabled = enabled;
        target.volume = vol;
    })
}

#[tauri::command]
pub fn set_stems_enabled(audio: State<'_, AudioHost>, enabled_map: HashMap<String, bool>) -> AppConfig {
    audio.update_config_and_sync(|c| {
        if let Some(&v) = enabled_map.get("piano") { c.stems.piano.enabled = v; }
        if let Some(&v) = enabled_map.get("bass") { c.stems.bass.enabled = v; }
        if let Some(&v) = enabled_map.get("guitar") { c.stems.guitar.enabled = v; }
        if let Some(&v) = enabled_map.get("drums") { c.stems.drums.enabled = v; }
        if let Some(&v) = enabled_map.get("vinyl") { c.stems.vinyl.enabled = v; }
        if let Some(&v) = enabled_map.get("rain") { c.stems.rain.enabled = v; }
        if let Some(&v) = enabled_map.get("typing") { c.stems.typing.enabled = v; }
    })
}

#[tauri::command]
pub fn set_eq_preset(audio: State<'_, AudioHost>, preset: String) -> AppConfig {
    audio.update_config_and_sync(|c| {
        c.eq_preset = preset.clone();
        if preset != "custom" {
            c.eq_bands = eq_preset_bands(&preset);
        }
    })
}

#[tauri::command]
pub fn set_eq_band(audio: State<'_, AudioHost>, index: usize, gain_db: f32) -> AppConfig {
    audio.update_config_and_sync(|c| {
        if index < 5 {
            c.eq_bands[index] = gain_db.clamp(-12.0, 12.0);
            c.eq_preset = "custom".to_string();
        }
    })
}

#[tauri::command]
pub fn set_dsp_params(
    audio: State<'_, AudioHost>,
    tape_wobble: f32,
    warmth: f32,
    master_lpf_hz: f32,
    rhodes_vibrato: f32,
) -> AppConfig {
    audio.update_config_and_sync(|c| {
        c.tape_wobble = tape_wobble.clamp(0.0, 1.0);
        c.warmth = warmth.clamp(0.0, 1.0);
        c.master_lpf_hz = master_lpf_hz.clamp(2200.0, 16000.0);
        c.rhodes_vibrato = rhodes_vibrato.clamp(0.0, 1.0);
    })
}

#[tauri::command]
pub fn set_custom_progression(
    audio: State<'_, AudioHost>,
    ctrl: State<'_, AppControlState>,
    root: String,
    mode: String,
    chords: Vec<String>,
) -> Result<InitialStatePayload, String> {
    if chords.is_empty() {
        return Err("Select at least one chord.".to_string());
    }
    let cfg = audio.update_config_and_sync(|c| {
        c.mood = "custom".to_string();
        c.custom_progression.root = root.clone();
        c.custom_progression.mode = mode.clone();
        c.custom_progression.chords = chords.clone();
    });
    let mut eng = audio.engine.lock();
    eng.cfg = cfg.clone();
    let track = build_track_spec(eng.seq.track.track_number + 1, eng.seq.track.seed + 17, &cfg, None, None);
    eng.next_track(Some(track));
    let playback = eng.snapshot();
    drop(eng);

    let rec = read_recording_status(&audio);
    Ok(InitialStatePayload {
        config: cfg,
        playback,
        audio_status: audio.output_status(),
        devices: audio.cached_devices(),
        vibe_active: ctrl.vibe_active.load(Ordering::Acquire),
        recording: rec.recording,
        count_in_waiting: rec.count_in_waiting,
        count_in_beat: rec.count_in_beat,
        recording_secs: rec.elapsed_secs,
    })
}

#[tauri::command]
pub fn apply_vibe_seed(
    audio: State<'_, AudioHost>,
    ctrl: State<'_, AppControlState>,
    seed_str: String,
) -> Result<InitialStatePayload, String> {
    let parsed = decode_vibe_seed(&seed_str)?;
    let cfg = audio.update_config_and_sync(|c| {
        c.bpm = parsed.bpm;
        c.swing = parsed.swing;
        c.mood = parsed.mood.clone();
        c.custom_progression.root = parsed.key_root.clone();
        c.custom_progression.mode = parsed.mode.clone();
        c.custom_progression.chords = parsed.chords.clone();
        c.eq_preset = parsed.eq_preset.clone();
        if parsed.eq_preset != "custom" {
            c.eq_bands = eq_preset_bands(&parsed.eq_preset);
        }
    });

    let mut eng = audio.engine.lock();
    eng.cfg = cfg.clone();
    let voiced = voice_lead_progression(&parsed.key_root, &parsed.mode, &parsed.chords);
    let mut track = build_track_spec(
        eng.seq.track.track_number + 1,
        parsed.seed,
        &cfg,
        Some(parsed.bpm),
        Some(parsed.swing),
    );
    track.key_root = parsed.key_root;
    track.mode = parsed.mode;
    track.chords = voiced;
    eng.next_track(Some(track));
    let playback = eng.snapshot();
    drop(eng);

    let rec = read_recording_status(&audio);
    Ok(InitialStatePayload {
        config: cfg,
        playback,
        audio_status: audio.output_status(),
        devices: audio.cached_devices(),
        vibe_active: ctrl.vibe_active.load(Ordering::Acquire),
        recording: rec.recording,
        count_in_waiting: rec.count_in_waiting,
        count_in_beat: rec.count_in_beat,
        recording_secs: rec.elapsed_secs,
    })
}

#[tauri::command]
pub fn list_audio_devices(audio: State<'_, AudioHost>) -> (AudioDeviceList, AudioEngineStatus) {
    (audio.list_devices(), audio.output_status())
}

#[tauri::command]
pub fn update_audio_output(
    audio: State<'_, AudioHost>,
    output_cfg: AudioOutputConfig,
) -> Result<(AppConfig, AudioEngineStatus, AudioDeviceList), String> {
    let status = audio.rebuild_audio_output(output_cfg)?;
    let cfg = audio.config.lock().clone();
    let devices = audio.list_devices();
    Ok((cfg, status, devices))
}

#[tauri::command]
pub fn update_keybinds(
    app: AppHandle,
    audio: State<'_, AudioHost>,
    keybinds: KeybindsConfig,
) -> Result<AppConfig, String> {
    let prev = audio.config.lock().keybinds.clone();
    if let Err(err) = sync_hotkeys(&app, &keybinds) {
        let _ = sync_hotkeys(&app, &prev);
        return Err(err);
    }
    Ok(audio.update_config_and_sync(|c| c.keybinds = keybinds))
}

#[tauri::command]
pub fn set_recording_keybind(ctrl: State<'_, AppControlState>, recording: bool) {
    ctrl.is_recording_keybind.store(recording, Ordering::Release);
}

#[tauri::command]
pub fn update_appearance(
    app: AppHandle,
    audio: State<'_, AudioHost>,
    theme: String,
    pin_window: bool,
    webview_unload_secs: u64,
    glass_window: bool,
) -> AppConfig {
    let cfg = audio.update_config_and_sync(|c| {
        c.theme = theme;
        c.pin_window = pin_window;
        c.webview_unload_secs = webview_unload_secs;
        c.glass_window = glass_window;
    });
    if let Some(win) = app.get_webview_window("main") {
        apply_glass_window(&win, glass_window);
    }
    refresh_vibe_window(&app, false);
    cfg
}

#[tauri::command]
pub async fn toggle_vibe(app: AppHandle, enable: bool) -> Result<bool, String> {
    let app_clone = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || toggle_vibe_mode(&app_clone, enable))
        .await
        .map_err(|e| format!("Vibe Mode task panicked: {e}"))??;
    app.state::<WallpaperShakeState>().sync_now();
    Ok(res)
}

#[tauri::command]
pub async fn exit_screensaver(app: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        exit_screensaver_to_top(&app);
    })
    .await;
}

#[tauri::command]
pub async fn update_vibe_settings(
    app: AppHandle,
    audio: State<'_, AudioHost>,
    vibe_cfg: VibeModeConfig,
) -> Result<AppConfig, String> {
    let (prev_hw, prev_vsync) = {
        let cfg = audio.config.lock();
        (cfg.vibe.hw_accel, cfg.vibe.vsync)
    };
    let cfg = audio.update_config_and_sync(|c| {
        c.vibe = vibe_cfg.clone();
        c.vibe.layer = match c.vibe.layer.as_str() {
            "desktop" => "desktop".to_string(),
            "screensaver" => "screensaver".to_string(),
            _ => "top".to_string(),
        };
        c.vibe.opacity = c.vibe.opacity.clamp(0.15, 1.0);
        c.vibe.time_base_ms = c.vibe.time_base_ms.clamp(15.0, 180.0);
        c.vibe.bloom_intensity = c.vibe.bloom_intensity.clamp(0.0, 1.5);
        c.vibe.max_fps = match c.vibe.max_fps {
            0 | 30 | 60 | 90 | 120 => c.vibe.max_fps,
            _ => 60,
        };
        c.vibe.scope_color_mode = if c.vibe.scope_color_mode == "gradient" {
            "gradient".to_string()
        } else {
            "solid".to_string()
        };
        c.vibe.scope_gradient = sanitize_scope_gradient(&c.vibe.scope_gradient);
        c.vibe.saved_gradients = sanitize_gradient_presets(&c.vibe.saved_gradients);
        if let Some(ref aid) = c.vibe.active_gradient_id {
            if !c.vibe.saved_gradients.iter().any(|p| p.id == *aid) {
                c.vibe.active_gradient_id = None;
            }
        }
        c.vibe.toy_sfx_volume = c.vibe.toy_sfx_volume.clamp(0.0, 1.0);
        c.vibe.scope_punch = c.vibe.scope_punch.clamp(0.5, 3.0);
        c.vibe.scope_boost = c.vibe.scope_boost.clamp(0.0, 2.0);
        c.vibe.scope_thickness = c.vibe.scope_thickness.clamp(0.4, 3.0);
        c.vibe.scope_size = c.vibe.scope_size.clamp(0.25, 1.75);
        c.vibe.scope_crop = c.vibe.scope_crop.clamp(0.0, 0.80);
        c.vibe.scope_x_offset = c.vibe.scope_x_offset.clamp(-0.50, 0.50);
        c.vibe.scope_y_offset = c.vibe.scope_y_offset.clamp(-0.50, 0.50);
        c.vibe.particle_speed = c.vibe.particle_speed.clamp(0.3, 10.0);
        c.vibe.particle_direction = c.vibe.particle_direction.map(|d| d.rem_euclid(360.0));
        c.vibe.shake_intensity = c.vibe.shake_intensity.clamp(0.0, 3.0);
        c.vibe.shake_sensitivity = c.vibe.shake_sensitivity.clamp(0.5, 2.0);
        c.vibe.shake_decay = c.vibe.shake_decay.clamp(0.25, 3.0);
    });
    app.state::<WallpaperShakeState>().sync_now();
    refresh_vibe_window(
        &app,
        prev_hw != cfg.vibe.hw_accel || prev_vsync != cfg.vibe.vsync,
    );
    let vibe_on = app
        .state::<AppControlState>()
        .vibe_active
        .load(Ordering::Acquire);
    audio.sync_desktop_loopback(vibe_on);
    Ok(cfg)
}

#[tauri::command]
pub fn get_wallpaper_status(shake: State<'_, WallpaperShakeState>) -> WallpaperStatusPayload {
    shake.status()
}

#[tauri::command]
pub async fn scan_wallpaper_engine(app: AppHandle) -> Result<WallpaperStatusPayload, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<WallpaperShakeState>().scan_wpe_now())
        .await
        .map_err(|e| format!("Wallpaper Engine scan panicked: {e}"))
}

#[tauri::command]
pub fn launch_wallpaper_engine(app: AppHandle) {
    app.state::<WallpaperShakeState>().launch_wallpaper_engine(app.clone());
}

#[tauri::command]
pub async fn get_keystroke_available(
    app: AppHandle,
    ks: State<'_, KeystrokeBridgeState>,
) -> Result<bool, String> {
    let now = tauri::async_runtime::spawn_blocking(crate::keystroke_bridge::is_keystroke_connected)
        .await
        .map_err(|e| format!("Keystroke availability check failed: {e}"))?;
    let prev = ks.connected.swap(now, Ordering::AcqRel);
    if now != prev {
        let _ = app.emit("keystroke:availability", now);
    }
    Ok(now)
}

#[tauri::command]
pub async fn get_keystroke_state() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let resp = send_bridge_cmd(serde_json::json!({ "cmd": "get_state" }))?;
        resp.get("state")
            .cloned()
            .ok_or_else(|| "Missing state in Keystroke bridge response.".to_string())
    })
    .await
    .map_err(|e| format!("Keystroke state task failed: {e}"))?
}

#[tauri::command]
pub async fn set_keystroke_config(config: serde_json::Value) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let resp = send_bridge_cmd(serde_json::json!({ "cmd": "set_config", "config": config }))?;
        resp.get("state")
            .cloned()
            .ok_or_else(|| "Missing state in Keystroke bridge response.".to_string())
    })
    .await
    .map_err(|e| format!("Keystroke config task failed: {e}"))?
}

#[tauri::command]
pub async fn save_keystroke_preset(
    preset: serde_json::Value,
    select: bool,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let resp = send_bridge_cmd(serde_json::json!({
            "cmd": "save_custom_preset",
            "preset": preset,
            "select": select,
        }))?;
        resp.get("state")
            .cloned()
            .ok_or_else(|| "Missing state in Keystroke bridge response.".to_string())
    })
    .await
    .map_err(|e| format!("Keystroke save preset task failed: {e}"))?
}

#[tauri::command]
pub async fn delete_keystroke_preset(id: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let resp = send_bridge_cmd(serde_json::json!({
            "cmd": "delete_custom_preset",
            "id": id,
        }))?;
        resp.get("state")
            .cloned()
            .ok_or_else(|| "Missing state in Keystroke bridge response.".to_string())
    })
    .await
    .map_err(|e| format!("Keystroke delete preset task failed: {e}"))?
}

#[tauri::command]
pub async fn keystroke_action(
    app: AppHandle,
    action: String,
    enabled: Option<bool>,
) -> Result<Option<serde_json::Value>, String> {
    let payload = match action.as_str() {
        "test_sound" => serde_json::json!({ "cmd": "test_sound" }),
        "open_editor" => serde_json::json!({ "cmd": "open_editor" }),
        "open_folder" => serde_json::json!({ "cmd": "open_folder" }),
        "snap_to_tray" => serde_json::json!({ "cmd": "snap_to_tray" }),
        "set_startup" => serde_json::json!({ "cmd": "set_startup", "enabled": enabled.unwrap_or(false) }),
        "quit" => serde_json::json!({ "cmd": "quit" }),
        _ => return Err(format!("Unknown Keystroke action: {action}")),
    };
    let is_quit = action == "quit";
    let resp = tauri::async_runtime::spawn_blocking(move || send_bridge_cmd(payload))
        .await
        .map_err(|e| format!("Keystroke action task failed: {e}"))??;
    if is_quit {
        app.state::<KeystrokeBridgeState>()
            .connected
            .store(false, Ordering::Release);
        let _ = app.emit("keystroke:availability", false);
    }
    Ok(resp.get("state").cloned())
}

#[tauri::command]
pub fn read_keystroke_preset_file(path: String) -> Result<String, String> {
    read_preset_json(&path)
}

#[tauri::command]
pub fn write_keystroke_preset_file(path: String, content: String) -> Result<(), String> {
    write_preset_json(&path, &content)
}

#[tauri::command]
pub fn update_sessions_config(
    audio: State<'_, AudioHost>,
    sessions: SessionsConfig,
) -> AppConfig {
    audio.update_config_and_sync(|c| {
        c.sessions = sessions;
    })
}

#[tauri::command]
pub fn start_session_recording(audio: State<'_, AudioHost>) -> Result<RecordingStatusPayload, String> {
    {
        let rec_slot = audio.recording.lock();
        if rec_slot.is_some() {
            drop(rec_slot);
            return Ok(read_recording_status(&audio));
        }
    }
    let sr = audio.output_status().sample_rate.max(8000);
    let (active, tap_tx, started_ms) = ActiveRecording::start(sr, false)?;
    audio.engine.lock().arm_recording_count_in(tap_tx, started_ms);
    *audio.recording.lock() = Some(active);
    Ok(read_recording_status(&audio))
}

#[tauri::command]
pub fn cancel_recording_count_in(audio: State<'_, AudioHost>) -> RecordingStatusPayload {
    audio.engine.lock().cancel_recording_count_in();
    if let Some(active) = audio.recording.lock().take() {
        let (_, _, pcm_path) = active.stop();
        let _ = fs::remove_file(pcm_path);
    }
    read_recording_status(&audio)
}

#[tauri::command]
pub fn get_recording_status(audio: State<'_, AudioHost>) -> RecordingStatusPayload {
    read_recording_status(&audio)
}

#[tauri::command]
pub fn prepare_session_export(
    audio: State<'_, AudioHost>,
    pending: State<'_, PendingExportState>,
) -> Result<PreparedExportPayload, String> {
    let active = audio
        .recording
        .lock()
        .take()
        .ok_or_else(|| "No active session recording.".to_string())?;
    audio.engine.lock().set_recorder_tap(None);
    let (started_at, sample_rate, pcm_path) = active.stop();

    let sess_cfg = audio.config.lock().sessions.clone();
    let suggested = build_default_export_path(
        started_at,
        &sess_cfg.output_dir,
        &sess_cfg.default_format,
    );

    *pending.0.lock() = Some(PendingSessionExport {
        pcm_path,
        sample_rate,
    });

    Ok(PreparedExportPayload {
        suggested_path: suggested.to_string_lossy().into_owned(),
        ask_where_to_save: sess_cfg.ask_where_to_save,
    })
}

#[tauri::command]
pub async fn finish_session_export(
    app: AppHandle,
    pending: State<'_, PendingExportState>,
    target_path: String,
) -> Result<String, String> {
    let job = pending
        .0
        .lock()
        .take()
        .ok_or_else(|| "No pending session export.".to_string())?;

    let target = PathBuf::from(&target_path);
    let pcm_path = job.pcm_path;
    let sr = job.sample_rate;

    let res = tauri::async_runtime::spawn_blocking(move || {
        let encode_res = export_pcm_to_target(&pcm_path, sr, &target);
        let _ = fs::remove_file(&pcm_path);
        encode_res.map(|_| target.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| format!("Export task panicked: {e}"))??;

    show_saved_notification(&res);
    let _ = app.emit("session:saved", res.clone());
    Ok(res)
}

#[tauri::command]
pub fn cancel_session_export(pending: State<'_, PendingExportState>) {
    if let Some(job) = pending.0.lock().take() {
        let _ = fs::remove_file(job.pcm_path);
    }
}

#[tauri::command]
pub fn reveal_in_explorer(path: String) {
    reveal_file_in_explorer(&path);
}

#[tauri::command]
pub fn request_close(app: AppHandle) {
    request_close_overlay(&app);
}

#[tauri::command]
pub fn hide_overlay_after_animation(app: AppHandle) {
    finalize_hide_overlay(&app);
}

#[tauri::command]
pub fn get_update_status(state: State<'_, UpdateState>) -> Option<UpdateInfo> {
    state.0.lock().clone()
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let info = app
        .state::<UpdateState>()
        .0
        .lock()
        .clone()
        .ok_or_else(|| "No pending update is available.".to_string())?;

    let script_path = tauri::async_runtime::spawn_blocking(move || download_and_stage_update(&info))
        .await
        .map_err(|e| format!("Update download task failed: {e}"))??;

    spawn_updater_helper(&script_path)?;
    quit_application(&app);
    Ok(())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    quit_application(&app);
}
