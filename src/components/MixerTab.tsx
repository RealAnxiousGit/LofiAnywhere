import React from "react";
import { api } from "../api";
import type {
  AppConfig,
  KeystrokeBridgeState,
  KeystrokeConfig,
  PlaybackSnapshot,
  StemsConfig,
} from "../types";
import { HardwareSwitch } from "./HardwareControls";

interface MixerTabProps {
  config: AppConfig;
  playback: PlaybackSnapshot;
  keystrokeState: KeystrokeBridgeState | null;
  onConfigChange: (next: AppConfig) => void;
  onPlaybackChange: (next: PlaybackSnapshot) => void;
  onKeystrokeConfigUpdate: (next: KeystrokeConfig) => void;
}

const STEM_META: { key: keyof StemsConfig; label: string }[] = [
  { key: "piano", label: "Keys" },
  { key: "bass", label: "Plucked Bass" },
  { key: "guitar", label: "Lead / Pluck" },
  { key: "drums", label: "Lofi Drums" },
  { key: "vinyl", label: "Vinyl Crackle" },
  { key: "rain", label: "Window Rain" },
];

export const MixerTab: React.FC<MixerTabProps> = ({
  config,
  playback,
  keystrokeState,
  onConfigChange,
  onPlaybackChange,
  onKeystrokeConfigUpdate,
}) => {
  const lofiEnabledCount = STEM_META.reduce(
    (acc, item) => acc + (config.stems[item.key].enabled ? 1 : 0),
    0
  );
  const ksSoundsOn = keystrokeState ? keystrokeState.config.sounds_enabled : false;
  const enabledCount = lofiEnabledCount + (ksSoundsOn ? 1 : 0);

  return (
    <div className="tab-panel-enter flex flex-col gap-3">
      {/* Master Bus Fader & Mute/Duck Pads */}
      <section aria-label="Master level and ducking">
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

        <div className="mt-2.5 grid grid-cols-2 gap-1.5">
          <button
            type="button"
            aria-pressed={playback.is_ducked}
            onClick={() => void api.toggleDuck().then(onPlaybackChange)}
            className="hw-pad px-2.5 py-1.5 text-xs font-medium"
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
            className="hw-pad px-2.5 py-1.5 text-xs font-medium"
            style={{
              backgroundColor: playback.is_muted ? "var(--danger)" : "var(--raised)",
              borderColor: playback.is_muted ? "var(--danger)" : "var(--border)",
              color: playback.is_muted ? "#FFFFFF" : "var(--text)",
            }}
          >
            {playback.is_muted ? "Muted" : "Mute All"}
          </button>
        </div>
      </section>

      <div className="hw-divider" />

      {/* Individual Stem Channels */}
      <section aria-label="Instrument stem mixer" className="flex flex-col gap-2">
        <div className="flex items-center justify-between gap-2">
          <div className="text-xs font-semibold" style={{ color: "var(--text)" }}>
            Stems
          </div>
          <span className="text-[11px]" style={{ color: "var(--muted)" }}>
            Ctrl+Click toggle to solo
          </span>
        </div>

        <div
          className="divide-y rounded-[4px] border"
          style={{
            backgroundColor: "var(--surface)",
            borderColor: "var(--border)",
          }}
        >
          {STEM_META.map((item) => {
            const stem = config.stems[item.key];
            const isSoloed = enabledCount === 1 && stem.enabled;
            const pct = Math.round(stem.volume * 100);
            return (
              <div
                key={item.key}
                className="px-2.5 py-2"
                style={{ borderColor: "var(--border)" }}
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 text-xs font-medium" style={{ color: "var(--text)" }}>
                    <span>{item.label}</span>
                    {isSoloed && (
                      <span
                        className="rounded-[2px] px-1 py-0.5 font-mono-readout text-[9px] font-bold leading-none"
                        style={{ backgroundColor: "var(--accent)", color: "var(--on-accent)" }}
                      >
                        SOLO
                      </span>
                    )}
                  </div>

                  <div className="flex items-center gap-2">
                    <span className="font-mono-readout w-9 text-right text-xs" style={{ color: "var(--muted)" }}>
                      {pct}%
                    </span>
                    <HardwareSwitch
                      checked={stem.enabled}
                      label={`Toggle ${item.label}`}
                      title="Click to toggle · Ctrl+Click to solo/unsolo"
                      onClick={(e) => {
                        if (e.ctrlKey || e.metaKey) {
                          const unsolo = enabledCount === 1 && stem.enabled;
                          const nextStems = { ...config.stems };
                          const enabledMap: Record<string, boolean> = {};
                          for (const m of STEM_META) {
                            const val = unsolo ? true : m.key === item.key;
                            nextStems[m.key] = { ...nextStems[m.key], enabled: val };
                            enabledMap[m.key] = val;
                          }
                          onConfigChange({ ...config, stems: nextStems });
                          void api.setStemsEnabled(enabledMap).then(onConfigChange);
                          if (keystrokeState) {
                            onKeystrokeConfigUpdate({
                              ...keystrokeState.config,
                              sounds_enabled: unsolo,
                            });
                          }
                          return;
                        }
                        const nextEnabled = !stem.enabled;
                        const nextStems = {
                          ...config.stems,
                          [item.key]: { ...stem, enabled: nextEnabled },
                        };
                        onConfigChange({ ...config, stems: nextStems });
                        void api.setStem(item.key, nextEnabled, stem.volume).then(onConfigChange);
                      }}
                    />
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
                  className="lofi-slider mt-1.5 w-full"
                />
              </div>
            );
          })}

          {keystrokeState && (() => {
            const ksCfg = keystrokeState.config;
            const ksPct = Math.round(ksCfg.master_volume * 100);
            const ksSoloed = enabledCount === 1 && ksCfg.sounds_enabled;
            return (
              <div className="px-2.5 py-2" style={{ borderColor: "var(--border)" }}>
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 text-xs font-medium" style={{ color: "var(--text)" }}>
                    <span>Keystroke</span>
                    {ksSoloed && (
                      <span
                        className="rounded-[2px] px-1 py-0.5 font-mono-readout text-[9px] font-bold leading-none"
                        style={{ backgroundColor: "var(--accent)", color: "var(--on-accent)" }}
                      >
                        SOLO
                      </span>
                    )}
                  </div>

                  <div className="flex items-center gap-2">
                    <span className="font-mono-readout w-9 text-right text-xs" style={{ color: "var(--muted)" }}>
                      {ksPct}%
                    </span>
                    <HardwareSwitch
                      checked={ksCfg.sounds_enabled}
                      label="Toggle Keystroke"
                      title="Click to toggle · Ctrl+Click to solo/unsolo"
                      onClick={(e) => {
                        if (e.ctrlKey || e.metaKey) {
                          const unsolo = enabledCount === 1 && ksCfg.sounds_enabled;
                          const nextStems = { ...config.stems };
                          const enabledMap: Record<string, boolean> = {};
                          for (const m of STEM_META) {
                            nextStems[m.key] = { ...nextStems[m.key], enabled: unsolo };
                            enabledMap[m.key] = unsolo;
                          }
                          onConfigChange({ ...config, stems: nextStems });
                          void api.setStemsEnabled(enabledMap).then(onConfigChange);
                          onKeystrokeConfigUpdate({ ...ksCfg, sounds_enabled: true });
                          return;
                        }
                        onKeystrokeConfigUpdate({ ...ksCfg, sounds_enabled: !ksCfg.sounds_enabled });
                      }}
                    />
                  </div>
                </div>

                <input
                  aria-label="Keystroke volume"
                  type="range"
                  min={0}
                  max={125}
                  value={ksPct}
                  disabled={!ksCfg.sounds_enabled}
                  onChange={(e) => {
                    onKeystrokeConfigUpdate({
                      ...ksCfg,
                      master_volume: Number(e.target.value) / 100,
                    });
                  }}
                  className="lofi-slider mt-1.5 w-full"
                />
              </div>
            );
          })()}
        </div>
      </section>
    </div>
  );
};
