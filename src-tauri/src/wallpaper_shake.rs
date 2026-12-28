use crate::audio::shake::ShakePhysics;
use crate::audio::AudioHost;
use crate::window::AppControlState;
use parking_lot::Mutex;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use windows::core::{w, HSTRING, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EndPaint,
    MapWindowPoints, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
    HDC, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumChildWindows,
    EnumWindows, GetClassNameW, GetForegroundWindow, GetMessageW, GetParent, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, IsWindow, IsWindowVisible, PostMessageW,
    RegisterClassW, SendMessageTimeoutW, SetWindowPos, SystemParametersInfoW, TranslateMessage,
    HWND_BOTTOM, MSG, SMTO_NORMAL, SPI_GETDESKWALLPAPER, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSENDCHANGING, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNORMAL, WM_DESTROY,
    WM_ERASEBKGND, WM_PAINT, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_VISIBLE,
};

pub const OVERSCAN_PAD_PX: i32 = 84;
const STEAM_WPE_URL: &str = "steam://rungameid/431960";
const WPE_EXES: &[&str] = &[
    "wallpaper64.exe",
    "wallpaper32.exe",
    "webwallpaper32.exe",
    "wallpaperengine.exe",
];

#[derive(Debug, Clone, Serialize)]
pub struct WallpaperStatusPayload {
    pub source: String,
    pub hooked: bool,
    pub wpe_detected: bool,
    pub launching: bool,
    pub message: String,
}

