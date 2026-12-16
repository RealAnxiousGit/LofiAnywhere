use crate::audio::AudioHost;
use crate::config::save_config;
use crate::vibe::toggle_vibe_mode;
use crate::window::{toggle_overlay, AppControlState};
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub fn setup_tray(app: &AppHandle) -> Result<(), String> {
    let play_item = MenuItem::with_id(app, "play_pause", "Play / Pause", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let next_item = MenuItem::with_id(app, "next_track", "Next Track", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let duck_item = MenuItem::with_id(app, "quick_duck", "Quick Duck (20%)", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let mute_item = MenuItem::with_id(app, "mute", "Mute / Unmute", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let loop_item = MenuItem::with_id(app, "loop_track", "Toggle Loop Track", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let vibe_item = MenuItem::with_id(app, "vibe_mode", "Toggle Vibe Mode", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let sep = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let open_item = MenuItem::with_id(app, "open", "Open LofiAnywhere", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)
        .map_err(|e| e.to_string())?;

    let menu = Menu::with_items(
        app,
        &[
            &play_item,
            &next_item,
            &duck_item,
            &mute_item,
            &loop_item,
            &vibe_item,
            &sep,
            &open_item,
            &quit_item,
        ],
    )
    .map_err(|e| e.to_string())?;

    let icon_bytes = include_bytes!("../icons/32x32.png");
    let icon = tauri::image::Image::from_bytes(icon_bytes).map_err(|e| e.to_string())?;

    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("LofiAnywhere")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let audio = app.state::<AudioHost>();
            match event.id.as_ref() {
                "play_pause" => {
                    audio.engine.lock().toggle_play();
                    let _ = app.emit("playback:changed", ());
                }
                "next_track" => {
                    audio.engine.lock().next_track(None);
                    let _ = app.emit("playback:changed", ());
                }
                "quick_duck" => {
                    audio.engine.lock().toggle_duck();
                    let _ = app.emit("playback:changed", ());
                }
                "mute" => {
                    audio.engine.lock().toggle_mute();
                    let _ = app.emit("playback:changed", ());
                }
                "loop_track" => {
                    audio.update_config_and_sync(|c| c.loop_track = !c.loop_track);
                    let _ = app.emit("playback:changed", ());
                }
                "vibe_mode" => {
                    let active = app.state::<AppControlState>().vibe_active.load(Ordering::Acquire);
                    let _ = toggle_vibe_mode(app, !active);
                    let _ = app.emit("playback:changed", ());
                }
                "open" => {
                    toggle_overlay(app, false);
                }
                "quit" => {
                    let cfg = audio.config.lock().clone();
                    let _ = save_config(&cfg);
                    app.state::<AppControlState>()
                        .should_quit
                        .store(true, Ordering::Release);
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_overlay(tray.app_handle(), false);
            }
        })
        .build(app)
        .map_err(|e| format!("Failed to build tray icon: {e}"))?;

    Ok(())
}
