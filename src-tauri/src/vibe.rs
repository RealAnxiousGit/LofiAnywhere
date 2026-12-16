use crate::audio::AudioHost;
use crate::window::AppControlState;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, HWND_BOTTOM, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
};

fn apply_vibe_zorder(win: &tauri::WebviewWindow, layer: &str) {
    let on_top = layer != "desktop";
    let _ = win.set_always_on_top(on_top);
    if let Ok(hwnd_raw) = win.hwnd() {
        let hwnd = HWND(hwnd_raw.0 as *mut _);
        let insert_after = if on_top { HWND_TOPMOST } else { HWND_BOTTOM };
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

pub fn toggle_vibe_mode(app: &AppHandle, enable: bool) -> Result<bool, String> {
    let ctrl = app.state::<AppControlState>();

    if !enable {
        ctrl.vibe_active.store(false, Ordering::Release);
        if let Some(win) = app.get_webview_window("vibe") {
            let _ = win.close();
        }
        return Ok(false);
    }

    let cfg = app.state::<AudioHost>().config.lock().clone();
    if let Some(win) = app.get_webview_window("vibe") {
        apply_vibe_zorder(&win, &cfg.vibe.layer);
        let _ = win.emit("vibe:config-changed", ());
        ctrl.vibe_active.store(true, Ordering::Release);
        return Ok(true);
    }

    let main_win = app.get_webview_window("main");
    let mon = if let Some(ref mw) = main_win {
        mw.current_monitor().ok().flatten().or_else(|| mw.primary_monitor().ok().flatten())
    } else {
        app.primary_monitor().ok().flatten()
    };

    let (x, y, w, h) = if let Some(m) = mon {
        let scale = m.scale_factor();
        let pos = m.position();
        let sz = m.size();
        (
            pos.x as f64 / scale,
            pos.y as f64 / scale,
            sz.width as f64 / scale,
            sz.height as f64 / scale,
        )
    } else {
        (0.0, 0.0, 1920.0, 1080.0)
    };

    let url = WebviewUrl::App(format!("vibe.html?hw={}", if cfg.vibe.hw_accel { 1 } else { 0 }).into());
    let mut builder = WebviewWindowBuilder::new(app, "vibe", url)
        .title("LofiAnywhere Vibe Mode")
        .position(x, y)
        .inner_size(w, h)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .skip_taskbar(true)
        .focused(false)
        .shadow(false)
        .always_on_top(cfg.vibe.layer != "desktop");

    if cfg.vibe.hw_accel {
        builder = builder.additional_browser_args("--gpu-preference=high-performance");
    } else {
        builder = builder.additional_browser_args("--disable-gpu");
    }

    let win = builder
        .build()
        .map_err(|e| format!("Failed to open Vibe Mode window: {e}"))?;

    let _ = win.set_ignore_cursor_events(true);
    apply_vibe_zorder(&win, &cfg.vibe.layer);
    ctrl.vibe_active.store(true, Ordering::Release);
    Ok(true)
}

pub fn refresh_vibe_window(app: &AppHandle, recreate_if_hw_changed: bool) {
    let ctrl = app.state::<AppControlState>();
    if !ctrl.vibe_active.load(Ordering::Acquire) {
        return;
    }
    if recreate_if_hw_changed {
        if let Some(win) = app.get_webview_window("vibe") {
            let _ = win.close();
        }
        let app_clone = app.clone();
        thread::spawn(move || {
            for _ in 0..24 {
                if app_clone.get_webview_window("vibe").is_none() {
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
            if app_clone.state::<AppControlState>().vibe_active.load(Ordering::Acquire) {
                let _ = toggle_vibe_mode(&app_clone, true);
            }
        });
        return;
    }
    let layer = app.state::<AudioHost>().config.lock().vibe.layer.clone();
    if let Some(win) = app.get_webview_window("vibe") {
        apply_vibe_zorder(&win, &layer);
        let _ = win.emit("vibe:config-changed", ());
    }
}