impl Default for WallpaperStatusPayload {
    fn default() -> Self {
        Self {
            source: "none".to_string(),
            hooked: false,
            wpe_detected: false,
            launching: false,
            message: "Idle".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct HookedWpe {
    hwnd: isize,
    orig_x: i32,
    orig_y: i32,
    orig_w: i32,
    orig_h: i32,
    overscanned: bool,
    last_dx: i32,
    last_dy: i32,
}

struct StaticWallpaperHandle {
    hwnd: isize,
    orig_x: i32,
    orig_y: i32,
    last_dx: i32,
    last_dy: i32,
    thread_stop: Arc<AtomicBool>,
}

impl StaticWallpaperHandle {
    fn close(&self) {
        self.thread_stop.store(true, Ordering::Release);
        let hwnd = HWND(self.hwnd as *mut _);
        if !hwnd.0.is_null() {
            unsafe {
                let _ = PostMessageW(hwnd, WM_DESTROY, WPARAM(0), LPARAM(0));
            }
        }
    }
}

struct StaticBitmapState {
    mem_dc: isize,
    bmp: isize,
    old_bmp: isize,
    w: i32,
    h: i32,
}

static STATIC_BMP: OnceLock<Mutex<Option<StaticBitmapState>>> = OnceLock::new();

fn static_bmp_slot() -> &'static Mutex<Option<StaticBitmapState>> {
    STATIC_BMP.get_or_init(|| Mutex::new(None))
}

struct WorkerRuntime {
    wpe: Option<HookedWpe>,
    static_win: Option<StaticWallpaperHandle>,
    static_path: Option<PathBuf>,
    last_wpe_check: Instant,
    last_overscan_verify: Instant,
}

impl Default for WorkerRuntime {
    fn default() -> Self {
        Self {
            wpe: None,
            static_win: None,
            static_path: None,
            last_wpe_check: Instant::now() - Duration::from_secs(10),
            last_overscan_verify: Instant::now(),
        }
    }
}

struct ShakeShared {
    offset_x: f32,
    offset_y: f32,
    status: WallpaperStatusPayload,
    hooked_wpe: Option<HookedWpe>,
}

pub struct WallpaperShakeState {
    shared: Arc<Mutex<ShakeShared>>,
    pending_impulse: Arc<Mutex<(f32, f32)>>,
    stop_flag: Arc<AtomicBool>,
    launching: Arc<AtomicBool>,
    force_rescan: Arc<AtomicBool>,
    started: AtomicBool,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Default for WallpaperShakeState {
    fn default() -> Self {
        Self {
            shared: Arc::new(Mutex::new(ShakeShared {
                offset_x: 0.0,
                offset_y: 0.0,
                status: WallpaperStatusPayload::default(),
                hooked_wpe: None,
            })),
            pending_impulse: Arc::new(Mutex::new((0.0, 0.0))),
            stop_flag: Arc::new(AtomicBool::new(false)),
            launching: Arc::new(AtomicBool::new(false)),
            force_rescan: Arc::new(AtomicBool::new(false)),
            started: AtomicBool::new(false),
            worker: Mutex::new(None),
        }
    }
}

impl WallpaperShakeState {
    pub fn start(&self, app: AppHandle) {
        if self.started.swap(true, Ordering::AcqRel) {
            return;
        }
        let shared = Arc::clone(&self.shared);
        let pending_impulse = Arc::clone(&self.pending_impulse);
        let stop_flag = Arc::clone(&self.stop_flag);
        let launching = Arc::clone(&self.launching);
        let force_rescan = Arc::clone(&self.force_rescan);

        let handle = thread::spawn(move || {
            let mut physics = ShakePhysics::new();
            let mut rt = WorkerRuntime::default();
            let mut last_tick = Instant::now();

            while !stop_flag.load(Ordering::Acquire) {
                let (vibe_on, layer, shake_on, intensity, sensitivity, decay, use_desktop_audio) = {
                    let ctrl = app.state::<AppControlState>();
                    let audio = app.state::<AudioHost>();
                    let cfg = audio.config.lock();
                    (
                        ctrl.vibe_active.load(Ordering::Acquire),
                        cfg.vibe.layer.clone(),
                        cfg.vibe.screen_shake,
                        cfg.vibe.shake_intensity,
                        cfg.vibe.shake_sensitivity,
                        cfg.vibe.shake_decay,
                        cfg.vibe.use_desktop_audio,
                    )
                };

                let do_rescan = force_rescan.swap(false, Ordering::AcqRel);
                let active_any = vibe_on && shake_on;
                let allow_wallpaper = active_any && layer != "screensaver";

                if !active_any && !do_rescan {
                    restore_all(&mut rt);
                    physics.reset();
                    {
                        let mut sh = shared.lock();
                        sh.offset_x = 0.0;
                        sh.offset_y = 0.0;
                        if sh.status.hooked && !launching.load(Ordering::Acquire) {
                            sh.status.hooked = false;
                            sh.status.message = "Screen Shake is off.".to_string();
                        }
                    }
                    thread::sleep(Duration::from_millis(150));
                    last_tick = Instant::now();
                    continue;
                }

                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f32().clamp(0.001, 0.05);
                last_tick = now;

                let (imp_x, imp_y) = {
                    let mut p = pending_impulse.lock();
                    let val = *p;
                    *p = (0.0, 0.0);
                    val
                };
                if imp_x.abs() > 0.01 || imp_y.abs() > 0.01 {
                    let mag = imp_x.hypot(imp_y);
                    physics.inject_impulse(imp_x / mag, imp_y / mag, mag);
                }

                let sig = app.state::<AudioHost>().current_shake_signal(use_desktop_audio);
                let (sx, sy) = if active_any {
                    physics.step(sig, dt, intensity, sensitivity, decay)
                } else {
                    physics.reset();
                    (0.0, 0.0)
                };
                let dx = sx.round().clamp(-OVERSCAN_PAD_PX as f32 + 2.0, OVERSCAN_PAD_PX as f32 - 2.0) as i32;
                let dy = sy.round().clamp(-OVERSCAN_PAD_PX as f32 + 2.0, OVERSCAN_PAD_PX as f32 - 2.0) as i32;

                {
                    let mut sh = shared.lock();
                    sh.offset_x = sx;
                    sh.offset_y = sy;
                }

                if allow_wallpaper || do_rescan {
                    if do_rescan || rt.last_wpe_check.elapsed() >= Duration::from_secs(2) {
                        rt.last_wpe_check = Instant::now();
                        refresh_wallpaper_target(&mut rt, &shared, launching.load(Ordering::Acquire));
                    }

                    if allow_wallpaper {
                        let fs_paused = is_foreground_fullscreen_app();
                        if let Some(ref mut wpe) = rt.wpe {
                            if !is_valid_window(wpe.hwnd) {
                                rt.wpe = None;
                                shared.lock().hooked_wpe = None;
                            } else if fs_paused {
                                restore_wpe(wpe);
                                shared.lock().hooked_wpe = Some(*wpe);
                            } else {
                                if !wpe.overscanned || rt.last_overscan_verify.elapsed() >= Duration::from_secs(2) {
                                    rt.last_overscan_verify = Instant::now();
                                    ensure_wpe_overscan(wpe);
                                    shared.lock().hooked_wpe = Some(*wpe);
                                }
                                if wpe.last_dx != dx || wpe.last_dy != dy {
                                    shift_wpe(wpe, dx, dy);
                                    shared.lock().hooked_wpe = Some(*wpe);
                                }
                            }
                        } else if let Some(ref mut sw) = rt.static_win {
                            if !is_valid_window(sw.hwnd) {
                                rt.static_win = None;
                            } else if fs_paused {
                                shift_static(sw, 0, 0);
                            } else if sw.last_dx != dx || sw.last_dy != dy {
                                shift_static(sw, dx, dy);
                            }
                        }
                    } else {
                        restore_all(&mut rt);
                    }
                } else {
                    restore_all(&mut rt);
                }

                thread::sleep(Duration::from_millis(8));
            }

            restore_all(&mut rt);
            let mut sh = shared.lock();
            sh.offset_x = 0.0;
            sh.offset_y = 0.0;
            sh.hooked_wpe = None;
            sh.status.hooked = false;
        });
        *self.worker.lock() = Some(handle);
    }

    pub fn current_offset(&self) -> (f32, f32) {
        let sh = self.shared.lock();
        (sh.offset_x, sh.offset_y)
    }

    pub fn status(&self) -> WallpaperStatusPayload {
        let mut st = self.shared.lock().status.clone();
        st.launching = self.launching.load(Ordering::Acquire);
        st
    }

    pub fn sync_now(&self) {
        self.force_rescan.store(true, Ordering::Release);
    }

    pub fn inject_explode_impulse(&self) {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let angle: f32 = rng.gen_range(0.0..std::f32::consts::TAU);
        let mag: f32 = 3800.0;
        let dx = angle.cos() * 0.85;
        let dy = angle.sin() * 1.15 + 0.35;
        let norm = dx.hypot(dy).max(0.001);
        *self.pending_impulse.lock() = ((dx / norm) * mag, (dy / norm) * mag);
    }

    pub fn inject_strike_impulse(&self) {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let dx: f32 = rng.gen_range(-0.35..0.35);
        let dy: f32 = 1.0;
        let mag: f32 = 3100.0;
        let norm = dx.hypot(dy).max(0.001);
        *self.pending_impulse.lock() = ((dx / norm) * mag, (dy / norm) * mag);
    }

    pub fn scan_wpe_now(&self) -> WallpaperStatusPayload {
        self.force_rescan.store(true, Ordering::Release);
        let found = find_wallpaper_engine_hwnd();
        let mut sh = self.shared.lock();
        if found.is_some() {
            sh.status = WallpaperStatusPayload {
                source: "wallpaper_engine".to_string(),
                hooked: true,
                wpe_detected: true,
                launching: false,
                message: "Hooked into Wallpaper Engine!".to_string(),
            };
        } else {
            sh.status.wpe_detected = false;
            sh.status.launching = self.launching.load(Ordering::Acquire);
            if sh.status.source == "wallpaper_engine" {
                sh.status.source = "none".to_string();
                sh.status.hooked = false;
            }
            sh.status.message = "Wallpaper Engine not detected.".to_string();
        }
        sh.status.clone()
    }

    pub fn launch_wallpaper_engine(&self, app: AppHandle) {
        if self.launching.swap(true, Ordering::AcqRel) {
            return;
        }
        {
            let mut sh = self.shared.lock();
            sh.status.launching = true;
            sh.status.message = "Opening Wallpaper Engine via Steam...".to_string();
            let _ = app.emit("wallpaper-engine:status", sh.status.clone());
        }

        unsafe {
            let url = HSTRING::from(STEAM_WPE_URL);
            let _ = ShellExecuteW(None, w!("open"), &url, None, None, SW_SHOWNORMAL);
        }

        let shared = Arc::clone(&self.shared);
        let launching = Arc::clone(&self.launching);
        let force_rescan = Arc::clone(&self.force_rescan);
        let stop_flag = Arc::clone(&self.stop_flag);

        thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(45);
            let mut detected = false;
            while Instant::now() < deadline && !stop_flag.load(Ordering::Acquire) {
                if find_wallpaper_engine_hwnd().is_some() {
                    detected = true;
                    break;
                }
                thread::sleep(Duration::from_millis(500));
            }
            launching.store(false, Ordering::Release);

            let status = if detected {
                thread::sleep(Duration::from_millis(600));
                force_rescan.store(true, Ordering::Release);
                WallpaperStatusPayload {
                    source: "wallpaper_engine".to_string(),
                    hooked: true,
                    wpe_detected: true,
                    launching: false,
                    message: "Hooked into Wallpaper Engine!".to_string(),
                }
            } else {
                WallpaperStatusPayload {
                    source: "none".to_string(),
                    hooked: false,
                    wpe_detected: false,
                    launching: false,
                    message: "Wallpaper Engine did not open in time.".to_string(),
                }
            };
            shared.lock().status = status.clone();
            let _ = app.emit("wallpaper-engine:status", status);
        });
    }

    pub fn shutdown(&self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(handle) = self.worker.lock().take() {
            let _ = handle.join();
        }
        // Extra safety pass in case the worker exited before a final restore call.
        if let Some(mut wpe) = self.shared.lock().hooked_wpe.take() {
            restore_wpe(&mut wpe);
        }
    }
}

fn is_valid_window(raw: isize) -> bool {
    if raw == 0 {
        return false;
    }
    unsafe { IsWindow(HWND(raw as *mut _)).as_bool() }
}

fn restore_wpe(wpe: &mut HookedWpe) {
    if !wpe.overscanned && wpe.last_dx == 0 && wpe.last_dy == 0 {
        return;
    }
    if is_valid_window(wpe.hwnd) {
        unsafe {
            let _ = SetWindowPos(
                HWND(wpe.hwnd as *mut _),
                None,
                wpe.orig_x,
                wpe.orig_y,
                wpe.orig_w,
                wpe.orig_h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING,
            );
        }
    }
    wpe.overscanned = false;
    wpe.last_dx = 0;
    wpe.last_dy = 0;
}

fn ensure_wpe_overscan(wpe: &mut HookedWpe) {
    let hwnd = HWND(wpe.hwnd as *mut _);
    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_ok() {
            let cw = rect.right - rect.left;
            let ch = rect.bottom - rect.top;
            let want_w = wpe.orig_w + OVERSCAN_PAD_PX * 2;
            let want_h = wpe.orig_h + OVERSCAN_PAD_PX * 2;
            if wpe.overscanned && (cw - want_w).abs() <= 2 && (ch - want_h).abs() <= 2 {
                return;
            }
            let _ = SetWindowPos(
                hwnd,
                None,
                wpe.orig_x - OVERSCAN_PAD_PX,
                wpe.orig_y - OVERSCAN_PAD_PX,
                want_w,
                want_h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING,
            );
            wpe.overscanned = true;
            wpe.last_dx = 0;
            wpe.last_dy = 0;
        }
    }
}

