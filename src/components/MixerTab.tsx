import React from "react";
import { api } from "../api";
import type { AppConfig, PlaybackSnapshot, StemsConfig } from "../types";

interface MixerTabProps {
  config: AppConfig;
  playback: PlaybackSnapshot;
  onConfigChange: (next: AppConfig) => void;
  onPlaybackChange: (next: PlaybackSnapshot) => void;
}

const STEM_META: { key: keyof StemsConfig; label: string; note: string }[] = [
  { key: "piano", label: "Rhodes EP", note: "Shell voicings, bell tine & vibrato" },
  { key: "bass", label: "Plucked Bass", note: "Warm upright/fingered bass & pickups" },
  { key: "guitar", label: "Jazz Guitar", note: "Staggered Karplus-Strong plucks" },
  { key: "drums", label: "Lofi Drums", note: "Acoustic kit, punchy kicks & crisp hats" },
  { key: "vinyl", label: "Vinyl Crackle", note: "Subtle stylus dust ticks & surface" },
  { key: "rain", label: "Window Rain", note: "Layered stereo rain & droplets" },
  { key: "typing", label: "Keyboard Typing", note: "Unique soft crunchy sound per key" },
];

export const MixerTab: React.FC<MixerTabProps> = ({
  config,
  playback,
  onConfigChange,
  onPlaybackChange,
}) => {
  return (
    <div className="tab-panel-enter flex flex-col gap-3">
      {/* Master Bus Bar */}
      <section
        aria-label="Master level and ducking"
        className="rounded-lg border p-3"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div className="flex items-center justify-between">
          <label htmlFor="master-vol" className="text-xs font-semibold" style={{ color: "var(--text)" }}>
            Master Output
          </label>
          <span className="font-mono-readout text-xs" style={{ color: "var(--accent)" }}>
            {Math.round(config.master_volume * 100)}%
          </span>
        </div>

        <input
          id="master-vol"
          type="range"
          min={0}
          max={100}
          value={Math.round(config.master_volume * 100)}
          onChange={(e) => {
            const vol = Number(e.target.value) / 100;
            onConfigChange({ ...config, master_volume: vol });
            void api.setMasterVolume(vol).then(onConfigChange);
          }}
          className="lofi-slider mt-2 w-full"
        />

        <div className="mt-2.5 grid grid-cols-2 gap-2">
          <button
            type="button"
            aria-pressed={playback.is_ducked}
            onClick={() => void api.toggleDuck().then(onPlaybackChange)}
            className="rounded-md border px-2.5 py-1.5 text-xs font-medium transition-colors"
            style={{
              backgroundColor: playback.is_ducked ? "var(--accent)" : "var(--raised)",
              borderColor: playback.is_ducked ? "var(--accent)" : "var(--border)",
              color: playback.is_ducked ? "var(--on-accent)" : "var(--text)",
            }}
          >
            {playback.is_ducked ? "Ducked (20%)" : "Quick Duck (20%)"}
          </button>

          <button
            type="button"
            aria-pressed={playback.is_muted}
            onClick={() => void api.toggleMute().then(onPlaybackChange)}
            className="rounded-md border px-2.5 py-1.5 text-xs font-medium transition-colors"
            style={{
              backgroundColor: playback.is_muted ? "var(--danger)" : "var(--raised)",
              borderColor: playback.is_muted ? "var(--danger)" : "var(--border)",
              color: playback.is_muted ? "#111214" : "var(--text)",
            }}
          >
            {playback.is_muted ? "Muted" : "Mute All"}
          </button>
        </div>
      </section>

      {/* Individual Stem Channels */}
      <section
        aria-label="Instrument stem mixer"
        className="flex flex-col gap-2 rounded-lg border p-3"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div className="text-xs font-semibold" style={{ color: "var(--text)" }}>
          Stem Channels (50ms Click-Free Ramp)
        </div>

        <div className="flex flex-col gap-2.5">
          {STEM_META.map((item) => {
            const stem = config.stems[item.key];
            const pct = Math.round(stem.volume * 100);
            return (
              <div
                key={item.key}
                className="rounded-md border px-2.5 py-2"
                style={{
                  backgroundColor: "var(--raised)",
                  borderColor: "var(--border)",
                }}
              >
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <div className="text-xs font-medium" style={{ color: "var(--text)" }}>
                      {item.label}
                    </div>
                    <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                      {item.note}
                    </div>
                  </div>

                  <div className="flex items-center gap-2">
                    <span className="font-mono-readout w-9 text-right text-xs" style={{ color: "var(--muted)" }}>
                      {pct}%
                    </span>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={stem.enabled}
                      aria-label={`Toggle ${item.label}`}
                      onClick={() => {
                        const nextEnabled = !stem.enabled;
                        const nextStems = {
                          ...config.stems,
                          [item.key]: { ...stem, enabled: nextEnabled },
                        };
                        onConfigChange({ ...config, stems: nextStems });
                        void api.setStem(item.key, nextEnabled, stem.volume).then(onConfigChange);
                      }}
                      className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors"
                      style={{
                        backgroundColor: stem.enabled ? "var(--accent)" : "var(--bg)",
                        borderColor: stem.enabled ? "var(--accent)" : "var(--border)",
                      }}
                    >
                      <span
                        className="inline-block h-3.5 w-3.5 rounded-full transition-transform"
                        style={{
                          backgroundColor: stem.enabled ? "var(--on-accent)" : "var(--muted)",
                          transform: stem.enabled ? "translateX(17px)" : "translateX(2px)",
                        }}
                      />
                    </button>
                  </div>
                </div>

                <input
                  aria-label={`${item.label} volume`}
                  type="range"
                  min={0}
                  max={100}
                  value={pct}
                  disabled={!stem.enabled}
                  onChange={(e) => {
                    const nextVol = Number(e.target.value) / 100;
                    const nextStems = {
                      ...config.stems,
                      [item.key]: { ...stem, volume: nextVol },
                    };
                    onConfigChange({ ...config, stems: nextStems });
                    void api.setStem(item.key, stem.enabled, nextVol).then(onConfigChange);
                  }}
                  className="lofi-slider mt-2 w-full"
                />
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
};
