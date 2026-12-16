import React, { useCallback, useEffect, useRef, useState } from "react";
import { api } from "./api";
import { CassetteMark, CloseIcon, DownloadIcon, PinIcon, VibeWaveIcon } from "./components/Icons";
import { MixerTab } from "./components/MixerTab";
import { PlayTab } from "./components/PlayTab";
import { SettingsTab } from "./components/SettingsTab";
import { ToneTab } from "./components/ToneTab";
import { UpdateModal } from "./components/UpdateModal";
import type {
  AppConfig,
  AudioDeviceList,
  AudioEngineStatus,
  PlaybackSnapshot,
  UpdateInfo,
} from "./types";

type MainTab = "play" | "mixer" | "tone" | "settings";

function formatElapsed(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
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

  const [vibeActive, setVibeActive] = useState(false);
  const [vibeBusy, setVibeBusy] = useState(false);
  const [isRecordingSession, setIsRecordingSession] = useState(false);
  const [countInWaiting, setCountInWaiting] = useState(false);
  const [countInBeat, setCountInBeat] = useState<number | null>(null);
  const [recordingSecs, setRecordingSecs] = useState(0);
  const [isExporting, setIsExporting] = useState(false);
  const [savedBannerPath, setSavedBannerPath] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);

  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [showUpdateModal, setShowUpdateModal] = useState(false);
  const [updating, setUpdating] = useState(false);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const autoOpenedUpdateRef = useRef(false);

  const applyUpdateNotice = useCallback((info: UpdateInfo | null) => {
    if (!info) return;
    setUpdateInfo(info);
    if (!autoOpenedUpdateRef.current) {
      autoOpenedUpdateRef.current = true;
      setShowUpdateModal(true);
    }
  }, []);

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
      setVibeActive(payload.vibe_active);
      setIsRecordingSession(payload.recording);
      setCountInWaiting(payload.count_in_waiting);
      setCountInBeat(payload.count_in_beat);
      setRecordingSecs(payload.recording_secs);
      setLoadError(null);
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : "Unable to connect to audio engine.");
    }
  }, [initialTheme]);

  useEffect(() => {
    void hydrateAll();
    void api.getUpdateStatus().then(applyUpdateNotice);
  }, [hydrateAll, applyUpdateNotice]);

  useEffect(() => {
    if (!config) return;
    document.documentElement.setAttribute("data-theme", config.theme);
    document.documentElement.setAttribute("data-glass", config.glass_window ? "true" : "false");
  }, [config]);

  // Fast 100ms poll during bar-synced count-in, 500ms elapsed timer tick while recording
  const isCountingIn = countInWaiting || countInBeat !== null;
  useEffect(() => {
    if (!isRecordingSession && !isCountingIn) return;
    const intervalMs = isCountingIn ? 95 : 500;
    const id = window.setInterval(() => {
      if (isBrowserPreview) {
        if (isRecordingSession) setRecordingSecs((s) => s + 1);
      } else {
        void api.getRecordingStatus().then((st) => {
          setIsRecordingSession(st.recording);
          setCountInWaiting(st.count_in_waiting);
          setCountInBeat(st.count_in_beat);
          setRecordingSecs(st.elapsed_secs);
        });
      }
    }, intervalMs);
    return () => window.clearInterval(id);
  }, [isRecordingSession, isCountingIn, isBrowserPreview]);

  // Poll playback telemetry every 450ms only while UI is mounted and visible
  useEffect(() => {
    const id = window.setInterval(() => {
      if (!document.hidden && motionState === "open") {
        void api.getPlaybackSnapshot().then(setPlayback);
      }
    }, 450);
    return () => window.clearInterval(id);
  }, [motionState]);

  useEffect(() => {
    let unlistenOpen: (() => void) | undefined;
    let unlistenClose: (() => void) | undefined;
    let unlistenPlayback: (() => void) | undefined;
    let unlistenConfig: (() => void) | undefined;
    let unlistenSaved: (() => void) | undefined;
    let unlistenDevice: (() => void) | undefined;
    let unlistenUpdate: (() => void) | undefined;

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
      void hydrateAll();
    }).then((fn) => {
      unlistenPlayback = fn;
    });

    void api.listenEvent<void>("config:changed", () => {
      void hydrateAll();
    }).then((fn) => {
      unlistenConfig = fn;
    });

    void api.listenEvent<string>("session:saved", (path) => {
      setSavedBannerPath(path);
      window.setTimeout(() => setSavedBannerPath(null), 6500);
    }).then((fn) => {
      unlistenSaved = fn;
    });

    void api.listenEvent<void>("audio:device-changed", () => {
      void hydrateAll();
    }).then((fn) => {
      unlistenDevice = fn;
    });

    void api.listenEvent<UpdateInfo>("app:update-available", (info) => {
      applyUpdateNotice(info);
    }).then((fn) => {
      unlistenUpdate = fn;
    });

    return () => {
      unlistenOpen?.();
      unlistenClose?.();
      unlistenPlayback?.();
      unlistenConfig?.();
      unlistenSaved?.();
      unlistenDevice?.();
      unlistenUpdate?.();
    };
  }, [hydrateAll, applyUpdateNotice]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isRecordingKey) {
        if (showUpdateModal) {
          if (!updating) setShowUpdateModal(false);
          return;
        }
        if (vibeActive && config?.vibe.layer === "screensaver") {
          void api.exitScreensaver();
        } else {
          void api.requestClose();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isRecordingKey, showUpdateModal, updating, vibeActive, config?.vibe.layer]);

  const handleToggleRecord = async () => {
    if (isExporting) return;
    setExportError(null);

    if (isCountingIn) {
      try {
        const st = await api.cancelRecordingCountIn();
        setIsRecordingSession(st.recording);
        setCountInWaiting(st.count_in_waiting);
        setCountInBeat(st.count_in_beat);
        setRecordingSecs(0);
      } catch (err) {
        setExportError(err instanceof Error ? err.message : "Could not cancel count-in.");
      }
      return;
    }

    if (!isRecordingSession) {
      try {
        const st = await api.startSessionRecording();
        setIsRecordingSession(st.recording);
        setCountInWaiting(st.count_in_waiting);
        setCountInBeat(st.count_in_beat);
        setRecordingSecs(st.elapsed_secs);
      } catch (err) {
        setExportError(err instanceof Error ? err.message : "Could not start session recording.");
      }
      return;
    }

    // Stop recording and either save directly or open the OS Save dialog when enabled
    try {
      setIsRecordingSession(false);
      const prepared = await api.prepareSessionExport();
      let targetPath: string | null = prepared.suggested_path;

      if (prepared.ask_where_to_save) {
        targetPath = await api.pickSaveSessionPath(prepared.suggested_path);
        if (!targetPath) {
          await api.cancelSessionExport();
          setRecordingSecs(0);
          return;
        }
      }

      setIsExporting(true);
      const saved = await api.finishSessionExport(targetPath);
      setRecordingSecs(0);
      setSavedBannerPath(saved);
      window.setTimeout(() => setSavedBannerPath(null), 6500);
    } catch (err) {
      setExportError(err instanceof Error ? err.message : "Failed to export session audio.");
    } finally {
      setIsExporting(false);
    }
  };

  const handleToggleVibe = async () => {
    if (vibeBusy) return;
    setVibeBusy(true);
    setExportError(null);
    try {
      const active = await api.toggleVibe(!vibeActive);
      setVibeActive(active);
    } catch (err) {
      setExportError(err instanceof Error ? err.message : "Failed to toggle Vibe Mode.");
    } finally {
      setVibeBusy(false);
    }
  };

  const handleInstallUpdate = async () => {
    if (updating || !updateInfo) return;
    setShowUpdateModal(true);
    setUpdateError(null);
    setUpdating(true);
    try {
      await api.installUpdate();
    } catch (err) {
      setUpdateError(err instanceof Error ? err.message : "Failed to download and install update.");
      setUpdating(false);
    }
  };

  return (
    <div
      data-motion={motionState}
      className="deck-shell relative flex h-[532px] w-[360px] flex-col overflow-hidden"
    >
      {/* Tactile Hardware Chassis Header */}
      <header
        data-tauri-drag-region
        className="flex h-[48px] shrink-0 items-center justify-between border-b px-2.5"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
      >
        <div data-tauri-drag-region className="flex items-center gap-1.5">
          <span style={{ color: "var(--accent)" }}>
            <CassetteMark className="h-4 w-4" />
          </span>
          <h1 data-tauri-drag-region className="text-xs font-bold tracking-tight" style={{ color: "var(--text)" }}>
            LofiAnywhere
          </h1>
        </div>

        <div className="flex items-center gap-1">
          {/* Vibe Mode Toggle */}
          <button
            type="button"
            disabled={vibeBusy}
            aria-pressed={vibeActive}
            aria-label={vibeActive ? "Disable Vibe Mode" : "Enable Vibe Mode"}
            title="Toggle Vibe Mode overlay"
            onClick={() => void handleToggleVibe()}
            className="hw-pad flex h-7 items-center gap-1 px-1.5 text-[11px] font-semibold disabled:opacity-60"
            style={{
              backgroundColor: vibeActive ? "var(--accent)" : "var(--raised)",
              borderColor: vibeActive ? "var(--accent)" : "var(--border)",
              color: vibeActive ? "var(--on-accent)" : "var(--text)",
            }}
          >
            <VibeWaveIcon className="h-3.5 w-3.5" />
            <span>Vibe</span>
          </button>

          {/* Auto-Updater button (shown only when a newer GitHub release is available) */}
          {updateInfo && (
            <button
              type="button"
              disabled={updating}
              aria-label={`Update to v${updateInfo.latest_version}`}
              title={`Install update v${updateInfo.latest_version}`}
              onClick={() => void handleInstallUpdate()}
              className="hw-pad flex h-7 items-center gap-1 px-1.5 text-[11px] font-semibold disabled:opacity-60"
              style={{
                backgroundColor: "var(--lcd)",
                borderColor: "var(--accent)",
                color: "var(--accent)",
              }}
            >
              <DownloadIcon className="h-3.5 w-3.5" />
              <span>Update</span>
            </button>
          )}

          {/* Session Recorder */}
          <button
            type="button"
            disabled={isExporting}
            onClick={() => void handleToggleRecord()}
            title={
              isCountingIn
                ? "Counting in... Click to cancel"
                : isRecordingSession
                  ? "Stop & export session"
                  : "Record Session"
            }
            aria-label={
              isCountingIn
                ? "Cancel recording count-in"
                : isRecordingSession
                  ? "Stop recording session"
                  : "Record Session"
            }
            className="hw-pad flex h-7 min-w-[28px] flex-col items-center justify-center px-1"
            style={{
              backgroundColor: isRecordingSession ? "#D9383E" : isCountingIn ? "var(--lcd)" : "var(--raised)",
              borderColor: isRecordingSession ? "#F2635F" : isCountingIn ? "var(--accent)" : "var(--border)",
              color: isRecordingSession ? "#FFFFFF" : isCountingIn ? "var(--accent)" : "var(--text)",
            }}
          >
            {isCountingIn ? (
              <span className="font-mono-readout text-xs font-bold leading-none">
                {countInBeat !== null ? countInBeat : "..."}
              </span>
            ) : isRecordingSession ? (
              <>
                <span className="inline-block h-2 w-2 rounded-[1px] bg-white" aria-hidden="true" />
                <span className="font-mono-readout mt-0.5 text-[9px] leading-none text-white">
                  {formatElapsed(recordingSecs)}
                </span>
              </>
            ) : isExporting ? (
              <span className="font-mono-readout text-[10px] leading-none" style={{ color: "var(--accent)" }}>
                Save
              </span>
            ) : (
              <span
                className="inline-block h-2.5 w-2.5 rounded-full"
                style={{ backgroundColor: "#E5484D" }}
                aria-hidden="true"
              />
            )}
          </button>

          {config && (
            <button
              type="button"
              aria-pressed={config.pin_window}
              aria-label={config.pin_window ? "Unpin overlay window" : "Pin overlay window"}
              title={config.pin_window ? "Pinned" : "Pin window"}
              onClick={() =>
                void api
                  .updateAppearance(
                    config.theme,
                    !config.pin_window,
                    config.webview_unload_secs,
                    config.glass_window
                  )
                  .then(setConfig)
              }
              className="hw-pad flex h-7 w-7 items-center justify-center"
              style={{
                backgroundColor: config.pin_window ? "var(--accent)" : "var(--raised)",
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
            title="Minimize to tray (Shift+Home or Esc)"
            onClick={() => void api.requestClose()}
            className="hw-pad flex h-7 w-7 items-center justify-center"
            style={{
              backgroundColor: "var(--raised)",
              borderColor: "var(--border)",
              color: "var(--muted)",
            }}
          >
            <CloseIcon className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      {/* Hardware Underline Tab Selector */}
      <nav
        aria-label="Primary controls"
        role="tablist"
        className="grid shrink-0 grid-cols-4 border-b"
        style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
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
              className="border-b-2 py-2 text-xs font-semibold transition-colors"
              style={{
                borderBottomColor: active ? "var(--accent)" : "transparent",
                backgroundColor: active ? "var(--bg)" : "transparent",
                color: active ? "var(--text)" : "var(--muted)",
              }}
            >
              {label}
            </button>
          );
        })}
      </nav>

      {/* Clickable Saved Session Confirmation or Export Error */}
      {savedBannerPath && (
        <button
          type="button"
          onClick={() => void api.revealInExplorer(savedBannerPath)}
          className="mx-3 mt-2 rounded-md border px-2.5 py-1.5 text-left text-[11px] font-medium transition-opacity hover:opacity-90"
          style={{
            backgroundColor: "var(--surface)",
            borderColor: "var(--accent)",
            color: "var(--text)",
          }}
        >
          <span className="block truncate">Saved to {savedBannerPath}</span>
          <span className="text-[10px]" style={{ color: "var(--accent)" }}>
            Click to highlight file in Explorer
          </span>
        </button>
      )}
      {exportError && (
        <div
          className="mx-3 mt-2 rounded-md border px-2.5 py-1.5 text-[11px]"
          style={{
            backgroundColor: "var(--surface)",
            borderColor: "var(--danger)",
            color: "var(--danger)",
          }}
        >
          {exportError}
        </div>
      )}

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
                vibeActive={vibeActive}
                onConfigChange={setConfig}
                onVibeChange={setVibeActive}
                onAudioUpdated={(cfg, status, devList) => {
                  setConfig(cfg);
                  setAudioStatus(status);
                  setDevices(devList);
                }}
                onRecordingKeyChange={setIsRecordingKey}
              />
            )}
          </>
        )}
      </main>

      {showUpdateModal && updateInfo && (
        <UpdateModal
          update={updateInfo}
          updating={updating}
          error={updateError}
          onUpdateNow={() => void handleInstallUpdate()}
          onClose={() => {
            if (!updating) setShowUpdateModal(false);
          }}
        />
      )}
    </div>
  );
};

export default App;
