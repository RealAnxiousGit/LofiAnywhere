# LofiAnywhere

LofiAnywhere is a lightweight, offline-first procedural lofi music companion built for PC gaming. All musical harmony, bass, Rhodes electric piano, jazz guitar, ambience, typing sounds, and DSP run natively in Rust on the real-time audio thread with zero AI-generated audio assets.

## Features

- **Procedural Audio Engine (Rust + `cpal`)**
  - **Rotating Keys & Lead Voices:** Keys alternate per track between **Rhodes EP** (bell tines + vibrato), **Wurlitzer Reed EP**, and **Felt Upright Piano**; lead/pluck alternates between **Jazz Guitar**, **Warm Tape Pad**, and **Muted Flute**.
  - **Multi-Kit Lofi Drums & Percussion:** 3 CC0 1.0 Public Domain drum kits (**Acoustic Kit**, **Brushed Jazz Kit**, **Boom-Bap Kit**) plus shakers, tambourine, toms, bongos, and snaps across `4/4`, `3/4`, `6/8`, `5/4`, and `7/8` meters, kick transient attack punch, and dedicated kick-to-bass sidechain + 78 Hz pocket carve.
  - **Realistic Ambience:** High-passed vinyl stylus surface noise with crisp micro-ticks, plus multi-layered stereo window rain with randomized individual droplet splashes.
  - **Mechanical Keyboard Stem:** Optional stem in Mixer (off by default) backed by real MIT-licensed mechanical switch press/release recordings mapped deterministically per key with left-to-right keyboard stereo panning. Never logs keystrokes.
  - **Mixer Solo Shortcut:** `Ctrl+Click` any stem toggle in Mixer to solo that stem, and `Ctrl+Click` again while soloed to restore all stems.
- **Jazz Voice Leading, Loop Track & Rewind**
  - Rootless and shell jazz voicings (`maj9`, `m9`, `m11`, `13`, `7b9`, `7#9`) with automatic semitone voice-leading minimization.
  - Auto-Mix Radio bridges smoothly between 24 to 32 bar tracks, or toggle **Loop** to loop the current track seamlessly.
  - **5-Minute Rewind Buffer:** Circular phrase history stack replays prior phrases deterministically.
- **Master Bus & Gaming EQ**
  - Click-free 50ms smoothed gain ramps, kick-to-chord sidechain glue, dual-LFO tape wobble, warmth saturation, and a 5-band biquad EQ (`60Hz`, `250Hz`, `1kHz`, `4kHz`, `12kHz`) including a **Background Focus** preset.
- **Audio Output & Interface Support**
  - Route LofiAnywhere to any Windows audio output independently (`System Default - <Active Device>` that follows Windows default changes live, or specific speakers, headphones, virtual cables, and multi-channel USB audio interfaces).
  - Supports sample rate selection (`Auto`, `44.1 kHz`, `48 kHz`, `88.2 kHz`, `96 kHz`), buffer size selection, multi-channel interface pair routing (`Out 1-2`, `Out 3-4`, etc.), **Mono audio** (off by default), **Basic limiter** (on by default), Stereo Width, and Output Trim.
  - **Communication Attenuation & Pause on Other Media:** Automatically lowers LofiAnywhere music smoothly when speech is detected in Discord, Zoom, TeamSpeak, Telegram, Teams, Slack, Skype, Mumble, or custom apps (with configurable **Audio Attenuation Strength**), and **Pause on Other Media** pauses LofiAnywhere when external media plays and resumes after playback stops.
- **Vibe Mode**
  - Overlay with a smoothed Catmull-Rom audio oscilloscope, wide-spread ambient particles, and **Blend Mode** choices: **Always-On Top**, **Desktop**, and interactive **Screensaver** (solid black backdrop with click/key exit and automatic idle cursor hiding outside the overlay).
  - Supports **GPU Acceleration** (dedicated GPU WebGL2 by default, plus Low-GPU 2D fallback), **Max Framerate** (`30`, `60`, `90`, `120`, `Unlimited`), **V-Sync**, **Time Base** (`ms`), **Bloom Intensity**, **Opacity**, **Particle Direction** (`Auto` or `0-360°`), **Particle Speed**, **Reactive** peaks & bloom, **Use Desktop Audio** (WASAPI loopback following your selected Audio output device even while paused), plus **Oscilloscope / Particle 1 / Particle 2** color pickers.
- **Interface & Glass Window**
  - Switchable accent themes and **Glass Window** mode under **Settings > Interface** for a transparent tinted glass overlay pane.
- **Automatic GitHub Releases Updater**
  - Checks GitHub Releases on launch; when an update is available, reveals an **Update** button beside **Vibe** and opens the release changelog modal with **Update Now**, **Not Now**, and close controls to download and restart automatically across both installer and portable builds.
- **Session Recorder & Export**
  - Header **Record Session** button enters a visual time-signature count-in synced to the next bar downbeat (`4-3-2-1`, `3-2-1`, `6-5-4-3-2-1`, `5-4-3-2-1`, `7-6-5-4-3-2-1`), then records live mixed audio with an elapsed timer (`0:00`) and exports to `FLAC`, `MP3`, `OGG`, or `M4A`.
  - Saves by default to `Music\LofiAnywhere\sessions\Untitled Session YYYY-MM-DD HH-MM-SS.<ext>` (configurable in **Settings > Sessions**, with an optional **Ask me where to export each time** toggle) and displays a clickable **Saved to ...** notification that opens Explorer and highlights the exported file.
- **Persistent Settings & Shortcuts**
  - Settings persist in `%APPDATA%\LofiAnywhere\settings.json` across both the installer and portable package. The Windows installer includes an optional **Clear settings** checkbox (unchecked by default).
  - Only `Shift+Home` (toggle `360x532` floating overlay) is bound by default; playback shortcuts start unbound and can be configured in **Settings > Keys**.

## Credits

- Acoustic, brushed, and boom-bap drum kits & percussion adapted from [Virtuosity Drums](https://github.com/sfzinstruments/virtuosity_drums), [Karoryfer Swirly Drums](https://github.com/sfzinstruments/karoryfer.swirly-drums), [Karoryfer Big Rusty Drums](https://github.com/sfzinstruments/karoryfer.big-rusty-drums), and [Body Percussion](https://github.com/sfzinstruments/body_percussion) (CC0 1.0 Universal / Public Domain).
- Mechanical keyboard switch recordings adapted from [MechSim](https://github.com/cjlangan/MechSim) (MIT License) and [KeyCream](https://github.com/halitsever/keycream) (MIT License).

## Building from Source

```powershell
npm install
npm run build
cd src-tauri
cargo test
npx tauri build --bundles nsis
```
