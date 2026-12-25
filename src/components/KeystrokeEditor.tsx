import React, { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type {
  KeystrokeBridgeState,
  KeystrokeEasingMode,
  KeystrokeKeyframe,
  KeystrokePreset,
} from "../types";
import { KEYSTROKE_EASINGS } from "../types";
import { HardwareSwitch } from "./HardwareControls";

interface KeystrokeEditorProps {
  customPresets: KeystrokePreset[];
  activePresetId: string | null;
  onStateUpdated: (next: KeystrokeBridgeState) => void;
}

const MAX_TIMELINE_SECS = 2.0;

function makeKeyframe(timeSecs: number): KeystrokeKeyframe {
  return {
    time_secs: Math.max(0, Math.min(MAX_TIMELINE_SECS, timeSecs)),
    offset_x: 0,
    offset_y: 0,
    uniform_scale: true,
    scale_x: 1,
    scale_y: 1,
    rotation_deg: 0,
    tilt_x_deg: 0,
    tilt_y_deg: 0,
    skew_deg: 0,
    opacity: 1,
    blur_px: 0,
    glow_px: 0,
    tint_rgb: [242, 239, 233],
    gradient_rgb: [229, 162, 74],
    gradient_mix: 0,
    easing: "bezier",
    bezier: [0.22, 1.0, 0.36, 1.0],
  };
}

function makeDefaultPreset(name: string): KeystrokePreset {
  return {
    id: name,
    name,
    duration_secs: 0.45,
    keyframes: [
      {
        ...makeKeyframe(0.0),
        offset_y: 12,
        scale_x: 0.45,
        scale_y: 0.45,
        opacity: 0,
        glow_px: 6,
        easing: "spring_elastic",
        bezier: [0.34, 1.56, 0.64, 1.0],
      },
      {
        ...makeKeyframe(0.16),
        scale_x: 1.15,
        scale_y: 1.15,
        opacity: 1,
        glow_px: 3,
        easing: "ease_out",
        bezier: [0.0, 0.0, 0.58, 1.0],
      },
      {
        ...makeKeyframe(0.45),
        offset_y: -6,
        scale_x: 0.96,
        scale_y: 0.96,
        opacity: 0,
      },
    ],
  };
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

function defaultBezierFor(mode: KeystrokeEasingMode): [number, number, number, number] {
  switch (mode) {
    case "linear":
      return [0, 0, 1, 1];
    case "ease_in":
      return [0.42, 0, 1, 1];
    case "ease_out":
      return [0, 0, 0.58, 1];
    case "ease_in_out":
      return [0.42, 0, 0.58, 1];
    case "spring_elastic":
      return [0.34, 1.56, 0.64, 1];
    case "step":
      return [0, 0, 0, 0];
    default:
      return [0.22, 1.0, 0.36, 1.0];
  }
}

function cubicBezier(x: number, x1: number, y1: number, x2: number, y2: number): number {
  const cx = Math.max(0, Math.min(1, x));
  const sx1 = Math.max(0, Math.min(1, x1));
  const sx2 = Math.max(0, Math.min(1, x2));
  const sampleX = (u: number) => {
    const inv = 1 - u;
    return 3 * inv * inv * u * sx1 + 3 * inv * u * u * sx2 + u * u * u;
  };
  const sampleY = (u: number) => {
    const inv = 1 - u;
    return 3 * inv * inv * u * y1 + 3 * inv * u * u * y2 + u * u * u;
  };
  let lo = 0;
  let hi = 1;
  let u = cx;
  for (let i = 0; i < 14; i++) {
    u = 0.5 * (lo + hi);
    if (sampleX(u) < cx) lo = u;
    else hi = u;
  }
  return sampleY(u);
}

function evalEasing(mode: KeystrokeEasingMode, t: number, cp: [number, number, number, number]): number {
  const x = Math.max(0, Math.min(1, t));
  switch (mode) {
    case "linear":
      return x;
    case "ease_in":
      return cubicBezier(x, 0.42, 0, 1, 1);
    case "ease_out":
      return cubicBezier(x, 0, 0, 0.58, 1);
    case "ease_in_out":
      return cubicBezier(x, 0.42, 0, 0.58, 1);
    case "bezier":
      return cubicBezier(x, cp[0], cp[1], cp[2], cp[3]);
    case "spring_elastic":
      if (x <= 0) return 0;
      if (x >= 1) return 1;
      return 1 - Math.exp(-7.5 * x) * Math.cos(x * Math.PI * 2 * 2.2);
    case "step":
      return x < 1 ? 0 : 1;
  }
}

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

function evalPreset(preset: KeystrokePreset, tSecs: number) {
  const sorted = [...preset.keyframes].sort((a, b) => a.time_secs - b.time_secs);
  if (sorted.length === 0) return makeKeyframe(0);
  if (sorted.length === 1 || tSecs <= sorted[0].time_secs) return sorted[0];
  const last = sorted[sorted.length - 1];
  if (tSecs >= last.time_secs) return last;
  for (let i = 0; i < sorted.length - 1; i++) {
    const a = sorted[i];
    const b = sorted[i + 1];
    if (tSecs >= a.time_secs && tSecs <= b.time_secs) {
      const span = Math.max(1e-5, b.time_secs - a.time_secs);
      const u = Math.max(0, Math.min(1, (tSecs - a.time_secs) / span));
      const e = evalEasing(a.easing, u, a.bezier);
      const aSy = a.uniform_scale ? a.scale_x : a.scale_y;
      const bSy = b.uniform_scale ? b.scale_x : b.scale_y;
      return {
        ...a,
        time_secs: tSecs,
        offset_x: lerp(a.offset_x, b.offset_x, e),
        offset_y: lerp(a.offset_y, b.offset_y, e),
        scale_x: Math.max(0.01, lerp(a.scale_x, b.scale_x, e)),
        scale_y: Math.max(0.01, lerp(aSy, bSy, e)),
        uniform_scale: false,
        rotation_deg: lerp(a.rotation_deg, b.rotation_deg, e),
        tilt_x_deg: lerp(a.tilt_x_deg, b.tilt_x_deg, e),
        tilt_y_deg: lerp(a.tilt_y_deg, b.tilt_y_deg, e),
        skew_deg: lerp(a.skew_deg, b.skew_deg, e),
        opacity: Math.max(0, Math.min(1, lerp(a.opacity, b.opacity, e))),
        blur_px: Math.max(0, lerp(a.blur_px, b.blur_px, e)),
        glow_px: Math.max(0, lerp(a.glow_px, b.glow_px, e)),
        tint_rgb: [
          lerp(a.tint_rgb[0], b.tint_rgb[0], e),
          lerp(a.tint_rgb[1], b.tint_rgb[1], e),
          lerp(a.tint_rgb[2], b.tint_rgb[2], e),
        ] as [number, number, number],
        gradient_rgb: [
          lerp(a.gradient_rgb[0], b.gradient_rgb[0], e),
          lerp(a.gradient_rgb[1], b.gradient_rgb[1], e),
          lerp(a.gradient_rgb[2], b.gradient_rgb[2], e),
        ] as [number, number, number],
        gradient_mix: Math.max(0, Math.min(1, lerp(a.gradient_mix, b.gradient_mix, e))),
      };
    }
  }
  return last;
}

export const KeystrokeEditor: React.FC<KeystrokeEditorProps> = ({
  customPresets,
  activePresetId,
  onStateUpdated,
}) => {
  const [draft, setDraft] = useState<KeystrokePreset>(() => {
    const found =
      customPresets.find((p) => p.id === activePresetId) ?? customPresets[0];
    return found ? structuredClone(found) : makeDefaultPreset("Custom Pop");
  });
  const [selectedKf, setSelectedKf] = useState(0);
  const [playing, setPlaying] = useState(true);
  const [loop, setLoop] = useState(true);
  const [lightBg, setLightBg] = useState(false);
  const [showPath, setShowPath] = useState(true);
  const [previewChar, setPreviewChar] = useState("K");
  const [playhead, setPlayhead] = useState(0.16);
  const [statusMsg, setStatusMsg] = useState<{ text: string; err: boolean } | null>(null);
  const [dragHandle, setDragHandle] = useState<1 | 2 | null>(null);
  const [dirty, setDirty] = useState(false);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const playheadRef = useRef(playhead);
  playheadRef.current = playhead;
  const draftRef = useRef(draft);
  draftRef.current = draft;
  const playingRef = useRef(playing);
  playingRef.current = playing;
  const loopRef = useRef(loop);
  loopRef.current = loop;
  const lightBgRef = useRef(lightBg);
  lightBgRef.current = lightBg;
  const showPathRef = useRef(showPath);
  showPathRef.current = showPath;
  const charRef = useRef(previewChar);
  charRef.current = previewChar;

  const kfIndex = Math.min(selectedKf, Math.max(0, draft.keyframes.length - 1));
  const kf = draft.keyframes[kfIndex] ?? makeKeyframe(0);

  useEffect(() => {
    if (dirty) return;
    const remote = customPresets.find((p) => p.id === draftRef.current.id);
    if (!remote) return;
    if (JSON.stringify(remote) !== JSON.stringify(draftRef.current)) {
      setDraft(structuredClone(remote));
      setSelectedKf((idx) => Math.min(idx, Math.max(0, remote.keyframes.length - 1)));
    }
  }, [customPresets, dirty]);

  const updateDraft = (updater: (prev: KeystrokePreset) => KeystrokePreset) => {
    setDirty(true);
    setDraft((prev) => {
      const next = updater(structuredClone(prev));
      const maxT = next.keyframes.reduce((m, k) => Math.max(m, k.time_secs), 0.1);
      next.duration_secs = Math.max(0.08, Math.min(MAX_TIMELINE_SECS, maxT));
      return next;
    });
  };

  const updateKf = (patch: Partial<KeystrokeKeyframe>) => {
    updateDraft((prev) => {
      if (prev.keyframes[kfIndex]) {
        prev.keyframes[kfIndex] = { ...prev.keyframes[kfIndex], ...patch };
      }
      return prev;
    });
  };

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let alive = true;
    let last = performance.now();
    let raf = 0;

    const render = (now: number) => {
      if (!alive) return;
      const dt = Math.min(0.05, Math.max(0, (now - last) / 1000));
      last = now;
      const curDraft = draftRef.current;
      const dur = Math.max(0.1, curDraft.duration_secs);
      let t = playheadRef.current;
      if (playingRef.current) {
        t += dt;
        if (t > dur) t = loopRef.current ? 0 : dur;
        playheadRef.current = t;
        setPlayhead(t);
      }

      const dpr = window.devicePixelRatio || 1;
      const w = 320;
      const h = 118;
      if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
        canvas.width = Math.floor(w * dpr);
        canvas.height = Math.floor(h * dpr);
      }
      ctx.save();
      ctx.scale(dpr, dpr);
      ctx.fillStyle = lightBgRef.current ? "#EFECE6" : "#0D0F13";
      ctx.fillRect(0, 0, w, h);

      // Subtle crosshair
      ctx.strokeStyle = lightBgRef.current ? "rgba(0,0,0,0.08)" : "rgba(255,255,255,0.08)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(w / 2, 0);
      ctx.lineTo(w / 2, h);
      ctx.moveTo(0, h / 2);
      ctx.lineTo(w, h / 2);
      ctx.stroke();

      if (showPathRef.current) {
        ctx.strokeStyle = "rgba(232,157,72,0.55)";
        ctx.lineWidth = 1.4;
        ctx.beginPath();
        for (let i = 0; i <= 32; i++) {
          const s = evalPreset(curDraft, (i / 32) * dur);
          const px = w / 2 + s.offset_x;
          const py = h / 2 + s.offset_y;
          if (i === 0) ctx.moveTo(px, py);
          else ctx.lineTo(px, py);
        }
        ctx.stroke();
      }

      const s = evalPreset(curDraft, t);
      const tiltScaleX = Math.max(0.15, Math.cos((s.tilt_y_deg * Math.PI) / 180));
      const tiltScaleY = Math.max(0.15, Math.cos((s.tilt_x_deg * Math.PI) / 180));
      const r = Math.round(lerp(s.tint_rgb[0], s.gradient_rgb[0], s.gradient_mix));
      const g = Math.round(lerp(s.tint_rgb[1], s.gradient_rgb[1], s.gradient_mix));
      const b = Math.round(lerp(s.tint_rgb[2], s.gradient_rgb[2], s.gradient_mix));
      const fill = `rgb(${r},${g},${b})`;

      ctx.save();
      ctx.translate(w / 2 + s.offset_x, h / 2 + s.offset_y);
      ctx.rotate((s.rotation_deg * Math.PI) / 180);
      ctx.transform(1, 0, Math.tan((s.skew_deg * Math.PI) / 180), 1, 0, 0);
      ctx.scale(s.scale_x * tiltScaleX, s.scale_y * tiltScaleY);
      ctx.globalAlpha = s.opacity;
      if (s.blur_px > 0.2) {
        ctx.filter = `blur(${Math.min(10, s.blur_px).toFixed(1)}px)`;
      }
      if (s.glow_px > 0.2) {
        ctx.shadowColor = fill;
        ctx.shadowBlur = s.glow_px * 2.2;
      }
      ctx.fillStyle = fill;
      ctx.font = '700 42px "Plus Jakarta Sans", "Segoe UI", sans-serif';
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText((charRef.current || "K").slice(0, 2), 0, 2);
      ctx.restore();
      ctx.restore();

      raf = requestAnimationFrame(render);
    };

    raf = requestAnimationFrame(render);
    return () => {
      alive = false;
      cancelAnimationFrame(raf);
    };
  }, []);

  const handleSave = async () => {
    try {
      const sorted = structuredClone(draft);
      sorted.keyframes.sort((a, b) => a.time_secs - b.time_secs);
      const next = await api.saveKeystrokePreset(sorted, true);
      onStateUpdated(next);
      const savedId =
        next.config.animation.kind === "custom" ? next.config.animation.id : sorted.id;
      const saved = next.custom_presets.find((p) => p.id === savedId);
      if (saved) {
        setDraft(structuredClone(saved));
        setSelectedKf((idx) => Math.min(idx, Math.max(0, saved.keyframes.length - 1)));
      }
      setDirty(false);
      setStatusMsg({ text: "Saved to Documents\\Keystroke\\Presets", err: false });
    } catch (err) {
      setStatusMsg({ text: err instanceof Error ? err.message : "Save failed", err: true });
    }
  };

  const handleDelete = async () => {
    try {
      const next = await api.deleteKeystrokePreset(draft.id);
      onStateUpdated(next);
      const fallback = next.custom_presets[0];
      setDraft(fallback ? structuredClone(fallback) : makeDefaultPreset("Custom Pop"));
      setSelectedKf(0);
      setDirty(false);
      setStatusMsg({ text: "Deleted preset", err: false });
    } catch (err) {
      setStatusMsg({ text: err instanceof Error ? err.message : "Delete failed", err: true });
    }
  };

  const handleBezierPointer = (e: React.PointerEvent<SVGSVGElement>) => {
    if (!dragHandle) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const nx = Math.max(0, Math.min(1, (e.clientX - rect.left - 12) / (rect.width - 24)));
    const ny = Math.max(-0.35, Math.min(1.65, 1.65 - ((e.clientY - rect.top - 8) / (rect.height - 16)) * 2.0));
    const nextB: [number, number, number, number] = [...kf.bezier];
    if (dragHandle === 1) {
      nextB[0] = Number(nx.toFixed(2));
      nextB[1] = Number(ny.toFixed(2));
    } else {
      nextB[2] = Number(nx.toFixed(2));
      nextB[3] = Number(ny.toFixed(2));
    }
    updateKf({ easing: "bezier", bezier: nextB });
  };

  const bW = 120;
  const bH = 96;
  const px = (x: number) => 12 + x * (bW - 24);
  const py = (y: number) => 8 + ((1.65 - y) / 2.0) * (bH - 16);

  return (
    <div className="flex flex-col gap-2">
      {/* Toolbar */}
      <div className="flex items-center gap-1.5">
        <select
          aria-label="Custom preset selector"
          value={draft.id}
          onChange={(e) => {
            const p = customPresets.find((c) => c.id === e.target.value);
            if (p) {
              setDraft(structuredClone(p));
              setDirty(false);
              setSelectedKf(0);
              setPlayhead(0);
            }
          }}
          className="min-w-0 flex-1 rounded-[4px] border px-1.5 py-1 text-[11px]"
          style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
        >
          {customPresets.length === 0 && <option value={draft.id}>{draft.name}</option>}
          {customPresets.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>

        <button
          type="button"
          onClick={() => void api.keystrokeAction("open_editor")}
          className="hw-pad shrink-0 px-2 py-1 text-[10px] font-semibold"
          style={{
            backgroundColor: "var(--raised)",
            borderColor: "var(--accent)",
            color: "var(--accent)",
          }}
          title="Open Keystroke's full 980x640 GPU editor"
        >
          Pop Out
        </button>
      </div>

      <div className="flex items-center gap-1.5">
        <input
          type="text"
          aria-label="Preset name"
          value={draft.name}
          onChange={(e) => updateDraft((prev) => ({ ...prev, name: e.target.value }))}
          placeholder="Preset name"
          className="min-w-0 flex-1 rounded-[4px] border px-2 py-1 text-[11px]"
          style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
        />
      </div>

      <div className="grid grid-cols-6 gap-1">
        <button
          type="button"
          onClick={() => {
            const n = customPresets.length + 1;
            setDraft(makeDefaultPreset(`Custom ${n}`));
            setDirty(false);
            setSelectedKf(0);
            setPlayhead(0);
            setStatusMsg({ text: "New draft created", err: false });
          }}
          className="hw-pad py-1 text-[10px]"
          style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
        >
          New
        </button>
        <button
          type="button"
          onClick={() => {
            const name = `${draft.name} Copy`;
            setDraft((prev) => ({ ...prev, id: name, name }));
            setDirty(true);
            setStatusMsg({ text: "Duplicated (click Save)", err: false });
          }}
          className="hw-pad py-1 text-[10px]"
          style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
        >
          Dup
        </button>
        <button
          type="button"
          onClick={() => void handleSave()}
          className="hw-pad py-1 text-[10px] font-semibold"
          style={{ backgroundColor: "var(--accent)", borderColor: "var(--accent)", color: "var(--on-accent)" }}
        >
          Save
        </button>
        <button
          type="button"
          onClick={() => void handleDelete()}
          className="hw-pad py-1 text-[10px]"
          style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--danger)" }}
        >
          Del
        </button>
        <button
          type="button"
          onClick={() =>
            void api.importKeystrokePresetJson().then((p) => {
              if (!p) return;
              setDraft(p);
              setDirty(false);
              setSelectedKf(0);
              setStatusMsg({ text: "Imported JSON", err: false });
            })
          }
          className="hw-pad py-1 text-[10px]"
          style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
        >
          Import
        </button>
        <button
          type="button"
          onClick={() =>
            void api.exportKeystrokePresetJson(draft).then((ok) => {
              if (ok) setStatusMsg({ text: "Exported JSON", err: false });
            })
          }
          className="hw-pad py-1 text-[10px]"
          style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
        >
          Export
        </button>
      </div>

      {statusMsg && (
        <div
          className="text-[10px]"
          style={{ color: statusMsg.err ? "var(--danger)" : "var(--accent)" }}
        >
          {statusMsg.text}
        </div>
      )}

      {/* Live Preview Stage */}
      <div
        className="flex flex-col gap-1.5 rounded-[4px] border p-1.5"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <canvas
          ref={canvasRef}
          className="h-[118px] w-full rounded-[3px] border"
          style={{ borderColor: "var(--border)" }}
          aria-label="Animation live preview"
        />
        <div className="flex items-center justify-between gap-1 text-[10px]">
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => setPlaying((v) => !v)}
              className="hw-pad px-2 py-0.5"
              style={{
                backgroundColor: playing ? "var(--accent)" : "var(--raised)",
                borderColor: playing ? "var(--accent)" : "var(--border)",
                color: playing ? "var(--on-accent)" : "var(--text)",
              }}
            >
              {playing ? "Pause" : "Play"}
            </button>
            <button
              type="button"
              onClick={() => setLoop((v) => !v)}
              className="hw-pad px-1.5 py-0.5"
              style={{
                backgroundColor: loop ? "var(--raised)" : "var(--lcd)",
                borderColor: loop ? "var(--accent)" : "var(--border)",
                color: loop ? "var(--accent)" : "var(--muted)",
              }}
            >
              Loop
            </button>
            <input
              type="text"
              maxLength={2}
              value={previewChar}
              onChange={(e) => setPreviewChar(e.target.value || "K")}
              aria-label="Preview character"
              className="font-mono-readout w-7 rounded-[3px] border px-1 py-0.5 text-center text-[10px]"
              style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
            />
          </div>
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => setShowPath((v) => !v)}
              className="hw-pad px-1.5 py-0.5"
              style={{
                backgroundColor: showPath ? "var(--raised)" : "var(--lcd)",
                borderColor: "var(--border)",
                color: showPath ? "var(--text)" : "var(--muted)",
              }}
            >
              Path
            </button>
            <button
              type="button"
              onClick={() => setLightBg((v) => !v)}
              className="hw-pad px-1.5 py-0.5"
              style={{
                backgroundColor: lightBg ? "#EFECE6" : "#0D0F13",
                borderColor: "var(--border)",
                color: lightBg ? "#121316" : "#F0ECE4",
              }}
            >
              BG
            </button>
          </div>
        </div>
      </div>

      {/* Keyframe Timeline */}
      <div
        className="flex flex-col gap-1.5 rounded-[4px] border p-2"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div className="flex items-center justify-between text-[10px]">
          <span className="font-semibold" style={{ color: "var(--text)" }}>
            Timeline
          </span>
          <span className="font-mono-readout" style={{ color: "var(--muted)" }}>
            {playhead.toFixed(2)}s / {draft.duration_secs.toFixed(2)}s
          </span>
          <div className="flex gap-1">
            <button
              type="button"
              onClick={() => {
                const t = Number(Math.max(0, Math.min(MAX_TIMELINE_SECS, playhead)).toFixed(2));
                updateDraft((prev) => {
                  prev.keyframes.push(makeKeyframe(t));
                  return prev;
                });
                setSelectedKf(draft.keyframes.length);
              }}
              className="hw-pad px-1.5 py-0.5"
              style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--text)" }}
            >
              + KF
            </button>
            {draft.keyframes.length > 2 && (
              <button
                type="button"
                onClick={() => {
                  updateDraft((prev) => {
                    prev.keyframes.splice(kfIndex, 1);
                    return prev;
                  });
                  setSelectedKf(Math.max(0, kfIndex - 1));
                }}
                className="hw-pad px-1.5 py-0.5"
                style={{ backgroundColor: "var(--raised)", borderColor: "var(--border)", color: "var(--danger)" }}
              >
                - KF
              </button>
            )}
          </div>
        </div>

        <input
          type="range"
          min={0}
          max={Math.round(Math.max(0.2, draft.duration_secs) * 100)}
          value={Math.round(playhead * 100)}
          onChange={(e) => {
            setPlaying(false);
            setPlayhead(Number(e.target.value) / 100);
          }}
          className="lofi-slider w-full"
          aria-label="Timeline playhead"
        />

        <div className="flex flex-wrap gap-1">
          {draft.keyframes.map((k, idx) => (
            <button
              key={idx}
              type="button"
              onClick={() => {
                setSelectedKf(idx);
                setPlaying(false);
                setPlayhead(k.time_secs);
              }}
              className="font-mono-readout rounded-[3px] border px-1.5 py-0.5 text-[10px]"
              style={{
                backgroundColor: idx === kfIndex ? "var(--accent)" : "var(--lcd)",
                borderColor: idx === kfIndex ? "var(--accent)" : "var(--border)",
                color: idx === kfIndex ? "var(--on-accent)" : "var(--text)",
              }}
            >
              KF{idx + 1} ({k.time_secs.toFixed(2)}s)
            </button>
          ))}
        </div>
      </div>

      {/* Easing Curve + Keyframe Inspector */}
      <div
        className="flex gap-2 rounded-[4px] border p-2"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <svg
          ref={svgRef}
          width={bW}
          height={bH}
          className="shrink-0 rounded-[3px] border"
          style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", touchAction: "none" }}
          onPointerMove={handleBezierPointer}
          onPointerUp={(e) => {
            if (svgRef.current?.hasPointerCapture(e.pointerId)) {
              svgRef.current.releasePointerCapture(e.pointerId);
            }
            setDragHandle(null);
          }}
          onPointerCancel={() => setDragHandle(null)}
          onPointerLeave={() => {
            if (!dragHandle) setDragHandle(null);
          }}
          aria-label="Cubic Bezier easing curve"
        >
          <rect x={px(0)} y={py(1)} width={bW - 24} height={py(0) - py(1)} fill="none" stroke="rgba(255,255,255,0.12)" />
          <line x1={px(0)} y1={py(0)} x2={px(kf.bezier[0])} y2={py(kf.bezier[1])} stroke="rgba(232,157,72,0.45)" />
          <line x1={px(1)} y1={py(1)} x2={px(kf.bezier[2])} y2={py(kf.bezier[3])} stroke="rgba(91,155,255,0.45)" />
          <path
            d={Array.from({ length: 25 }, (_, i) => {
              const u = i / 24;
              const y = evalEasing(kf.easing, u, kf.bezier);
              return `${i === 0 ? "M" : "L"}${px(u).toFixed(1)},${py(y).toFixed(1)}`;
            }).join(" ")}
            fill="none"
            stroke="#E89D48"
            strokeWidth={2}
          />
          <circle
            cx={px(kf.bezier[0])}
            cy={py(kf.bezier[1])}
            r={4.5}
            fill="#E89D48"
            style={{ cursor: "grab" }}
            onPointerDown={(e) => {
              e.stopPropagation();
              svgRef.current?.setPointerCapture(e.pointerId);
              setDragHandle(1);
            }}
          />
          <circle
            cx={px(kf.bezier[2])}
            cy={py(kf.bezier[3])}
            r={4.5}
            fill="#5B9BFF"
            style={{ cursor: "grab" }}
            onPointerDown={(e) => {
              e.stopPropagation();
              svgRef.current?.setPointerCapture(e.pointerId);
              setDragHandle(2);
            }}
          />
        </svg>

        <div className="flex min-w-0 flex-1 flex-col gap-1.5">
          <label className="text-[10px]" style={{ color: "var(--muted)" }}>
            Easing (KF{kfIndex + 1})
          </label>
          <select
            value={kf.easing}
            onChange={(e) => {
              const mode = e.target.value as KeystrokeEasingMode;
              updateKf({ easing: mode, bezier: defaultBezierFor(mode) });
            }}
            className="w-full rounded-[4px] border px-1.5 py-1 text-[11px]"
            style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
          >
            {KEYSTROKE_EASINGS.map((em) => (
              <option key={em.id} value={em.id}>
                {em.label}
              </option>
            ))}
          </select>
          <div className="font-mono-readout text-[10px]" style={{ color: "var(--muted)" }}>
            ({kf.bezier[0].toFixed(2)}, {kf.bezier[1].toFixed(2)}) · ({kf.bezier[2].toFixed(2)}, {kf.bezier[3].toFixed(2)})
          </div>
          <div className="flex items-center justify-between text-[10px]">
            <span style={{ color: "var(--muted)" }}>Time</span>
            <span className="font-mono-readout" style={{ color: "var(--text)" }}>
              {kf.time_secs.toFixed(2)}s
            </span>
          </div>
          <input
            type="range"
            min={0}
            max={200}
            value={Math.round(kf.time_secs * 100)}
            onChange={(e) => updateKf({ time_secs: Number(e.target.value) / 100 })}
            className="lofi-slider w-full"
          />
        </div>
      </div>

      {/* Keyframe Inspector Grid */}
      <div
        className="flex flex-col gap-2 rounded-[4px] border p-2"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div className="grid grid-cols-2 gap-2.5 text-[10px]">
          <MiniSlider label="Offset X" value={kf.offset_x} min={-120} max={120} step={1} fmt={(v) => `${Math.round(v)}px`} onChange={(v) => updateKf({ offset_x: v })} />
          <MiniSlider label="Offset Y" value={kf.offset_y} min={-80} max={80} step={1} fmt={(v) => `${Math.round(v)}px`} onChange={(v) => updateKf({ offset_y: v })} />
        </div>

        <div className="flex items-center justify-between text-[10px]">
          <span style={{ color: "var(--muted)" }}>Uniform Scale</span>
          <HardwareSwitch
            checked={kf.uniform_scale}
            label="Uniform Scale"
            onClick={() => updateKf({ uniform_scale: !kf.uniform_scale, scale_y: kf.scale_x })}
          />
        </div>

        <div className="grid grid-cols-2 gap-2.5 text-[10px]">
          <MiniSlider label={kf.uniform_scale ? "Scale" : "Scale X"} value={kf.scale_x} min={0.1} max={3.0} step={0.05} fmt={(v) => `${v.toFixed(2)}x`} onChange={(v) => updateKf(kf.uniform_scale ? { scale_x: v, scale_y: v } : { scale_x: v })} />
          {!kf.uniform_scale ? (
            <MiniSlider label="Scale Y" value={kf.scale_y} min={0.1} max={3.0} step={0.05} fmt={(v) => `${v.toFixed(2)}x`} onChange={(v) => updateKf({ scale_y: v })} />
          ) : (
            <MiniSlider label="Opacity" value={kf.opacity} min={0} max={1} step={0.02} fmt={(v) => `${Math.round(v * 100)}%`} onChange={(v) => updateKf({ opacity: v })} />
          )}
        </div>

        <div className="grid grid-cols-2 gap-2.5 text-[10px]">
          {!kf.uniform_scale && (
            <MiniSlider label="Opacity" value={kf.opacity} min={0} max={1} step={0.02} fmt={(v) => `${Math.round(v * 100)}%`} onChange={(v) => updateKf({ opacity: v })} />
          )}
          <MiniSlider label="Rotate" value={kf.rotation_deg} min={-180} max={180} step={1} fmt={(v) => `${Math.round(v)}°`} onChange={(v) => updateKf({ rotation_deg: v })} />
          <MiniSlider label="Skew" value={kf.skew_deg} min={-45} max={45} step={1} fmt={(v) => `${Math.round(v)}°`} onChange={(v) => updateKf({ skew_deg: v })} />
          <MiniSlider label="Tilt X" value={kf.tilt_x_deg} min={-85} max={85} step={1} fmt={(v) => `${Math.round(v)}°`} onChange={(v) => updateKf({ tilt_x_deg: v })} />
          <MiniSlider label="Tilt Y" value={kf.tilt_y_deg} min={-85} max={85} step={1} fmt={(v) => `${Math.round(v)}°`} onChange={(v) => updateKf({ tilt_y_deg: v })} />
          <MiniSlider label="Blur" value={kf.blur_px} min={0} max={12} step={0.5} fmt={(v) => `${v.toFixed(1)}px`} onChange={(v) => updateKf({ blur_px: v })} />
          <MiniSlider label="Glow" value={kf.glow_px} min={0} max={16} step={0.5} fmt={(v) => `${v.toFixed(1)}px`} onChange={(v) => updateKf({ glow_px: v })} />
        </div>

        <div className="grid grid-cols-3 items-end gap-2 text-[10px]">
          <label className="flex flex-col gap-1" style={{ color: "var(--muted)" }}>
            <span>Tint</span>
            <input
              type="color"
              value={rgbToHex(kf.tint_rgb)}
              onChange={(e) => updateKf({ tint_rgb: hexToRgb(e.target.value) })}
              className="h-6 w-full rounded-[3px] border bg-transparent p-0.5"
              style={{ borderColor: "var(--border)" }}
            />
          </label>
          <label className="flex flex-col gap-1" style={{ color: "var(--muted)" }}>
            <span>Gradient</span>
            <input
              type="color"
              value={rgbToHex(kf.gradient_rgb)}
              onChange={(e) => updateKf({ gradient_rgb: hexToRgb(e.target.value) })}
              className="h-6 w-full rounded-[3px] border bg-transparent p-0.5"
              style={{ borderColor: "var(--border)" }}
            />
          </label>
          <MiniSlider label="Mix" value={kf.gradient_mix} min={0} max={1} step={0.05} fmt={(v) => `${Math.round(v * 100)}%`} onChange={(v) => updateKf({ gradient_mix: v })} />
        </div>
      </div>
    </div>
  );
};

interface MiniSliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  fmt: (v: number) => string;
  onChange: (v: number) => void;
}

const MiniSlider: React.FC<MiniSliderProps> = ({ label, value, min, max, step, fmt, onChange }) => (
  <div className="flex flex-col gap-1">
    <div className="flex justify-between">
      <span style={{ color: "var(--muted)" }}>{label}</span>
      <span className="font-mono-readout" style={{ color: "var(--text)" }}>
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
