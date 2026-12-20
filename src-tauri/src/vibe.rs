use crate::audio::AudioHost;
use crate::window::{mark_vibe_transition, monotonic_ms_now, AppControlState};
use std::fs;
use std::sync::atomic::Ordering;
use std::sync::mpsc::sync_channel;
use std::thread;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect, SetForegroundWindow,
    SetWindowLongW, SetWindowPos, GWL_EXSTYLE, HWND_BOTTOM, HWND_TOPMOST, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT,
};

pub fn vibe_browser_args(hw_accel: bool, vsync: bool) -> &'static str {
    match (hw_accel, vsync) {
        (true, false) => "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --force-high-performance-gpu --disable-gpu-vsync --disable-frame-rate-limit --disable-renderer-backgrounding --disable-background-timer-throttling --disable-backgrounding-occluded-windows",
        (true, true) => "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --force-high-performance-gpu --disable-renderer-backgrounding --disable-background-timer-throttling --disable-backgrounding-occluded-windows",
        (false, false) => "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-webgl --disable-webgl2 --disable-gpu-vsync --disable-frame-rate-limit --disable-renderer-backgrounding --disable-background-timer-throttling --disable-backgrounding-occluded-windows",
        (false, true) => "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-webgl --disable-webgl2 --disable-renderer-backgrounding --disable-background-timer-throttling --disable-backgrounding-occluded-windows",
    }
}

pub fn normalized_vibe_cursor(app: &AppHandle) -> Option<(f32, f32)> {
    let win = app.get_webview_window("vibe")?;
    let raw_hwnd = win.hwnd().ok()?;
    let hwnd = HWND(raw_hwnd.0 as *mut _);
    unsafe {
        let mut pt = POINT::default();
        let mut rect = RECT::default();
        if GetCursorPos(&mut pt).is_err() || GetWindowRect(hwnd, &mut rect).is_err() {
            return None;
        }
        let w = (rect.right - rect.left) as f32;
        let h = (rect.bottom - rect.top) as f32;
        if w <= 1.0 || h <= 1.0 {
            return None;
        }
        let nx = (pt.x - rect.left) as f32 / w;
        let ny = (pt.y - rect.top) as f32 / h;
        if (-0.05..=1.05).contains(&nx) && (-0.05..=1.05).contains(&ny) {
            Some((nx.clamp(0.0, 1.0), ny.clamp(0.0, 1.0)))
        } else {
            None
        }
    }
}

pub fn vibe_data_subdir(hw_accel: bool, vsync: bool) -> &'static str {
    match (hw_accel, vsync) {
        (true, false) => "vibe-gpu-novsync",
        (true, true) => "vibe-gpu-vsync",
        (false, false) => "vibe-lite-novsync",
        (false, true) => "vibe-lite-vsync",
    }
}

struct VibeBusyGuard<'a> {
    ctrl: &'a AppControlState,
}

impl<'a> VibeBusyGuard<'a> {
    fn try_acquire(ctrl: &'a AppControlState) -> Option<Self> {
        ctrl.vibe_busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Self { ctrl })
    }
}

impl Drop for VibeBusyGuard<'_> {
    fn drop(&mut self) {
        self.ctrl.vibe_busy.store(false, Ordering::Release);
    }
}

pub fn destroy_vibe_window(app: &AppHandle) {
    let ctrl = app.state::<AppControlState>();
    ctrl.vibe_active.store(false, Ordering::Release);
    ctrl.screensaver_active.store(false, Ordering::Release);
    app.state::<AudioHost>().sync_desktop_loopback(false);
    let overlay_open = ctrl.overlay_visible.load(Ordering::Acquire);
    crate::hotkeys::sync_screensaver_hotkeys(app, false, overlay_open);
    if let Some(win) = app.get_webview_window("vibe") {
        let _ = win.hide();
        let _ = win.destroy();
    }
}

pub fn exit_screensaver_to_top(app: &AppHandle) {
    let ctrl = app.state::<AppControlState>();
    if !ctrl.screensaver_active.swap(false, Ordering::AcqRel) {
        return;
    }
    let overlay_open = ctrl.overlay_visible.load(Ordering::Acquire);
    crate::hotkeys::sync_screensaver_hotkeys(app, false, overlay_open);
    let updated = app.state::<AudioHost>().update_config_and_sync(|c| {
        if c.vibe.layer == "screensaver" {
            c.vibe.layer = "top".to_string();
        }
    });
    if updated.vibe.layer == "top" {
        refresh_vibe_window(app, false);
        let _ = app.emit("config:changed", ());
    }
}

