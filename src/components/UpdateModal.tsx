import React from "react";
import type { UpdateInfo } from "../types";
import { CloseIcon, DownloadIcon } from "./Icons";

interface UpdateModalProps {
  update: UpdateInfo;
  updating: boolean;
  error: string | null;
  onUpdateNow: () => void;
  onClose: () => void;
}

function renderInlineMarkdown(text: string): React.ReactNode[] {
  const parts = text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g);
  return parts.map((part, idx) => {
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return (
        <strong key={idx} className="font-semibold" style={{ color: "var(--text)" }}>
          {part.slice(2, -2)}
        </strong>
      );
    }
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code
          key={idx}
          className="font-mono-readout rounded px-1 py-0.5 text-[10px]"
          style={{ backgroundColor: "var(--lcd)", color: "var(--accent)" }}
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    return <React.Fragment key={idx}>{part}</React.Fragment>;
  });
}

function renderChangelogLines(raw: string): React.ReactNode {
  const trimmed = raw.trim();
  if (!trimmed) {
    return (
      <p className="text-xs leading-relaxed" style={{ color: "var(--muted)" }}>
        View release details on GitHub.
      </p>
    );
  }

  const lines = trimmed.split(/\r?\n/);
  return (
    <div className="space-y-1.5">
      {lines.map((line, i) => {
        const s = line.trim();
        if (!s) {
          return <div key={i} className="h-1" />;
        }
        if (s.startsWith("### ")) {
          return (
            <h4
              key={i}
              className="pt-1 text-[11px] font-bold uppercase tracking-wider"
              style={{ color: "var(--accent)" }}
            >
              {renderInlineMarkdown(s.slice(4))}
            </h4>
          );
        }
        if (s.startsWith("## ") || s.startsWith("# ")) {
          const text = s.replace(/^#{1,3}\s+/, "");
          return (
            <h3 key={i} className="pt-1 text-xs font-bold" style={{ color: "var(--text)" }}>
              {renderInlineMarkdown(text)}
            </h3>
          );
        }
        if (s.startsWith("- ") || s.startsWith("* ")) {
          return (
            <div key={i} className="flex items-start gap-2 text-[11px] leading-snug" style={{ color: "var(--muted)" }}>
              <span className="mt-[5px] h-1 w-1 shrink-0 rounded-full" style={{ backgroundColor: "var(--accent)" }} />
              <span>{renderInlineMarkdown(s.slice(2))}</span>
            </div>
          );
        }
        return (
          <p key={i} className="text-[11px] leading-snug" style={{ color: "var(--muted)" }}>
            {renderInlineMarkdown(s)}
          </p>
        );
      })}
    </div>
  );
}

export const UpdateModal: React.FC<UpdateModalProps> = ({
  update,
  updating,
  error,
  onUpdateNow,
  onClose,
}) => {
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="update-modal-title"
      className="absolute inset-0 z-40 flex items-center justify-center p-3"
      style={{ backgroundColor: "rgba(8, 9, 12, 0.76)" }}
    >
      <div
        className="flex max-h-[440px] w-full flex-col overflow-hidden rounded-[6px] border shadow-2xl"
        style={{
          backgroundColor: "var(--surface)",
          borderColor: "var(--border)",
          boxShadow: "0 20px 40px rgba(0, 0, 0, 0.75)",
          textShadow: "none",
        }}
      >
        <div
          className="flex items-center justify-between border-b px-3 py-2.5"
          style={{ backgroundColor: "var(--bg)", borderColor: "var(--border)" }}
        >
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2
                id="update-modal-title"
                className="text-xs font-bold tracking-tight"
                style={{ color: "var(--text)" }}
              >
                Update Available
              </h2>
              <span
                className="font-mono-readout rounded px-1.5 py-0.5 text-[10px] font-semibold"
                style={{
                  backgroundColor: "var(--lcd)",
                  border: "1px solid var(--border)",
                  color: "var(--accent)",
                }}
              >
                v{update.current_version} -&gt; v{update.latest_version}
              </span>
            </div>
            <p className="mt-0.5 truncate text-[11px]" style={{ color: "var(--muted)" }}>
              {update.release_name}
            </p>
          </div>

          <button
            type="button"
            disabled={updating}
            aria-label="Close changelog"
            title="Close changelog"
            onClick={onClose}
            className="hw-pad flex h-7 w-7 shrink-0 items-center justify-center disabled:opacity-50"
            style={{
              backgroundColor: "var(--raised)",
              borderColor: "var(--border)",
              color: "var(--muted)",
            }}
          >
            <CloseIcon className="h-3.5 w-3.5" />
          </button>
        </div>

        <div
          className="deck-scroll min-h-[140px] flex-1 overflow-y-auto px-3 py-2.5"
          style={{ backgroundColor: "var(--bg)" }}
        >
          {renderChangelogLines(update.changelog)}
        </div>

        {(updating || error) && (
          <div
            className="border-t px-3 py-2 text-[11px] font-medium"
            style={{
              backgroundColor: "var(--lcd)",
              borderColor: "var(--border)",
              color: error ? "var(--danger)" : "var(--accent)",
            }}
          >
            {error
              ? error
              : "Downloading update... LofiAnywhere will restart automatically."}
          </div>
        )}

        <div
          className="flex items-center justify-end gap-2 border-t px-3 py-2.5"
          style={{ backgroundColor: "var(--surface)", borderColor: "var(--border)" }}
        >
          <button
            type="button"
            disabled={updating}
            onClick={onClose}
            className="hw-pad h-8 px-3 text-xs font-semibold disabled:opacity-50"
            style={{
              backgroundColor: "var(--raised)",
              borderColor: "var(--border)",
              color: "var(--muted)",
            }}
          >
            Not Now
          </button>
          <button
            type="button"
            disabled={updating}
            onClick={onUpdateNow}
            className="hw-pad flex h-8 items-center gap-1.5 px-3 text-xs font-bold disabled:opacity-60"
            style={{
              backgroundColor: "var(--accent)",
              borderColor: "var(--accent)",
              color: "var(--on-accent)",
              textShadow: "none",
            }}
          >
            <DownloadIcon className="h-3.5 w-3.5" />
            <span>{updating ? "Updating..." : "Update Now"}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
