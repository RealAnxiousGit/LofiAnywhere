pub mod audio;
pub mod commands;
pub mod config;
pub mod hotkeys;
pub mod keyboard_hook;
pub mod keystroke_bridge;
pub mod media_monitor;
pub mod notify;
pub mod tray;
pub mod updater;
pub mod vibe;
pub mod vibe_toys;
pub mod wallpaper_shake;
pub mod window;

use audio::AudioHost;
use commands::PendingExportState;
use hotkeys::sync_hotkeys;
use parking_lot::Mutex;
use std::sync::atomic::Ordering;
use tauri::{Emitter, Manager, RunEvent};
use tray::setup_tray;
use window::{apply_glass_window, attach_window_events, AppControlState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let audio_host = AudioHost::start();
    // Built-in typing clicks are replaced by the live Keystroke bridge stem when Keystroke runs.
    audio_host.typing_enabled.store(false, Ordering::Release);
    let (initial_keybinds, initial_glass) = {
        let cfg = audio_host.config.lock();
        (cfg.keybinds.clone(), cfg.glass_window)
    };
    let ctrl_state = AppControlState::new();
    let pending_export = PendingExportState(Mutex::new(None));

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(audio_host)
        .manage(ctrl_state)
        .manage(pending_export)
        .manage(updater::UpdateState::default())
        .manage(wallpaper_shake::WallpaperShakeState::default())
        .manage(keystroke_bridge::KeystrokeBridgeState::default())
        .manage(vibe_toys::VibeToysState::default())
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
            commands::set_stems_enabled,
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
            commands::exit_screensaver,
            commands::update_vibe_settings,
            commands::get_wallpaper_status,
            commands::scan_wallpaper_engine,
            commands::launch_wallpaper_engine,
            commands::get_keystroke_available,
            commands::get_keystroke_state,
            commands::set_keystroke_config,
            commands::save_keystroke_preset,
            commands::delete_keystroke_preset,
            commands::keystroke_action,
            commands::read_keystroke_preset_file,
            commands::write_keystroke_preset_file,
            commands::update_sessions_config,
            commands::start_session_recording,
            commands::cancel_recording_count_in,
            commands::get_recording_status,
            commands::prepare_session_export,
            commands::finish_session_export,
            commands::cancel_session_export,
            commands::reveal_in_explorer,
            commands::request_close,
            commands::hide_overlay_after_animation,
            commands::get_update_status,
            commands::install_update,
            commands::quit_app,
        ])
        .setup(move |app| {
            let handle = app.handle();
            if let Some(win) = handle.get_webview_window("main") {
                apply_glass_window(&win, initial_glass);
                attach_window_events(handle.clone(), &win);
            }
            setup_tray(handle)?;
            let _ = sync_hotkeys(handle, &initial_keybinds);
            let handle_dev = handle.clone();
            handle.state::<AudioHost>().set_device_changed_callback(move || {
                let _ = handle_dev.emit("audio:device-changed", ());
            });
            media_monitor::start_media_monitor(handle.clone());
            handle.state::<wallpaper_shake::WallpaperShakeState>().start(handle.clone());
            keystroke_bridge::start_keystroke_monitor(handle.clone());
            vibe_toys::start_playback_mouse_watcher(handle.clone());
            let handle_upd = handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                if let Ok(Some(info)) = updater::check_for_update() {
                    *handle_upd.state::<updater::UpdateState>().0.lock() = Some(info.clone());
                    let ctrl = handle_upd.state::<AppControlState>();
                    if !ctrl.overlay_visible.load(Ordering::Acquire)
                        && !ctrl.screensaver_active.load(Ordering::Acquire)
                    {
                        window::open_overlay(&handle_upd, true);
                    }
                    let _ = handle_upd.emit("app:update-available", &info);
                    std::thread::sleep(std::time::Duration::from_millis(350));
                    let _ = handle_upd.emit("app:update-available", &info);
                }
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
