# Keystroke <-> LofiAnywhere Local Bridge Contract

Version: `1`

Both **Keystroke** (`F:\Agent Projects\Keystroke`) and **LofiAnywhere** (`F:\Agent Projects\LofiAnywhere`) share this local IPC bridge so users can access Keystroke's Controls, Settings, Animation Editor, and live Keystroke sound volume stem directly inside LofiAnywhere's `Shift+Home` overlay whenever Keystroke is running.

## Discovery File

Path: `%APPDATA%\Keystroke\bridge.json`

Written atomically on Keystroke startup (skipped during `--verify-capture`), removed cleanly on Keystroke shutdown (only if `pid == current_process_id`).

```json
{
  "version": 1,
  "port": 51234,
  "pid": 12345,
  "token": "0123456789abcdef0123456789abcdef"
}
```

## Transport Protocol

- Loopback TCP: `127.0.0.1:<port>` (never binds publicly).
- Framing: one UTF-8 JSON object per line (`\n`-terminated request -> `\n`-terminated response -> connection closes).
- Every request must include `"token"` matching `bridge.json`.

## Request Commands

Every request has `"cmd"` (snake_case) plus `"token"`:

- `{"cmd":"ping","token":"..."}`
  - Returns `{"ok":true,"version":1,"pid":12345}` directly on the listener thread.
- `{"cmd":"get_state","token":"..."}`
  - Returns `{"ok":true,"state":<BridgeStatePayload>}`.
- `{"cmd":"set_config","token":"...","config":<AppConfig>}`
  - Clamps values, applies live sound pack / theme / startup changes, persists `config.toml`, refreshes popover, returns updated `{"ok":true,"state":<BridgeStatePayload>}`.
- `{"cmd":"save_custom_preset","token":"...","preset":<CustomAnimationPreset>,"select":true}`
  - Sanitizes name/id, sorts keyframes, saves JSON to `Documents\Keystroke\Presets`, reloads presets, optionally selects it, returns updated `{"ok":true,"state":<BridgeStatePayload>}`.
- `{"cmd":"delete_custom_preset","token":"...","id":"..."}`
  - Deletes custom preset JSON, reloads presets (resets active selection to `Pop` if deleted), returns updated `{"ok":true,"state":<BridgeStatePayload>}`.
- `{"cmd":"test_sound","token":"..."}`
  - Plays a sample keystroke sound (`'k'`), returns `{"ok":true}`.
- `{"cmd":"open_editor","token":"..."}`
  - Opens Keystroke's native `980x640` GPU Animation Editor window, returns `{"ok":true}`.
- `{"cmd":"open_folder","token":"..."}`
  - Opens `Documents\Keystroke` in Explorer, returns `{"ok":true}`.
- `{"cmd":"snap_to_tray","token":"..."}`
  - Resets Keystroke's popover position back near the tray, returns `{"ok":true}`.
- `{"cmd":"set_startup","token":"...","enabled":true}`
  - Updates Windows Run registry entry and saves `config.toml`, returns updated `{"ok":true,"state":<BridgeStatePayload>}`.
- `{"cmd":"quit","token":"..."}`
  - Replies `{"ok":true}` and exits Keystroke cleanly (removing `bridge.json`).

## Keeping Both Apps in Sync

Whenever **Keystroke** changes any of the following:
1. Fields, enums, or valid ranges on `AppConfig` (`src/config.rs` / `src/types.rs`)
2. Built-in animation presets (`BuiltInPreset`) or easing modes (`EasingMode`)
3. `CustomAnimationPreset` or `Keyframe` fields (`src/animation/keyframe.rs`)
4. Sound preset or status fields (`src/bridge.rs`)

Update:
1. This contract (`KEYSTROKE_BRIDGE.md`) in both repos
2. `F:\Agent Projects\Keystroke\src\bridge.rs`
3. `F:\Agent Projects\LofiAnywhere\src\types.ts`, `src\components\KeystrokeTab.tsx`, and `src\components\KeystrokeEditor.tsx`