fn shift_wpe(wpe: &mut HookedWpe, dx: i32, dy: i32) {
    unsafe {
        let _ = SetWindowPos(
            HWND(wpe.hwnd as *mut _),
            None,
            wpe.orig_x - OVERSCAN_PAD_PX + dx,
            wpe.orig_y - OVERSCAN_PAD_PX + dy,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING,
        );
    }
    wpe.last_dx = dx;
    wpe.last_dy = dy;
}

fn shift_static(sw: &mut StaticWallpaperHandle, dx: i32, dy: i32) {
    if !is_valid_window(sw.hwnd) {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            HWND(sw.hwnd as *mut _),
            None,
            sw.orig_x + dx,
            sw.orig_y + dy,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
    }
    sw.last_dx = dx;
    sw.last_dy = dy;
}

fn restore_all(rt: &mut WorkerRuntime) {
    if let Some(ref mut wpe) = rt.wpe {
        restore_wpe(wpe);
    }
    rt.wpe = None;
    if let Some(sw) = rt.static_win.take() {
        sw.close();
    }
    rt.static_path = None;
}

fn refresh_wallpaper_target(
    rt: &mut WorkerRuntime,
    shared: &Arc<Mutex<ShakeShared>>,
    is_launching: bool,
) {
    if let Some(found) = find_wallpaper_engine_hwnd() {
        if let Some(sw) = rt.static_win.take() {
            sw.close();
        }
        rt.static_path = None;
        let same = rt.wpe.map(|w| w.hwnd == found.hwnd).unwrap_or(false);
        if !same {
            if let Some(ref mut old) = rt.wpe {
                restore_wpe(old);
            }
            rt.wpe = Some(found);
        }
        let mut sh = shared.lock();
        sh.hooked_wpe = rt.wpe;
        sh.status = WallpaperStatusPayload {
            source: "wallpaper_engine".to_string(),
            hooked: true,
            wpe_detected: true,
            launching: is_launching,
            message: "Hooked: Wallpaper Engine".to_string(),
        };
        return;
    }

    if let Some(ref mut old) = rt.wpe {
        restore_wpe(old);
    }
    rt.wpe = None;

    if let Some(wp_path) = read_static_wallpaper_path() {
        let need_spawn = rt.static_win.is_none()
            || rt.static_path.as_ref() != Some(&wp_path)
            || !rt.static_win.as_ref().map(|s| is_valid_window(s.hwnd)).unwrap_or(false);
        if need_spawn {
            if let Some(old) = rt.static_win.take() {
                old.close();
            }
            if let Some(handle) = spawn_static_wallpaper_window(&wp_path) {
                rt.static_win = Some(handle);
                rt.static_path = Some(wp_path);
            }
        }
        if rt.static_win.is_some() {
            shared.lock().status = WallpaperStatusPayload {
                source: "static_wallpaper".to_string(),
                hooked: true,
                wpe_detected: false,
                launching: is_launching,
                message: "Using Windows Wallpaper".to_string(),
            };
            return;
        }
    }

    shared.lock().status = WallpaperStatusPayload {
        source: "none".to_string(),
        hooked: false,
        wpe_detected: false,
        launching: is_launching,
        message: "No wallpaper target found".to_string(),
    };
}

