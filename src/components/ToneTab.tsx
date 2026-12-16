import React from "react";
import { api } from "../api";
import type { AppConfig } from "../types";

interface ToneTabProps {
  config: AppConfig;
  onConfigChange: (next: AppConfig) => void;
}

const EQ_PRESETS = [
  { id: "flat", label: "Flat" },
  { id: "bass_boost", label: "Bass Boost" },
  { id: "late_night", label: "Late Night" },
  { id: "background_focus", label: "Background Focus" },
];

const BAND_LABELS = ["60Hz", "250Hz", "1kHz", "4kHz", "12kHz"];

export const ToneTab: React.FC<ToneTabProps> = ({ config, onConfigChange }) => {
  const pushDsp = (
    tapeWobble: number,
    warmth: number,
    masterLpfHz: number,
    rhodesVibrato: number
  ) => {
    onConfigChange({
      ...config,
      tape_wobble: tapeWobble,
      warmth,
      master_lpf_hz: masterLpfHz,
      rhodes_vibrato: rhodesVibrato,
    });
    void api.setDspParams(tapeWobble, warmth, masterLpfHz, rhodesVibrato).then(onConfigChange);
  };

  return (
    <div className="tab-panel-enter flex flex-col gap-3">
      {/* 5-Band EQ & Gaming Presets */}
      <section
        aria-label="5-band equalizer"
        className="rounded-lg border p-3"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div className="mb-2 flex items-center justify-between">
          <span className="text-xs font-semibold" style={{ color: "var(--text)" }}>
            5-Band Equalizer
          </span>
          <button
            type="button"
            onClick={() => void api.setEqPreset("flat").then(onConfigChange)}
            className="text-[11px] font-medium underline-offset-2 hover:underline"
            style={{ color: "var(--muted)" }}
          >
            Reset Flat
          </button>
        </div>

        <div className="grid grid-cols-2 gap-1.5">
          {EQ_PRESETS.map((p) => {
            const active = config.eq_preset === p.id;
            return (
              <button
                key={p.id}
                type="button"
                aria-pressed={active}
                onClick={() => void api.setEqPreset(p.id).then(onConfigChange)}
                className="rounded-md border px-2 py-1.5 text-xs font-medium transition-colors"
                style={{
                  backgroundColor: active ? "var(--accent)" : "var(--raised)",
                  borderColor: active ? "var(--accent)" : "var(--border)",
                  color: active ? "var(--on-accent)" : "var(--text)",
                }}
              >
                {p.label}
              </button>
            );
          })}
        </div>

        <p className="mt-2 text-[11px]" style={{ color: "var(--muted)" }}>
          {config.eq_preset === "background_focus"
            ? "Background Focus scoops 1kHz to 4kHz so game footsteps and Discord voice stay clear."
            : "Adjust bands from -12 dB to +12 dB."}
        </p>

        <div className="mt-3 flex flex-col gap-2">
          {BAND_LABELS.map((freq, idx) => {
            const val = config.eq_bands[idx] ?? 0;
            return (
              <div key={freq} className="flex items-center gap-2.5">
                <label
                  htmlFor={`eq-band-${idx}`}
                  className="font-mono-readout w-11 text-[11px]"
                  style={{ color: "var(--muted)" }}
                >
                  {freq}
                </label>
                <input
                  id={`eq-band-${idx}`}
                  type="range"
                  min={-12}
                  max={12}
                  step={0.5}
                  value={val}
                  onChange={(e) => {
                    const db = Number(e.target.value);
                    const nextBands = [...config.eq_bands] as [number, number, number, number, number];
                    nextBands[idx] = db;
                    onConfigChange({ ...config, eq_preset: "custom", eq_bands: nextBands });
                    void api.setEqBand(idx, db).then(onConfigChange);
                  }}
                  className="lofi-slider flex-1"
                />
                <span
                  className="font-mono-readout w-12 text-right text-[11px]"
                  style={{ color: "var(--text)" }}
                >
                  {val > 0 ? `+${val.toFixed(1)}` : val.toFixed(1)}
                </span>
              </div>
            );
          })}
        </div>
      </section>

      {/* Master Tape Character & Rhodes Vibrato */}
      <section
        aria-label="Master tape character and vibrato"
        className="rounded-lg border p-3"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div className="mb-2 text-xs font-semibold" style={{ color: "var(--text)" }}>
          Instrument & Tape Character
        </div>

        <div className="flex flex-col gap-2.5">
          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="vibrato-slider" style={{ color: "var(--muted)" }}>
                Rhodes Vibrato
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {Math.round(config.rhodes_vibrato * 100)}%
              </span>
            </div>
            <input
              id="vibrato-slider"
              type="range"
              min={0}
              max={100}
              value={Math.round(config.rhodes_vibrato * 100)}
              onChange={(e) =>
                pushDsp(
                  config.tape_wobble,
                  config.warmth,
                  config.master_lpf_hz,
                  Number(e.target.value) / 100
                )
              }
              className="lofi-slider w-full"
            />
          </div>

          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="wobble-slider" style={{ color: "var(--muted)" }}>
                Tape Wobble (Wow + Flutter)
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {Math.round(config.tape_wobble * 100)}%
              </span>
            </div>
            <input
              id="wobble-slider"
              type="range"
              min={0}
              max={100}
              value={Math.round(config.tape_wobble * 100)}
              onChange={(e) =>
                pushDsp(
                  Number(e.target.value) / 100,
                  config.warmth,
                  config.master_lpf_hz,
                  config.rhodes_vibrato
                )
              }
              className="lofi-slider w-full"
            />
          </div>

          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="warmth-slider" style={{ color: "var(--muted)" }}>
                Saturation Warmth
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {Math.round(config.warmth * 100)}%
              </span>
            </div>
            <input
              id="warmth-slider"
              type="range"
              min={0}
              max={100}
              value={Math.round(config.warmth * 100)}
              onChange={(e) =>
                pushDsp(
                  config.tape_wobble,
                  Number(e.target.value) / 100,
                  config.master_lpf_hz,
                  config.rhodes_vibrato
                )
              }
              className="lofi-slider w-full"
            />
          </div>

          <div>
            <div className="mb-1 flex justify-between text-xs">
              <label htmlFor="lpf-slider" style={{ color: "var(--muted)" }}>
                Master Low-Pass Cutoff
              </label>
              <span className="font-mono-readout" style={{ color: "var(--text)" }}>
                {(config.master_lpf_hz / 1000).toFixed(1)} kHz
              </span>
            </div>
            <input
              id="lpf-slider"
              type="range"
              min={2200}
              max={16000}
              step={200}
              value={config.master_lpf_hz}
              onChange={(e) =>
                pushDsp(
                  config.tape_wobble,
                  config.warmth,
                  Number(e.target.value),
                  config.rhodes_vibrato
                )
              }
              className="lofi-slider w-full"
            />
          </div>
        </div>
      </section>
    </div>
  );
};