/// Applies z-order and verifies click-through or interactive Screensaver flags.
/// Must NOT be called synchronously from the main event-loop thread because it uses run_on_main_thread + channel wait.
fn apply_vibe_zorder_and_styles(
    app: &AppHandle,
    win: &tauri::WebviewWindow,
    layer: &str,
    restore_fg: Option<isize>,
) -> Result<bool, String> {
    let is_screensaver = layer == "screensaver";
    let on_top = layer != "desktop";
    let _ = win.set_ignore_cursor_events(!is_screensaver);
    let _ = win.set_enabled(is_screensaver);
    let _ = win.set_always_on_top(on_top);
    let _ = win.set_always_on_bottom(!on_top);

    let (tx, rx) = sync_channel::<bool>(1);
    let app_clone = app.clone();
    let win_clone = win.clone();

    app.run_on_main_thread(move || {
        let verified = (|| -> bool {
            let Ok(hwnd_raw) = win_clone.hwnd() else {
                return false;
            };
            let hwnd = HWND(hwnd_raw.0 as *mut _);
            let click_through = WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0;
            let keep = WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0;
            let insert_after = if on_top { HWND_TOPMOST } else { HWND_BOTTOM };
            let overlay_visible = app_clone
                .state::<AppControlState>()
                .overlay_visible
                .load(Ordering::Acquire);

            unsafe {
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if is_screensaver {
                    SetWindowLongW(hwnd, GWL_EXSTYLE, ((ex | keep) & !click_through) as i32);
                    let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED;
                    if overlay_visible {
                        flags |= SWP_NOACTIVATE;
                    }
                    let _ = SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, flags);
                    if !overlay_visible {
                        let _ = SetForegroundWindow(hwnd);
                    }
                } else {
                    SetWindowLongW(hwnd, GWL_EXSTYLE, (ex | click_through | keep) as i32);
                    let _ = SetWindowPos(
                        hwnd,
                        insert_after,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );

                    // Keep the overlay control panel above Vibe Mode and prevent focus theft on show()
                    if GetForegroundWindow() == hwnd {
                        let mut restored = false;
                        if let Some(fg_raw) = restore_fg {
                            let fg = HWND(fg_raw as *mut _);
                            if !fg.0.is_null() && fg != hwnd {
                                restored = SetForegroundWindow(fg).as_bool();
                            }
                        }
                        if !restored && overlay_visible {
                            if let Some(main_win) = app_clone.get_webview_window("main") {
                                if let Ok(main_raw) = main_win.hwnd() {
                                    let _ = SetForegroundWindow(HWND(main_raw.0 as *mut _));
                                }
                            }
                        }
                    }
                }

                if on_top && overlay_visible {
                    if let Some(main_win) = app_clone.get_webview_window("main") {
                        if let Ok(main_raw) = main_win.hwnd() {
                            let main_hwnd = HWND(main_raw.0 as *mut _);
                            let _ = SetWindowPos(
                                main_hwnd,
                                HWND_TOPMOST,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                            );
                        }
                    }
                }

                let after = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if is_screensaver {
                    (after & WS_EX_TRANSPARENT.0) == 0 && (after & WS_EX_LAYERED.0) != 0
                } else {
                    (after & (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0))
                        == (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0)
                }
            }
        })();
        let _ = tx.send(verified);
    })
    .map_err(|e| format!("Failed to schedule Vibe Mode window style update: {e}"))?;

    rx.recv_timeout(Duration::from_secs(3))
        .map_err(|_| "Timed out verifying Vibe Mode window flags".to_string())
}

/// Toggles Vibe Mode. Always invoke from a worker thread (`spawn_blocking` / `async` command),
/// never synchronously on the main UI thread where WebView2 builder deadlocks on Windows.
pub fn toggle_vibe_mode(app: &AppHandle, enable: bool) -> Result<bool, String> {
    let ctrl = app.state::<AppControlState>();
    let _op_lock = ctrl.vibe_op_lock.lock();

    if !enable {
        destroy_vibe_window(app);
        return Ok(false);
    }

    enable_vibe_locked(app)
}

