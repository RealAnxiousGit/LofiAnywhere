use crate::config::KeybindsConfig;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedChord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub vk: i32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct VibeToySnapshot {
    pub pull_active: bool,
    pub push_active: bool,
    pub magnetize_active: bool,
    pub explode_seq: u32,
    pub strike_seq: u32,
    pub explode_fired: bool,
    pub strike_fired: bool,
}

#[derive(Debug)]
struct ToyPollInner {
    prev_explode_down: bool,
    prev_strike_down: bool,
    last_explode_at: Option<Instant>,
    last_strike_at: Option<Instant>,
    explode_seq: u32,
    strike_seq: u32,
}

impl Default for ToyPollInner {
    fn default() -> Self {
        Self {
            prev_explode_down: false,
            prev_strike_down: false,
            last_explode_at: None,
            last_strike_at: None,
            explode_seq: 0,
            strike_seq: 0,
        }
    }
}

#[derive(Default)]
pub struct VibeToysState {
    inner: Mutex<ToyPollInner>,
}

const TAP_COOLDOWN: Duration = Duration::from_millis(180);

pub fn has_any_toy_bind(keybinds: &KeybindsConfig) -> bool {
    [
        keybinds.particle_pull.as_deref(),
        keybinds.particle_push.as_deref(),
        keybinds.particle_explode.as_deref(),
        keybinds.particle_strike.as_deref(),
        keybinds.particle_magnetize.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|s| !s.trim().is_empty())
}

pub fn is_mouse_combo(raw: &str) -> bool {
    parse_chord(raw).is_some_and(|c| matches!(c.vk, 0x01 | 0x02 | 0x04))
}

pub fn has_any_playback_mouse_bind(keybinds: &KeybindsConfig) -> bool {
    [
        keybinds.toggle_overlay.as_deref(),
        keybinds.play_pause.as_deref(),
        keybinds.rewind.as_deref(),
        keybinds.next_track.as_deref(),
        keybinds.quick_duck.as_deref(),
        keybinds.mute.as_deref(),
        keybinds.loop_track.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(is_mouse_combo)
}

pub fn parse_chord(raw: &str) -> Option<ParsedChord> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut vk: Option<i32> = None;

    for part in trimmed.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            token => {
                vk = token_to_vk(token);
                if vk.is_none() {
                    return None;
                }
            }
        }
    }

    Some(ParsedChord {
        ctrl,
        alt,
        shift,
        vk: vk?,
    })
}

fn token_to_vk(tok: &str) -> Option<i32> {
    if tok.len() == 1 {
        let b = tok.as_bytes()[0].to_ascii_uppercase();
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(b as i32);
        }
    }
    if let Some(rest) = tok.strip_prefix('f') {
        if let Ok(n) = rest.parse::<i32>() {
            if (1..=12).contains(&n) {
                return Some(0x6F + n);
            }
        }
    }
    match tok {
        "mouseleft" | "leftclick" | "lmb" => Some(0x01),
        "mouseright" | "rightclick" | "rmb" => Some(0x02),
        "mousemiddle" | "middleclick" | "mmb" => Some(0x04),
        "space" => Some(0x20),
        "enter" | "return" => Some(0x0D),
        "backspace" => Some(0x08),
        "tab" => Some(0x09),
        "home" => Some(0x24),
        "end" => Some(0x23),
        "insert" => Some(0x2D),
        "delete" | "del" => Some(0x2E),
        "pageup" | "pgup" => Some(0x21),
        "pagedown" | "pgdn" => Some(0x22),
        "left" | "arrowleft" => Some(0x25),
        "up" | "arrowup" => Some(0x26),
        "right" | "arrowright" => Some(0x27),
        "down" | "arrowdown" => Some(0x28),
        _ => None,
    }
}

#[cfg(windows)]
fn is_vk_down(vk: i32) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
fn is_vk_down(_vk: i32) -> bool {
    false
}

fn is_chord_down(combo: Option<&str>, ctrl_down: bool, alt_down: bool, shift_down: bool) -> bool {
    let Some(raw) = combo else {
        return false;
    };
    let Some(chord) = parse_chord(raw) else {
        return false;
    };
    if chord.ctrl != ctrl_down || chord.alt != alt_down || chord.shift != shift_down {
        return false;
    }
    is_vk_down(chord.vk)
}

