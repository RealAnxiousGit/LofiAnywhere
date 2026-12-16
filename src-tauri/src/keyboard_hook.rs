use crate::audio::engine::KeyEventMsg;
use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

struct HookState {
    tx: Sender<KeyEventMsg>,
    enabled: Arc<AtomicBool>,
    pressed: parking_lot::Mutex<[bool; 256]>,
}

static HOOK_STATE: OnceLock<HookState> = OnceLock::new();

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
        let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), HINSTANCE::default(), 0)
        else {
            return;
        };
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(hook);
    });
}
