# LofiAnywhere

LofiAnywhere is a lightweight, offline-first procedural lofi music companion built for PC gaming. All musical harmony, bass, Rhodes electric piano, jazz guitar, ambience, typing sounds, and DSP run natively in Rust on the real-time audio thread with zero AI-generated audio assets.

## Features

- **Procedural Audio Engine (Rust + `cpal`)**
  - **Rhodes EP:** Sine/triangle body with FM bell tines, resonant low-pass filtering, adjustable stereo vibrato, and soft saturation.
  - **Plucked Bass:** Warm upright and fingered electric bass synthesis with harmonic pluck decay, smooth mono glide, and beat-4 ghost pickups.
  - **Jazz Guitar:** Damped Karplus-Strong string synthesis with spring reverb and staggered strum timing.
  - **Acoustic Lofi Drums:** Polyphonic sampler backed by CC0 1.0 Public Domain acoustic drum one-shots (punchy kicks, snappy & dusty snares, woody cross-stick rimshots, closed/pedal/open hats with choke, and jazz ride) across 8 grooves and occasional `3/4` jazz waltz & `6/8` sway tracks.
  - **Realistic Ambience:** High-passed vinyl stylus surface noise with crisp micro-ticks, plus multi-layered stereo window rain with randomized individual droplet splashes.
  - **Keyboard Typing Stem:** Optional stem in Mixer (off by default) that plays deterministic, soft crunchy mechanical keycap sounds mapped uniquely per key with left-to-right keyboard stereo panning. Never logs keystrokes.
- **Jazz Voice Leading, Loop Track & Rewind**
  - Rootless and shell jazz voicings (`maj9`, `m9`, `m11`, `13`, `7b9`, `7#9`) with automatic semitone voice-leading minimization.
  - Auto-Mix Radio bridges smoothly between 24 to 32 bar tracks, or toggle **Loop** to loop the current track seamlessly.
  - **5-Minute Rewind Buffer:** Circular phrase history stack replays prior phrases deterministically.
- **Master Bus & Gaming EQ**
  - Click-free 50ms smoothed gain ramps, kick-to-chord sidechain glue, dual-LFO tape wobble, warmth saturation, and a 5-band biquad EQ (`60Hz`, `250Hz`, `1kHz`, `4kHz`, `12kHz`) including a **Background Focus** preset.
- **Audio Output & Interface Support**
  - Route LofiAnywhere to any Windows audio output independently (`System Default - <Active Device>` that follows Windows default changes live, or specific speakers, headphones, virtual cables, and multi-channel USB audio interfaces).
  - Supports sample rate selection (`Auto`, `44.1 kHz`, `48 kHz`, `88.2 kHz`, `96 kHz`), buffer size selection, multi-channel interface pair routing (`Out 1-2`, `Out 3-4`, etc.), **Mono audio** (off by default), **Basic limiter** (on by default), Stereo Width, and Output Trim.
- **Vibe Mode**
  - Click-through fullscreen overlay featuring a centered audio oscilloscope alongside gentle drifting fireflies and rising warm embers.
  - Uses dedicated GPU WebGL2 acceleration by default (with a Settings toggle to disable GPU acceleration during demanding games, plus `Always on Top` vs `Behind Windows` layer placement and opacity control).
- **Session Recorder & Export**
  - Header **Record Session** button records live mixed audio with an elapsed timer (`0:00`) and exports to `FLAC`, `MP3`, `OGG`, or `M4A`.
  - Saves by default to `Music\LofiAnywhere\sessions\Untitled Session YYYY-MM-DD HH-MM-SS.<ext>` (configurable in **Settings > Sessions**, with an optional **Ask me where to export each time** toggle) and displays a clickable **Saved to ...** notification that opens Explorer and highlights the exported file.
- **Persistent Settings & Shortcuts**
  - Settings persist in `%APPDATA%\LofiAnywhere\settings.json` across both the installer and portable package. The Windows installer includes an optional **Clear settings** checkbox (unchecked by default).
  - Only `Shift+Home` (toggle `360x532` floating overlay) is bound by default; playback shortcuts start unbound and can be configured in **Settings > Keys**.

## Credits

- Acoustic drum one-shots adapted from [Virtuosity Drums](https://github.com/sfzinstruments/virtuosity_drums) by Versilian Studios & Karoryfer Samples, licensed under **CC0 1.0 Universal (Public Domain)**.

## Building from Source

```powershell
npm install
npm run build
cd src-tauri
cargo test
npx tauri build --bundles nsis
```