fn enable_vibe_locked(app: &AppHandle) -> Result<bool, String> {
    let ctrl = app.state::<AppControlState>();
    if ctrl.should_quit.load(Ordering::Acquire) {
        return Ok(false);
    }

    let Some(_guard) = VibeBusyGuard::try_acquire(&ctrl) else {
        return Ok(ctrl.vibe_active.load(Ordering::Acquire));
    };

    let cfg = app.state::<AudioHost>().config.lock().clone();
    if let Some(win) = app.get_webview_window("vibe") {
        let verified = apply_vibe_zorder_and_styles(app, &win, &cfg.vibe.layer, None)?;
        if !verified {
            destroy_vibe_window(app);
            return Err("Aborted Vibe Mode: could not verify click-through window flags".to_string());
        }
        let _ = win.emit("vibe:config-changed", ());
        ctrl.vibe_active.store(true, Ordering::Release);
        app.state::<AudioHost>().sync_desktop_loopback(true);
        let ss = cfg.vibe.layer == "screensaver";
        ctrl.screensaver_active.store(ss, Ordering::Release);
        let overlay_open = ctrl.overlay_visible.load(Ordering::Acquire);
        crate::hotkeys::sync_screensaver_hotkeys(app, ss, overlay_open);
        return Ok(true);
    }

    let prev_fg_raw = unsafe { GetForegroundWindow().0 as isize };
    let prev_fg = if prev_fg_raw != 0 { Some(prev_fg_raw) } else { None };

    let main_win = app.get_webview_window("main");
    let mon = if let Some(ref mw) = main_win {
        mw.current_monitor()
            .ok()
            .flatten()
            .or_else(|| mw.primary_monitor().ok().flatten())
    } else {
        app.primary_monitor().ok().flatten()
    };

    let (phys_bounds, (x, y, w, h)) = if let Some(m) = mon {
        let scale = m.scale_factor();
        let pos = m.position();
        let sz = m.size();
        (
            Some((pos.x, pos.y, sz.width, sz.height)),
            (
                pos.x as f64 / scale,
                pos.y as f64 / scale,
                sz.width as f64 / scale,
                sz.height as f64 / scale,
            ),
        )
    } else {
        (None, (0.0, 0.0, 1920.0, 1080.0))
    };

    let data_dir = app
        .path()
        .app_local_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("LofiAnywhere"))
        .join(vibe_data_subdir(cfg.vibe.hw_accel, cfg.vibe.vsync));
    let _ = fs::create_dir_all(&data_dir);

    let url = WebviewUrl::App(
        format!(
            "vibe.html?hw={}&vsync={}",
            if cfg.vibe.hw_accel { 1 } else { 0 },
            if cfg.vibe.vsync { 1 } else { 0 }
        )
        .into(),
    );
    let win = WebviewWindowBuilder::new(app, "vibe", url)
        .title("LofiAnywhere Vibe Mode")
        .position(x, y)
        .inner_size(w, h)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .focusable(true)
        .focused(false)
        .always_on_top(false)
        .data_directory(data_dir)
        .additional_browser_args(vibe_browser_args(cfg.vibe.hw_accel, cfg.vibe.vsync))
        .build()
        .map_err(|e| format!("Failed to open Vibe Mode window: {e}"))?;

    let app_evt = app.clone();
    win.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            let ctrl = app_evt.state::<AppControlState>();
            if !ctrl.screensaver_active.load(Ordering::Acquire) || ctrl.vibe_busy.load(Ordering::Acquire) {
                return;
            }
            let since_vibe = monotonic_ms_now().saturating_sub(ctrl.vibe_toggled_ms.load(Ordering::Acquire));
            if since_vibe < 500 {
                return;
            }
            let app_chk = app_evt.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(75));
                let ctrl2 = app_chk.state::<AppControlState>();
                if !ctrl2.screensaver_active.load(Ordering::Acquire) {
                    return;
                }
                let fg = unsafe { GetForegroundWindow() };
                let vibe_hwnd = app_chk
                    .get_webview_window("vibe")
                    .and_then(|w| w.hwnd().ok())
                    .map(|h| HWND(h.0 as *mut _));
                let main_hwnd = app_chk
                    .get_webview_window("main")
                    .and_then(|w| w.hwnd().ok())
                    .map(|h| HWND(h.0 as *mut _));
                let on_our_windows = Some(fg) == vibe_hwnd
                    || (Some(fg) == main_hwnd && ctrl2.overlay_visible.load(Ordering::Acquire));
                if !on_our_windows {
                    exit_screensaver_to_top(&app_chk);
                }
            });
        }
    });

    if let Some((px, py, pw, ph)) = phys_bounds {
        let _ = win.set_position(PhysicalPosition::new(px, py));
        let _ = win.set_size(PhysicalSize::new(pw, ph));
    }

    let is_screensaver = cfg.vibe.layer == "screensaver";
    if let Err(e) = win.set_ignore_cursor_events(!is_screensaver) {
        let _ = win.destroy();
        return Err(format!("Failed to configure Vibe Mode cursor pass-through: {e}"));
    }
    let _ = win.set_enabled(is_screensaver);
    mark_vibe_transition(&ctrl);

    match apply_vibe_zorder_and_styles(app, &win, &cfg.vibe.layer, prev_fg) {
        Ok(true) => {}
        Ok(false) => {
            let _ = win.destroy();
            return Err("Aborted Vibe Mode: could not verify window flags".to_string());
        }
        Err(e) => {
            let _ = win.destroy();
            return Err(e);
        }
    }

    if let Err(e) = win.show() {
        let _ = win.destroy();
        return Err(format!("Failed to show Vibe Mode window: {e}"));
    }
    let _ = win.set_enabled(is_screensaver);
    mark_vibe_transition(&ctrl);
    // Let tao's queued set_visible/ShowWindow finish on the message loop before verifying final z-order & focus.
    thread::sleep(Duration::from_millis(60));

    // Re-apply after show() because tao refreshes WS_EX styles and focus on visibility transitions
    match apply_vibe_zorder_and_styles(app, &win, &cfg.vibe.layer, prev_fg) {
        Ok(true) => {}
        Ok(false) => {
            let _ = win.hide();
            let _ = win.destroy();
            return Err("Aborted Vibe Mode: window flags cleared on show".to_string());
        }
        Err(e) => {
            let _ = win.hide();
            let _ = win.destroy();
            return Err(e);
        }
    }

    ctrl.vibe_active.store(true, Ordering::Release);
    app.state::<AudioHost>().sync_desktop_loopback(true);
    ctrl.screensaver_active.store(is_screensaver, Ordering::Release);
    let overlay_open = ctrl.overlay_visible.load(Ordering::Acquire);
    crate::hotkeys::sync_screensaver_hotkeys(app, is_screensaver, overlay_open);
    Ok(true)
}

