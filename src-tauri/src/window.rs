use crate::audio::AudioHost;
use crate::config::save_config;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE,
};

pub const PANEL_WIDTH: f64 = 360.0;
pub const PANEL_HEIGHT: f64 = 532.0;

static CLOCK_START: OnceLock<Instant> = OnceLock::new();

pub fn monotonic_ms_now() -> u64 {
    let start = CLOCK_START.get_or_init(Instant::now);
    start.elapsed().as_millis() as u64
}

fn monotonic_ms() -> u64 {
    monotonic_ms_now()
}

pub fn apply_glass_window(win: &WebviewWindow, _glass: bool) {
    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0 as *mut _);
    unsafe {
        let corner_pref: i32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(33), // DWMWA_WINDOW_CORNER_PREFERENCE
            &corner_pref as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        // Keep DWMSBT_NONE so Windows never overlays a murky Acrylic slab over transparent DirectComposition
        let backdrop_type: i32 = 1; // DWMSBT_NONE
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(38), // DWMWA_SYSTEMBACKDROP_TYPE
            &backdrop_type as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

pub struct AppControlState {
    pub should_quit: AtomicBool,
    pub overlay_visible: AtomicBool,
    pub is_recording_keybind: AtomicBool,
    pub sleep_gen: AtomicU64,
    pub opened_at_ms: AtomicU64,
    pub vibe_active: AtomicBool,
    pub vibe_busy: AtomicBool,
    pub vibe_op_lock: Mutex<()>,
    pub vibe_toggled_ms: AtomicU64,
    pub screensaver_active: Arc<AtomicBool>,
    pub registered_shortcuts: Mutex<Vec<String>>,
}

impl AppControlState {
    pub fn new() -> Self {
        Self {
            should_quit: AtomicBool::new(false),
            overlay_visible: AtomicBool::new(false),
            is_recording_keybind: AtomicBool::new(false),
            sleep_gen: AtomicU64::new(0),
            opened_at_ms: AtomicU64::new(0),
            vibe_active: AtomicBool::new(false),
            vibe_busy: AtomicBool::new(false),
            vibe_op_lock: Mutex::new(()),
            vibe_toggled_ms: AtomicU64::new(0),
            screensaver_active: Arc::new(AtomicBool::new(false)),
            registered_shortcuts: Mutex::new(Vec::new()),
        }
    }
}

pub fn quit_application(app: &AppHandle) {
    let ctrl = app.state::<AppControlState>();
    if ctrl.should_quit.swap(true, Ordering::AcqRel) {
        return;
    }
    let cfg = app.state::<AudioHost>().config.lock().clone();
    let _ = save_config(&cfg);
    app.state::<crate::wallpaper_shake::WallpaperShakeState>().shutdown();
    crate::vibe::destroy_vibe_window(app);
    app.state::<AudioHost>().shutdown();
    crate::keyboard_hook::stop_keyboard_listener();
    let app_exit = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(160));
        app_exit.exit(0);
    });
}

pub fn mark_vibe_transition(ctrl: &AppControlState) {
    ctrl.vibe_toggled_ms.store(monotonic_ms(), Ordering::Release);
}

pub fn ensure_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(win) = app.get_webview_window("main") {
        return Ok(win);
    }
    let cfg = app
        .config()
        .app
        .windows
        .first()
        .cloned()
        .ok_or_else(|| "Missing main window configuration".to_string())?;
    let win = WebviewWindowBuilder::from_config(app, &cfg)
        .map_err(|e| format!("Failed to create window builder: {e}"))?
        .build()
        .map_err(|e| format!("Failed to recreate overlay window: {e}"))?;
    apply_glass_window(&win, app.state::<AudioHost>().config.lock().glass_window);
    attach_window_events(app.clone(), &win);
    Ok(win)
}

pub fn attach_window_events(app: AppHandle, win: &WebviewWindow) {
    win.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            let ctrl = app.state::<AppControlState>();
            if !ctrl.overlay_visible.load(Ordering::Acquire) {
                return;
            }
            // Ignore initial Windows/WebView2 focus settlement immediately after opening.
            let elapsed = monotonic_ms().saturating_sub(ctrl.opened_at_ms.load(Ordering::Acquire));
            if elapsed < 450 {
                return;
            }
            let since_vibe = monotonic_ms().saturating_sub(ctrl.vibe_toggled_ms.load(Ordering::Acquire));
            if ctrl.is_recording_keybind.load(Ordering::Acquire)
                || ctrl.vibe_busy.load(Ordering::Acquire)
                || since_vibe < 1200
            {
                return;
            }
            let pinned = app.state::<AudioHost>().config.lock().pin_window;
            if pinned {
                return;
            }
            request_close_overlay(&app);
        }
    });
}

