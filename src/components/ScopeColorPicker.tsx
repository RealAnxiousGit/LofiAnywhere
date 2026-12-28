import React, { useState } from "react";
import type { GradientPreset } from "../types";
import { CloseIcon, PencilIcon } from "./Icons";

interface ScopeColorPickerProps {
  mode: "solid" | "gradient" | string;
  solidColor: string | null;
  themeAccent: string;
  gradientStops: string[];
  savedGradients: GradientPreset[];
  activeGradientId: string | null;
  rainbowActive: boolean;
  vibeShiftedActive: boolean;
  onChangeMode: (mode: "solid" | "gradient") => void;
  onChangeSolid: (hex: string | null) => void;
  onChangeGradient: (stops: string[]) => void;
  onSelectBuiltInGradient: (stops: string[]) => void;
  onSelectSavedGradient: (preset: GradientPreset) => void;
  onSaveNewGradient: () => void;
  onRenameGradient: (id: string, name: string) => void;
  onDeleteGradient: (id: string) => void;
  onClose: () => void;
}

const GRADIENT_PRESETS: { name: string; stops: string[] }[] = [
  { name: "Sunset", stops: ["#FF943E", "#F2635F"] },
  { name: "Aurora", stops: ["#34D399", "#5B9BFF", "#B482FF"] },
  { name: "Neon", stops: ["#5B9BFF", "#F2635F"] },
];