fn hwnd_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    }
}

fn hwnd_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    }
}

fn pid_exe_basename(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&full)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
    }
}

fn window_rect_in_parent(parent: HWND, child: HWND) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(child, &mut r).ok()?;
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w < 400 || h < 300 {
            return None;
        }
        let mut pts = [POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom }];
        let _ = MapWindowPoints(None, parent, &mut pts);
        Some((pts[0].x, pts[0].y, w, h))
    }
}

pub(crate) fn find_wallpaper_engine_hwnd() -> Option<HookedWpe> {
    let mut parents: Vec<HWND> = Vec::new();
    unsafe extern "system" fn collect_parents(hwnd: HWND, lparam: LPARAM) -> windows::Win32::Foundation::BOOL {
        let cls = hwnd_class_name(hwnd);
        if cls == "Progman" || cls == "WorkerW" {
            let list = &mut *(lparam.0 as *mut Vec<HWND>);
            list.push(hwnd);
        }
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(collect_parents), LPARAM(&mut parents as *mut _ as isize));
    }

    for parent in parents {
        struct SearchCtx {
            parent: HWND,
            found: Option<HookedWpe>,
        }
        let mut ctx = SearchCtx { parent, found: None };
        unsafe extern "system" fn check_child(hwnd: HWND, lparam: LPARAM) -> windows::Win32::Foundation::BOOL {
            let ctx = &mut *(lparam.0 as *mut SearchCtx);
            if ctx.found.is_some() || !IsWindowVisible(hwnd).as_bool() {
                return true.into();
            }
            let cls = hwnd_class_name(hwnd);
            let title = hwnd_title(hwnd);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let is_wpe_class = cls.starts_with("WPE") || title.contains("WPELiveWallpaper");
            let is_wpe_exe = pid_exe_basename(pid)
                .map(|exe| WPE_EXES.iter().any(|&c| c == exe))
                .unwrap_or(false);
            if is_wpe_class || is_wpe_exe {
                let direct_parent = GetParent(hwnd).ok().filter(|p| !p.0.is_null()).unwrap_or(ctx.parent);
                if let Some((x, y, w, h)) = window_rect_in_parent(direct_parent, hwnd) {
                    ctx.found = Some(HookedWpe {
                        hwnd: hwnd.0 as isize,
                        orig_x: x,
                        orig_y: y,
                        orig_w: w,
                        orig_h: h,
                        overscanned: false,
                        last_dx: 0,
                        last_dy: 0,
                    });
                    return false.into();
                }
            }
            true.into()
        }
        unsafe {
            let _ = EnumChildWindows(parent, Some(check_child), LPARAM(&mut ctx as *mut _ as isize));
        }
        if ctx.found.is_some() {
            return ctx.found;
        }
    }
    None
}