pub fn refresh_vibe_window(app: &AppHandle, recreate_if_hw_changed: bool) {
    let ctrl = app.state::<AppControlState>();
    let layer = app.state::<AudioHost>().config.lock().vibe.layer.clone();
    let active = ctrl.vibe_active.load(Ordering::Acquire);
    let ss = active && layer == "screensaver";
    ctrl.screensaver_active.store(ss, Ordering::Release);
    let overlay_open = ctrl.overlay_visible.load(Ordering::Acquire);
    crate::hotkeys::sync_screensaver_hotkeys(app, ss, overlay_open);
    if !active {
        return;
    }
    if recreate_if_hw_changed {
        let app_clone = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let ctrl = app_clone.state::<AppControlState>();
            let _op_lock = ctrl.vibe_op_lock.lock();
            if ctrl.should_quit.load(Ordering::Acquire)
                || !ctrl.vibe_active.load(Ordering::Acquire)
            {
                return;
            }
            if let Some(win) = app_clone.get_webview_window("vibe") {
                let _ = win.hide();
                let _ = win.destroy();
            }
            for _ in 0..40 {
                if app_clone.get_webview_window("vibe").is_none() {
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
            // Let WebView2 finish releasing data_dir file locks before recreating the window.
            thread::sleep(Duration::from_millis(200));
            if !ctrl.should_quit.load(Ordering::Acquire)
                && ctrl.vibe_active.load(Ordering::Acquire)
            {
                let _ = enable_vibe_locked(&app_clone);
            }
        });
        return;
    }

    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(win) = app_clone.get_webview_window("vibe") {
            let _ = apply_vibe_zorder_and_styles(&app_clone, &win, &layer, None);
            let _ = win.emit("vibe:config-changed", ());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn vibe_browser_args_never_disable_gpu_compositor() {
        for hw in [true, false] {
            for vsync in [true, false] {
                let args = vibe_browser_args(hw, vsync);
                assert!(
                    !args.split_whitespace().any(|t| t == "--disable-gpu"),
                    "Standalone --disable-gpu found in ({hw}, {vsync}): {args}"
                );
                assert!(args.contains("msWebOOUI"));
                assert_eq!(args.contains("--disable-gpu-vsync"), !vsync);
                if hw {
                    assert!(args.contains("--force-high-performance-gpu"));
                } else {
                    assert!(args.contains("--disable-webgl"));
                }
            }
        }
    }

    #[test]
    fn vibe_browser_args_disables_background_throttling() {
        for hw in [true, false] {
            for vsync in [true, false] {
                let args = vibe_browser_args(hw, vsync);
                assert!(args.contains("--disable-renderer-backgrounding"));
                assert!(args.contains("--disable-background-timer-throttling"));
                assert!(args.contains("--disable-backgrounding-occluded-windows"));
            }
        }
    }

    #[test]
    fn vibe_data_subdirs_are_isolated() {
        let dirs: HashSet<&'static str> = [
            vibe_data_subdir(true, false),
            vibe_data_subdir(true, true),
            vibe_data_subdir(false, false),
            vibe_data_subdir(false, true),
        ]
        .into_iter()
        .collect();
        assert_eq!(dirs.len(), 4);
    }
}
