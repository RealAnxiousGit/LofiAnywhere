import React, { useState } from "react";
import { api } from "../api";
import type {
  KeystrokeBridgeState,
  KeystrokeConfig,
  KeystrokeHotkeyChord,
} from "../types";
import { KEYSTROKE_BUILTIN_PRESETS } from "../types";
import { HardwareSwitch } from "./HardwareControls";
import { KeystrokeEditor } from "./KeystrokeEditor";

interface KeystrokeTabProps {
  ksState: KeystrokeBridgeState | null;
  error: string | null;
  onStateChange: (next: KeystrokeBridgeState) => void;
  onConfigUpdate: (next: KeystrokeConfig) => void;
  onRecordingKeyChange: (recording: boolean) => void;
  onRefresh: () => void;
}

type KeystrokeSubTab = "controls" | "settings" | "editor";
type HotkeyField = "toggle_animations" | "toggle_sounds" | "toggle_popover";

function vkLabel(vk: number): string {
  if ((vk >= 0x41 && vk <= 0x5a) || (vk >= 0x30 && vk <= 0x39)) {
    return String.fromCharCode(vk);
  }
  if (vk >= 0x70 && vk <= 0x7b) return `F${vk - 0x6f}`;
  const map: Record<number, string> = {
    0x20: "Space",
    0x0d: "Enter",
    0x08: "Backspace",
    0x09: "Tab",
    0x24: "Home",
    0x23: "End",
    0x2d: "Insert",
    0x2e: "Delete",
  };
  return map[vk] ?? `VK_${vk.toString(16).toUpperCase().padStart(2, "0")}`;
}

function formatChord(chord: KeystrokeHotkeyChord): string {
  const parts: string[] = [];
  if (chord.ctrl) parts.push("Ctrl");
  if (chord.alt) parts.push("Alt");
  if (chord.shift) parts.push("Shift");
  parts.push(vkLabel(chord.vk));
  return parts.join("+");
}