fn is_foreground_fullscreen_app() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        let cls = hwnd_class_name(fg);
        if cls == "Progman" || cls == "WorkerW" || cls == "Shell_TrayWnd" || cls == "Shell_SecondaryTrayWnd" {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        // Only treat true exclusive/borderless fullscreen as covering the desktop
        // (maximized windows leave the taskbar visible so r.bottom < dr.bottom).
        if let Some(progman) = find_progman_and_shelldll().map(|(p, _)| p) {
            let mut dr = RECT::default();
            if GetWindowRect(progman, &mut dr).is_ok() {
                return r.left <= dr.left
                    && r.top <= dr.top
                    && r.right >= dr.right
                    && r.bottom >= dr.bottom;
            }
        }
        false
    }
}

fn find_progman_and_shelldll() -> Option<(HWND, HWND)> {
    struct Ctx {
        host: Option<HWND>,
        shelldll: Option<HWND>,
    }
    let mut ctx = Ctx { host: None, shelldll: None };
    unsafe extern "system" fn find_view(hwnd: HWND, lparam: LPARAM) -> windows::Win32::Foundation::BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if hwnd_class_name(hwnd) == "SHELLDLL_DefView" {
            ctx.shelldll = Some(hwnd);
            return false.into();
        }
        true.into()
    }
    unsafe extern "system" fn find_top(hwnd: HWND, lparam: LPARAM) -> windows::Win32::Foundation::BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        let cls = hwnd_class_name(hwnd);
        if cls == "Progman" || cls == "WorkerW" {
            let mut inner = Ctx { host: Some(hwnd), shelldll: None };
            let _ = EnumChildWindows(hwnd, Some(find_view), LPARAM(&mut inner as *mut _ as isize));
            if inner.shelldll.is_some() {
                ctx.host = Some(hwnd);
                ctx.shelldll = inner.shelldll;
                return false.into();
            }
        }
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(find_top), LPARAM(&mut ctx as *mut _ as isize));
        if ctx.shelldll.is_none() {
            if let Some(p) = find_progman_only() {
                let mut res = 0usize;
                let _ = SendMessageTimeoutW(p, 0x052C, WPARAM(0xD), LPARAM(0x1), SMTO_NORMAL, 500, Some(&mut res));
                let _ = EnumWindows(Some(find_top), LPARAM(&mut ctx as *mut _ as isize));
            }
        }
    }
    Some((ctx.host?, ctx.shelldll?))
}

