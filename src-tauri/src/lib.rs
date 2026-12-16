pub mod audio;
pub mod commands;
pub mod config;
pub mod hotkeys;
pub mod tray;
pub mod window;

use audio::AudioHost;
use hotkeys::sync_hotkeys;
use std::sync::atomic::Ordering;
use tauri::{Manager, RunEvent};
use tray::setup_tray;
use window::{attach_window_events, AppControlState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let audio_host = AudioHost::start();
    let initial_keybinds = audio_host.config.lock().keybinds.clone();
    let ctrl_state = AppControlState::new();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(audio_host)
        .manage(ctrl_state)
        .invoke_handler(tauri::generate_handler![
            commands::get_initial_state,
            commands::get_playback_snapshot,
            commands::get_visualizer_frame,
            commands::toggle_play,
            commands::next_track,
            commands::rewind_phrase,
            commands::set_lock_vibe,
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
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Failed to build LofiAnywhere Tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { api, .. } = event {
            // Keep Rust audio alive in the tray when WebView2 unloads for Low-RAM sleep.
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
