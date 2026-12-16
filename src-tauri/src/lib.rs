pub mod audio;
pub mod commands;
pub mod config;
pub mod hotkeys;
pub mod keyboard_hook;
pub mod notify;
pub mod tray;
pub mod vibe;
pub mod window;

use audio::AudioHost;
use commands::PendingExportState;
use hotkeys::sync_hotkeys;
use keyboard_hook::start_keyboard_listener;
use parking_lot::Mutex;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{Emitter, Manager, RunEvent};
use tray::setup_tray;
use window::{attach_window_events, AppControlState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let audio_host = AudioHost::start();
    start_keyboard_listener(
        audio_host.key_tx.clone(),
        Arc::clone(&audio_host.typing_enabled),
    );
    let initial_keybinds = audio_host.config.lock().keybinds.clone();
    let ctrl_state = AppControlState::new();
    let pending_export = PendingExportState(Mutex::new(None));

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(audio_host)
        .manage(ctrl_state)
        .manage(pending_export)
        .invoke_handler(tauri::generate_handler![
            commands::get_initial_state,
            commands::get_playback_snapshot,
            commands::get_visualizer_frame,
            commands::get_vibe_frame,
            commands::toggle_play,
            commands::next_track,
            commands::rewind_phrase,
            commands::set_loop_track,
            commands::set_mood,
            commands::set_bpm,
            commands::set_swing,
            commands::set_master_volume,
            commands::toggle_duck,
            commands::toggle_mute,
            commands::set_stem,
            commands::set_eq_preset,
            commands::set_eq_band,
            commands::set_dsp_params,
            commands::set_custom_progression,
            commands::apply_vibe_seed,
            commands::list_audio_devices,
            commands::update_audio_output,
            commands::update_keybinds,
            commands::set_recording_keybind,
            commands::update_appearance,
            commands::toggle_vibe,
            commands::update_vibe_settings,
            commands::update_sessions_config,
            commands::start_session_recording,
            commands::get_recording_status,
            commands::prepare_session_export,
            commands::finish_session_export,
            commands::cancel_session_export,
            commands::reveal_in_explorer,
            commands::request_close,
            commands::hide_overlay_after_animation,
        ])
        .setup(move |app| {
            let handle = app.handle();
            if let Some(win) = handle.get_webview_window("main") {
                attach_window_events(handle.clone(), &win);
            }
            setup_tray(handle)?;
            let _ = sync_hotkeys(handle, &initial_keybinds);
            let handle_dev = handle.clone();
            handle.state::<AudioHost>().set_device_changed_callback(move || {
                let _ = handle_dev.emit("audio:device-changed", ());
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Failed to build LofiAnywhere Tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { api, .. } = event {
            if !app_handle
                .state::<AppControlState>()
                .should_quit
                .load(Ordering::Acquire)
            {
                api.prevent_exit();
            }
        }
    });
}
