import React, { useEffect, useRef, useState } from "react";
import pkg from "../../package.json";
import { api } from "../api";
import type {
  AppConfig,
  AudioDeviceList,
  AudioEngineStatus,
  AudioOutputConfig,
  KeybindsConfig,
  WallpaperStatusPayload,
} from "../types";
import { VIBE_THEMES } from "../types";
import { HardwareSwitch } from "./HardwareControls";
import { CheckIcon, RefreshIcon, WallpaperEngineIcon } from "./Icons";
import { ScopeColorPicker } from "./ScopeColorPicker";

interface SettingsTabProps {
  config: AppConfig;
  devices: AudioDeviceList;
  audioStatus: AudioEngineStatus;
  vibeActive: boolean;
  wallpaperStatus: WallpaperStatusPayload | null;
  onScanWallpaperEngine: () => void;
  onConfigChange: (next: AppConfig) => void;
  onVibeChange: (active: boolean) => void;
  onAudioUpdated: (cfg: AppConfig, status: AudioEngineStatus, devices: AudioDeviceList) => void;
  onRecordingKeyChange: (recording: boolean) => void;
}

type SettingsSubTab = "audio" | "sessions" | "vibe" | "keys" | "look";

const KEYBIND_ROWS: { key: keyof KeybindsConfig; label: string }[] = [
  { key: "toggle_overlay", label: "Overlay Toggle" },
  { key: "play_pause", label: "Play / Pause" },
  { key: "rewind", label: "Rewind Phrase" },
  { key: "next_track", label: "Next Track" },
  { key: "quick_duck", label: "Quick Duck (20%)" },
  { key: "mute", label: "Mute / Unmute" },
  { key: "loop_track", label: "Loop Track" },
];

const PARTICLE_TOY_KEYBIND_ROWS: { key: keyof KeybindsConfig; label: string }[] = [
  { key: "particle_pull", label: "Pull (Hold)" },
  { key: "particle_push", label: "Push (Hold)" },
  { key: "particle_explode", label: "Explode (Tap)" },
  { key: "particle_strike", label: "Strike (Tap)" },
  { key: "particle_magnetize", label: "Magnetize (Hold)" },
];

const COMPASS_LABELS = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

function formatParticleDirection(deg: number | null): string {
  if (deg === null) return "Auto";
  const rounded = Math.round(deg) % 360;
  const idx = Math.round(rounded / 45) % 8;
  return `${Math.round(deg)}° (${COMPASS_LABELS[idx]})`;
}

function formatKeyCombo(e: React.KeyboardEvent): string | null {
  const ignored = ["Control", "Shift", "Alt", "Meta"];
  if (ignored.includes(e.key)) return null;

  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");

  let keyName = e.key;
  if (keyName === " ") keyName = "Space";
  else if (keyName.length === 1) keyName = keyName.toUpperCase();
  else if (keyName === "ArrowLeft") keyName = "Left";
  else if (keyName === "ArrowRight") keyName = "Right";
  else if (keyName === "ArrowUp") keyName = "Up";
  else if (keyName === "ArrowDown") keyName = "Down";

  parts.push(keyName);
  return parts.join("+");
}

function formatBindDisplay(val: string | null): string {
  if (!val) return "Unbound";
  return val
    .replace(/\bMouseLeft\b/gi, "Left Click")
    .replace(/\bMouseMiddle\b/gi, "Middle Click")
    .replace(/\bMouseRight\b/gi, "Right Click");
}

function normalizeCombo(val: string | null): string | null {
  if (!val || !val.trim()) return null;
  const parts = val
    .split("+")
    .map((p) => p.trim().toLowerCase())
    .filter(Boolean);
  if (parts.length === 0) return null;
  const mods: string[] = [];
  let key = "";
  for (const p of parts) {
    if (p === "ctrl" || p === "control") mods.push("ctrl");
    else if (p === "alt" || p === "option") mods.push("alt");
    else if (p === "shift") mods.push("shift");
    else key = p;
  }
  mods.sort();
  return key ? [...mods, key].join("+") : null;
}

function simplifyBindLabel(label: string): string {
  return label
    .replace(/\s*\(Hold\)$/i, "")
    .replace(/\s*\(Tap\)$/i, "")
    .replace(/\s*\(20%\)$/i, "");
}

const ALL_KEYBIND_ROWS: { key: keyof KeybindsConfig; label: string }[] = [
  ...KEYBIND_ROWS,
  ...PARTICLE_TOY_KEYBIND_ROWS,
];