export const ScopeColorPicker: React.FC<ScopeColorPickerProps> = ({
  mode,
  solidColor,
  themeAccent,
  gradientStops,
  savedGradients,
  activeGradientId,
  rainbowActive,
  vibeShiftedActive,
  onChangeMode,
  onChangeSolid,
  onChangeGradient,
  onSelectBuiltInGradient,
  onSelectSavedGradient,
  onSaveNewGradient,
  onRenameGradient,
  onDeleteGradient,
  onClose,
}) => {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingName, setEditingName] = useState("");

  const activeMode: "solid" | "gradient" = mode === "gradient" ? "gradient" : "solid";
  const stops = gradientStops.length >= 2 ? gradientStops.slice(0, 4) : ["#E89D48", "#F2635F"];
  const effectiveSolid = solidColor ?? themeAccent;
  const gradientCss = `linear-gradient(to right, ${stops.join(", ")})`;

  const updateStop = (idx: number, hex: string) => {
    const next = stops.slice();
    next[idx] = hex.toUpperCase();
    onChangeGradient(next);
  };

  const addStop = () => {
    if (stops.length >= 4) return;
    onChangeGradient([...stops, stops[stops.length - 1] ?? "#5B9BFF"]);
  };

  const removeStop = (idx: number) => {
    if (stops.length <= 2) return;
    onChangeGradient(stops.filter((_, i) => i !== idx));
  };

  const commitRename = (id: string) => {
    const clean = editingName.trim();
    if (clean) {
      onRenameGradient(id, clean.slice(0, 32));
    }
    setEditingId(null);
    setEditingName("");
  };

  return (
    <div
      className="flex flex-col gap-2 rounded-[4px] border p-2"
      style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      aria-label="Oscilloscope color picker"
    >
      <div className="flex items-center justify-between gap-2">
        <div
          role="tablist"
          aria-label="Oscilloscope color mode"
          className="flex flex-1 gap-1 rounded-[3px] border p-0.5"
          style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)" }}
        >
          {(["solid", "gradient"] as const).map((tabId) => {
            const active = activeMode === tabId;
            return (
              <button
                key={tabId}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => onChangeMode(tabId)}
                className="flex-1 rounded-[2px] px-2 py-0.5 text-[11px] font-semibold capitalize transition-colors"
                style={{
                  backgroundColor: active ? "var(--accent)" : "transparent",
                  color: active ? "var(--on-accent)" : "var(--muted)",
                }}
              >
                {tabId}
              </button>
            );
          })}
        </div>
        <button
          type="button"
          onClick={onClose}
          className="hw-pad px-1.5 py-0.5 text-[10px]"
          style={{
            backgroundColor: "var(--raised)",
            borderColor: "var(--border)",
            color: "var(--muted)",
          }}
        >
          Done
        </button>
      </div>

      {rainbowActive ? (
        <div
          className="rounded-[3px] border px-2 py-1 text-[10px]"
          style={{
            borderColor: "var(--border)",
            backgroundColor: "var(--lcd)",
            color: "var(--accent)",
          }}
        >
          Scope Rainbow is on and overrides this color.
        </div>
      ) : (
        vibeShiftedActive && (
          <div
            className="rounded-[3px] border px-2 py-1 text-[10px]"
            style={{
              borderColor: "var(--border)",
              backgroundColor: "var(--lcd)",
              color: "var(--accent)",
            }}
          >
            Vibe-Shifted Colors is on and overrides this color.
          </div>
        )
      )}

      {activeMode === "solid" ? (
        <div className="flex items-center gap-2">
          <input
            aria-label="Oscilloscope Solid Color"
            type="color"
            value={effectiveSolid}
            onChange={(e) => onChangeSolid(e.target.value.toUpperCase())}
            className="h-7 w-12 shrink-0 rounded-[4px] border bg-transparent p-0.5"
            style={{ borderColor: "var(--border)" }}
          />
          <span
            className="font-mono-readout flex-1 truncate text-[11px]"
            style={{ color: "var(--text)" }}
          >
            {effectiveSolid.toUpperCase()}
          </span>
          <button
            type="button"
            onClick={() => onChangeSolid(null)}
            className="hw-pad shrink-0 px-2 py-1 text-[10px]"
            style={{
              backgroundColor: "var(--raised)",
              borderColor: "var(--border)",
              color: "var(--text)",
            }}
          >
            Theme Default
          </button>
        </div>
      ) : (
        <div className="flex flex-col gap-2">
          <div
            className="h-4 w-full rounded-[3px] border"
            style={{ background: gradientCss, borderColor: "var(--border)" }}
            aria-label="Gradient preview"
          />

          <div className="flex flex-wrap items-center gap-1.5">
            {stops.map((stop, idx) => (
              <div
                key={`${idx}-${stop}`}
                className="flex items-center gap-1 rounded-[3px] border p-0.5"
                style={{ backgroundColor: "var(--lcd)", borderColor: "var(--border)" }}
              >
                <input
                  aria-label={`Gradient Stop ${idx + 1}`}
                  type="color"
                  value={stop}
                  onChange={(e) => updateStop(idx, e.target.value)}
                  className="h-5 w-7 rounded-[2px] border-0 bg-transparent p-0"
                />
                <span className="font-mono-readout text-[10px]" style={{ color: "var(--text)" }}>
                  {idx + 1}
                </span>
                {stops.length > 2 && (
                  <button
                    type="button"
                    aria-label={`Remove stop ${idx + 1}`}
                    onClick={() => removeStop(idx)}
                    className="px-1 text-[10px] leading-none hover:opacity-80"
                    style={{ color: "var(--muted)" }}
                  >
                    x
                  </button>
                )}
              </div>
            ))}
            {stops.length < 4 && (
              <button
                type="button"
                onClick={addStop}
                className="hw-pad px-2 py-1 text-[10px]"
                style={{
                  backgroundColor: "var(--raised)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              >
                + Add Stop
              </button>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            {GRADIENT_PRESETS.map((preset) => (
              <button
                key={preset.name}
                type="button"
                onClick={() => onSelectBuiltInGradient(preset.stops)}
                className="hw-pad flex flex-1 items-center justify-center gap-1.5 px-1.5 py-1 text-[10px]"
                style={{
                  backgroundColor: "var(--lcd)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
              >
                <span
                  className="inline-block h-2.5 w-5 rounded-[2px] border border-black/40"
                  style={{ background: `linear-gradient(to right, ${preset.stops.join(", ")})` }}
                  aria-hidden="true"
                />
                <span>{preset.name}</span>
              </button>
            ))}
          </div>

          <div className="hw-divider" />

          <div className="flex items-center justify-between gap-2">
            <span className="text-[10px] font-semibold uppercase tracking-wider" style={{ color: "var(--muted)" }}>
              Saved
            </span>
            <button
              type="button"
              onClick={onSaveNewGradient}
              className="hw-pad px-2 py-0.5 text-[10px] font-medium"
              style={{
                backgroundColor: "var(--raised)",
                borderColor: "var(--accent)",
                color: "var(--accent)",
              }}
            >
              + Save New
            </button>
          </div>

          {savedGradients.length === 0 ? (
            <div className="text-[10px]" style={{ color: "var(--muted)" }}>
              No saved presets yet.
            </div>
          ) : (
            <div className="flex flex-col gap-1">
              {savedGradients.map((preset) => {
                const isActive = activeGradientId === preset.id;
                const isEditing = editingId === preset.id;
                return (
                  <div
                    key={preset.id}
                    className="flex items-center gap-1.5 rounded-[3px] border px-1.5 py-1"
                    style={{
                      backgroundColor: "var(--lcd)",
                      borderColor: isActive ? "var(--accent)" : "var(--border)",
                    }}
                  >
                    <button
                      type="button"
                      onClick={() => onSelectSavedGradient(preset)}
                      className="flex min-w-0 flex-1 items-center gap-1.5 text-left text-[11px]"
                      style={{ color: "var(--text)" }}
                    >
                      <span
                        className="inline-block h-3 w-6 shrink-0 rounded-[2px] border border-black/40"
                        style={{ background: `linear-gradient(to right, ${preset.stops.join(", ")})` }}
                        aria-hidden="true"
                      />
                      {!isEditing && <span className="truncate">{preset.name}</span>}
                    </button>

                    {isEditing ? (
                      <input
                        autoFocus
                        type="text"
                        maxLength={32}
                        aria-label="Rename gradient preset"
                        value={editingName}
                        onChange={(e) => setEditingName(e.target.value)}
                        onBlur={() => commitRename(preset.id)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") {
                            e.preventDefault();
                            commitRename(preset.id);
                          } else if (e.key === "Escape") {
                            e.preventDefault();
                            setEditingId(null);
                            setEditingName("");
                          }
                        }}
                        className="min-w-0 flex-1 rounded-[2px] border px-1.5 py-0.5 text-[11px]"
                        style={{
                          backgroundColor: "var(--surface)",
                          borderColor: "var(--accent)",
                          color: "var(--text)",
                        }}
                      />
                    ) : (
                      <div className="flex shrink-0 items-center gap-0.5">
                        <button
                          type="button"
                          aria-label={`Rename ${preset.name}`}
                          title="Rename preset"
                          onClick={() => {
                            setEditingId(preset.id);
                            setEditingName(preset.name);
                          }}
                          className="rounded-[2px] p-1 hover:opacity-90"
                          style={{ color: "var(--muted)" }}
                        >
                          <PencilIcon className="h-3 w-3" />
                        </button>
                        <button
                          type="button"
                          aria-label={`Delete ${preset.name}`}
                          title="Delete preset"
                          onClick={() => onDeleteGradient(preset.id)}
                          className="rounded-[2px] p-1 hover:opacity-90"
                          style={{ color: "var(--danger)" }}
                        >
                          <CloseIcon className="h-3 w-3" />
                        </button>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