impl VibeToysState {
    pub fn poll_and_update(
        &self,
        keybinds: &KeybindsConfig,
        vibe_active: bool,
        recording_keybind: bool,
    ) -> VibeToySnapshot {
        if !vibe_active || recording_keybind || !has_any_toy_bind(keybinds) {
            let mut inner = self.inner.lock();
            inner.prev_explode_down = false;
            inner.prev_strike_down = false;
            return VibeToySnapshot {
                explode_seq: inner.explode_seq,
                strike_seq: inner.strike_seq,
                ..Default::default()
            };
        }

        let ctrl_down = is_vk_down(0x11);
        let alt_down = is_vk_down(0x12);
        let shift_down = is_vk_down(0x10);

        let pull = is_chord_down(keybinds.particle_pull.as_deref(), ctrl_down, alt_down, shift_down);
        let push = is_chord_down(keybinds.particle_push.as_deref(), ctrl_down, alt_down, shift_down);
        let mag = is_chord_down(
            keybinds.particle_magnetize.as_deref(),
            ctrl_down,
            alt_down,
            shift_down,
        );
        let explode_down =
            is_chord_down(keybinds.particle_explode.as_deref(), ctrl_down, alt_down, shift_down);
        let strike_down =
            is_chord_down(keybinds.particle_strike.as_deref(), ctrl_down, alt_down, shift_down);

        self.update_from_raw(pull, push, mag, explode_down, strike_down, Instant::now())
    }

    pub fn update_from_raw(
        &self,
        pull_active: bool,
        push_active: bool,
        magnetize_active: bool,
        explode_down: bool,
        strike_down: bool,
        now: Instant,
    ) -> VibeToySnapshot {
        let mut inner = self.inner.lock();

        let explode_ready = inner
            .last_explode_at
            .map(|t| now.duration_since(t) >= TAP_COOLDOWN)
            .unwrap_or(true);
        let explode_fired = explode_down && !inner.prev_explode_down && explode_ready;
        if explode_fired {
            inner.explode_seq = inner.explode_seq.wrapping_add(1);
            inner.last_explode_at = Some(now);
        }
        inner.prev_explode_down = explode_down;

        let strike_ready = inner
            .last_strike_at
            .map(|t| now.duration_since(t) >= TAP_COOLDOWN)
            .unwrap_or(true);
        let strike_fired = strike_down && !inner.prev_strike_down && strike_ready;
        if strike_fired {
            inner.strike_seq = inner.strike_seq.wrapping_add(1);
            inner.last_strike_at = Some(now);
        }
        inner.prev_strike_down = strike_down;

        VibeToySnapshot {
            pull_active,
            push_active,
            magnetize_active,
            explode_seq: inner.explode_seq,
            strike_seq: inner.strike_seq,
            explode_fired,
            strike_fired,
        }
    }
}

