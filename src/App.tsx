import React, { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { CassetteMark, CloseIcon, PinIcon } from "./components/Icons";
import { MixerTab } from "./components/MixerTab";
import { PlayTab } from "./components/PlayTab";
import { SettingsTab } from "./components/SettingsTab";
import { ToneTab } from "./components/ToneTab";
import type {
  AppConfig,
  AudioDeviceList,
  AudioEngineStatus,
  PlaybackSnapshot,
} from "./types";

type MainTab = "play" | "mixer" | "tone" | "settings";

function formatTimer(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export const App: React.FC = () => {
  const isBrowserPreview = typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window);
  const urlParams = isBrowserPreview ? new URLSearchParams(window.location.search) : null;
  const initialTab = (urlParams?.get("previewTab") as MainTab | null) ?? "play";
  const initialTheme = urlParams?.get("previewTheme");

  const [tab, setTab] = useState<MainTab>(initialTab);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [playback, setPlayback] = useState<PlaybackSnapshot | null>(null);
  const [audioStatus, setAudioStatus] = useState<AudioEngineStatus | null>(null);
  const [devices, setDevices] = useState<AudioDeviceList | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [motionState, setMotionState] = useState<"open" | "closing">("open");
  const [isRecordingKey, setIsRecordingKey] = useState(false);

  // Header session focus timer
  const [timerRunning, setTimerRunning] = useState(false);
  const [secondsLeft, setSecondsLeft] = useState(25 * 60);

  const hydrateAll = useCallback(async () => {
    try {
      const payload = await api.getInitialState();
      if (initialTheme) {
        payload.config.theme = initialTheme as AppConfig["theme"];
      }
      setConfig(payload.config);
      setPlayback(payload.playback);
      setAudioStatus(payload.audio_status);
      setDevices(payload.devices);
      setLoadError(null);
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : "Unable to connect to audio engine.");
    }
  }, []);

  useEffect(() => {
    void hydrateAll();
  }, [hydrateAll]);

  useEffect(() => {
    if (!config) return;
    document.documentElement.setAttribute("data-theme", config.theme);
    if (!timerRunning) {
      setSecondsLeft(config.session_timer_mins * 60);
    }
  }, [config, timerRunning]);

  // Session timer countdown tick
  useEffect(() => {
    if (!timerRunning) return;
    const id = window.setInterval(() => {
      setSecondsLeft((prev) => {
        if (prev <= 1) {
          setTimerRunning(false);
          return (config?.session_timer_mins ?? 25) * 60;
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [timerRunning, config?.session_timer_mins]);

  // Poll playback telemetry every 450ms only while UI is mounted and visible
  useEffect(() => {
    const id = window.setInterval(() => {
      if (!document.hidden && motionState === "open") {
        void api.getPlaybackSnapshot().then(setPlayback);
      }
    }, 450);
    return () => window.clearInterval(id);
  }, [motionState]);

  // Tauri overlay enter / close animation events & tray/hotkey sync
  useEffect(() => {
    let unlistenOpen: (() => void) | undefined;
    let unlistenClose: (() => void) | undefined;
    let unlistenPlayback: (() => void) | undefined;

    void api.listenEvent<boolean>("overlay:open", () => {
      setMotionState("open");
      void hydrateAll();
    }).then((fn) => {
      unlistenOpen = fn;
    });

    void api.listenEvent<void>("overlay:request-close", () => {
      setMotionState("closing");
      window.setTimeout(() => {
        void api.hideOverlayAfterAnimation();
      }, 115);
    }).then((fn) => {
      unlistenClose = fn;
    });

    void api.listenEvent<void>("playback:changed", () => {
      void api.getInitialState().then((p) => {
        setConfig(p.config);
        setPlayback(p.playback);
      });
    }).then((fn) => {
      unlistenPlayback = fn;
    });

    return () => {
      unlistenOpen?.();
      unlistenClose?.();
      unlistenPlayback?.();
    };
  }, [hydrateAll]);

  // Escape closes overlay cleanly (unless recording a keybind)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isRecordingKey) {
        void api.requestClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isRecordingKey]);

  return (
    <div
      data-motion={motionState}
      className="deck-shell flex h-[520px] w-[360px] flex-col overflow-hidden"
    >
      {/* Draggable Compact Header */}
      <header
        data-tauri-drag-region
        className="flex h-10 shrink-0 items-center justify-between border-b px-3"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div data-tauri-drag-region className="flex items-center gap-2">
          <span style={{ color: "var(--accent)" }}>
            <CassetteMark className="h-4 w-4" />
          </span>
          <h1 data-tauri-drag-region className="text-xs font-bold tracking-tight" style={{ color: "var(--text)" }}>
            LofiAnywhere
          </h1>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => {
              if (timerRunning) {
                setTimerRunning(false);
              } else {
                setTimerRunning(true);
              }
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              setTimerRunning(false);
              setSecondsLeft((config?.session_timer_mins ?? 25) * 60);
            }}
            title="Click to start/pause session timer, right-click to reset"
            aria-label={`Session timer ${formatTimer(secondsLeft)}`}
            className="font-mono-readout rounded border px-1.5 py-0.5 text-[11px] transition-colors"
            style={{
              backgroundColor: timerRunning ? "var(--accent)" : "var(--bg)",
              borderColor: timerRunning ? "var(--accent)" : "var(--border)",
              color: timerRunning ? "var(--on-accent)" : "var(--muted)",
            }}
          >
            {formatTimer(secondsLeft)}
          </button>

          {config && (
            <button
              type="button"
              aria-pressed={config.pin_window}
              aria-label={config.pin_window ? "Unpin overlay window" : "Pin overlay window"}
              title={config.pin_window ? "Pinned (stays open)" : "Pin window"}
              onClick={() =>
                void api
                  .updateAppearance(
                    config.theme,
                    !config.pin_window,
                    config.webview_unload_secs,
                    config.session_timer_mins
                  )
                  .then(setConfig)
              }
              className="flex h-6 w-6 items-center justify-center rounded border transition-colors"
              style={{
                backgroundColor: config.pin_window ? "var(--accent)" : "var(--bg)",
                borderColor: config.pin_window ? "var(--accent)" : "var(--border)",
                color: config.pin_window ? "var(--on-accent)" : "var(--muted)",
              }}
            >
              <PinIcon className="h-3.5 w-3.5" />
            </button>
          )}

          <button
            type="button"
            aria-label="Hide overlay"
            title="Hide (Shift+Home or Esc)"
            onClick={() => void api.requestClose()}
            className="flex h-6 w-6 items-center justify-center rounded border transition-colors"
            style={{
              backgroundColor: "var(--bg)",
              borderColor: "var(--border)",
              color: "var(--muted)",
            }}
          >
            <CloseIcon className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      {/* Primary Tab Navigation */}
      <nav
        aria-label="Primary controls"
        role="tablist"
        className="grid shrink-0 grid-cols-4 border-b px-2 py-1.5"
        style={{ backgroundColor: "var(--bg)", borderColor: "var(--border)" }}
      >
        {(
          [
            ["play", "Play"],
            ["mixer", "Mixer"],
            ["tone", "Tone"],
            ["settings", "Settings"],
          ] as [MainTab, string][]
        ).map(([id, label]) => {
          const active = tab === id;
          return (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setTab(id)}
              className="rounded-md py-1 text-xs font-semibold transition-colors"
              style={{
                backgroundColor: active ? "var(--surface)" : "transparent",
                color: active ? "var(--accent)" : "var(--muted)",
              }}
            >
              {label}
            </button>
          );
        })}
      </nav>

      {/* Scrollable Main Content */}
      <main className="deck-scroll flex-1 overflow-y-auto p-3">
        {loadError ? (
          <div
            className="rounded-lg border p-3 text-xs"
            style={{ backgroundColor: "var(--surface)", borderColor: "var(--danger)", color: "var(--text)" }}
          >
            <div className="font-semibold" style={{ color: "var(--danger)" }}>
              Audio engine error
            </div>
            <p className="mt-1" style={{ color: "var(--muted)" }}>
              {loadError}
            </p>
            <button
              type="button"
              onClick={() => void hydrateAll()}
              className="mt-2.5 rounded-md px-3 py-1.5 text-xs font-semibold"
              style={{ backgroundColor: "var(--accent)", color: "var(--on-accent)" }}
            >
              Retry connection
            </button>
          </div>
        ) : !config || !playback || !audioStatus || !devices ? (
          <div
            className="rounded-lg border p-3 text-xs"
            style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)", color: "var(--muted)" }}
          >
            Loading audio engine state...
          </div>
        ) : (
          <>
            {tab === "play" && (
              <PlayTab
                config={config}
                playback={playback}
                isClosing={motionState === "closing"}
                onPlaybackChange={setPlayback}
                onHydrateAll={hydrateAll}
              />
            )}
            {tab === "mixer" && (
              <MixerTab
                config={config}
                playback={playback}
                onConfigChange={setConfig}
                onPlaybackChange={setPlayback}
              />
            )}
            {tab === "tone" && <ToneTab config={config} onConfigChange={setConfig} />}
            {tab === "settings" && (
              <SettingsTab
                config={config}
                devices={devices}
                audioStatus={audioStatus}
                onConfigChange={setConfig}
                onAudioUpdated={(cfg, status, devList) => {
                  setConfig(cfg);
                  setAudioStatus(status);
                  setDevices(devList);
                }}
                onHydrateAll={hydrateAll}
                onRecordingKeyChange={setIsRecordingKey}
              />
            )}
          </>
        )}
      </main>
    </div>
  );
};

export default App;
