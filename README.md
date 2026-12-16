# LofiAnywhere

LofiAnywhere is a lightweight, offline-first procedural lofi music companion built for PC gaming. All audio synthesis, jazz harmony, humanization, and DSP run natively in Rust on the real-time audio thread with zero AI-generated audio assets and zero pre-recorded MP3 loops.

## Features

- **100% Procedural Audio Engine (Rust + `cpal`)**
  - **Rhodes EP:** Sine/triangle body with FM bell tines, resonant low-pass filtering, stereo tremolo, and soft saturation.
  - **Sub Bass:** Filtered sine/triangle bass playing roots, fifths, and beat-4 ghost pickups.
  - **Jazz Guitar:** Damped Karplus-Strong string synthesis with spring reverb and staggered strum timing.
  - **Dusty Drum Kit:** Pitch-enveloped sine kick with transient click, Dilla-dragged snare/rimshot (+12ms to +22ms behind the beat), and drunk hi-hats with velocity and decay variation.
  - **Independent Ambience:** Continuous procedural vinyl crackle and stereo window rain.
- **Jazz Voice Leading & Auto-Mix Transitions**
  - Uses rootless and shell jazz voicings (`maj9`, `m9`, `m11`, `13`, `7b9`, `7#9`) with automatic semitone voice-leading minimization.
  - Evolves across 24 to 32 bar tracks (`Intro`, `Groove`, `Breakdown`, `Variation`) and bridges into fresh progressions on the next bar downbeat, or stays locked with **Lock Vibe**.
  - **5-Minute Rewind Buffer:** Circular phrase history stack lets you step back and replay previous phrases deterministically.
- **Master Bus & Gaming EQ**
  - Click-free 50ms smoothed gain ramps, drum-to-chord sidechain glue compression, dual-LFO tape wobble, warmth saturation, and a 5-band biquad EQ (`60Hz`, `250Hz`, `1kHz`, `4kHz`, `12kHz`) including a **Background Focus** preset that scoops 1kHz to 4kHz for game audio and voice chat.
- **Audio Output & Interface Support**
  - Route LofiAnywhere to any connected Windows audio output independently from your game or Discord (`System Default - <Active Device>` or specific speakers, headphones, virtual cables, or multi-channel USB audio interfaces).
  - Supports sample rate selection (`Auto`, `44.1 kHz`, `48 kHz`, `88.2 kHz`, `96 kHz`), buffer size selection, multi-channel output pair routing (`Out 1-2`, `Out 3-4`, etc.), **Mono audio** toggle (off by default), **Basic limiter** toggle (on by default), Stereo Width, and Output Trim.
- **Low-RAM Overlay & System Tray**
  - Lives in the Windows system tray and toggles a compact `360x520` floating overlay with `Shift+Home` (customizable in Settings).
  - Releases the mouse cursor when opened over borderless/windowed games and closes cleanly when you click back into your game.
  - Unloads the WebView2 UI after a configurable idle period (default 15 seconds) while Rust audio continues playing in the background.
- **Persistent Settings in AppData**
  - Settings are stored at `%APPDATA%\LofiAnywhere\settings.json` so reinstalling the portable executable or the Windows installer preserves your configuration.
  - The Windows installer includes an optional **Clear settings** checkbox (unchecked by default) if you want a clean reset.

## Default Shortcuts

Only the overlay toggle is bound by default so LofiAnywhere never conflicts with your games:

- `Shift+Home`: Toggle floating overlay (rebindable in **Settings > Keys**)
- `Esc`: Close overlay

Playback actions (`Play / Pause`, `Rewind`, `Next Track`, `Quick Duck`, `Mute`, `Lock Vibe`) start unbound and can be configured in **Settings > Keys**.

## Building from Source

### Prerequisites

- Node.js 20+
- Rust (`x86_64-pc-windows-msvc` with Visual Studio C++ Build Tools, or `x86_64-pc-windows-gnu` with MSYS2 MinGW64)

### Commands

```powershell
npm install
npm run build
cd src-tauri
cargo test
npx tauri build --bundles nsis
```