fn find_progman_only() -> Option<HWND> {
    let mut found: Option<HWND> = None;
    unsafe extern "system" fn scan(hwnd: HWND, lparam: LPARAM) -> windows::Win32::Foundation::BOOL {
        if hwnd_class_name(hwnd) == "Progman" {
            let slot = &mut *(lparam.0 as *mut Option<HWND>);
            *slot = Some(hwnd);
            return false.into();
        }
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(scan), LPARAM(&mut found as *mut _ as isize));
    }
    found
}

pub fn read_static_wallpaper_path() -> Option<PathBuf> {
    let mut buf = vec![0u16; 520];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    if !ok {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    if text.is_empty() {
        return None;
    }
    let path = PathBuf::from(text);
    path.exists().then_some(path)
}

pub fn decode_image_to_bgra(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();
        let res = (|| -> Result<(u32, u32, Vec<u8>), String> {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("WIC factory failed: {e}"))?;
            let wide = HSTRING::from(path.as_os_str());
            let decoder = factory
                .CreateDecoderFromFilename(
                    &wide,
                    None,
                    windows::Win32::Foundation::GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )
                .map_err(|e| format!("WIC decode failed: {e}"))?;
            let frame = decoder.GetFrame(0).map_err(|e| format!("WIC frame failed: {e}"))?;
            let converter = factory
                .CreateFormatConverter()
                .map_err(|e| format!("WIC converter failed: {e}"))?;
            converter
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .map_err(|e| format!("WIC convert init failed: {e}"))?;
            let mut w = 0u32;
            let mut h = 0u32;
            converter.GetSize(&mut w, &mut h).map_err(|e| format!("WIC size failed: {e}"))?;
            if w == 0 || h == 0 {
                return Err("Empty wallpaper dimensions".to_string());
            }
            let stride = w * 4;
            let mut pixels = vec![0u8; (stride as usize) * (h as usize)];
            converter
                .CopyPixels(std::ptr::null(), stride, &mut pixels)
                .map_err(|e| format!("WIC copy failed: {e}"))?;
            Ok((w, h, pixels))
        })();
        if need_uninit {
            CoUninitialize();
        }
        res
    }
}

