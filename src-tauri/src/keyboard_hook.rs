use crate::audio::engine::KeyEventMsg;
use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, PM_NOREMOVE,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

struct HookState {
    tx: Sender<KeyEventMsg>,
    enabled: Arc<AtomicBool>,
    pressed: parking_lot::Mutex<[bool; 256]>,
}

static HOOK_STATE: OnceLock<HookState> = OnceLock::new();
static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(state) = HOOK_STATE.get() {
            if state.enabled.load(Ordering::Acquire) {
                let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
                let vk = (kb.vkCode & 0xFF) as usize;
                let msg = wparam.0 as u32;
                let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

                if is_down {
                    let mut pressed = state.pressed.lock();
                    if !pressed[vk] {
                        pressed[vk] = true;
                        let _ = state.tx.try_send(KeyEventMsg {
                            vk_code: vk as u16,
                            is_key_up: false,
                        });
                    }
                } else if is_up {
                    let mut pressed = state.pressed.lock();
                    pressed[vk] = false;
                    let _ = state.tx.try_send(KeyEventMsg {
                        vk_code: vk as u16,
                        is_key_up: true,
                    });
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

pub fn start_keyboard_listener(tx: Sender<KeyEventMsg>, enabled: Arc<AtomicBool>) {
    let _ = HOOK_STATE.set(HookState {
        tx,
        enabled,
        pressed: parking_lot::Mutex::new([false; 256]),
    });

    thread::spawn(|| unsafe {
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        HOOK_THREAD_ID.store(GetCurrentThreadId(), Ordering::Release);
        let hmod = GetModuleHandleW(None)
            .map(|m| HINSTANCE(m.0))
            .unwrap_or_default();
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0)
            .or_else(|_| {
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), HINSTANCE::default(), 0)
            });
        let Ok(hook) = hook else {
            HOOK_THREAD_ID.store(0, Ordering::Release);
            return;
        };
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(hook);
        HOOK_THREAD_ID.store(0, Ordering::Release);
    });
}

pub fn stop_keyboard_listener() {
    let tid = HOOK_THREAD_ID.swap(0, Ordering::AcqRel);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ll_keyboard_hook_installs_and_uninstalls_cleanly() {
        unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            let hmod = GetModuleHandleW(None)
                .map(|m| HINSTANCE(m.0))
                .unwrap_or_default();
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0)
                .or_else(|_| {
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), HINSTANCE::default(), 0)
                })
                .expect("WH_KEYBOARD_LL hook must install cleanly");
            let _ = UnhookWindowsHookEx(hook);
        }
    }
}
