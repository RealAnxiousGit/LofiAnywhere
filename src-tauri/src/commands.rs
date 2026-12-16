use crate::audio::dsp::VISUALIZER_BINS;
use crate::audio::engine::PlaybackSnapshot;
use crate::audio::output::{AudioDeviceList, AudioEngineStatus};
use crate::audio::radio::build_track_spec;
use crate::audio::theory::{decode_vibe_seed, voice_lead_progression};
use crate::audio::AudioHost;
use crate::config::{eq_preset_bands, AppConfig, AudioOutputConfig, KeybindsConfig};
use crate::hotkeys::sync_hotkeys;
use crate::window::{finalize_hide_overlay, request_close_overlay, AppControlState};
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, State};

#[derive(Debug, Clone, Serialize)]
pub struct InitialStatePayload {
    pub config: AppConfig,
    pub playback: PlaybackSnapshot,
    pub audio_status: AudioEngineStatus,
    pub devices: AudioDeviceList,
}

#[tauri::command]
pub fn get_initial_state(audio: State<'_, AudioHost>) -> InitialStatePayload {
    InitialStatePayload {
        config: audio.config.lock().clone(),
        playback: audio.snapshot(),
        audio_status: audio.output_status(),
        devices: audio.list_devices(),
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
pub fn set_lock_vibe(audio: State<'_, AudioHost>, locked: bool) -> PlaybackSnapshot {
    audio.update_config_and_sync(|c| c.lock_vibe = locked);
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
            _ => return,
        };
        target.enabled = enabled;
        target.volume = vol;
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
) -> AppConfig {
    audio.update_config_and_sync(|c| {
        c.tape_wobble = tape_wobble.clamp(0.0, 1.0);
        c.warmth = warmth.clamp(0.0, 1.0);
        c.master_lpf_hz = master_lpf_hz.clamp(2200.0, 16000.0);
    })
}

#[tauri::command]
pub fn set_custom_progression(
    audio: State<'_, AudioHost>,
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

    Ok(InitialStatePayload {
        config: cfg,
        playback: eng.snapshot(),
        audio_status: audio.output_status(),
        devices: audio.list_devices(),
    })
}

#[tauri::command]
pub fn apply_vibe_seed(
    audio: State<'_, AudioHost>,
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

    Ok(InitialStatePayload {
        config: cfg,
        playback: eng.snapshot(),
        audio_status: audio.output_status(),
        devices: audio.list_devices(),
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
    audio: State<'_, AudioHost>,
    theme: String,
    pin_window: bool,
    webview_unload_secs: u64,
    session_timer_mins: u32,
) -> AppConfig {
    audio.update_config_and_sync(|c| {
        c.theme = theme;
        c.pin_window = pin_window;
        c.webview_unload_secs = webview_unload_secs;
        c.session_timer_mins = session_timer_mins.clamp(1, 180);
    })
}

#[tauri::command]
pub fn request_close(app: AppHandle) {
    request_close_overlay(&app);
}

#[tauri::command]
pub fn hide_overlay_after_animation(app: AppHandle) {
    finalize_hide_overlay(&app);
}