function rgbToHex(rgb: [number, number, number]): string {
  return (
    "#" +
    rgb
      .map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0"))
      .join("")
  );
}

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return [242, 239, 233];
  const n = parseInt(clean, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function fontStemFromPath(fontPath: string): string {
  const parts = fontPath.split(/[\\/]/);
  const file = parts[parts.length - 1] ?? fontPath;
  return file.replace(/\.(ttf|otf)$/i, "") || fontPath;
}

function keyEventToChord(e: React.KeyboardEvent): KeystrokeHotkeyChord | null {
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return null;
  const code = e.code || "";
  let vk = 0;
  if (/^Key[A-Z]$/.test(code)) {
    vk = code.charCodeAt(3);
  } else if (/^Digit[0-9]$/.test(code)) {
    vk = code.charCodeAt(5);
  } else if (/^F([1-9]|1[0-2])$/.test(code)) {
    vk = 0x6f + parseInt(code.slice(1), 10);
  } else {
    const codeMap: Record<string, number> = {
      Space: 0x20,
      Enter: 0x0d,
      NumpadEnter: 0x0d,
      Backspace: 0x08,
      Tab: 0x09,
      Home: 0x24,
      End: 0x23,
      Insert: 0x2d,
      Delete: 0x2e,
    };
    vk = codeMap[code] ?? (e.keyCode || 0);
  }
  if (vk === 0) return null;
  return {
    ctrl: e.ctrlKey,
    alt: e.altKey,
    shift: e.shiftKey,
    vk,
  };
}

export const KeystrokeTab: React.FC<KeystrokeTabProps> = ({
  ksState,
  error,
  onStateChange,
  onConfigUpdate,
  onRecordingKeyChange,
  onRefresh,
}) => {
  const isBrowserPreview = typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window);
  const initialSubTab = isBrowserPreview
    ? ((new URLSearchParams(window.location.search).get("previewKsSubTab") as KeystrokeSubTab | null) ?? "controls")
    : "controls";
  const [subTab, setSubTab] = useState<KeystrokeSubTab>(initialSubTab);
  const [recordingHotkey, setRecordingHotkey] = useState<HotkeyField | null>(null);
  const [newExe, setNewExe] = useState("");
  const [banner, setBanner] = useState<{ text: string; err: boolean } | null>(null);

  if (!ksState) {
    return (
      <div
        className="tab-panel-enter flex flex-col gap-2 rounded-[4px] border p-3 text-xs"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)", color: "var(--muted)" }}
      >
        <div>{error ?? "Connecting to Keystroke..."}</div>
        <button
          type="button"
          onClick={onRefresh}
          className="hw-pad self-start px-2.5 py-1 text-[11px]"
          style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
        >
          Retry
        </button>
      </div>
    );
  }

  const { config: cfg, sound_presets: soundPresets, custom_presets: customPresets, user_fonts: userFonts, status } = ksState;

  const liveLabel = status.auto_paused
    ? "Paused"
    : cfg.animations_enabled && cfg.sounds_enabled
    ? "On"
    : cfg.animations_enabled
    ? "Visuals"
    : cfg.sounds_enabled
    ? "Audio"
    : "Off";
  const dotColor = status.auto_paused
    ? "var(--danger)"
    : cfg.animations_enabled || cfg.sounds_enabled
    ? "var(--accent)"
    : "var(--muted)";

  const detectionLabel =
    status.last_caret_source === "text_box"
      ? "Text box"
      : status.last_caret_source === "cursor"
      ? "Cursor"
      : status.last_caret_source === "anchor"
      ? "Anchor"
      : "Off";

  const animValue =
    cfg.animation.kind === "built_in"
      ? `b:${cfg.animation.id}`
      : `c:${cfg.animation.id}`;
  const customAnimMissing =
    cfg.animation.kind === "custom" &&
    !customPresets.some((p) => p.id === cfg.animation.id);
  const activeSoundPreset = soundPresets.find((sp) => sp.id === cfg.sound_preset_id);
  const browsedFontMissing =
    cfg.overlay_font_path !== null &&
    !userFonts.some((f) => f.path === cfg.overlay_font_path);

  const errMsg = status.overlay_error || status.audio_error || status.magnify_error || error;

  const patchCfg = (patch: Partial<KeystrokeConfig>) => {
    onConfigUpdate({ ...cfg, ...patch });
  };

  const addExcludedProcess = () => {
    const entry = newExe.trim();
    if (!entry) return;
    if (!cfg.excluded_processes.some((x) => x.toLowerCase() === entry.toLowerCase())) {
      patchCfg({ excluded_processes: [...cfg.excluded_processes, entry] });
    }
    setNewExe("");
  };

  return (
    <div className="tab-panel-enter flex min-h-full flex-col gap-2.5">
      {/* Status Header + Sub-tabs */}
      <div className="flex items-center justify-between gap-2 px-0.5 text-[11px]">
        <div className="flex min-w-0 items-center gap-1.5">
          <span
            className="inline-block h-2 w-2 shrink-0 rounded-full"
            style={{ backgroundColor: dotColor }}
            aria-hidden="true"
          />
          <span className="font-semibold" style={{ color: "var(--text)" }}>
            Keystroke
          </span>
          <span className="font-mono-readout text-[10px]" style={{ color: "var(--muted)" }}>
            {liveLabel}
          </span>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            title="Switch Keystroke theme"
            onClick={() =>
              patchCfg({ ui_theme: cfg.ui_theme === "light_paper" ? "dark_ink" : "light_paper" })
            }
            className="hw-pad px-1.5 py-0.5 text-[10px]"
            style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--muted)" }}
          >
            {cfg.ui_theme === "light_paper" ? "Dark" : "Light"}
          </button>
          <button
            type="button"
            title="Pin Keystroke window"
            aria-pressed={cfg.pin_popover}
            onClick={() => patchCfg({ pin_popover: !cfg.pin_popover })}
            className="hw-pad px-1.5 py-0.5 text-[10px]"
            style={{
              backgroundColor: cfg.pin_popover ? "var(--accent)" : "var(--raised)",
              borderColor: cfg.pin_popover ? "var(--accent)" : "var(--border)",
              color: cfg.pin_popover ? "var(--on-accent)" : "var(--muted)",
            }}
          >
            Pin
          </button>
          <button
            type="button"
            onClick={() => void api.keystrokeAction("open_editor")}
            className="ml-0.5 text-[10px] font-medium underline-offset-2 hover:underline"
            style={{ color: "var(--accent)" }}
          >
            GPU Editor
          </button>
        </div>
      </div>

      <div
        role="tablist"
        aria-label="Keystroke sections"
        className="flex gap-1 rounded-[4px] border p-1"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        {(
          [
            ["controls", "Controls"],
            ["settings", "Settings"],
            ["editor", "Editor"],
          ] as [KeystrokeSubTab, string][]
        ).map(([id, label]) => {
          const active = subTab === id;
          return (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setSubTab(id)}
              className="flex-1 rounded-[3px] px-2 py-1 text-[11px] font-semibold transition-colors"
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

      {errMsg && (
        <div
          className="rounded-[4px] border px-2 py-1 text-[10px]"
          style={{ backgroundColor: "var(--lcd)", borderColor: "var(--danger)", color: "var(--danger)" }}
        >
          {errMsg}
        </div>
      )}
      {!errMsg && status.auto_paused && status.auto_pause_reason && (
        <div
          className="rounded-[4px] border px-2 py-1 text-[10px]"
          style={{ backgroundColor: "var(--lcd)", borderColor: "var(--accent)", color: "var(--accent)" }}
        >
          {status.auto_pause_reason}
        </div>
      )}
      {banner && (
        <div
          className="text-[10px]"
          style={{ color: banner.err ? "var(--danger)" : "var(--accent)" }}
        >
          {banner.text}
        </div>
      )}

      {/* CONTROLS SUB-TAB */}
      {subTab === "controls" && (
        <section aria-label="Keystroke controls" className="flex flex-1 flex-col gap-2.5">
          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="flex items-center gap-1.5 text-xs font-medium" style={{ color: "var(--text)" }}>
                <span>Animations</span>
                <span className="font-mono-readout text-[10px]" style={{ color: "var(--muted)" }}>
                  {formatChord(cfg.hotkeys.toggle_animations)}
                </span>
              </div>
            </div>
            <HardwareSwitch
              checked={cfg.animations_enabled}
              label="Keystroke Animations"
              onClick={() => patchCfg({ animations_enabled: !cfg.animations_enabled })}
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-1.5 text-xs font-medium" style={{ color: "var(--text)" }}>
              <span>Key Sounds</span>
              <span className="font-mono-readout text-[10px]" style={{ color: "var(--muted)" }}>
                {formatChord(cfg.hotkeys.toggle_sounds)}
              </span>
            </div>
            <HardwareSwitch
              checked={cfg.sounds_enabled}
              label="Keystroke Sounds"
              onClick={() => patchCfg({ sounds_enabled: !cfg.sounds_enabled })}
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                Key Combo
              </div>
              <div className="text-[10px]" style={{ color: "var(--muted)" }}>
                5x, 10x, 20x, 50x, 100x+
              </div>
            </div>
            <HardwareSwitch
              checked={cfg.combo_enabled}
              label="Key Combo"
              onClick={() => patchCfg({ combo_enabled: !cfg.combo_enabled })}
            />
          </div>

          <div className="hw-divider" />

          <div>
            <div className="mb-1 flex items-center justify-between">
              <label htmlFor="ks-anim-select" className="text-xs font-semibold" style={{ color: "var(--text)" }}>
                Animation
              </label>
              <button
                type="button"
                onClick={() => setSubTab("editor")}
                className="hw-pad px-2 py-0.5 text-[10px]"
                style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
              >
                Edit
              </button>
            </div>
            <select
              id="ks-anim-select"
              value={animValue}
              onChange={(e) => {
                const v = e.target.value;
                if (v.startsWith("b:")) {
                  patchCfg({ animation: { kind: "built_in", id: v.slice(2) as any } });
                } else {
                  patchCfg({ animation: { kind: "custom", id: v.slice(2) } });
                }
              }}
              className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
              style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
            >
              <optgroup label="Built-in">
                {KEYSTROKE_BUILTIN_PRESETS.map((p) => (
                  <option key={p.id} value={`b:${p.id}`}>
                    {p.label}
                  </option>
                ))}
              </optgroup>
              {(customPresets.length > 0 || customAnimMissing) && (
                <optgroup label="Custom Keyframes">
                  {customAnimMissing && cfg.animation.kind === "custom" && (
                    <option value={`c:${cfg.animation.id}`}>
                      {cfg.animation.id} (Missing)
                    </option>
                  )}
                  {customPresets.map((p) => (
                    <option key={p.id} value={`c:${p.id}`}>
                      {p.name}
                    </option>
                  ))}
                </optgroup>
              )}
            </select>

            {cfg.animation.kind === "built_in" && cfg.animation.id === "flip" && (
              <div className="mt-1.5 flex items-center gap-2 text-[11px]">
                <span style={{ color: "var(--muted)" }}>Axis</span>
                {(["horizontal", "vertical"] as const).map((axis) => (
                  <button
                    key={axis}
                    type="button"
                    onClick={() => patchCfg({ flip_axis: axis })}
                    className="hw-pad px-2 py-0.5 text-[10px] capitalize"
                    style={{
                      backgroundColor: cfg.flip_axis === axis ? "var(--accent)" : "var(--raised)",
                      borderColor: cfg.flip_axis === axis ? "var(--accent)" : "var(--border)",
                      color: cfg.flip_axis === axis ? "var(--on-accent)" : "var(--text)",
                    }}
                  >
                    {axis}
                  </button>
                ))}
              </div>
            )}
          </div>

          <KsSlider label="Scale" value={cfg.animation_scale} min={0.5} max={2.2} step={0.05} fmt={(v) => `${v.toFixed(2)}x`} onChange={(v) => patchCfg({ animation_scale: v })} />
          <KsSlider label="Opacity" value={cfg.animation_opacity} min={0.2} max={1.0} step={0.02} fmt={(v) => `${Math.round(v * 100)}%`} onChange={(v) => patchCfg({ animation_opacity: v })} />
          <KsSlider label="Speed" value={cfg.animation_speed} min={0.35} max={2.5} step={0.05} fmt={(v) => `${v.toFixed(2)}x`} onChange={(v) => patchCfg({ animation_speed: v })} />

          <div className="hw-divider" />

          <div>
            <div className="mb-1 flex items-center justify-between">
              <label htmlFor="ks-sound-select" className="text-xs font-semibold" style={{ color: "var(--text)" }}>
                Sound
              </label>
              <button
                type="button"
                onClick={() => void api.keystrokeAction("test_sound")}
                className="hw-pad px-2 py-0.5 text-[10px]"
                style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
              >
                Test
              </button>
            </div>
            {soundPresets.length === 0 ? (
              <div className="text-[11px]" style={{ color: "var(--danger)" }}>
                No sound packs found
              </div>
            ) : (
              <>
                <select
                  id="ks-sound-select"
                  value={cfg.sound_preset_id}
                  onChange={(e) => patchCfg({ sound_preset_id: e.target.value })}
                  className="w-full rounded-[4px] border px-2 py-1.5 text-xs"
                  style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
                >
                  {soundPresets.map((sp) => (
                    <option key={sp.id} value={sp.id}>
                      {sp.name}
                    </option>
                  ))}
                </select>
                {activeSoundPreset?.description && (
                  <div className="mt-1 text-[10px]" style={{ color: "var(--muted)" }}>
                    {activeSoundPreset.description}
                  </div>
                )}
              </>
            )}
          </div>

          <KsSlider label="Volume" value={cfg.master_volume} min={0} max={1.25} step={0.02} fmt={(v) => `${Math.round(v * 100)}%`} onChange={(v) => patchCfg({ master_volume: v })} />

          <footer
            className="mt-auto flex items-center justify-between border-t pt-2"
            style={{ borderColor: "var(--border)" }}
          >
            <span className="font-mono-readout text-[10px]" style={{ color: "var(--muted)" }}>
              Panel: {formatChord(cfg.hotkeys.toggle_popover)}
            </span>
            <button
              type="button"
              onClick={() => void api.keystrokeAction("quit")}
              className="hw-pad px-2 py-0.5 text-[10px]"
              style={{ backgroundColor: "var(--lcd)", borderColor: "#E5484D", color: "#F2726D" }}
            >
              Quit Keystroke
            </button>
          </footer>
        </section>
      )}

      {/* SETTINGS SUB-TAB */}
      {subTab === "settings" && (
        <section aria-label="Keystroke settings" className="flex flex-col gap-2.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="font-semibold" style={{ color: "var(--text)" }}>
              Text-Box Matching
            </span>
            <span className="font-mono-readout text-[10px]" style={{ color: "var(--muted)" }}>
              {detectionLabel}
            </span>
          </div>

          <ToggleRow label="Auto-match app font & size" checked={cfg.auto_match_font} onClick={() => patchCfg({ auto_match_font: !cfg.auto_match_font })} />
          <ToggleRow label="Mask static letter during anim" checked={cfg.in_box_masking} onClick={() => patchCfg({ in_box_masking: !cfg.in_box_masking })} />
          <ToggleRow label="Paste wave (Ctrl+V)" checked={cfg.paste_wave_enabled} onClick={() => patchCfg({ paste_wave_enabled: !cfg.paste_wave_enabled })} />
          <ToggleRow
            label="Screen-recorder mode"
            title="Show overlay in OBS and Snipping Tool (uses vector text)"
            checked={cfg.screen_recorder_mode}
            onClick={() => patchCfg({ screen_recorder_mode: !cfg.screen_recorder_mode })}
          />
          <ToggleRow
            label="Hide typing caret while typing"
            title="Covers the blinking text cursor while typing and restores it on pause"
            checked={cfg.hide_caret_while_typing}
            onClick={() => patchCfg({ hide_caret_while_typing: !cfg.hide_caret_while_typing })}
          />

          <KsSlider
            label="Hold-back delay"
            value={cfg.keystroke_delay_ms}
            min={0}
            max={120}
            step={5}
            fmt={(v) => (v < 1 ? "Off" : `${Math.round(v)} ms`)}
            onChange={(v) => patchCfg({ keystroke_delay_ms: Math.round(v) })}
          />

          <div className="flex items-center gap-1.5">
            <select
              aria-label="Default font"
              value={cfg.overlay_font_path ?? "__DEFAULT__"}
              onChange={(e) =>
                patchCfg({ overlay_font_path: e.target.value === "__DEFAULT__" ? null : e.target.value })
              }
              className="min-w-0 flex-1 rounded-[4px] border px-2 py-1 text-[11px]"
              style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
            >
              <option value="__DEFAULT__">Arial (Default)</option>
              {browsedFontMissing && cfg.overlay_font_path && (
                <option value={cfg.overlay_font_path}>
                  {fontStemFromPath(cfg.overlay_font_path)}
                </option>
              )}
              {userFonts.map((f) => (
                <option key={f.path} value={f.path}>
                  {f.name}
                </option>
              ))}
            </select>
            <button
              type="button"
              onClick={() =>
                void api.pickKeystrokeFont().then((p) => {
                  if (p) patchCfg({ overlay_font_path: p });
                })
              }
              className="hw-pad shrink-0 px-2 py-1 text-[10px]"
              style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
            >
              Browse
            </button>
          </div>

          <div className="grid grid-cols-2 gap-2">
            <label className="flex flex-col gap-1 text-[10px]" style={{ color: "var(--muted)" }}>
              <span>No-caret fallback</span>
              <select
                value={cfg.fallback_mode}
                onChange={(e) => patchCfg({ fallback_mode: e.target.value as KeystrokeConfig["fallback_mode"] })}
                className="rounded-[4px] border px-1.5 py-1 text-[11px]"
                style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
              >
                <option value="mouse_cursor">Mouse cursor</option>
                <option value="bottom_center_anchor">Bottom-center</option>
                <option value="suppress">Suppress visuals</option>
              </select>
            </label>

            <label className="flex flex-col gap-1 text-[10px]" style={{ color: "var(--muted)" }}>
              <span>Password fields</span>
              <select
                value={cfg.password_mode}
                onChange={(e) => patchCfg({ password_mode: e.target.value as KeystrokeConfig["password_mode"] })}
                className="rounded-[4px] border px-1.5 py-1 text-[11px]"
                style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
              >
                <option value="neutral_dot">Neutral dot</option>
                <option value="pause">Pause</option>
              </select>
            </label>
          </div>

          <div className="flex items-center justify-between gap-2 text-xs">
            <span style={{ color: "var(--muted)" }}>Override color</span>
            <input
              type="color"
              aria-label="Override color"
              value={rgbToHex(cfg.overlay_color_rgb)}
              onChange={(e) => patchCfg({ overlay_color_rgb: hexToRgb(e.target.value) })}
              className="h-6 w-12 rounded-[3px] border bg-transparent p-0.5"
              style={{ borderColor: "var(--border)" }}
            />
          </div>

          <button
            type="button"
            onClick={() => void api.keystrokeAction("open_folder")}
            className="hw-pad self-start px-2 py-1 text-[10px]"
            style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
          >
            Open Keystroke Folder
          </button>

          <div className="hw-divider" />

          <div className="text-xs font-semibold" style={{ color: "var(--text)" }}>
            Key Combo
          </div>
          <ToggleRow label="Milestone chime sounds" checked={cfg.combo_sounds_enabled} onClick={() => patchCfg({ combo_sounds_enabled: !cfg.combo_sounds_enabled })} />
          <ToggleRow label="Screen shake (100x+)" checked={cfg.combo_screen_shake} onClick={() => patchCfg({ combo_screen_shake: !cfg.combo_screen_shake })} />
          <div className="flex items-center justify-between text-xs">
            <span style={{ color: "var(--muted)" }}>Placement</span>
            <select
              value={cfg.combo_placement}
              onChange={(e) => patchCfg({ combo_placement: e.target.value as KeystrokeConfig["combo_placement"] })}
              className="rounded-[4px] border px-2 py-1 text-[11px]"
              style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
            >
              <option value="near_caret">Near caret</option>
              <option value="corner_hud">Corner HUD</option>
            </select>
          </div>

          <div className="hw-divider" />

          <div className="text-xs font-semibold" style={{ color: "var(--text)" }}>
            Magnifier
          </div>
          <div className="grid grid-cols-2 gap-2.5">
            <KsSlider label="Zoom" value={cfg.magnify.zoom} min={1.2} max={3.5} step={0.1} fmt={(v) => `${v.toFixed(1)}x`} onChange={(v) => patchCfg({ magnify: { ...cfg.magnify, zoom: v } })} />
            <KsSlider label="Idle" value={cfg.magnify.idle_timeout_secs} min={0.4} max={3.5} step={0.1} fmt={(v) => `${v.toFixed(1)}s`} onChange={(v) => patchCfg({ magnify: { ...cfg.magnify, idle_timeout_secs: v } })} />
            <KsSlider label="Width" value={cfg.magnify.width} min={180} max={560} step={10} fmt={(v) => `${Math.round(v)}px`} onChange={(v) => patchCfg({ magnify: { ...cfg.magnify, width: v } })} />
            <KsSlider label="Height" value={cfg.magnify.height} min={72} max={220} step={4} fmt={(v) => `${Math.round(v)}px`} onChange={(v) => patchCfg({ magnify: { ...cfg.magnify, height: v } })} />
          </div>

          <div className="hw-divider" />

          <div className="text-xs font-semibold" style={{ color: "var(--text)" }}>
            Hotkeys & System
          </div>
          {(
            [
              ["toggle_animations", "Animations"],
              ["toggle_sounds", "Sounds"],
              ["toggle_popover", "Panel"],
            ] as [HotkeyField, string][]
          ).map(([field, label]) => {
            const isRec = recordingHotkey === field;
            return (
              <div key={field} className="flex items-center justify-between text-xs">
                <span style={{ color: "var(--muted)" }}>{label}</span>
                <button
                  type="button"
                  onClick={() => {
                    const next = isRec ? null : field;
                    setRecordingHotkey(next);
                    onRecordingKeyChange(next !== null);
                  }}
                  onBlur={() => {
                    if (isRec) {
                      setRecordingHotkey(null);
                      onRecordingKeyChange(false);
                    }
                  }}
                  onKeyDown={(e) => {
                    if (!isRec) return;
                    e.preventDefault();
                    e.stopPropagation();
                    if (e.key === "Escape") {
                      setRecordingHotkey(null);
                      onRecordingKeyChange(false);
                      return;
                    }
                    const chord = keyEventToChord(e);
                    if (chord) {
                      patchCfg({ hotkeys: { ...cfg.hotkeys, [field]: chord } });
                      setRecordingHotkey(null);
                      onRecordingKeyChange(false);
                    }
                  }}
                  className="font-mono-readout min-w-[108px] rounded-[4px] border px-2 py-0.5 text-[10px]"
                  style={{
                    backgroundColor: isRec ? "var(--accent)" : "var(--lcd)",
                    borderColor: isRec ? "var(--accent)" : "var(--border)",
                    color: isRec ? "var(--on-accent)" : "var(--text)",
                  }}
                >
                  {isRec ? "Press chord..." : formatChord(cfg.hotkeys[field])}
                </button>
              </div>
            );
          })}

          <div className="flex items-center justify-between text-xs">
            <span style={{ color: "var(--muted)" }}>Fullscreen games</span>
            <select
              value={cfg.auto_pause_scope}
              onChange={(e) => patchCfg({ auto_pause_scope: e.target.value as KeystrokeConfig["auto_pause_scope"] })}
              className="rounded-[4px] border px-2 py-1 text-[11px]"
              style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
            >
              <option value="visuals_only">Visuals only</option>
              <option value="visuals_and_sounds">Visuals & sounds</option>
              <option value="disabled">Disabled</option>
            </select>
          </div>

          <div className="flex items-center gap-1.5">
            <input
              type="text"
              value={newExe}
              onChange={(e) => setNewExe(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  addExcludedProcess();
                }
              }}
              placeholder="Exclude process (game.exe)"
              className="min-w-0 flex-1 rounded-[4px] border px-2 py-1 text-[11px]"
              style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
            />
            <button
              type="button"
              onClick={addExcludedProcess}
              className="hw-pad shrink-0 px-2 py-1 text-[10px]"
              style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
            >
              Add
            </button>
          </div>

          {cfg.excluded_processes.length > 0 && (
            <div className="flex flex-wrap gap-1">
              {cfg.excluded_processes.map((exe, i) => (
                <button
                  key={`${exe}-${i}`}
                  type="button"
                  onClick={() =>
                    patchCfg({
                      excluded_processes: cfg.excluded_processes.filter((_, idx) => idx !== i),
                    })
                  }
                  className="font-mono-readout rounded-[3px] border px-1.5 py-0.5 text-[10px]"
                  style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
                >
                  {exe} x
                </button>
              ))}
            </div>
          )}

          <ToggleRow
            label="Start with Windows"
            checked={cfg.start_with_windows}
            onClick={() => {
              const target = !cfg.start_with_windows;
              void api
                .keystrokeAction("set_startup", target)
                .then((st) => {
                  if (st) onStateChange(st);
                })
                .catch((e) => setBanner({ text: e instanceof Error ? e.message : "Startup update failed", err: true }));
            }}
          />

          <button
            type="button"
            onClick={() => void api.keystrokeAction("snap_to_tray")}
            className="hw-pad self-start px-2 py-1 text-[10px]"
            style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
          >
            Snap Window to Tray
          </button>

          <div className="grid grid-cols-2 gap-2.5">
            <KsSlider label="Pitch jitter" value={cfg.pitch_jitter_pct} min={0} max={6} step={0.1} fmt={(v) => `±${v.toFixed(1)}%`} onChange={(v) => patchCfg({ pitch_jitter_pct: v })} />
            <KsSlider label="Gain jitter" value={cfg.gain_jitter_db} min={0} max={3} step={0.1} fmt={(v) => `±${v.toFixed(1)} dB`} onChange={(v) => patchCfg({ gain_jitter_db: v })} />
          </div>
        </section>
      )}

      {/* EDITOR SUB-TAB */}
      {subTab === "editor" && (
        <KeystrokeEditor
          customPresets={customPresets}
          activePresetId={cfg.animation.kind === "custom" ? cfg.animation.id : null}
          onStateUpdated={onStateChange}
        />
      )}
    </div>
  );
};

const ToggleRow: React.FC<{
  label: string;
  checked: boolean;
  title?: string;
  onClick: () => void;
}> = ({ label, checked, title, onClick }) => (
  <div className="flex items-center justify-between gap-2 text-xs" title={title}>
    <span style={{ color: "var(--text)" }}>{label}</span>
    <HardwareSwitch checked={checked} label={label} title={title} onClick={onClick} />
  </div>
);

const KsSlider: React.FC<{
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  fmt: (v: number) => string;
  onChange: (v: number) => void;
}> = ({ label, value, min, max, step, fmt, onChange }) => (
  <div>
    <div className="mb-1 flex justify-between text-xs">
      <span style={{ color: "var(--muted)" }}>{label}</span>
      <span className="font-mono-readout text-[11px]" style={{ color: "var(--text)" }}>
        {fmt(value)}
      </span>
    </div>
    <input
      type="range"
      min={min}
      max={max}
      step={step}
      value={value}
      onChange={(e) => onChange(Number(e.target.value))}
      className="lofi-slider w-full"
    />
  </div>
);
