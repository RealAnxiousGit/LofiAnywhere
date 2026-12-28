use crate::audio::AudioHost;
use crate::config::KeybindsConfig;
use crate::vibe::exit_screensaver_to_top;
use crate::window::{toggle_overlay_async, AppControlState};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Debug, Clone, Copy)]
pub enum HotkeyAction {
    ToggleOverlay,
    PlayPause,
    Rewind,
    NextTrack,
    QuickDuck,
    Mute,
    LoopTrack,
}

pub(crate) fn dispatch_action(app: &AppHandle, action: HotkeyAction) {
    let audio = app.state::<AudioHost>();
    match action {
        HotkeyAction::ToggleOverlay => toggle_overlay_async(app.clone(), true),
        HotkeyAction::PlayPause => {
            audio.engine.lock().toggle_play();
            let _ = app.emit("playback:changed", ());
        }
        HotkeyAction::Rewind => {
            audio.engine.lock().rewind();
            let _ = app.emit("playback:changed", ());
        }
        HotkeyAction::NextTrack => {
            audio.engine.lock().next_track(None);
            let _ = app.emit("playback:changed", ());
        }
        HotkeyAction::QuickDuck => {
            audio.engine.lock().toggle_duck();
            let _ = app.emit("playback:changed", ());
        }
        HotkeyAction::Mute => {
            audio.engine.lock().toggle_mute();
            let _ = app.emit("playback:changed", ());
        }
        HotkeyAction::LoopTrack => {
            audio.update_config_and_sync(|c| c.loop_track = !c.loop_track);
            let _ = app.emit("playback:changed", ());
        }
    }
}

pub fn sync_hotkeys(app: &AppHandle, keybinds: &KeybindsConfig) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let ctrl = app.state::<AppControlState>();
    let mut registered = ctrl.registered_shortcuts.lock();
    registered.clear();

    let entries: [(Option<&str>, HotkeyAction, &str); 7] = [
        (keybinds.toggle_overlay.as_deref(), HotkeyAction::ToggleOverlay, "Overlay Toggle"),
        (keybinds.play_pause.as_deref(), HotkeyAction::PlayPause, "Play / Pause"),
        (keybinds.rewind.as_deref(), HotkeyAction::Rewind, "Rewind"),
        (keybinds.next_track.as_deref(), HotkeyAction::NextTrack, "Next Track"),
        (keybinds.quick_duck.as_deref(), HotkeyAction::QuickDuck, "Quick Duck"),
        (keybinds.mute.as_deref(), HotkeyAction::Mute, "Mute"),
        (keybinds.loop_track.as_deref(), HotkeyAction::LoopTrack, "Loop Track"),
    ];

    for (maybe_combo, action, label) in entries {
        let Some(combo) = maybe_combo.map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        if crate::vibe_toys::is_mouse_combo(combo) {
            // Mouse-button shortcuts are polled by vibe_toys::start_playback_mouse_watcher.
            continue;
        }
        let app_handle = app.clone();
        gs.on_shortcut(combo, move |_app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                dispatch_action(&app_handle, action);
            }
        })
        .map_err(|e| format!("Could not bind \"{combo}\" for {label}: {e}"))?;
        registered.push(combo.to_string());
    }

    let screensaver_on = ctrl.screensaver_active.load(Ordering::Acquire);
    let overlay_open = ctrl.overlay_visible.load(Ordering::Acquire);
    drop(registered);
    sync_screensaver_hotkeys(app, screensaver_on, overlay_open);

    Ok(())
}

/// Registers Screensaver exit shortcuts cleanly while Screensaver Blend Mode is active.
/// `Space`/`Enter`/`Backspace` are suppressed when the main overlay is open so UI typing works.
pub fn sync_screensaver_hotkeys(
    app: &AppHandle,
    screensaver_active: bool,
    overlay_visible: bool,
) {
    let gs = app.global_shortcut();
    let user_bound = app
        .state::<AppControlState>()
        .registered_shortcuts
        .lock()
        .clone();
    let is_user_bound = |k: &str| user_bound.iter().any(|b| b.eq_ignore_ascii_case(k));

    for key in ["Escape", "Space", "Enter", "Backspace"] {
        if !is_user_bound(key) {
            let _ = gs.unregister(key);
        }
    }
    if !screensaver_active {
        return;
    }

    let keys: &[&str] = if overlay_visible {
        &["Escape"]
    } else {
        &["Escape", "Space", "Enter", "Backspace"]
    };

    for &key in keys {
        if is_user_bound(key) {
            continue;
        }
        let app_handle = app.clone();
        let _ = gs.on_shortcut(key, move |_app, _shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let app_exit = app_handle.clone();
            std::thread::spawn(move || {
                exit_screensaver_to_top(&app_exit);
            });
        });
    }
}
