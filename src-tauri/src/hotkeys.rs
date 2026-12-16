use crate::audio::AudioHost;
use crate::config::KeybindsConfig;
use crate::window::{toggle_overlay, AppControlState};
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
    LockVibe,
}

fn dispatch_action(app: &AppHandle, action: HotkeyAction) {
    let audio = app.state::<AudioHost>();
    match action {
        HotkeyAction::ToggleOverlay => toggle_overlay(app, true),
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
        HotkeyAction::LockVibe => {
            audio.update_config_and_sync(|c| c.lock_vibe = !c.lock_vibe);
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
        (keybinds.lock_vibe.as_deref(), HotkeyAction::LockVibe, "Lock Vibe"),
    ];

    for (maybe_combo, action, label) in entries {
        let Some(combo) = maybe_combo.map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let app_handle = app.clone();
        gs.on_shortcut(combo, move |_app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                dispatch_action(&app_handle, action);
            }
        })
        .map_err(|e| format!("Could not bind \"{combo}\" for {label}: {e}"))?;
        registered.push(combo.to_string());
    }

    Ok(())
}
