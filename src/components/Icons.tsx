// Small inline SVG icons (no icon library needed). They draw with `currentColor`,
// so CSS decides their color, glow included.
import type { ReactNode } from "react";

function Icon({ children, size = 22 }: { children: ReactNode; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export const GaugeIcon = () => (
  <Icon>
    <path d="M4.5 17a8.5 8.5 0 1 1 15 0" />
    <path d="M12 13.5l4-5" />
    <circle cx="12" cy="14" r="1.4" />
  </Icon>
);

export const MouseIcon = () => (
  <Icon>
    <rect x="6.5" y="3" width="11" height="18" rx="5.5" />
    <path d="M12 7v3.5" />
  </Icon>
);

export const EyeIcon = () => (
  <Icon>
    <path d="M2.5 12s3.5-6.5 9.5-6.5S21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z" />
    <circle cx="12" cy="12" r="2.8" />
  </Icon>
);

export const WindowsIcon = () => (
  <Icon>
    <rect x="3.5" y="3.5" width="7.5" height="7.5" rx="1.2" />
    <rect x="13" y="3.5" width="7.5" height="7.5" rx="1.2" />
    <rect x="3.5" y="13" width="7.5" height="7.5" rx="1.2" />
    <rect x="13" y="13" width="7.5" height="7.5" rx="1.2" />
  </Icon>
);

export const ShieldIcon = ({ size = 22 }: { size?: number }) => (
  <Icon size={size}>
    <path d="M12 3l7.5 3v5.5c0 4.5-3.2 8.2-7.5 9.5-4.3-1.3-7.5-5-7.5-9.5V6z" />
    <path d="M9 12l2.2 2.2L15.5 10" />
  </Icon>
);

export const BoltIcon = ({ size = 14 }: { size?: number }) => (
  <Icon size={size}>
    <path d="M13 2.5L4.5 13.5H12l-1 8 8.5-11H12z" />
  </Icon>
);

export const RefreshIcon = ({ size = 14 }: { size?: number }) => (
  <Icon size={size}>
    <path d="M20 11a8 8 0 0 0-14.5-4.5L4 8" />
    <path d="M4 3.5V8h4.5" />
    <path d="M4 13a8 8 0 0 0 14.5 4.5L20 16" />
    <path d="M20 20.5V16h-4.5" />
  </Icon>
);

export const PowerIcon = ({ size = 14 }: { size?: number }) => (
  <Icon size={size}>
    <path d="M12 3v8" />
    <path d="M6.3 6.8a8 8 0 1 0 11.4 0" />
  </Icon>
);

export const ChipIcon = ({ size = 16 }: { size?: number }) => (
  <Icon size={size}>
    <rect x="6" y="6" width="12" height="12" rx="2" />
    <path d="M9 2.5V6M15 2.5V6M9 18v3.5M15 18v3.5M2.5 9H6M2.5 15H6M18 9h3.5M18 15h3.5" />
  </Icon>
);

export const ThreadsIcon = ({ size = 16 }: { size?: number }) => (
  <Icon size={size}>
    <path d="M4 7h16M4 12h16M4 17h16" />
  </Icon>
);

export const WarnIcon = ({ size = 11 }: { size?: number }) => (
  <Icon size={size}>
    <path d="M12 3.5 22 20.5H2z" />
    <path d="M12 10v4.5M12 17.5v.01" />
  </Icon>
);

export const RocketIcon = () => (
  <Icon>
    <path d="M12 15.5 8.5 12c1.5-4.5 4.5-8 11-8.5-.5 6.5-4 9.5-8.5 11z" />
    <path d="M8.5 12 5 12.5l-2 3 4 .5M12 15.5l-.5 3.5-3 2-.5-4" />
    <circle cx="15" cy="9" r="1.5" />
  </Icon>
);

export const CogIcon = () => (
  <Icon>
    <circle cx="12" cy="12" r="3" />
    <path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1" />
  </Icon>
);

export const BulbIcon = () => (
  <Icon>
    <path d="M9 18h6M10 21h4" />
    <path d="M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3z" />
  </Icon>
);

export const TrashIcon = ({ size = 14 }: { size?: number }) => (
  <Icon size={size}>
    <path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" />
  </Icon>
);

export const ExternalIcon = ({ size = 14 }: { size?: number }) => (
  <Icon size={size}>
    <path d="M14 4h6v6M20 4l-9 9M18 14v6H4V6h6" />
  </Icon>
);

export const BroomIcon = () => (
  <Icon>
    <path d="M14.5 3.5 11 10" />
    <path d="M7.5 10.5h7l2 3.5-1 6.5H6.5l-1-6.5z" />
    <path d="M9 14.5v6M12 14.5v6M15 14.5v6" />
  </Icon>
);

export const GamepadIcon = () => (
  <Icon>
    <path d="M7 7.5h10a5 5 0 0 1 4.8 6.3l-.9 3.2a2.5 2.5 0 0 1-4.2 1.1L14.5 16h-5l-2.2 2.1a2.5 2.5 0 0 1-4.2-1.1l-.9-3.2A5 5 0 0 1 7 7.5z" />
    <path d="M8 10.5v3M6.5 12h3" />
    <circle cx="15.5" cy="11" r=".8" />
    <circle cx="17.5" cy="13" r=".8" />
  </Icon>
);

export const PulseIcon = () => (
  <Icon>
    <path d="M3 12h4l2.5-6 4 12 2.5-6H21" />
  </Icon>
);

export const GearIcon = () => (
  <Icon>
    <path d="M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z" />
    <path d="M19.4 13.5a7.6 7.6 0 0 0 0-3l2-1.6-2-3.4-2.4 1a7.4 7.4 0 0 0-2.6-1.5L14 2.5h-4l-.4 2.5A7.4 7.4 0 0 0 7 6.5l-2.4-1-2 3.4 2 1.6a7.6 7.6 0 0 0 0 3l-2 1.6 2 3.4 2.4-1a7.4 7.4 0 0 0 2.6 1.5l.4 2.5h4l.4-2.5a7.4 7.4 0 0 0 2.6-1.5l2.4 1 2-3.4z" />
  </Icon>
);