fn aspect_fill_bgra(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut dst = vec![0u8; dw * dh * 4];
    let src_aspect = sw as f64 / sh.max(1) as f64;
    let dst_aspect = dw as f64 / dh.max(1) as f64;
    let (crop_w, crop_h) = if src_aspect > dst_aspect {
        (sh as f64 * dst_aspect, sh as f64)
    } else {
        (sw as f64, sw as f64 / dst_aspect)
    };
    let x0 = (sw as f64 - crop_w) * 0.5;
    let y0 = (sh as f64 - crop_h) * 0.5;
    for y in 0..dh {
        let sy = (y0 + (y as f64 + 0.5) / dh as f64 * crop_h).clamp(0.0, (sh - 1) as f64) as usize;
        for x in 0..dw {
            let sx = (x0 + (x as f64 + 0.5) / dw as f64 * crop_w).clamp(0.0, (sw - 1) as f64) as usize;
            let si = (sy * sw + sx) * 4;
            let di = (y * dw + x) * 4;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    dst
}

unsafe extern "system" fn static_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(ref bmp) = *static_bmp_slot().lock() {
                let _ = BitBlt(hdc, 0, 0, bmp.w, bmp.h, HDC(bmp.mem_dc as *mut _), 0, 0, SRCCOPY);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DESTROY => {
            if let Some(bmp) = static_bmp_slot().lock().take() {
                let _ = SelectObject(HDC(bmp.mem_dc as *mut _), windows::Win32::Graphics::Gdi::HGDIOBJ(bmp.old_bmp as *mut _));
                let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(bmp.bmp as *mut _));
                let _ = DeleteDC(HDC(bmp.mem_dc as *mut _));
            }
            let _ = DestroyWindow(hwnd);
            windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn spawn_static_wallpaper_window(path: &Path) -> Option<StaticWallpaperHandle> {
    let (host, shelldll) = find_progman_and_shelldll()?;
    let mut hr = RECT::default();
    if unsafe { GetWindowRect(host, &mut hr) }.is_err() {
        return None;
    }
    let mon_w = (hr.right - hr.left).max(1);
    let mon_h = (hr.bottom - hr.top).max(1);
    let full_w = mon_w + OVERSCAN_PAD_PX * 2;
    let full_h = mon_h + OVERSCAN_PAD_PX * 2;

    let (sw, sh, bgra) = decode_image_to_bgra(path).ok()?;
    let scaled = aspect_fill_bgra(&bgra, sw as usize, sh as usize, full_w as usize, full_h as usize);

    let (tx, rx) = std::sync::mpsc::sync_channel::<Option<isize>>(1);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thr = Arc::clone(&stop);
    let host_raw = host.0 as isize;
    let shell_raw = shelldll.0 as isize;

    thread::spawn(move || unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls_name = w!("LofiAnywhereWallpaperShake");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(static_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: cls_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = match CreateWindowExW(
            Default::default(),
            cls_name,
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            -OVERSCAN_PAD_PX,
            -OVERSCAN_PAD_PX,
            full_w,
            full_h,
            HWND(host_raw as *mut _),
            None,
            hinst,
            None,
        ) {
            Ok(h) => h,
            Err(_) => {
                let _ = tx.send(None);
                return;
            }
        };

        // Build DIB bitmap once for fast zero-copy BitBlt repaints.
        let mem_dc = CreateCompatibleDC(None);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: full_w,
                biHeight: -full_h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp: HBITMAP = match CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0) {
            Ok(b) => b,
            Err(_) => {
                let _ = DeleteDC(mem_dc);
                let _ = DestroyWindow(hwnd);
                let _ = tx.send(None);
                return;
            }
        };
        if !bits_ptr.is_null() {
            std::ptr::copy_nonoverlapping(scaled.as_ptr(), bits_ptr as *mut u8, scaled.len());
        }
        let old_bmp = SelectObject(mem_dc, bmp);
        *static_bmp_slot().lock() = Some(StaticBitmapState {
            mem_dc: mem_dc.0 as isize,
            bmp: bmp.0 as isize,
            old_bmp: old_bmp.0 as isize,
            w: full_w,
            h: full_h,
        });

        // Place strictly behind desktop icons (SHELLDLL_DefView) without stealing focus.
        let insert_after = if shell_raw != 0 {
            HWND(shell_raw as *mut _)
        } else {
            HWND_BOTTOM
        };
        let _ = SetWindowPos(
            hwnd,
            insert_after,
            -OVERSCAN_PAD_PX,
            -OVERSCAN_PAD_PX,
            full_w,
            full_h,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        );

        let _ = tx.send(Some(hwnd.0 as isize));

        let mut msg = MSG::default();
        while !stop_thr.load(Ordering::Acquire) && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });

    let hwnd_raw = rx.recv_timeout(Duration::from_secs(3)).ok().flatten()?;
    Some(StaticWallpaperHandle {
        hwnd: hwnd_raw,
        orig_x: -OVERSCAN_PAD_PX,
        orig_y: -OVERSCAN_PAD_PX,
        last_dx: 0,
        last_dy: 0,
        thread_stop: stop,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_wallpaper_engine_hwnd_is_safe_and_non_panicking() {
        let found = find_wallpaper_engine_hwnd();
        if let Some(wpe) = found {
            assert!(wpe.orig_w >= 400 && wpe.orig_h >= 300);
            assert!(is_valid_window(wpe.hwnd));
        }
    }

    #[test]
    fn wic_wallpaper_decoder_decodes_png_to_bgra() {
        let icon_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons").join("128x128.png");
        let (w, h, pixels) = decode_image_to_bgra(&icon_path)
            .expect("WIC must decode bundled 128x128.png cleanly");
        assert_eq!(w, 128);
        assert_eq!(h, 128);
        assert_eq!(pixels.len(), (w * h * 4) as usize);
    }
}
