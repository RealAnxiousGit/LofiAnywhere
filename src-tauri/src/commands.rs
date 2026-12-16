use crate::audio::dsp::{OSCILLOSCOPE_LEN, VISUALIZER_BINS};
use crate::audio::engine::PlaybackSnapshot;
use crate::audio::output::{AudioDeviceList, AudioEngineStatus};
use crate::audio::radio::build_track_spec;
use crate::audio::recorder::{build_default_export_path, export_pcm_to_target, ActiveRecording};
use crate::audio::theory::{decode_vibe_seed, voice_lead_progression};
use crate::audio::AudioHost;
use crate::config::{
    eq_preset_bands, AppConfig, AudioOutputConfig, KeybindsConfig, SessionsConfig, VibeModeConfig,
};
use crate::hotkeys::sync_hotkeys;
use crate::notify::{reveal_file_in_explorer, show_saved_notification};
use crate::vibe::{refresh_vibe_window, toggle_vibe_mode};
use crate::window::{finalize_hide_overlay, request_close_overlay, AppControlState};
use parking_lot::Mutex;
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};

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
    pub recording_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecordingStatusPayload {
    pub recording: bool,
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
    pub is_playing: bool,
}

#[tauri::command]
pub fn get_initial_state(
    audio: State<'_, AudioHost>,
    ctrl: State<'_, AppControlState>,
) -> InitialStatePayload {
    let rec_guard = audio.recording.lock();
    let (recording, recording_secs) = match rec_guard.as_ref() {
        Some(r) => (true, r.elapsed_secs()),
        None => (false, 0),
    };
    InitialStatePayload {
        config: audio.config.lock().clone(),
        playback: audio.snapshot(),
        audio_status: audio.output_status(),
        devices: audio.list_devices(),
        vibe_active: ctrl.vibe_active.load(Ordering::Acquire),
        recording,
        recording_secs,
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
pub fn get_vibe_frame(audio: State<'_, AudioHost>) -> VibeFramePayload {
    let wave: [f32; OSCILLOSCOPE_LEN] = audio.oscilloscope_frame();
    let cfg = audio.config.lock().clone();
    let snap = audio.snapshot();
    VibeFramePayload {
        wave: wave.to_vec(),
        theme: cfg.theme,
        hw_accel: cfg.vibe.hw_accel,
        layer: cfg.vibe.layer,
        opacity: cfg.vibe.opacity,
        is_playing: snap.is_playing && !snap.is_muted,
    }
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

    let rec = audio.recording.lock();
    Ok(InitialStatePayload {
        config: cfg,
        playback,
        audio_status: audio.output_status(),
        devices: audio.list_devices(),
        vibe_active: ctrl.vibe_active.load(Ordering::Acquire),
        recording: rec.is_some(),
        recording_secs: rec.as_ref().map_or(0, |r| r.elapsed_secs()),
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

    let rec = audio.recording.lock();
    Ok(InitialStatePayload {
        config: cfg,
        playback,
        audio_status: audio.output_status(),
        devices: audio.list_devices(),
        vibe_active: ctrl.vibe_active.load(Ordering::Acquire),
        recording: rec.is_some(),
        recording_secs: rec.as_ref().map_or(0, |r| r.elapsed_secs()),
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
) -> AppConfig {
    let cfg = audio.update_config_and_sync(|c| {
        c.theme = theme;
        c.pin_window = pin_window;
        c.webview_unload_secs = webview_unload_secs;
    });
    refresh_vibe_window(&app, false);
    cfg
}

#[tauri::command]
pub fn toggle_vibe(app: AppHandle, enable: bool) -> Result<bool, String> {
    toggle_vibe_mode(&app, enable)
}

#[tauri::command]
pub fn update_vibe_settings(
    app: AppHandle,
    audio: State<'_, AudioHost>,
    vibe_cfg: VibeModeConfig,
) -> AppConfig {
    let prev_hw = audio.config.lock().vibe.hw_accel;
    let cfg = audio.update_config_and_sync(|c| {
        c.vibe = vibe_cfg.clone();
        c.vibe.opacity = c.vibe.opacity.clamp(0.15, 1.0);
    });
    refresh_vibe_window(&app, prev_hw != cfg.vibe.hw_accel);
    cfg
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
    let mut rec_slot = audio.recording.lock();
    if let Some(ref active) = *rec_slot {
        return Ok(RecordingStatusPayload {
            recording: true,
            elapsed_secs: active.elapsed_secs(),
        });
    }
    let sr = audio.output_status().sample_rate.max(8000);
    let (active, tap_tx) = ActiveRecording::start(sr)?;
    audio.engine.lock().set_recorder_tap(Some(tap_tx));
    *rec_slot = Some(active);
    Ok(RecordingStatusPayload {
        recording: true,
        elapsed_secs: 0,
    })
}

#[tauri::command]
pub fn get_recording_status(audio: State<'_, AudioHost>) -> RecordingStatusPayload {
    let rec_slot = audio.recording.lock();
    match rec_slot.as_ref() {
        Some(active) => RecordingStatusPayload {
            recording: true,
            elapsed_secs: active.elapsed_secs(),
        },
        None => RecordingStatusPayload {
            recording: false,
            elapsed_secs: 0,
        },
    }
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
