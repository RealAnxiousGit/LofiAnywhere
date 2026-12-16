use crate::audio::AudioHost;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

pub const PANEL_WIDTH: f64 = 360.0;
pub const PANEL_HEIGHT: f64 = 532.0;

static CLOCK_START: OnceLock<Instant> = OnceLock::new();

fn monotonic_ms() -> u64 {
    let start = CLOCK_START.get_or_init(Instant::now);
    start.elapsed().as_millis() as u64
}

pub struct AppControlState {
    pub should_quit: AtomicBool,
    pub overlay_visible: AtomicBool,
    pub is_recording_keybind: AtomicBool,
    pub sleep_gen: AtomicU64,
    pub opened_at_ms: AtomicU64,
    pub vibe_active: AtomicBool,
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
            registered_shortcuts: Mutex::new(Vec::new()),
        }
    }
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
            if ctrl.is_recording_keybind.load(Ordering::Acquire) {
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
        ctrl.overlay_visible.store(true, Ordering::Release);
        let _ = win.show();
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