pub fn start_playback_mouse_watcher(app: tauri::AppHandle) {
    use crate::audio::AudioHost;
    use crate::hotkeys::{dispatch_action, HotkeyAction};
    use crate::window::AppControlState;
    use std::sync::atomic::Ordering;
    use tauri::Manager;

    std::thread::spawn(move || {
        let mut prev_down = [false; 7];
        let mut last_fire: [Option<Instant>; 7] = [None; 7];
        const ACTIONS: [HotkeyAction; 7] = [
            HotkeyAction::ToggleOverlay,
            HotkeyAction::PlayPause,
            HotkeyAction::Rewind,
            HotkeyAction::NextTrack,
            HotkeyAction::QuickDuck,
            HotkeyAction::Mute,
            HotkeyAction::LoopTrack,
        ];

        loop {
            let ctrl_state = app.state::<AppControlState>();
            if ctrl_state.should_quit.load(Ordering::Acquire) {
                break;
            }
            let keybinds = app.state::<AudioHost>().config.lock().keybinds.clone();
            if !has_any_playback_mouse_bind(&keybinds) {
                prev_down = [false; 7];
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            if ctrl_state.is_recording_keybind.load(Ordering::Acquire) {
                prev_down = [false; 7];
                std::thread::sleep(Duration::from_millis(30));
                continue;
            }

            let combos: [Option<&str>; 7] = [
                keybinds.toggle_overlay.as_deref(),
                keybinds.play_pause.as_deref(),
                keybinds.rewind.as_deref(),
                keybinds.next_track.as_deref(),
                keybinds.quick_duck.as_deref(),
                keybinds.mute.as_deref(),
                keybinds.loop_track.as_deref(),
            ];
            let ctrl_down = is_vk_down(0x11);
            let alt_down = is_vk_down(0x12);
            let shift_down = is_vk_down(0x10);
            let now = Instant::now();

            for i in 0..7 {
                let down = combos[i]
                    .filter(|s| is_mouse_combo(s))
                    .is_some_and(|s| is_chord_down(Some(s), ctrl_down, alt_down, shift_down));
                let ready = last_fire[i]
                    .map(|t| now.duration_since(t) >= TAP_COOLDOWN)
                    .unwrap_or(true);
                if down && !prev_down[i] && ready {
                    last_fire[i] = Some(now);
                    dispatch_action(&app, ACTIONS[i]);
                }
                prev_down[i] = down;
            }

            std::thread::sleep(Duration::from_millis(30));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_parser_handles_modifiers_keys_and_mouse_buttons() {
        assert_eq!(
            parse_chord("Shift+E"),
            Some(ParsedChord { ctrl: false, alt: false, shift: true, vk: b'E' as i32 })
        );
        assert_eq!(
            parse_chord("Ctrl+Alt+1"),
            Some(ParsedChord { ctrl: true, alt: true, shift: false, vk: b'1' as i32 })
        );
        assert_eq!(
            parse_chord("F8"),
            Some(ParsedChord { ctrl: false, alt: false, shift: false, vk: 0x77 })
        );
        assert_eq!(
            parse_chord("Space"),
            Some(ParsedChord { ctrl: false, alt: false, shift: false, vk: 0x20 })
        );
        assert_eq!(
            parse_chord("MouseLeft"),
            Some(ParsedChord { ctrl: false, alt: false, shift: false, vk: 0x01 })
        );
        assert_eq!(
            parse_chord("MouseMiddle"),
            Some(ParsedChord { ctrl: false, alt: false, shift: false, vk: 0x04 })
        );
        assert_eq!(
            parse_chord("MouseRight"),
            Some(ParsedChord { ctrl: false, alt: false, shift: false, vk: 0x02 })
        );
        assert_eq!(
            parse_chord("Shift+MouseLeft"),
            Some(ParsedChord { ctrl: false, alt: false, shift: true, vk: 0x01 })
        );
        assert_eq!(
            parse_chord("Ctrl+MouseRight"),
            Some(ParsedChord { ctrl: true, alt: false, shift: false, vk: 0x02 })
        );
        assert!(is_mouse_combo("MouseLeft"));
        assert!(is_mouse_combo("Shift+MouseMiddle"));
        assert!(!is_mouse_combo("Shift+Home"));
        assert_eq!(parse_chord(""), None);
        assert_eq!(parse_chord("Ctrl+NotAKey"), None);
    }

    #[test]
    fn tap_toys_fire_on_rising_edge_with_cooldown() {
        let state = VibeToysState::default();
        let t0 = Instant::now();

        let s1 = state.update_from_raw(true, false, false, true, false, t0);
        assert!(s1.pull_active && s1.explode_fired && s1.explode_seq == 1);

        // Holding Explode does not re-trigger
        let s2 = state.update_from_raw(true, false, false, true, false, t0 + Duration::from_millis(50));
        assert!(!s2.explode_fired && s2.explode_seq == 1);

        // Release and re-press inside cooldown does not fire
        let _ = state.update_from_raw(false, false, false, false, false, t0 + Duration::from_millis(60));
        let s3 = state.update_from_raw(false, false, false, true, false, t0 + Duration::from_millis(120));
        assert!(!s3.explode_fired && s3.explode_seq == 1);

        // Release and re-press after cooldown fires cleanly
        let _ = state.update_from_raw(false, false, false, false, false, t0 + Duration::from_millis(190));
        let s4 = state.update_from_raw(false, false, false, true, true, t0 + Duration::from_millis(220));
        assert!(s4.explode_fired && s4.explode_seq == 2);
        assert!(s4.strike_fired && s4.strike_seq == 1);
    }
}
