import React from "react";

interface HardwareSwitchProps {
  checked: boolean;
  label: string;
  disabled?: boolean;
  title?: string;
  onClick: (e: React.MouseEvent<HTMLButtonElement>) => void;
}

export const HardwareSwitch: React.FC<HardwareSwitchProps> = ({
  checked,
  label,
  disabled,
  title,
  onClick,
}) => (
  <button
    type="button"
    role="switch"
    disabled={disabled}
    aria-checked={checked}
    aria-label={label}
    title={title}
    onClick={onClick}
    className="relative inline-flex h-[18px] w-[34px] shrink-0 items-center rounded-[3px] border transition-colors disabled:opacity-60"
    style={{
      backgroundColor: checked ? "var(--accent)" : "var(--lcd)",
      borderColor: checked ? "var(--accent)" : "var(--border)",
    }}
  >
    <span
      className="inline-block h-3 w-3 rounded-[2px] transition-transform"
      style={{
        backgroundColor: checked ? "var(--on-accent)" : "var(--muted)",
        transform: checked ? "translateX(17px)" : "translateX(2px)",
      }}
    />
  </button>
);