export const SettingsTab: React.FC<SettingsTabProps> = ({
  config,
  devices,
  audioStatus,
  vibeActive,
  wallpaperStatus,
  onScanWallpaperEngine,
  onConfigChange,
  onVibeChange,
  onAudioUpdated,
  onRecordingKeyChange,
}) => {
  const isBrowserPreview = typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window);
  const initialSubTab = isBrowserPreview
    ? ((new URLSearchParams(window.location.search).get("previewSubTab") as SettingsSubTab | null) ?? "audio")
    : "audio";
  const [subTab, setSubTab] = useState<SettingsSubTab>(initialSubTab);
  const [streamBusy, setStreamBusy] = useState(false);
  const [audioErr, setAudioErr] = useState<string | null>(null);
  const [vibeBusy, setVibeBusy] = useState(false);
  const [vibeErr, setVibeErr] = useState<string | null>(null);
  const [newCommApp, setNewCommApp] = useState("");
  const [capturingKey, setCapturingKey] = useState<keyof KeybindsConfig | null>(null);
  const [keyErr, setKeyErr] = useState<string | null>(null);
  const [showMoreVibe, setShowMoreVibe] = useState(
    isBrowserPreview && new URLSearchParams(window.location.search).get("previewShowMore") === "1"
  );
  const [showScopePicker, setShowScopePicker] = useState(
    isBrowserPreview && new URLSearchParams(window.location.search).get("previewPicker") === "1"
  );
  const vibeSeqRef = useRef(0);

  useEffect(() => {
    if (!capturingKey) return;
    let active = false;
    const armTimer = window.setTimeout(() => {
      active = true;
    }, 0);

    const onMouseDown = (e: MouseEvent) => {
      if (!active) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest('[data-unbind-btn="true"]')) {
        // Let the Clear button unbind without recording a mouse click.
        setCapturingKey(null);
        onRecordingKeyChange(false);
        void api.setRecordingKeybind(false);
        return;
      }
      const btnName =
        e.button === 0
          ? "MouseLeft"
          : e.button === 1
          ? "MouseMiddle"
          : e.button === 2
          ? "MouseRight"
          : null;
      if (!btnName) return;
      e.preventDefault();
      e.stopPropagation();
      const parts: string[] = [];
      if (e.ctrlKey) parts.push("Ctrl");
      if (e.altKey) parts.push("Alt");
      if (e.shiftKey) parts.push("Shift");
      parts.push(btnName);
      void commitKeybind(capturingKey, parts.join("+"));
    };

    const onContextMenu = (e: MouseEvent) => {
      if (!active) return;
      e.preventDefault();
      e.stopPropagation();
    };

    window.addEventListener("mousedown", onMouseDown, true);
    window.addEventListener("contextmenu", onContextMenu, true);
    return () => {
      window.clearTimeout(armTimer);
      window.removeEventListener("mousedown", onMouseDown, true);
      window.removeEventListener("contextmenu", onContextMenu, true);
    };
  }, [capturingKey]);

  const selectedDeviceMeta = devices.devices.find((d) =>
    config.audio_output.device_name
      ? d.name === config.audio_output.device_name
      : d.name === devices.default_device_name
  );

  const maxCh = selectedDeviceMeta?.max_channels ?? audioStatus.channels;
  const pairCount = Math.max(1, Math.floor(maxCh / 2));

  // Only mark stream busy when WASAPI device/format rebuilds; DSP controls stay instant
  const pushAudioOutput = async (nextOut: AudioOutputConfig, rebuildsStream: boolean) => {
    if (rebuildsStream) setStreamBusy(true);
    setAudioErr(null);
    onConfigChange({ ...config, audio_output: nextOut });
    try {
      const [cfg, status, devList] = await api.updateAudioOutput(nextOut);
      onAudioUpdated(cfg, status, devList);
    } catch (err) {
      setAudioErr(err instanceof Error ? err.message : "Failed to switch audio output.");
    } finally {
      if (rebuildsStream) setStreamBusy(false);
    }
  };

  const handleRefreshDevices = async () => {
    setStreamBusy(true);
    setAudioErr(null);
    try {
      const [devList, status] = await api.listAudioDevices();
      onAudioUpdated(config, status, devList);
    } catch (err) {
      setAudioErr(err instanceof Error ? err.message : "Could not scan audio devices.");
    } finally {
      setStreamBusy(false);
    }
  };

  const commitKeybind = async (field: keyof KeybindsConfig, value: string | null) => {
    setKeyErr(null);
    const nextKeys: KeybindsConfig = { ...config.keybinds, [field]: value };
    try {
      const nextCfg = await api.updateKeybinds(nextKeys);
      onConfigChange(nextCfg);
    } catch (err) {
      setKeyErr(err instanceof Error ? err.message : "Shortcut could not be registered.");
    } finally {
      setCapturingKey(null);
      onRecordingKeyChange(false);
      void api.setRecordingKeybind(false);
    }
  };

  const updateVibe = (nextVibe: AppConfig["vibe"]) => {
    const seq = ++vibeSeqRef.current;
    onConfigChange({ ...config, vibe: nextVibe });
    void api.updateVibeSettings(nextVibe).then((savedCfg) => {
      if (seq === vibeSeqRef.current) {
        onConfigChange(savedCfg);
      }
    });
  };

  const defaultLabel = devices.default_device_name
    ? `System Default - ${devices.default_device_name}`
    : "System Default - No output device";

  return (
    <div className="tab-panel-enter flex min-h-full flex-col gap-3">
      {/* Settings Section Switcher */}
      <div
        role="tablist"
        aria-label="Settings sections"
        className="flex gap-1 rounded-[4px] border p-1"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        {(
          [
            ["audio", "Audio"],
            ["sessions", "Sessions"],
            ["vibe", "Vibe"],
            ["keys", "Keys"],
            ["look", "Interface"],
          ] as [SettingsSubTab, string][]
        ).map(([id, label]) => {
          const active = subTab === id;
          return (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setSubTab(id)}
              className="flex-1 rounded-[3px] px-1.5 py-1 text-[11px] font-semibold transition-colors"
              style={{
                backgroundColor: active ? "var(--accent)" : "transparent",
                color: active ? "var(--on-accent)" : "var(--muted)",
              }}
            >
              {label}
            </button>
          );
        })}
      </div>

      {/* AUDIO OUTPUT & INTERFACE SETTINGS */}
      {subTab === "audio" && (
        <section aria-label="Audio output settings" className="flex flex-col gap-2.5">
          <div>
            <div className="mb-1 flex items-center justify-between">
              <label htmlFor="output-device-select" className="text-xs font-semibold" style={{ color: "var(--text)" }}>
                Output Device
              </label>
              <button
                type="button"
                onClick={() => void handleRefreshDevices()}
                disabled={streamBusy}
                aria-label="Refresh audio output devices"
                className="hw-pad flex items-center gap-1 px-1.5 py-0.5 text-[11px]"
                style={{
                  backgroundColor: "var(--raised)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              >
                <RefreshIcon className="h-3 w-3" />
                <span>Refresh</span>
              </button>
            </div>

            <select
              id="output-device-select"
              value={config.audio_output.device_name ?? "__DEFAULT__"}
              disabled={streamBusy}
              onChange={(e) => {
                const val = e.target.value;
                void pushAudioOutput(
                  {
                    ...config.audio_output,
                    device_name: val === "__DEFAULT__" ? null : val,
                    channel_pair: 0,
                  },
                  true
                );
              }}
              className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--lcd)",
                borderColor: "var(--border)",
                color: "var(--text)",
              }}
            >
              <option value="__DEFAULT__">{defaultLabel}</option>
              {devices.devices.map((dev) => (
                <option key={dev.name} value={dev.name}>
                  {dev.name} ({dev.max_channels}ch)
                </option>
              ))}
            </select>
          </div>

          {pairCount > 1 && (
            <div>
              <label htmlFor="channel-pair-select" className="mb-1 block text-xs font-medium" style={{ color: "var(--muted)" }}>
                Output Pair
              </label>
              <select
                id="channel-pair-select"
                value={config.audio_output.channel_pair}
                disabled={streamBusy}
                onChange={(e) =>
                  void pushAudioOutput(
                    {
                      ...config.audio_output,
                      channel_pair: Number(e.target.value),
                    },
                    true
                  )
                }
                className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
                style={{
                  backgroundColor: "var(--lcd)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              >
                {Array.from({ length: pairCount }, (_, p) => (
                  <option key={p} value={p}>
                    Out {p * 2 + 1}-{p * 2 + 2}
                  </option>
                ))}
              </select>
            </div>
          )}

          <div className="grid grid-cols-2 gap-2">
            <div>
              <label htmlFor="sample-rate-select" className="mb-1 block text-xs font-medium" style={{ color: "var(--muted)" }}>
                Sample Rate
              </label>
              <select
                id="sample-rate-select"
                value={config.audio_output.sample_rate ?? "auto"}
                disabled={streamBusy}
                onChange={(e) => {
                  const v = e.target.value === "auto" ? null : Number(e.target.value);
                  void pushAudioOutput({ ...config.audio_output, sample_rate: v }, true);
                }}
                className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
                style={{
                  backgroundColor: "var(--lcd)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              >
                <option value="auto">Auto</option>
                <option value={44100}>44.1 kHz</option>
                <option value={48000}>48 kHz</option>
                <option value={88200}>88.2 kHz</option>
                <option value={96000}>96 kHz</option>
              </select>
            </div>

            <div>
              <label htmlFor="buffer-size-select" className="mb-1 block text-xs font-medium" style={{ color: "var(--muted)" }}>
                Buffer Size
              </label>
              <select
                id="buffer-size-select"
                value={config.audio_output.buffer_size ?? "auto"}
                disabled={streamBusy}
                onChange={(e) => {
                  const v = e.target.value === "auto" ? null : Number(e.target.value);
                  void pushAudioOutput({ ...config.audio_output, buffer_size: v }, true);
                }}
                className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
                style={{
                  backgroundColor: "var(--lcd)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              >
                <option value="auto">Auto</option>
                <option value={256}>256 smp</option>
                <option value={512}>512 smp</option>
                <option value={1024}>1024 smp</option>
                <option value={2048}>2048 smp</option>
              </select>
            </div>
          </div>

          <div className="hw-divider" />

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Mono audio
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Sum stereo to mono.
              </div>
            </div>
            <HardwareSwitch
              checked={config.audio_output.mono_audio}
              label="Mono audio"
              onClick={() =>
                void pushAudioOutput(
                  { ...config.audio_output, mono_audio: !config.audio_output.mono_audio },
                  false
                )
              }
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Basic limiter
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Caps peaks at -0.5 dBFS.
              </div>
            </div>
            <HardwareSwitch
              checked={config.audio_output.basic_limiter}
              label="Basic limiter"
              onClick={() =>
                void pushAudioOutput(
                  { ...config.audio_output, basic_limiter: !config.audio_output.basic_limiter },
                  false
                )
              }
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <div className="mb-1 flex justify-between text-xs">
                <label htmlFor="width-slider" style={{ color: "var(--muted)" }}>
                  Stereo Width
                </label>
                <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                  {config.audio_output.mono_audio
                    ? "Mono"
                    : `${Math.round(config.audio_output.stereo_width * 100)}%`}
                </span>
              </div>
              <input
                id="width-slider"
                type="range"
                min={0}
                max={125}
                disabled={config.audio_output.mono_audio}
                value={Math.round(config.audio_output.stereo_width * 100)}
                onChange={(e) => {
                  const w = Number(e.target.value) / 100;
                  void pushAudioOutput({ ...config.audio_output, stereo_width: w }, false);
                }}
                className="lofi-slider w-full"
              />
            </div>

            <div>
              <div className="mb-1 flex justify-between text-xs">
                <label htmlFor="trim-slider" style={{ color: "var(--muted)" }}>
                  Output Trim
                </label>
                <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                  {config.audio_output.output_trim_db > 0 ? "+" : ""}
                  {config.audio_output.output_trim_db.toFixed(1)} dB
                </span>
              </div>
              <input
                id="trim-slider"
                type="range"
                min={-12}
                max={6}
                step={0.5}
                value={config.audio_output.output_trim_db}
                onChange={(e) => {
                  const db = Number(e.target.value);
                  void pushAudioOutput({ ...config.audio_output, output_trim_db: db }, false);
                }}
                className="lofi-slider w-full"
              />
            </div>
          </div>

          <div className="hw-divider" />

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Pause on Other Media
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Pauses when other media plays.
              </div>
            </div>
            <HardwareSwitch
              checked={config.audio_output.pause_on_other_media}
              label="Pause on Other Media"
              onClick={() =>
                void pushAudioOutput(
                  {
                    ...config.audio_output,
                    pause_on_other_media: !config.audio_output.pause_on_other_media,
                  },
                  false
                )
              }
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Communication Audio Attenuation
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Ducks during Discord, Zoom, TeamSpeak, Telegram.
              </div>
            </div>
            <HardwareSwitch
              checked={config.audio_output.comm_attenuation_enabled}
              label="Communication Audio Attenuation"
              onClick={() =>
                void pushAudioOutput(
                  {
                    ...config.audio_output,
                    comm_attenuation_enabled: !config.audio_output.comm_attenuation_enabled,
                  },
                  false
                )
              }
            />
          </div>

          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="comm-strength-slider" style={{ color: "var(--muted)" }}>
                Audio Attenuation Strength
              </label>
              <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                {Math.round(config.audio_output.comm_attenuation_strength * 100)}%
              </span>
            </div>
            <input
              id="comm-strength-slider"
              type="range"
              min={0}
              max={100}
              disabled={!config.audio_output.comm_attenuation_enabled}
              value={Math.round(config.audio_output.comm_attenuation_strength * 100)}
              onChange={(e) => {
                const s = Number(e.target.value) / 100;
                void pushAudioOutput({ ...config.audio_output, comm_attenuation_strength: s }, false);
              }}
              className="lofi-slider w-full"
            />
          </div>

          <div>
            <label htmlFor="extra-comms-input" className="mb-1 block text-[11px]" style={{ color: "var(--muted)" }}>
              Extra Comms Apps
            </label>
            <div className="flex gap-1.5">
              <input
                id="extra-comms-input"
                type="text"
                placeholder="e.g. chatter.exe"
                value={newCommApp}
                onChange={(e) => setNewCommApp(e.target.value)}
                className="font-mono-readout min-w-0 flex-1 rounded-[4px] border px-2 py-1 text-[11px]"
                style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
              />
              <button
                type="button"
                onClick={() => {
                  const clean = newCommApp.trim();
                  if (!clean) return;
                  const normalized = clean.toLowerCase().endsWith(".exe")
                    ? clean.toLowerCase()
                    : `${clean.toLowerCase()}.exe`;
                  if (!config.audio_output.comm_apps.includes(normalized)) {
                    void pushAudioOutput(
                      { ...config.audio_output, comm_apps: [...config.audio_output.comm_apps, normalized] },
                      false
                    );
                  }
                  setNewCommApp("");
                }}
                className="hw-pad px-2.5 py-1 text-[11px] font-medium"
                style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
              >
                Add
              </button>
            </div>
            {config.audio_output.comm_apps.length > 0 && (
              <div className="mt-1.5 flex flex-wrap gap-1">
                {config.audio_output.comm_apps.map((exe) => (
                  <button
                    key={exe}
                    type="button"
                    title="Click to remove"
                    onClick={() =>
                      void pushAudioOutput(
                        {
                          ...config.audio_output,
                          comm_apps: config.audio_output.comm_apps.filter((x) => x !== exe),
                        },
                        false
                      )
                    }
                    className="hw-pad px-1.5 py-0.5 font-mono-readout text-[10px]"
                    style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)", color: "var(--muted)" }}
                  >
                    {exe} x
                  </button>
                ))}
              </div>
            )}
          </div>

          <div
            className="hw-lcd px-2 py-1.5 font-mono-readout text-[11px]"
            style={{ color: "var(--muted)" }}
          >
            <div className="truncate">
              {audioStatus.active_device_name} ({audioStatus.sample_rate} Hz · {audioStatus.channels}ch · {audioStatus.buffer_size_label})
            </div>
            {(audioErr || audioStatus.fallback_warning) && (
              <div className="mt-1 font-sans" style={{ color: "var(--danger)" }}>
                {audioErr ?? audioStatus.fallback_warning}
              </div>
            )}
          </div>
        </section>
      )}

      {/* SESSION RECORDING & EXPORT */}
      {subTab === "sessions" && (
        <section aria-label="Session export settings" className="flex flex-col gap-3">
          <div>
            <div className="mb-1 flex items-center justify-between">
              <label htmlFor="sessions-dir-input" className="text-xs font-semibold" style={{ color: "var(--text)" }}>
                Export Folder
              </label>
              <button
                type="button"
                onClick={() => void api.revealInExplorer(config.sessions.output_dir)}
                className="text-[11px] font-medium underline-offset-2 hover:underline"
                style={{ color: "var(--muted)" }}
              >
                Open Folder
              </button>
            </div>
            <div className="flex gap-1.5">
              <input
                id="sessions-dir-input"
                type="text"
                readOnly
                value={config.sessions.output_dir}
                className="font-mono-readout min-w-0 flex-1 rounded-[4px] border px-2 py-1.5 text-[11px]"
                style={{
                  backgroundColor: "var(--lcd)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              />
              <button
                type="button"
                onClick={() => {
                  void api.pickSessionsFolder(config.sessions.output_dir).then((dir) => {
                    if (!dir) return;
                    const next = { ...config.sessions, output_dir: dir };
                    onConfigChange({ ...config, sessions: next });
                    void api.updateSessionsConfig(next).then(onConfigChange);
                  });
                }}
                className="hw-pad px-2.5 py-1.5 text-xs font-medium"
                style={{
                  backgroundColor: "var(--raised)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              >
                Browse
              </button>
            </div>
          </div>

          <div>
            <label htmlFor="session-format-select" className="mb-1 block text-xs font-semibold" style={{ color: "var(--text)" }}>
              Export Format
            </label>
            <select
              id="session-format-select"
              value={config.sessions.default_format}
              onChange={(e) => {
                const next = { ...config.sessions, default_format: e.target.value };
                onConfigChange({ ...config, sessions: next });
                void api.updateSessionsConfig(next).then(onConfigChange);
              }}
              className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--lcd)",
                borderColor: "var(--border)",
                color: "var(--text)",
              }}
            >
              <option value="flac">FLAC (Lossless)</option>
              <option value="mp3">MP3 (320 kbps)</option>
              <option value="ogg">OGG (Vorbis)</option>
              <option value="m4a">M4A (AAC)</option>
            </select>
          </div>

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Ask where to save each time
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Opens Save dialog on stop.
              </div>
            </div>
            <HardwareSwitch
              checked={config.sessions.ask_where_to_save}
              label="Ask me where to export each time"
              onClick={() => {
                const next = {
                  ...config.sessions,
                  ask_where_to_save: !config.sessions.ask_where_to_save,
                };
                onConfigChange({ ...config, sessions: next });
                void api.updateSessionsConfig(next).then(onConfigChange);
              }}
            />
          </div>

          <p className="font-mono-readout text-[11px]" style={{ color: "var(--muted)" }}>
            Untitled Session YYYY-MM-DD HH-MM-SS
          </p>
        </section>
      )}

      {/* VIBE MODE VISUALS & PERFORMANCE */}
      {subTab === "vibe" && (
        <section aria-label="Vibe Mode visual settings" className="flex flex-col gap-2.5">
          {vibeErr && (
            <div
              className="rounded-[4px] border px-2 py-1 text-[11px]"
              style={{ borderColor: "var(--danger)", color: "var(--danger)", backgroundColor: "var(--lcd)" }}
            >
              {vibeErr}
            </div>
          )}

          {/* 1. Mode & Audio Source */}
          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Vibe Mode
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Oscilloscope and particles overlay.
              </div>
            </div>
            <HardwareSwitch
              checked={vibeActive}
              disabled={vibeBusy}
              label="Toggle Vibe Mode"
              onClick={() => {
                if (vibeBusy) return;
                setVibeBusy(true);
                setVibeErr(null);
                void api
                  .toggleVibe(!vibeActive)
                  .then(onVibeChange)
                  .catch((err) => {
                    setVibeErr(err instanceof Error ? err.message : "Failed to toggle Vibe Mode.");
                  })
                  .finally(() => {
                    setVibeBusy(false);
                  });
              }}
            />
          </div>

          <div>
            <label htmlFor="vibe-blend-select" className="mb-1 block text-xs font-medium" style={{ color: "var(--muted)" }}>
              Blend Mode
            </label>
            <select
              id="vibe-blend-select"
              value={config.vibe.layer}
              onChange={(e) => updateVibe({ ...config.vibe, layer: e.target.value })}
              className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--lcd)",
                borderColor: "var(--border)",
                color: "var(--text)",
              }}
            >
              <option value="top">Always-On Top</option>
              <option value="desktop">Desktop</option>
              <option value="screensaver">Screensaver</option>
            </select>
            {config.vibe.layer === "screensaver" && (
              <p className="mt-1 text-[11px]" style={{ color: "var(--accent)" }}>
                Click, press Space/Enter/Backspace/Esc, or Alt+Tab to exit. Shift+Home opens controls.
              </p>
            )}
          </div>

          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Use Desktop Audio
              </div>
              <div className="truncate text-[11px]" style={{ color: "var(--muted)" }}>
                Listen to {audioStatus.active_device_name}.
              </div>
            </div>
            <HardwareSwitch
              checked={config.vibe.use_desktop_audio}
              label="Use Desktop Audio"
              onClick={() =>
                updateVibe({ ...config.vibe, use_desktop_audio: !config.vibe.use_desktop_audio })
              }
            />
          </div>

          <div className="hw-divider" />

          {/* 2. Visuals & Oscilloscope */}
          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="vibe-opacity-slider" style={{ color: "var(--muted)" }}>
                Opacity
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {Math.round(config.vibe.opacity * 100)}%
              </span>
            </div>
            <input
              id="vibe-opacity-slider"
              type="range"
              min={15}
              max={100}
              value={Math.round(config.vibe.opacity * 100)}
              onChange={(e) => updateVibe({ ...config.vibe, opacity: Number(e.target.value) / 100 })}
              className="lofi-slider w-full"
            />
          </div>

          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="vibe-bloom-slider" style={{ color: "var(--muted)" }}>
                Bloom Intensity
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {Math.round(config.vibe.bloom_intensity * 100)}%
              </span>
            </div>
            <input
              id="vibe-bloom-slider"
              type="range"
              min={0}
              max={150}
              step={5}
              value={Math.round(config.vibe.bloom_intensity * 100)}
              onChange={(e) =>
                updateVibe({ ...config.vibe, bloom_intensity: Number(e.target.value) / 100 })
              }
              className="lofi-slider w-full"
            />
          </div>

          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between gap-2">
              <div className="min-w-0">
                <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                  Screen Shake
                </div>
                <div className="truncate text-[11px]" style={{ color: "var(--muted)" }}>
                  {config.vibe.screen_shake && wallpaperStatus?.hooked
                    ? wallpaperStatus.message
                    : "Low-end wallpaper recoil."}
                </div>
              </div>
              <div className="flex shrink-0 items-center gap-1.5">
                <button
                  type="button"
                  title="Scan for Wallpaper Engine"
                  aria-label="Scan for Wallpaper Engine"
                  onClick={onScanWallpaperEngine}
                  className="hw-pad flex h-6 w-6 items-center justify-center"
                  style={{
                    backgroundColor: wallpaperStatus?.wpe_detected ? "var(--raised)" : "var(--lcd)",
                    borderColor: wallpaperStatus?.wpe_detected ? "var(--accent)" : "var(--border)",
                    color: wallpaperStatus?.wpe_detected ? "var(--accent)" : "var(--muted)",
                  }}
                >
                  <WallpaperEngineIcon className="h-3.5 w-3.5" />
                </button>
                <HardwareSwitch
                  checked={config.vibe.screen_shake}
                  label="Screen Shake"
                  onClick={() =>
                    updateVibe({ ...config.vibe, screen_shake: !config.vibe.screen_shake })
                  }
                />
              </div>
            </div>

            {config.vibe.screen_shake && (
              <div>
                <div className="mb-1 flex justify-between text-xs">
                  <label htmlFor="vibe-shake-intensity-slider" style={{ color: "var(--muted)" }}>
                    Shake Intensity
                  </label>
                  <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                    {Math.round(config.vibe.shake_intensity * 100)}%
                  </span>
                </div>
                <input
                  id="vibe-shake-intensity-slider"
                  type="range"
                  min={0}
                  max={300}
                  step={5}
                  value={Math.round(config.vibe.shake_intensity * 100)}
                  onChange={(e) =>
                    updateVibe({ ...config.vibe, shake_intensity: Number(e.target.value) / 100 })
                  }
                  className="lofi-slider w-full"
                />
              </div>
            )}
          </div>

          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between">
              <button
                type="button"
                aria-expanded={showMoreVibe}
                onClick={() => setShowMoreVibe((v) => !v)}
                className="flex items-center gap-1.5 text-xs font-medium"
                style={{ color: "var(--text)" }}
              >
                <span
                  aria-hidden="true"
                  className="inline-block text-[10px] transition-transform"
                  style={{
                    color: "var(--muted)",
                    transform: showMoreVibe ? "rotate(90deg)" : "rotate(0deg)",
                  }}
                >
                  &#9654;
                </span>
                <span>Show More</span>
              </button>
              {showMoreVibe && (
                <button
                  type="button"
                  onClick={() =>
                    updateVibe({
                      ...config.vibe,
                      time_base_ms: 60,
                      scope_boost: 0,
                      scope_punch: 1.0,
                      scope_thickness: 1.0,
                      scope_size: 1.0,
                      scope_crop: 0,
                      scope_x_offset: 0,
                      scope_y_offset: 0,
                      shake_sensitivity: 1.0,
                      shake_decay: 0.7,
                    })
                  }
                  className="text-[11px] font-medium underline-offset-2 hover:underline"
                  style={{ color: "var(--accent)" }}
                >
                  Reset Scope
                </button>
              )}
            </div>

            {showMoreVibe && (
              <div
                className="flex flex-col gap-2 rounded-[4px] border p-2.5"
                style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
              >
                <div className="text-[10px] font-semibold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                  Signal
                </div>

                <div>
                  <div className="mb-1 flex justify-between text-xs">
                    <label htmlFor="vibe-window-slider" style={{ color: "var(--muted)" }}>
                      Window
                    </label>
                    <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                      {Math.round(config.vibe.time_base_ms)} ms
                    </span>
                  </div>
                  <input
                    id="vibe-window-slider"
                    type="range"
                    min={15}
                    max={180}
                    step={5}
                    value={Math.round(config.vibe.time_base_ms)}
                    onChange={(e) =>
                      updateVibe({ ...config.vibe, time_base_ms: Number(e.target.value) })
                    }
                    className="lofi-slider w-full"
                  />
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <div className="mb-1 flex justify-between text-xs">
                      <label htmlFor="vibe-boost-slider" style={{ color: "var(--muted)" }}>
                        Boost
                      </label>
                      <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                        {Math.round(config.vibe.scope_boost * 100)}%
                      </span>
                    </div>
                    <input
                      id="vibe-boost-slider"
                      type="range"
                      min={0}
                      max={200}
                      step={5}
                      value={Math.round(config.vibe.scope_boost * 100)}
                      onChange={(e) =>
                        updateVibe({ ...config.vibe, scope_boost: Number(e.target.value) / 100 })
                      }
                      className="lofi-slider w-full"
                    />
                  </div>

                  <div>
                    <div className="mb-1 flex justify-between text-xs">
                      <label htmlFor="vibe-punch-slider" style={{ color: "var(--muted)" }}>
                        Punch
                      </label>
                      <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                        {Math.round(config.vibe.scope_punch * 100)}%
                      </span>
                    </div>
                    <input
                      id="vibe-punch-slider"
                      type="range"
                      min={50}
                      max={300}
                      step={5}
                      value={Math.round(config.vibe.scope_punch * 100)}
                      onChange={(e) =>
                        updateVibe({ ...config.vibe, scope_punch: Number(e.target.value) / 100 })
                      }
                      className="lofi-slider w-full"
                    />
                  </div>
                </div>

                <div className="hw-divider" />
                <div className="text-[10px] font-semibold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                  Shape
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <div className="mb-1 flex justify-between text-xs">
                      <label htmlFor="vibe-thickness-slider" style={{ color: "var(--muted)" }}>
                        Thickness
                      </label>
                      <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                        {Math.round(config.vibe.scope_thickness * 100)}%
                      </span>
                    </div>
                    <input
                      id="vibe-thickness-slider"
                      type="range"
                      min={40}
                      max={300}
                      step={5}
                      value={Math.round(config.vibe.scope_thickness * 100)}
                      onChange={(e) =>
                        updateVibe({ ...config.vibe, scope_thickness: Number(e.target.value) / 100 })
                      }
                      className="lofi-slider w-full"
                    />
                  </div>

                  <div>
                    <div className="mb-1 flex justify-between text-xs">
                      <label htmlFor="vibe-size-slider" style={{ color: "var(--muted)" }}>
                        Size
                      </label>
                      <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                        {Math.round(config.vibe.scope_size * 100)}%
                      </span>
                    </div>
                    <input
                      id="vibe-size-slider"
                      type="range"
                      min={25}
                      max={175}
                      step={5}
                      value={Math.round(config.vibe.scope_size * 100)}
                      onChange={(e) =>
                        updateVibe({ ...config.vibe, scope_size: Number(e.target.value) / 100 })
                      }
                      className="lofi-slider w-full"
                    />
                  </div>
                </div>

                <div>
                  <div className="mb-1 flex justify-between text-xs">
                    <label htmlFor="vibe-crop-slider" style={{ color: "var(--muted)" }}>
                      Crop
                    </label>
                    <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                      {Math.round(config.vibe.scope_crop * 100)}%
                    </span>
                  </div>
                  <input
                    id="vibe-crop-slider"
                    type="range"
                    min={0}
                    max={80}
                    step={2}
                    value={Math.round(config.vibe.scope_crop * 100)}
                    onChange={(e) =>
                      updateVibe({ ...config.vibe, scope_crop: Number(e.target.value) / 100 })
                    }
                    className="lofi-slider w-full"
                  />
                </div>

                <div className="hw-divider" />
                <div className="text-[10px] font-semibold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                  Position
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <div className="mb-1 flex justify-between text-xs">
                      <label htmlFor="vibe-xoff-slider" style={{ color: "var(--muted)" }}>
                        X Offset
                      </label>
                      <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                        {config.vibe.scope_x_offset > 0 ? "+" : ""}
                        {Math.round(config.vibe.scope_x_offset * 100)}%
                      </span>
                    </div>
                    <input
                      id="vibe-xoff-slider"
                      type="range"
                      min={-50}
                      max={50}
                      step={1}
                      value={Math.round(config.vibe.scope_x_offset * 100)}
                      onChange={(e) =>
                        updateVibe({ ...config.vibe, scope_x_offset: Number(e.target.value) / 100 })
                      }
                      className="lofi-slider w-full"
                    />
                  </div>

                  <div>
                    <div className="mb-1 flex justify-between text-xs">
                      <label htmlFor="vibe-yoff-slider" style={{ color: "var(--muted)" }}>
                        Y Offset
                      </label>
                      <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                        {config.vibe.scope_y_offset > 0 ? "+" : ""}
                        {Math.round(config.vibe.scope_y_offset * 100)}%
                      </span>
                    </div>
                    <input
                      id="vibe-yoff-slider"
                      type="range"
                      min={-50}
                      max={50}
                      step={1}
                      value={Math.round(config.vibe.scope_y_offset * 100)}
                      onChange={(e) =>
                        updateVibe({ ...config.vibe, scope_y_offset: Number(e.target.value) / 100 })
                      }
                      className="lofi-slider w-full"
                    />
                  </div>
                </div>

                <div className="hw-divider" />
                <div className="text-[10px] font-semibold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                  Shake
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <div className="mb-1 flex justify-between text-xs">
                      <label htmlFor="vibe-shake-sens-slider" style={{ color: "var(--muted)" }}>
                        Bass Sens.
                      </label>
                      <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                        {Math.round(config.vibe.shake_sensitivity * 100)}%
                      </span>
                    </div>
                    <input
                      id="vibe-shake-sens-slider"
                      type="range"
                      min={50}
                      max={200}
                      step={5}
                      value={Math.round(config.vibe.shake_sensitivity * 100)}
                      onChange={(e) =>
                        updateVibe({ ...config.vibe, shake_sensitivity: Number(e.target.value) / 100 })
                      }
                      className="lofi-slider w-full"
                    />
                  </div>

                  <div>
                    <div className="mb-1 flex justify-between text-xs">
                      <label htmlFor="vibe-shake-decay-slider" style={{ color: "var(--muted)" }}>
                        Decay
                      </label>
                      <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                        {Math.round(config.vibe.shake_decay * 100)}%
                      </span>
                    </div>
                    <input
                      id="vibe-shake-decay-slider"
                      type="range"
                      min={25}
                      max={300}
                      step={5}
                      value={Math.round(config.vibe.shake_decay * 100)}
                      onChange={(e) =>
                        updateVibe({ ...config.vibe, shake_decay: Number(e.target.value) / 100 })
                      }
                      className="lofi-slider w-full"
                    />
                  </div>
                </div>
              </div>
            )}
          </div>

          <div className="hw-divider" />

          {/* 3. Particles */}
          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="vibe-speed-slider" style={{ color: "var(--muted)" }}>
                Particle Speed
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {config.vibe.particle_speed.toFixed(1)}x
              </span>
            </div>
            <input
              id="vibe-speed-slider"
              type="range"
              min={30}
              max={1000}
              step={10}
              value={Math.round(config.vibe.particle_speed * 100)}
              onChange={(e) =>
                updateVibe({ ...config.vibe, particle_speed: Number(e.target.value) / 100 })
              }
              className="lofi-slider w-full"
            />
          </div>

          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="vibe-direction-slider" style={{ color: "var(--muted)" }}>
                Particle Direction
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {formatParticleDirection(config.vibe.particle_direction)}
              </span>
            </div>
            <input
              id="vibe-direction-slider"
              type="range"
              min={-1}
              max={360}
              step={1}
              value={
                config.vibe.particle_direction === null
                  ? -1
                  : Math.round(config.vibe.particle_direction)
              }
              onChange={(e) => {
                const raw = Number(e.target.value);
                updateVibe({
                  ...config.vibe,
                  particle_direction: raw < 0 ? null : raw,
                });
              }}
              className="lofi-slider w-full"
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Mouse Control
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Cursor pushes particles away.
              </div>
            </div>
            <HardwareSwitch
              checked={config.vibe.mouse_control}
              label="Mouse Control"
              onClick={() => updateVibe({ ...config.vibe, mouse_control: !config.vibe.mouse_control })}
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Reactive
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Particles and bloom react to audio peaks.
              </div>
            </div>
            <HardwareSwitch
              checked={config.vibe.reactive}
              label="Reactive"
              onClick={() => updateVibe({ ...config.vibe, reactive: !config.vibe.reactive })}
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between gap-2">
              <div>
                <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                  Toy SFX
                </div>
                <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                  Sound effects for particle toy keybinds.
                </div>
              </div>
              <HardwareSwitch
                checked={config.vibe.toy_sfx_enabled}
                label="Toy SFX"
                onClick={() =>
                  updateVibe({ ...config.vibe, toy_sfx_enabled: !config.vibe.toy_sfx_enabled })
                }
              />
            </div>

            {config.vibe.toy_sfx_enabled && (
              <div>
                <div className="mb-1 flex justify-between text-xs">
                  <label htmlFor="vibe-toy-sfx-vol-slider" style={{ color: "var(--muted)" }}>
                    Toy SFX Volume
                  </label>
                  <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
                    {Math.round(config.vibe.toy_sfx_volume * 100)}%
                  </span>
                </div>
                <input
                  id="vibe-toy-sfx-vol-slider"
                  type="range"
                  min={0}
                  max={100}
                  step={5}
                  value={Math.round(config.vibe.toy_sfx_volume * 100)}
                  onChange={(e) =>
                    updateVibe({ ...config.vibe, toy_sfx_volume: Number(e.target.value) / 100 })
                  }
                  className="lofi-slider w-full"
                />
              </div>
            )}
          </div>

          <div className="hw-divider" />

          {/* 4. Colors */}
          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Colors
              </span>
              <button
                type="button"
                onClick={() =>
                  updateVibe({
                    ...config.vibe,
                    scope_color: null,
                    scope_color_mode: "solid",
                    scope_gradient: ["#E89D48", "#F2635F"],
                    active_gradient_id: null,
                    scope_rainbow: false,
                    particle_rainbow: false,
                    vibe_shifted_colors: false,
                    particle_color_1: "#FF943E",
                    particle_color_2: "#5B9BFF",
                  })
                }
                className="text-[11px] font-medium underline-offset-2 hover:underline"
                style={{ color: "var(--accent)" }}
              >
                Reset Defaults
              </button>
            </div>

            <div className="grid grid-cols-3 gap-2">
              <div className="flex flex-col gap-1 text-[11px]" style={{ color: "var(--muted)" }}>
                <span>Oscilloscope</span>
                <button
                  type="button"
                  aria-label="Oscilloscope Color"
                  aria-expanded={showScopePicker}
                  onClick={() => setShowScopePicker((v) => !v)}
                  className="relative h-7 w-full overflow-hidden rounded-[4px] border p-0.5"
                  style={{
                    borderColor: showScopePicker ? "var(--accent)" : "var(--border)",
                    opacity: config.vibe.scope_rainbow ? 0.72 : 1,
                  }}
                >
                  <span
                    className="block h-full w-full rounded-[2px]"
                    style={{
                      background: config.vibe.scope_rainbow
                        ? "linear-gradient(to right, #FF5555, #FFB84D, #4BE38D, #5B9BFF, #B482FF)"
                        : config.vibe.scope_color_mode === "gradient" &&
                          config.vibe.scope_gradient.length >= 2
                        ? `linear-gradient(to right, ${config.vibe.scope_gradient.join(", ")})`
                        : config.vibe.scope_color ??
                          VIBE_THEMES.find((t) => t.id === config.theme)?.accent ??
                          "#E89D48",
                    }}
                  />
                  {config.vibe.scope_rainbow && (
                    <span
                      className="absolute inset-0 flex items-center justify-center text-[9px] font-bold uppercase tracking-wider text-black/85"
                      style={{ textShadow: "0 0 4px rgba(255,255,255,0.65)" }}
                    >
                      Rainbow
                    </span>
                  )}
                </button>
              </div>

              <label className="flex flex-col gap-1 text-[11px]" style={{ color: "var(--muted)" }}>
                <span>Particles 1</span>
                <input
                  aria-label="Particle Color 1"
                  type="color"
                  value={config.vibe.particle_color_1}
                  onChange={(e) => updateVibe({ ...config.vibe, particle_color_1: e.target.value })}
                  className="h-7 w-full rounded-[4px] border bg-transparent p-0.5"
                  style={{ borderColor: "var(--border)" }}
                />
              </label>

              <label className="flex flex-col gap-1 text-[11px]" style={{ color: "var(--muted)" }}>
                <span>Particles 2</span>
                <input
                  aria-label="Particle Color 2"
                  type="color"
                  value={config.vibe.particle_color_2}
                  onChange={(e) => updateVibe({ ...config.vibe, particle_color_2: e.target.value })}
                  className="h-7 w-full rounded-[4px] border bg-transparent p-0.5"
                  style={{ borderColor: "var(--border)" }}
                />
              </label>
            </div>

            {showScopePicker && (
              <ScopeColorPicker
                mode={config.vibe.scope_color_mode}
                solidColor={config.vibe.scope_color}
                themeAccent={VIBE_THEMES.find((t) => t.id === config.theme)?.accent ?? "#E89D48"}
                gradientStops={config.vibe.scope_gradient}
                savedGradients={config.vibe.saved_gradients}
                activeGradientId={config.vibe.active_gradient_id}
                rainbowActive={config.vibe.scope_rainbow}
                vibeShiftedActive={config.vibe.vibe_shifted_colors}
                onChangeMode={(mode) => updateVibe({ ...config.vibe, scope_color_mode: mode })}
                onChangeSolid={(hex) => updateVibe({ ...config.vibe, scope_color: hex })}
                onChangeGradient={(stops) => {
                  const aid = config.vibe.active_gradient_id;
                  const nextSaved = aid
                    ? config.vibe.saved_gradients.map((p) =>
                        p.id === aid ? { ...p, stops } : p
                      )
                    : config.vibe.saved_gradients;
                  updateVibe({
                    ...config.vibe,
                    scope_color_mode: "gradient",
                    scope_gradient: stops,
                    saved_gradients: nextSaved,
                  });
                }}
                onSelectBuiltInGradient={(stops) =>
                  updateVibe({
                    ...config.vibe,
                    scope_color_mode: "gradient",
                    scope_gradient: [...stops],
                    active_gradient_id: null,
                  })
                }
                onSelectSavedGradient={(preset) =>
                  updateVibe({
                    ...config.vibe,
                    scope_color_mode: "gradient",
                    scope_gradient: [...preset.stops],
                    active_gradient_id: preset.id,
                  })
                }
                onSaveNewGradient={() => {
                  const existing = config.vibe.saved_gradients;
                  let n = existing.length + 1;
                  while (existing.some((p) => p.name.toLowerCase() === `custom ${n}`)) {
                    n++;
                  }
                  const newId = `grad_${Date.now()}_${n}`;
                  const created = {
                    id: newId,
                    name: `Custom ${n}`,
                    stops: [...config.vibe.scope_gradient],
                  };
                  updateVibe({
                    ...config.vibe,
                    scope_color_mode: "gradient",
                    saved_gradients: [...existing, created],
                    active_gradient_id: newId,
                  });
                }}
                onRenameGradient={(id, name) =>
                  updateVibe({
                    ...config.vibe,
                    saved_gradients: config.vibe.saved_gradients.map((p) =>
                      p.id === id ? { ...p, name } : p
                    ),
                  })
                }
                onDeleteGradient={(id) =>
                  updateVibe({
                    ...config.vibe,
                    saved_gradients: config.vibe.saved_gradients.filter((p) => p.id !== id),
                    active_gradient_id:
                      config.vibe.active_gradient_id === id
                        ? null
                        : config.vibe.active_gradient_id,
                  })
                }
                onClose={() => setShowScopePicker(false)}
              />
            )}

            <div className="flex items-center justify-between gap-2">
              <div>
                <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                  Scope Rainbow
                </div>
                <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                  Shifts oscilloscope color in a rainbow.
                </div>
              </div>
              <HardwareSwitch
                checked={config.vibe.scope_rainbow}
                label="Scope Rainbow"
                onClick={() => updateVibe({ ...config.vibe, scope_rainbow: !config.vibe.scope_rainbow })}
              />
            </div>

            <div className="flex items-center justify-between gap-2">
              <div>
                <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                  Particle Rainbow
                </div>
                <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                  Each particle shifts RGB faster with speed.
                </div>
              </div>
              <HardwareSwitch
                checked={config.vibe.particle_rainbow}
                label="Particle Rainbow"
                onClick={() =>
                  updateVibe({ ...config.vibe, particle_rainbow: !config.vibe.particle_rainbow })
                }
              />
            </div>

            <div className="flex items-center justify-between gap-2">
              <div className="min-w-0">
                <div className="flex items-center gap-1.5 text-xs font-medium" style={{ color: "var(--text)" }}>
                  <span>Vibe-Shifted Colors</span>
                  <span
                    className="rounded-[2px] border px-1 py-0.5 font-mono-readout text-[8px] font-bold leading-none"
                    style={{
                      borderColor: "var(--accent)",
                      color: "var(--accent)",
                      backgroundColor: "var(--lcd)",
                    }}
                  >
                    EXPERIMENTAL
                  </span>
                </div>
                <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                  Shifts scope and particle colors with each track's mood, key, and chords.
                </div>
              </div>
              <HardwareSwitch
                checked={config.vibe.vibe_shifted_colors}
                label="Vibe-Shifted Colors"
                onClick={() =>
                  updateVibe({
                    ...config.vibe,
                    vibe_shifted_colors: !config.vibe.vibe_shifted_colors,
                  })
                }
              />
            </div>
          </div>

          <div className="hw-divider" />

          {/* 5. Performance */}
          <div>
            <label htmlFor="vibe-fps-select" className="mb-1 block text-xs font-medium" style={{ color: "var(--muted)" }}>
              Max Framerate
            </label>
            <select
              id="vibe-fps-select"
              value={config.vibe.max_fps}
              onChange={(e) => updateVibe({ ...config.vibe, max_fps: Number(e.target.value) })}
              className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--lcd)",
                borderColor: "var(--border)",
                color: "var(--text)",
              }}
            >
              <option value={30}>30</option>
              <option value={60}>60</option>
              <option value={90}>90</option>
              <option value={120}>120</option>
              <option value={0}>Unlimited</option>
            </select>
          </div>

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                V-Sync
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Limits framerate to your monitor's refresh rate, use if you notice screen tearing.
              </div>
            </div>
            <HardwareSwitch
              checked={config.vibe.vsync}
              label="V-Sync"
              onClick={() => updateVibe({ ...config.vibe, vsync: !config.vibe.vsync })}
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                GPU Acceleration
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Uses dedicated GPU.
              </div>
            </div>
            <HardwareSwitch
              checked={config.vibe.hw_accel}
              label="GPU Acceleration"
              onClick={() => updateVibe({ ...config.vibe, hw_accel: !config.vibe.hw_accel })}
            />
          </div>
        </section>
      )}

      {/* GLOBAL KEYBINDS */}
      {subTab === "keys" && (() => {
        const comboToRows = new Map<string, { key: keyof KeybindsConfig; label: string }[]>();
        for (const r of ALL_KEYBIND_ROWS) {
          const norm = normalizeCombo(config.keybinds[r.key]);
          if (!norm) continue;
          const list = comboToRows.get(norm) ?? [];
          list.push(r);
          comboToRows.set(norm, list);
        }

        const renderKeybindRow = (row: { key: keyof KeybindsConfig; label: string }) => {
          const currentVal = config.keybinds[row.key];
          const isRecording = capturingKey === row.key;
          const norm = normalizeCombo(currentVal);
          const conflicts = norm
            ? (comboToRows.get(norm) ?? [])
                .filter((other) => other.key !== row.key)
                .map((other) => simplifyBindLabel(other.label))
            : [];
          const hasConflict = !isRecording && conflicts.length > 0;
          const conflictText = hasConflict ? `Also bound to: ${conflicts.join(", ")}` : undefined;

          return (
            <div
              key={row.key}
              className="flex items-center justify-between gap-2 px-2.5 py-1.5"
              style={{ borderColor: "var(--border)" }}
            >
              <span className="text-xs font-medium" style={{ color: "var(--text)" }}>
                {row.label}
              </span>

              <div className="flex items-center gap-1.5">
                <div className="group relative">
                  <button
                    type="button"
                    title={conflictText}
                    onClick={() => {
                      setKeyErr(null);
                      setCapturingKey(row.key);
                      onRecordingKeyChange(true);
                      void api.setRecordingKeybind(true);
                    }}
                    onKeyDown={(e) => {
                      if (!isRecording) return;
                      e.preventDefault();
                      e.stopPropagation();
                      if (e.key === "Escape") {
                        setCapturingKey(null);
                        onRecordingKeyChange(false);
                        void api.setRecordingKeybind(false);
                        return;
                      }
                      const combo = formatKeyCombo(e);
                      if (combo) {
                        void commitKeybind(row.key, combo);
                      }
                    }}
                    className="font-mono-readout min-w-[92px] rounded-[4px] border px-2 py-1 text-center text-[11px]"
                    style={{
                      backgroundColor: isRecording
                        ? "var(--accent)"
                        : hasConflict
                        ? "rgba(229, 72, 77, 0.24)"
                        : "var(--lcd)",
                      borderColor: isRecording
                        ? "var(--accent)"
                        : hasConflict
                        ? "#E5484D"
                        : "var(--border)",
                      color: isRecording
                        ? "var(--on-accent)"
                        : hasConflict
                        ? "#FF8A8A"
                        : currentVal
                        ? "var(--text)"
                        : "var(--muted)",
                    }}
                  >
                    {isRecording ? "Key or click..." : formatBindDisplay(currentVal)}
                  </button>

                  {hasConflict && (
                    <div
                      role="tooltip"
                      className="pointer-events-none invisible absolute bottom-full right-0 z-30 mb-1.5 w-max max-w-[220px] rounded-[4px] border px-2 py-1 text-[10px] font-medium leading-snug opacity-0 shadow-lg transition-opacity group-hover:visible group-hover:opacity-100 group-focus-within:visible group-focus-within:opacity-100"
                      style={{
                        backgroundColor: "#2B1013",
                        borderColor: "#E5484D",
                        color: "#FFD6D6",
                      }}
                    >
                      {conflictText}
                    </div>
                  )}
                </div>

                {currentVal && (
                  <button
                    type="button"
                    data-unbind-btn="true"
                    aria-label={`Clear ${row.label} shortcut`}
                    onClick={() => void commitKeybind(row.key, null)}
                    className="hw-pad px-1.5 py-1 text-[11px]"
                    style={{
                      backgroundColor: "var(--raised)",
                      borderColor: "var(--border)",
                      color: "var(--muted)",
                    }}
                  >
                    Clear
                  </button>
                )}
              </div>
            </div>
          );
        };

        return (
          <section aria-label="Global shortcuts" className="flex flex-col gap-2">
            <p className="text-[11px]" style={{ color: "var(--muted)" }}>
              Click an action, then press a key or Left/Middle/Right Click. Esc cancels.
            </p>

            {keyErr && (
              <div
                className="rounded-[4px] border px-2 py-1 text-[11px]"
                style={{ borderColor: "var(--danger)", color: "var(--danger)", backgroundColor: "var(--lcd)" }}
              >
                {keyErr}
              </div>
            )}

            <div
              className="divide-y rounded-[4px] border"
              style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
            >
              {KEYBIND_ROWS.map(renderKeybindRow)}
            </div>

            <div className="hw-divider mt-1" />

            <div className="flex items-center justify-between px-0.5">
              <span className="text-xs font-semibold" style={{ color: "var(--text)" }}>
                Particle Toys
              </span>
              <span className="text-[11px]" style={{ color: "var(--muted)" }}>
                Active in Vibe Mode
              </span>
            </div>

            <div
              className="divide-y rounded-[4px] border"
              style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
            >
              {PARTICLE_TOY_KEYBIND_ROWS.map(renderKeybindRow)}
            </div>
          </section>
        );
      })()}

      {/* COLOR THEMES & WINDOW PREFERENCES */}
      {subTab === "look" && (
        <section aria-label="Interface theme and overlay preferences" className="flex flex-col gap-3">
          <div>
            <div className="mb-1.5 text-xs font-semibold" style={{ color: "var(--text)" }}>
              Theme
            </div>
            <div className="grid grid-cols-1 gap-1.5">
              {VIBE_THEMES.map((t) => {
                const selected = config.theme === t.id;
                return (
                  <button
                    key={t.id}
                    type="button"
                    aria-pressed={selected}
                    onClick={() =>
                      void api
                        .updateAppearance(
                          t.id,
                          config.pin_window,
                          config.webview_unload_secs,
                          config.glass_window
                        )
                        .then(onConfigChange)
                    }
                    className="hw-pad flex items-center justify-between px-2.5 py-1.5 text-xs font-medium"
                    style={{
                      backgroundColor: selected ? "var(--raised)" : "var(--surface)",
                      borderColor: selected ? t.accent : "var(--border)",
                      color: "var(--text)",
                    }}
                  >
                    <span className="flex items-center gap-2">
                      <span
                        className="inline-block h-3.5 w-3.5 rounded-[2px] border border-black/40"
                        style={{ backgroundColor: t.accent }}
                        aria-hidden="true"
                      />
                      <span>{t.label}</span>
                    </span>
                    {selected && <CheckIcon className="h-3.5 w-3.5" />}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="hw-divider" />

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Glass Window
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Transparent glass pane.
              </div>
            </div>
            <HardwareSwitch
              checked={config.glass_window}
              label="Glass Window"
              onClick={() =>
                void api
                  .updateAppearance(
                    config.theme,
                    config.pin_window,
                    config.webview_unload_secs,
                    !config.glass_window
                  )
                  .then(onConfigChange)
              }
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Pin overlay
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Keep visible when clicking outside.
              </div>
            </div>
            <HardwareSwitch
              checked={config.pin_window}
              label="Pin overlay window"
              onClick={() =>
                void api
                  .updateAppearance(
                    config.theme,
                    !config.pin_window,
                    config.webview_unload_secs,
                    config.glass_window
                  )
                  .then(onConfigChange)
              }
            />
          </div>

          <div>
            <label htmlFor="ram-sleep-select" className="mb-1 block text-xs font-medium" style={{ color: "var(--muted)" }}>
              UI Sleep Timeout
            </label>
            <select
              id="ram-sleep-select"
              value={config.webview_unload_secs}
              onChange={(e) =>
                void api
                  .updateAppearance(
                    config.theme,
                    config.pin_window,
                    Number(e.target.value),
                    config.glass_window
                  )
                  .then(onConfigChange)
              }
              className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--lcd)",
                borderColor: "var(--border)",
                color: "var(--text)",
              }}
            >
              <option value={5}>5s (Lowest RAM)</option>
              <option value={15}>15s (Balanced)</option>
              <option value={60}>60s (Relaxed)</option>
              <option value={0}>Keep UI Warm</option>
            </select>
          </div>
        </section>
      )}

      {/* Persistent Settings Footer (Escape Hatch) */}
      <footer
        className="sticky -bottom-3 z-10 -mx-3 mt-auto flex items-center justify-between border-t px-3 py-2"
        style={{ backgroundColor: "var(--bg)", borderColor: "var(--border)" }}
      >
        <span className="text-[11px]" style={{ color: "var(--muted)" }}>
          X minimizes to tray
        </span>
        <div className="flex items-center gap-2">
          <span className="font-mono-readout text-[11px]" style={{ color: "var(--muted)" }}>
            v{pkg.version}
          </span>
          <button
            type="button"
            onClick={() => void api.quitApp()}
            className="hw-pad px-2.5 py-1 text-xs font-normal"
            style={{
              backgroundColor: "var(--lcd)",
              borderColor: "#E5484D",
              color: "#F2726D",
            }}
          >
            Quit App
          </button>
        </div>
      </footer>
    </div>
  );
};
