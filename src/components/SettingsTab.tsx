import React, { useState } from "react";
import { api } from "../api";
import type {
  AppConfig,
  AudioDeviceList,
  AudioEngineStatus,
  AudioOutputConfig,
  KeybindsConfig,
} from "../types";
import { VIBE_THEMES } from "../types";
import { CheckIcon, RefreshIcon } from "./Icons";

interface SettingsTabProps {
  config: AppConfig;
  devices: AudioDeviceList;
  audioStatus: AudioEngineStatus;
  vibeActive: boolean;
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

export const SettingsTab: React.FC<SettingsTabProps> = ({
  config,
  devices,
  audioStatus,
  vibeActive,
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
  const [capturingKey, setCapturingKey] = useState<keyof KeybindsConfig | null>(null);
  const [keyErr, setKeyErr] = useState<string | null>(null);

  const selectedDeviceMeta = devices.devices.find((d) =>
    config.audio_output.device_name
      ? d.name === config.audio_output.device_name
      : d.name === devices.default_device_name
  );

  const maxCh = selectedDeviceMeta?.max_channels ?? audioStatus.channels;
  const pairCount = Math.max(1, Math.floor(maxCh / 2));

  // Only show busy spinner on actual WASAPI stream changes; DSP toggles/sliders update instantaneously.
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

  const defaultLabel = devices.default_device_name
    ? `System Default - ${devices.default_device_name}`
    : "System Default - No output device";

  return (
    <div className="tab-panel-enter flex flex-col gap-2.5">
      {/* Settings Sub-Navigation */}
      <div
        role="tablist"
        aria-label="Settings sections"
        className="grid grid-cols-5 gap-1 rounded-lg border p-1"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        {(
          [
            ["audio", "Audio"],
            ["sessions", "Sessions"],
            ["vibe", "Vibe"],
            ["keys", "Keys"],
            ["look", "Look"],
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
              className="rounded-md py-1 text-[11px] font-semibold transition-colors"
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
        <section
          aria-label="Audio output settings"
          className="flex flex-col gap-2.5 rounded-lg border p-3"
          style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
        >
          <div>
            <div className="mb-1 flex items-center justify-between">
              <label htmlFor="output-device-select" className="text-xs font-semibold" style={{ color: "var(--text)" }}>
                Audio Output Device
              </label>
              <button
                type="button"
                onClick={() => void handleRefreshDevices()}
                disabled={streamBusy}
                aria-label="Refresh audio output devices"
                className="flex items-center gap-1 rounded border px-1.5 py-0.5 text-[11px]"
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
              className="w-full rounded-md border px-2 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--bg)",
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

            {devices.devices.length === 0 && (
              <p className="mt-1 text-[11px]" style={{ color: "var(--danger)" }}>
                No Windows audio output device detected. Connect speakers or an interface and click Refresh.
              </p>
            )}
          </div>

          {maxCh > 2 && (
            <div>
              <label htmlFor="channel-pair-select" className="mb-1 block text-xs font-medium" style={{ color: "var(--muted)" }}>
                Interface Output Channel Pair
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
                className="w-full rounded-md border px-2 py-1.5 text-xs"
                style={{
                  backgroundColor: "var(--bg)",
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
                className="w-full rounded-md border px-2 py-1.5 text-xs"
                style={{
                  backgroundColor: "var(--bg)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              >
                <option value="auto">Auto (Native)</option>
                {[44100, 48000, 88200, 96000].map((sr) => {
                  const supported = selectedDeviceMeta
                    ? selectedDeviceMeta.supported_sample_rates.includes(sr)
                    : true;
                  return (
                    <option key={sr} value={sr}>
                      {(sr / 1000).toFixed(1).replace(".0", "")} kHz{supported ? "" : " (Fallback)"}
                    </option>
                  );
                })}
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
                className="w-full rounded-md border px-2 py-1.5 text-xs"
                style={{
                  backgroundColor: "var(--bg)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              >
                <option value="auto">Auto (Default)</option>
                <option value={256}>256 smp (Low)</option>
                <option value={512}>512 smp (Balanced)</option>
                <option value={1024}>1024 smp (Safe)</option>
                <option value={2048}>2048 smp (Extra Safe)</option>
              </select>
            </div>
          </div>

          {/* Mono Audio Toggle */}
          <div
            className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-2"
            style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)" }}
          >
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Mono audio
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Off by default. Use only for mono playback devices.
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={config.audio_output.mono_audio}
              aria-label="Mono audio"
              onClick={() =>
                void pushAudioOutput(
                  {
                    ...config.audio_output,
                    mono_audio: !config.audio_output.mono_audio,
                  },
                  false
                )
              }
              className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors"
              style={{
                backgroundColor: config.audio_output.mono_audio ? "var(--accent)" : "var(--bg)",
                borderColor: config.audio_output.mono_audio ? "var(--accent)" : "var(--border)",
              }}
            >
              <span
                className="inline-block h-3.5 w-3.5 rounded-full transition-transform"
                style={{
                  backgroundColor: config.audio_output.mono_audio ? "var(--on-accent)" : "var(--muted)",
                  transform: config.audio_output.mono_audio ? "translateX(17px)" : "translateX(2px)",
                }}
              />
            </button>
          </div>

          {/* Basic Limiter Toggle */}
          <div
            className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-2"
            style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)" }}
          >
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Basic limiter
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Prevents clipping at -0.5 dBFS. Turn off for extra loudness.
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={config.audio_output.basic_limiter}
              aria-label="Basic limiter"
              onClick={() =>
                void pushAudioOutput(
                  {
                    ...config.audio_output,
                    basic_limiter: !config.audio_output.basic_limiter,
                  },
                  false
                )
              }
              className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors"
              style={{
                backgroundColor: config.audio_output.basic_limiter ? "var(--accent)" : "var(--bg)",
                borderColor: config.audio_output.basic_limiter ? "var(--accent)" : "var(--border)",
              }}
            >
              <span
                className="inline-block h-3.5 w-3.5 rounded-full transition-transform"
                style={{
                  backgroundColor: config.audio_output.basic_limiter ? "var(--on-accent)" : "var(--muted)",
                  transform: config.audio_output.basic_limiter ? "translateX(17px)" : "translateX(2px)",
                }}
              />
            </button>
          </div>

          {/* Stereo Width & Output Trim */}
          <div className="grid grid-cols-2 gap-3 pt-0.5">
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

          {/* Live Engine Telemetry */}
          <div
            className="rounded border px-2 py-1.5 font-mono-readout text-[11px]"
            style={{ backgroundColor: "var(--bg)", borderColor: "var(--border)", color: "var(--muted)" }}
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

      {/* SESSION RECORDING & EXPORT PREFERENCES */}
      {subTab === "sessions" && (
        <section
          aria-label="Session export settings"
          className="flex flex-col gap-3 rounded-lg border p-3"
          style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
        >
          <div>
            <div className="mb-1 flex items-center justify-between">
              <label htmlFor="sessions-dir-input" className="text-xs font-semibold" style={{ color: "var(--text)" }}>
                Default Export Folder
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
                className="font-mono-readout min-w-0 flex-1 rounded-md border px-2 py-1.5 text-[11px]"
                style={{
                  backgroundColor: "var(--bg)",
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
                className="rounded-md border px-2.5 py-1.5 text-xs font-medium"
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
              Default Export Format
            </label>
            <select
              id="session-format-select"
              value={config.sessions.default_format}
              onChange={(e) => {
                const next = { ...config.sessions, default_format: e.target.value };
                onConfigChange({ ...config, sessions: next });
                void api.updateSessionsConfig(next).then(onConfigChange);
              }}
              className="w-full rounded-md border px-2 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--bg)",
                borderColor: "var(--border)",
                color: "var(--text)",
              }}
            >
              <option value="flac">FLAC (Lossless, Recommended)</option>
              <option value="mp3">MP3 (320 kbps Stereo)</option>
              <option value="ogg">OGG (Vorbis Stereo)</option>
              <option value="m4a">M4A (AAC Stereo)</option>
            </select>
          </div>

          <div
            className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-2"
            style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)" }}
          >
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Ask me where to export each time
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Opens Windows Save dialog when stopping a recording.
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={config.sessions.ask_where_to_save}
              aria-label="Ask me where to export each time"
              onClick={() => {
                const next = {
                  ...config.sessions,
                  ask_where_to_save: !config.sessions.ask_where_to_save,
                };
                onConfigChange({ ...config, sessions: next });
                void api.updateSessionsConfig(next).then(onConfigChange);
              }}
              className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors"
              style={{
                backgroundColor: config.sessions.ask_where_to_save ? "var(--accent)" : "var(--bg)",
                borderColor: config.sessions.ask_where_to_save ? "var(--accent)" : "var(--border)",
              }}
            >
              <span
                className="inline-block h-3.5 w-3.5 rounded-full transition-transform"
                style={{
                  backgroundColor: config.sessions.ask_where_to_save ? "var(--on-accent)" : "var(--muted)",
                  transform: config.sessions.ask_where_to_save ? "translateX(17px)" : "translateX(2px)",
                }}
              />
            </button>
          </div>

          <p className="text-[11px]" style={{ color: "var(--muted)" }}>
            Files are named Untitled Session YYYY-MM-DD HH-MM-SS using the session recording date and export time.
          </p>
        </section>
      )}

      {/* VIBE MODE VISUALS & GPU ACCELERATION */}
      {subTab === "vibe" && (
        <section
          aria-label="Vibe Mode visual settings"
          className="flex flex-col gap-3 rounded-lg border p-3"
          style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
        >
          <div
            className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-2"
            style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)" }}
          >
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Vibe Mode Overlay
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Click-through center oscilloscope, fireflies, and warm embers.
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={vibeActive}
              aria-label="Toggle Vibe Mode"
              onClick={() => void api.toggleVibe(!vibeActive).then(onVibeChange)}
              className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors"
              style={{
                backgroundColor: vibeActive ? "var(--accent)" : "var(--bg)",
                borderColor: vibeActive ? "var(--accent)" : "var(--border)",
              }}
            >
              <span
                className="inline-block h-3.5 w-3.5 rounded-full transition-transform"
                style={{
                  backgroundColor: vibeActive ? "var(--on-accent)" : "var(--muted)",
                  transform: vibeActive ? "translateX(17px)" : "translateX(2px)",
                }}
              />
            </button>
          </div>

          <div
            className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-2"
            style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)" }}
          >
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Graphics Acceleration (Dedicated GPU)
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Uses your dedicated GPU for smooth WebGL2 glow. Disable during heavy games.
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={config.vibe.hw_accel}
              aria-label="Graphics Acceleration"
              onClick={() => {
                const next = { ...config.vibe, hw_accel: !config.vibe.hw_accel };
                onConfigChange({ ...config, vibe: next });
                void api.updateVibeSettings(next).then(onConfigChange);
              }}
              className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors"
              style={{
                backgroundColor: config.vibe.hw_accel ? "var(--accent)" : "var(--bg)",
                borderColor: config.vibe.hw_accel ? "var(--accent)" : "var(--border)",
              }}
            >
              <span
                className="inline-block h-3.5 w-3.5 rounded-full transition-transform"
                style={{
                  backgroundColor: config.vibe.hw_accel ? "var(--on-accent)" : "var(--muted)",
                  transform: config.vibe.hw_accel ? "translateX(17px)" : "translateX(2px)",
                }}
              />
            </button>
          </div>

          <div>
            <label htmlFor="vibe-layer-select" className="mb-1 block text-xs font-medium" style={{ color: "var(--muted)" }}>
              Vibe Layer Placement
            </label>
            <select
              id="vibe-layer-select"
              value={config.vibe.layer}
              onChange={(e) => {
                const next = { ...config.vibe, layer: e.target.value };
                onConfigChange({ ...config, vibe: next });
                void api.updateVibeSettings(next).then(onConfigChange);
              }}
              className="w-full rounded-md border px-2 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--bg)",
                borderColor: "var(--border)",
                color: "var(--text)",
              }}
            >
              <option value="top">Always on Top (Desktop + Games)</option>
              <option value="desktop">Behind Windows (Desktop Wallpaper)</option>
            </select>
          </div>

          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="vibe-opacity-slider" style={{ color: "var(--muted)" }}>
                Visual Subtlety / Opacity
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
              onChange={(e) => {
                const next = { ...config.vibe, opacity: Number(e.target.value) / 100 };
                onConfigChange({ ...config, vibe: next });
                void api.updateVibeSettings(next).then(onConfigChange);
              }}
              className="lofi-slider w-full"
            />
          </div>
        </section>
      )}

      {/* GLOBAL KEYBINDS */}
      {subTab === "keys" && (
        <section
          aria-label="Global shortcuts"
          className="flex flex-col gap-2 rounded-lg border p-3"
          style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
        >
          <p className="text-[11px]" style={{ color: "var(--muted)" }}>
            Only the overlay toggle is bound by default. Click any action to bind a global shortcut, or Clear to unbind.
          </p>

          {keyErr && (
            <div
              className="rounded border px-2 py-1 text-[11px]"
              style={{ borderColor: "var(--danger)", color: "var(--danger)", backgroundColor: "var(--bg)" }}
            >
              {keyErr}
            </div>
          )}

          <div className="flex flex-col gap-1.5">
            {KEYBIND_ROWS.map((row) => {
              const currentVal = config.keybinds[row.key];
              const isRecording = capturingKey === row.key;
              return (
                <div
                  key={row.key}
                  className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-1.5"
                  style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)" }}
                >
                  <span className="text-xs font-medium" style={{ color: "var(--text)" }}>
                    {row.label}
                  </span>

                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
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
                      className="font-mono-readout min-w-[96px] rounded border px-2 py-1 text-center text-[11px]"
                      style={{
                        backgroundColor: isRecording ? "var(--accent)" : "var(--bg)",
                        borderColor: isRecording ? "var(--accent)" : "var(--border)",
                        color: isRecording ? "var(--on-accent)" : currentVal ? "var(--text)" : "var(--muted)",
                      }}
                    >
                      {isRecording ? "Press keys..." : currentVal ?? "Unbound"}
                    </button>

                    {currentVal && (
                      <button
                        type="button"
                        aria-label={`Clear ${row.label} shortcut`}
                        onClick={() => void commitKeybind(row.key, null)}
                        className="rounded border px-1.5 py-1 text-[11px]"
                        style={{
                          backgroundColor: "var(--bg)",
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
            })}
          </div>
        </section>
      )}

      {/* VIBE COLOR THEMES & OVERLAY PREFERENCES */}
      {subTab === "look" && (
        <section
          aria-label="Interface theme and overlay preferences"
          className="flex flex-col gap-3 rounded-lg border p-3"
          style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
        >
          <div>
            <div className="mb-1.5 text-xs font-semibold" style={{ color: "var(--text)" }}>
              Vibe Color Theme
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
                        .updateAppearance(t.id, config.pin_window, config.webview_unload_secs)
                        .then(onConfigChange)
                    }
                    className="flex items-center justify-between rounded-md border px-2.5 py-1.5 text-xs font-medium transition-colors"
                    style={{
                      backgroundColor: selected ? "var(--raised)" : "var(--bg)",
                      borderColor: selected ? t.accent : "var(--border)",
                      color: "var(--text)",
                    }}
                  >
                    <span className="flex items-center gap-2">
                      <span
                        className="inline-block h-3.5 w-3.5 rounded-sm border border-black/40"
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

          <div
            className="flex items-center justify-between gap-2 rounded-md border px-2.5 py-2"
            style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)" }}
          >
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Pin overlay window
              </div>
              <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                Stay open when clicking back into your game.
              </div>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={config.pin_window}
              aria-label="Pin overlay window"
              onClick={() =>
                void api
                  .updateAppearance(config.theme, !config.pin_window, config.webview_unload_secs)
                  .then(onConfigChange)
              }
              className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors"
              style={{
                backgroundColor: config.pin_window ? "var(--accent)" : "var(--bg)",
                borderColor: config.pin_window ? "var(--accent)" : "var(--border)",
              }}
            >
              <span
                className="inline-block h-3.5 w-3.5 rounded-full transition-transform"
                style={{
                  backgroundColor: config.pin_window ? "var(--on-accent)" : "var(--muted)",
                  transform: config.pin_window ? "translateX(17px)" : "translateX(2px)",
                }}
              />
            </button>
          </div>

          <div>
            <label htmlFor="ram-sleep-select" className="mb-1 block text-xs font-medium" style={{ color: "var(--muted)" }}>
              Low-RAM UI Sleep
            </label>
            <select
              id="ram-sleep-select"
              value={config.webview_unload_secs}
              onChange={(e) =>
                void api
                  .updateAppearance(config.theme, config.pin_window, Number(e.target.value))
                  .then(onConfigChange)
              }
              className="w-full rounded-md border px-2 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--bg)",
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
    </div>
  );
};