fn position_window(win: &WebviewWindow, centered: bool) {
    if let Ok(Some(mon)) = win.current_monitor().or_else(|_| win.primary_monitor()) {
        let scale = mon.scale_factor();
        let mon_pos = mon.position();
        let mon_size = mon.size();
        let w_phys = (PANEL_WIDTH * scale).round() as i32;
        let h_phys = (PANEL_HEIGHT * scale).round() as i32;

        let (x, y) = if centered {
            (
                mon_pos.x + (mon_size.width as i32 - w_phys) / 2,
                mon_pos.y + (mon_size.height as i32 - h_phys) / 2,
            )
        } else {
            let work = mon.work_area();
            let margin = (12.0 * scale).round() as i32;
            (
                work.position.x + work.size.width as i32 - w_phys - margin,
                work.position.y + work.size.height as i32 - h_phys - margin,
            )
        };
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
}

pub fn open_overlay(app: &AppHandle, centered: bool) {
    let ctrl = app.state::<AppControlState>();
    ctrl.sleep_gen.fetch_add(1, Ordering::AcqRel);
    ctrl.opened_at_ms.store(monotonic_ms(), Ordering::Release);

    if let Ok(win) = ensure_window(app) {
        let _ = win.unminimize();
        position_window(&win, centered);
        let glass = app.state::<AudioHost>().config.lock().glass_window;
        apply_glass_window(&win, glass);
        ctrl.overlay_visible.store(true, Ordering::Release);
        let _ = win.show();
        if ctrl.vibe_active.load(Ordering::Acquire) {
            if let Ok(raw_hwnd) = win.hwnd() {
                unsafe {
                    let _ = SetWindowPos(
                        HWND(raw_hwnd.0 as *mut _),
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE,
                    );
                }
            }
        }
        if ctrl.screensaver_active.load(Ordering::Acquire) {
            crate::hotkeys::sync_screensaver_hotkeys(app, true, true);
        }
        let _ = win.set_focus();
        let _ = win.emit("overlay:open", centered);
    }
}

pub fn toggle_overlay(app: &AppHandle, centered: bool) {
    let ctrl = app.state::<AppControlState>();
    if ctrl.overlay_visible.load(Ordering::Acquire) {
        request_close_overlay(app);
    } else {
        open_overlay(app, centered);
    }
}

/// Offloads WebView2 creation to a worker thread when "main" was unloaded to avoid Windows main-thread deadlock.
pub fn toggle_overlay_async(app: AppHandle, centered: bool) {
    let ctrl = app.state::<AppControlState>();
    if ctrl.overlay_visible.load(Ordering::Acquire) {
        request_close_overlay(&app);
        return;
    }
    if app.get_webview_window("main").is_some() {
        open_overlay(&app, centered);
    } else {
        tauri::async_runtime::spawn_blocking(move || {
            open_overlay(&app, centered);
        });
    }
}

pub fn request_close_overlay(app: &AppHandle) {
    let ctrl = app.state::<AppControlState>();
    if !ctrl.overlay_visible.load(Ordering::Acquire) {
        return;
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.emit("overlay:request-close", ());
    }
    let app_clone = app.clone();
    let gen = ctrl.sleep_gen.load(Ordering::Acquire);
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(180));
        let ctrl_inner = app_clone.state::<AppControlState>();
        if ctrl_inner.sleep_gen.load(Ordering::Acquire) == gen
            && ctrl_inner.overlay_visible.load(Ordering::Acquire)
        {
            finalize_hide_overlay(&app_clone);
        }
    });
}

pub fn finalize_hide_overlay(app: &AppHandle) {
    let ctrl = app.state::<AppControlState>();
    ctrl.overlay_visible.store(false, Ordering::Release);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    if ctrl.screensaver_active.load(Ordering::Acquire) {
        crate::hotkeys::sync_screensaver_hotkeys(app, true, false);
        if let Some(vwin) = app.get_webview_window("vibe") {
            let _ = vwin.set_focus();
        }
    }
    schedule_webview_unload(app);
}

fn schedule_webview_unload(app: &AppHandle) {
    let unload_secs = app.state::<AudioHost>().config.lock().webview_unload_secs;
    if unload_secs == 0 {
        return;
    }
    let ctrl = app.state::<AppControlState>();
    let gen = ctrl.sleep_gen.fetch_add(1, Ordering::AcqRel) + 1;
    let app_clone = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(unload_secs));
        let ctrl_inner = app_clone.state::<AppControlState>();
        if ctrl_inner.sleep_gen.load(Ordering::Acquire) == gen
            && !ctrl_inner.overlay_visible.load(Ordering::Acquire)
            && !ctrl_inner.should_quit.load(Ordering::Acquire)
        {
            if let Some(win) = app_clone.get_webview_window("main") {
                let _ = win.close();
            }
        }
    });
}
