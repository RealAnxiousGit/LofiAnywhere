import React, { useEffect, useRef, useState } from "react";
import { api } from "../api";
import type { AppConfig, PlaybackSnapshot } from "../types";
import { LoopIcon, NextIcon, PauseIcon, PlayIcon, RewindIcon } from "./Icons";

interface PlayTabProps {
  config: AppConfig;
  playback: PlaybackSnapshot;
  isClosing: boolean;
  onPlaybackChange: (next: PlaybackSnapshot) => void;
  onHydrateAll: () => Promise<void>;
}

const MOODS = [
  { id: "jazzy", label: "Jazzy 2-5-1" },
  { id: "melancholic", label: "Melancholic" },
  { id: "late_night", label: "Late Night" },
  { id: "rainy_study", label: "Rainy Study" },
  { id: "custom", label: "Custom" },
];

const ROOTS = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const MODES = [
  { id: "minor", label: "Minor" },
  { id: "major", label: "Major" },
  { id: "dorian", label: "Dorian" },
];
const JAZZ_CHORD_OPTIONS = [
  "Imaj9",
  "Imaj7",
  "i9",
  "i11",
  "ii9",
  "ii11",
  "ii7b5",
  "iii9",
  "IVmaj9",
  "IV13",
  "iv9",
  "iv11",
  "V13",
  "V7b9",
  "V7#9",
  "vi9",
  "bIIImaj9",
  "bVImaj7",
  "bVII13",
];

