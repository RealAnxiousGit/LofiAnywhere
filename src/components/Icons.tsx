import React from "react";

interface IconProps {
  className?: string;
}

export const CassetteMark: React.FC<IconProps> = ({ className = "w-4 h-4" }) => (
  <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
    <rect x="2.5" y="5" width="19" height="14" rx="2.5" stroke="currentColor" strokeWidth="1.75" />
    <rect x="6" y="8.5" width="12" height="5" rx="1.5" stroke="currentColor" strokeWidth="1.25" opacity="0.65" />
    <circle cx="8.5" cy="11" r="1.4" fill="currentColor" />
    <circle cx="15.5" cy="11" r="1.4" fill="currentColor" />
    <path d="M6.5 19L8 16.5H16L17.5 19" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

export const PlayIcon: React.FC<IconProps> = ({ className = "w-4 h-4" }) => (
  <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
    <path d="M7.5 5.25C7.5 4.65 8.15 4.28 8.66 4.59L19.16 10.84C19.66 11.14 19.66 11.86 19.16 12.16L8.66 18.41C8.15 18.72 7.5 18.35 7.5 17.75V5.25Z" />
  </svg>
);

export const PauseIcon: React.FC<IconProps> = ({ className = "w-4 h-4" }) => (
  <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
    <rect x="6.5" y="5" width="4" height="14" rx="1" />
    <rect x="13.5" y="5" width="4" height="14" rx="1" />
  </svg>
);

export const RewindIcon: React.FC<IconProps> = ({ className = "w-4 h-4" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M11 6L4 12L11 18V6Z" fill="currentColor" />
    <path d="M20 6L13 12L20 18V6Z" fill="currentColor" />
  </svg>
);

export const NextIcon: React.FC<IconProps> = ({ className = "w-4 h-4" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M5 6L13 12L5 18V6Z" fill="currentColor" />
    <path d="M14 6L21 12L14 18V6Z" fill="currentColor" />
  </svg>
);

export const LoopIcon: React.FC<IconProps> = ({ className = "w-3.5 h-3.5" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M17 2L21 6L17 10" />
    <path d="M3 11V9A4 4 0 0 1 7 5H21" />
    <path d="M7 22L3 18L7 14" />
    <path d="M21 13V15A4 4 0 0 1 17 19H3" />
  </svg>
);

export const VibeWaveIcon: React.FC<IconProps> = ({ className = "w-3.5 h-3.5" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M2 12H5.5L8 7L11 17L14.5 9L17 14L19 12H22" />
  </svg>
);

export const PinIcon: React.FC<IconProps> = ({ className = "w-3.5 h-3.5" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M12 17V22" />
    <path d="M8.5 4.5H15.5L14.5 10.5L17.5 13.5V15H6.5V13.5L9.5 10.5L8.5 4.5Z" />
  </svg>
);

export const CloseIcon: React.FC<IconProps> = ({ className = "w-3.5 h-3.5" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" className={className} aria-hidden="true">
    <path d="M6 6L18 18M18 6L6 18" />
  </svg>
);

export const RefreshIcon: React.FC<IconProps> = ({ className = "w-3.5 h-3.5" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M20 11A8 8 0 0 0 6.2 5.4L4 7.5" />
    <path d="M4 4V7.5H7.5" />
    <path d="M4 13A8 8 0 0 0 17.8 18.6L20 16.5" />
    <path d="M20 20V16.5H16.5" />
  </svg>
);

export const CheckIcon: React.FC<IconProps> = ({ className = "w-3.5 h-3.5" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M5 12.5L9.5 17L19 7.5" />
  </svg>
);

export const DownloadIcon: React.FC<IconProps> = ({ className = "w-3.5 h-3.5" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.95" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M12 4V15" />
    <path d="M7.5 10.5L12 15L16.5 10.5" />
    <path d="M5 17.5V19A1 1 0 0 0 6 20H18A1 1 0 0 0 19 19V17.5" />
  </svg>
);


export const WallpaperEngineIcon: React.FC<IconProps> = ({ className = "w-3.5 h-3.5" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M12 2.5L20 7.1V16.9L12 21.5L4 16.9V7.1L12 2.5Z" />
    <circle cx="12" cy="12" r="3.4" />
    <path d="M12 6.5V8.6M12 15.4V17.5M6.8 9.4L8.7 10.4M15.3 13.6L17.2 14.6M17.2 9.4L15.3 10.4M8.7 13.6L6.8 14.6" />
  </svg>
);

export const PencilIcon: React.FC<IconProps> = ({ className = "w-3 h-3" }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
    <path d="M12 20H21" />
    <path d="M16.5 3.5A2.1 2.1 0 0 1 19.5 6.5L7 19L3 20L4 16L16.5 3.5Z" />
  </svg>
);