export const PlayTab: React.FC<PlayTabProps> = ({
  config,
  playback,
  isClosing,
  onPlaybackChange,
  onHydrateAll,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [seedInput, setSeedInput] = useState(playback.vibe_seed);
  const [seedFeedback, setSeedFeedback] = useState<{ kind: "ok" | "err"; text: string } | null>(null);
  const [bpmLocal, setBpmLocal] = useState(config.bpm);
  const [swingLocal, setSwingLocal] = useState(Math.round(config.swing * 100));

  const [progRoot, setProgRoot] = useState(config.custom_progression.root);
  const [progMode, setProgMode] = useState(config.custom_progression.mode);
  const [progChords, setProgChords] = useState<string[]>(
    config.custom_progression.chords.length >= 4
      ? config.custom_progression.chords.slice(0, 4)
      : ["ii9", "V13", "Imaj9", "vi9"]
  );
  const [progStatus, setProgStatus] = useState<string | null>(null);

  useEffect(() => {
    setSeedInput(playback.vibe_seed);
  }, [playback.vibe_seed]);

  useEffect(() => {
    setBpmLocal(config.bpm);
    setSwingLocal(Math.round(config.swing * 100));
  }, [config.bpm, config.swing]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    let rafId = 0;
    let alive = true;
    let lastFetch = 0;
    let bins = new Array(32).fill(0.06);
    let smoothBins = new Array(32).fill(0.06);

    const drawFrame = (ts: number) => {
      if (!alive || document.hidden || isClosing) return;

      if (playback.is_playing && ts - lastFetch > 33) {
        lastFetch = ts;
        void api.getVisualizerFrame().then((next) => {
          if (alive && next.length === 32) {
            bins = next;
          }
        });
      }

      const dpr = window.devicePixelRatio || 1;
      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
        canvas.width = Math.floor(w * dpr);
        canvas.height = Math.floor(h * dpr);
      }

      ctx.save();
      ctx.scale(dpr, dpr);
      ctx.clearRect(0, 0, w, h);

      const style = getComputedStyle(document.documentElement);
      const accent = style.getPropertyValue("--accent").trim() || "#E89D48";
      const border = style.getPropertyValue("--border").trim() || "#353944";

      const barCount = 32;
      const gap = 3;
      const barW = (w - gap * (barCount - 1)) / barCount;

      for (let i = 0; i < barCount; i++) {
        const target = playback.is_playing ? Math.max(0.07, bins[i]) : 0.05;
        smoothBins[i] = prefersReduced ? target : smoothBins[i] * 0.72 + target * 0.28;
        const barH = Math.max(3, smoothBins[i] * (h - 6));
        const x = i * (barW + gap);
        const y = h - barH;
        ctx.fillStyle = playback.is_muted ? border : accent;
        ctx.globalAlpha = playback.is_playing ? 0.38 + smoothBins[i] * 0.62 : 0.3;
        ctx.beginPath();
        ctx.roundRect(x, y, barW, barH, 1.5);
        ctx.fill();
      }
      ctx.restore();

      if (playback.is_playing && !prefersReduced) {
        rafId = requestAnimationFrame(drawFrame);
      }
    };

    rafId = requestAnimationFrame(drawFrame);

    const onVisChange = () => {
      if (!document.hidden && !isClosing && playback.is_playing) {
        rafId = requestAnimationFrame(drawFrame);
      }
    };
    document.addEventListener("visibilitychange", onVisChange);

    return () => {
      alive = false;
      cancelAnimationFrame(rafId);
      document.removeEventListener("visibilitychange", onVisChange);
    };
  }, [playback.is_playing, playback.is_muted, isClosing, config.theme]);

  const handleCopySeed = async () => {
    try {
      await navigator.clipboard.writeText(playback.vibe_seed);
      setSeedFeedback({ kind: "ok", text: "Seed copied." });
    } catch {
      setSeedFeedback({ kind: "err", text: "Clipboard unavailable." });
    }
    setTimeout(() => setSeedFeedback(null), 2200);
  };

  const handleLoadSeed = async () => {
    try {
      await api.applyVibeSeed(seedInput);
      await onHydrateAll();
      setSeedFeedback({ kind: "ok", text: "Seed queued on next bar." });
    } catch (err) {
      setSeedFeedback({
        kind: "err",
        text: err instanceof Error ? err.message : "Invalid vibe seed.",
      });
    }
    setTimeout(() => setSeedFeedback(null), 2600);
  };

  const statusLabel = playback.is_muted
    ? "Muted"
    : playback.paused_by_media
      ? "Media Paused"
      : playback.comm_attenuated
        ? "Comms Duck"
        : playback.is_ducked
          ? "Ducked 20%"
          : playback.is_playing
            ? "Playing"
            : "Paused";

  return (
    <div className="tab-panel-enter flex flex-col gap-3">
      {/* Recessed LCD Display & Hardware Transport */}
      <section aria-label="Now playing">
        <div className="hw-lcd p-2.5">
          <div className="flex items-start justify-between gap-2">
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-1.5">
                <span
                  className="inline-block h-1.5 w-1.5 shrink-0 rounded-[1px]"
                  style={{
                    backgroundColor:
                      playback.is_playing && !playback.is_muted ? "var(--accent)" : "var(--muted)",
                  }}
                  aria-hidden="true"
                />
                <span className="truncate font-mono-readout text-[11px]" style={{ color: "var(--muted)" }}>
                  {statusLabel} · Track {playback.track_number} ({playback.phase})
                </span>
              </div>
              <div className="mt-1 flex items-baseline gap-2">
                <span className="font-mono-readout text-xl font-medium" style={{ color: "var(--text)" }}>
                  {playback.current_chord}
                </span>
                <span className="font-mono-readout text-xs" style={{ color: "var(--muted)" }}>
                  next {playback.next_chord}
                </span>
              </div>
              <div className="mt-0.5 truncate text-[10px]" style={{ color: "var(--muted)" }}>
                {playback.kit_label} · {playback.keys_label} · {playback.lead_label}
              </div>
            </div>

            <div className="shrink-0 text-right font-mono-readout text-xs" style={{ color: "var(--muted)" }}>
              <div style={{ color: "var(--text)" }}>
                {playback.key_label} · {playback.time_signature}
              </div>
              <div>
                Bar {playback.bar_index}/{playback.total_bars}
              </div>
            </div>
          </div>

          <canvas
            ref={canvasRef}
            className="mt-2 h-11 w-full"
            aria-label="Live audio spectrum"
          />
        </div>

        {/* Chamfered Hardware Transport Pads */}
        <div className="mt-2 flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => void api.rewindPhrase().then(onPlaybackChange)}
            disabled={playback.rewind_depth <= 1}
            title="Rewind phrase"
            aria-label="Rewind phrase"
            className="hw-pad flex h-9 w-11 items-center justify-center text-xs font-medium"
            style={{
              backgroundColor: "var(--raised)",
              borderColor: "var(--border)",
              color: "var(--text)",
            }}
          >
            <RewindIcon />
          </button>

          <button
            type="button"
            onClick={() => void api.togglePlay().then(onPlaybackChange)}
            aria-label={playback.is_playing ? "Pause music" : "Play music"}
            className="hw-pad flex h-9 flex-1 items-center justify-center gap-2 text-xs font-semibold"
            style={{
              backgroundColor: "var(--accent)",
              borderColor: "var(--accent)",
              color: "var(--on-accent)",
            }}
          >
            {playback.is_playing ? <PauseIcon /> : <PlayIcon />}
            <span>{playback.is_playing ? "Pause" : "Play"}</span>
          </button>

          <button
            type="button"
            onClick={() => void api.nextTrack().then(onPlaybackChange)}
            title="Next track"
            aria-label="Next track"
            className="hw-pad flex h-9 w-11 items-center justify-center text-xs font-medium"
            style={{
              backgroundColor: "var(--raised)",
              borderColor: "var(--border)",
              color: "var(--text)",
            }}
          >
            <NextIcon />
          </button>

          <button
            type="button"
            onClick={() => void api.setLoopTrack(!playback.loop_track).then(onPlaybackChange)}
            aria-pressed={playback.loop_track}
            title="Loop track"
            className="hw-pad flex h-9 items-center gap-1.5 px-2.5 text-xs font-medium"
            style={{
              backgroundColor: playback.loop_track ? "var(--accent)" : "var(--raised)",
              borderColor: playback.loop_track ? "var(--accent)" : "var(--border)",
              color: playback.loop_track ? "var(--on-accent)" : "var(--text)",
            }}
          >
            <LoopIcon />
            <span>Loop</span>
          </button>
        </div>
      </section>

      <div className="hw-divider" />

      {/* Mood Pads & Groove Faders */}
      <section aria-label="Mood and tempo">
        <div className="mb-2 flex items-center justify-between">
          <span className="text-xs font-semibold" style={{ color: "var(--text)" }}>
            Mood
          </span>
          <span className="font-mono-readout text-[11px]" style={{ color: "var(--muted)" }}>
            {playback.loop_track ? "Loop" : "Radio"}
          </span>
        </div>

        <div className="flex flex-wrap gap-1.5">
          {MOODS.map((m) => {
            const active = playback.mood === m.id;
            return (
              <button
                key={m.id}
                type="button"
                aria-pressed={active}
                onClick={() => void api.setMood(m.id).then(onPlaybackChange)}
                className="hw-pad px-2.5 py-1 text-xs font-medium"
                style={{
                  backgroundColor: active ? "var(--accent)" : "var(--raised)",
                  borderColor: active ? "var(--accent)" : "var(--border)",
                  color: active ? "var(--on-accent)" : "var(--text)",
                }}
              >
                {m.label}
              </button>
            );
          })}
        </div>

        {playback.mood === "custom" && (
          <div
            className="mt-2.5 flex flex-col gap-2 rounded-[4px] border p-2.5"
            style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
          >
            <div className="grid grid-cols-2 gap-2">
              <div>
                <label htmlFor="play-prog-root" className="mb-1 block text-[11px]" style={{ color: "var(--muted)" }}>
                  Key
                </label>
                <select
                  id="play-prog-root"
                  value={progRoot}
                  onChange={(e) => setProgRoot(e.target.value)}
                  className="w-full rounded-[4px] border px-2 py-1 text-xs"
                  style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
                >
                  {ROOTS.map((r) => (
                    <option key={r} value={r}>
                      {r}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label htmlFor="play-prog-mode" className="mb-1 block text-[11px]" style={{ color: "var(--muted)" }}>
                  Scale
                </label>
                <select
                  id="play-prog-mode"
                  value={progMode}
                  onChange={(e) => setProgMode(e.target.value)}
                  className="w-full rounded-[4px] border px-2 py-1 text-xs"
                  style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
                >
                  {MODES.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </div>
            </div>
            <div className="grid grid-cols-4 gap-1.5">
              {progChords.map((ch, idx) => (
                <select
                  key={idx}
                  aria-label={`Custom chord bar ${idx + 1}`}
                  value={ch}
                  onChange={(e) => {
                    const next = [...progChords];
                    next[idx] = e.target.value;
                    setProgChords(next);
                  }}
                  className="font-mono-readout rounded-[4px] border px-1 py-1 text-[11px]"
                  style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)", color: "var(--text)" }}
                >
                  {JAZZ_CHORD_OPTIONS.map((opt) => (
                    <option key={opt} value={opt}>
                      {opt}
                    </option>
                  ))}
                </select>
              ))}
            </div>
            <button
              type="button"
              onClick={() => {
                void api
                  .setCustomProgression(progRoot, progMode, progChords)
                  .then(async () => {
                    await onHydrateAll();
                    setProgStatus("Queued.");
                    setTimeout(() => setProgStatus(null), 2200);
                  })
                  .catch((err) => {
                    setProgStatus(err instanceof Error ? err.message : "Failed to apply.");
                  });
              }}
              className="hw-pad py-1.5 text-xs font-semibold"
              style={{
                backgroundColor: "var(--accent)",
                borderColor: "var(--accent)",
                color: "var(--on-accent)",
              }}
            >
              Apply Progression
            </button>
            {progStatus && (
              <div className="text-[11px]" style={{ color: "var(--accent)" }}>
                {progStatus}
              </div>
            )}
          </div>
        )}

        <div className="mt-3 grid grid-cols-2 gap-3">
          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="bpm-slider" style={{ color: "var(--muted)" }}>
                Tempo
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {Math.round(bpmLocal)} BPM
              </span>
            </div>
            <input
              id="bpm-slider"
              type="range"
              min={58}
              max={96}
              step={1}
              value={bpmLocal}
              onChange={(e) => {
                const v = Number(e.target.value);
                setBpmLocal(v);
                void api.setBpm(v).then(onPlaybackChange);
              }}
              className="lofi-slider w-full"
            />
          </div>

          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="swing-slider" style={{ color: "var(--muted)" }}>
                Swing
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {swingLocal}%
              </span>
            </div>
            <input
              id="swing-slider"
              type="range"
              min={50}
              max={65}
              step={1}
              value={swingLocal}
              onChange={(e) => {
                const v = Number(e.target.value);
                setSwingLocal(v);
                void api.setSwing(v / 100).then(onPlaybackChange);
              }}
              className="lofi-slider w-full"
            />
          </div>
        </div>
      </section>

      <div className="hw-divider" />

      {/* Seed Bar */}
      <section aria-label="Vibe seed">
        <div className="mb-1 flex items-center justify-between">
          <label htmlFor="vibe-seed-input" className="text-xs font-semibold" style={{ color: "var(--text)" }}>
            Seed
          </label>
          {seedFeedback && (
            <span
              className="text-[11px] font-medium"
              style={{ color: seedFeedback.kind === "err" ? "var(--danger)" : "var(--accent)" }}
            >
              {seedFeedback.text}
            </span>
          )}
        </div>
        <div className="flex gap-1.5">
          <input
            id="vibe-seed-input"
            type="text"
            value={seedInput}
            onChange={(e) => setSeedInput(e.target.value)}
            className="font-mono-readout min-w-0 flex-1 rounded-[4px] border px-2 py-1 text-[11px]"
            style={{
              backgroundColor: "var(--lcd)",
              borderColor: "var(--border)",
              color: "var(--text)",
            }}
          />
          <button
            type="button"
            onClick={() => void handleCopySeed()}
            className="hw-pad px-2.5 py-1 text-xs font-medium"
            style={{
              backgroundColor: "var(--raised)",
              borderColor: "var(--border)",
              color: "var(--text)",
            }}
          >
            Copy
          </button>
          <button
            type="button"
            onClick={() => void handleLoadSeed()}
            className="hw-pad px-2.5 py-1 text-xs font-medium"
            style={{
              backgroundColor: "var(--raised)",
              borderColor: "var(--border)",
              color: "var(--text)",
            }}
          >
            Load
          </button>
        </div>
      </section>
    </div>
  );
};
