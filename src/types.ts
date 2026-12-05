// Shapes shared between the components. They match the structs Rust sends back.

export type Page = "dashboard" | "checkup" | "session" | "performance" | "cleanup" | "input" | "visual" | "windows" | "debloat" | "services" | "tips" | "settings";
export type TweakPage = Exclude<Page, "dashboard" | "checkup" | "session" | "cleanup" | "tips" | "settings">;

// Same shape as TweakInfo in lib.rs
export type TweakInfo = {
  id: string;
  section: string;
  name: string;
  description: string;
  applied: boolean; // Easy Tweaks turned it on
  already_set: boolean; // Windows already has it, but not from us
  effect: "now" | "explorer" | "app" | "signout"; // when the change shows up (Effect in tweaks.rs)
  admin: boolean; // system-wide (HKLM, services, power plan...) instead of only this user
  warning: string | null; // shown before applying; Apply all skips these
};

// Same shape as AppInfo in lib.rs (built-in apps that can be removed)
export type AppInfo = { id: string; name: string; description: string; installed: boolean };

// Same shapes as LiveStats / SystemInfo in stats.rs
export type LiveStats = { cpu_usage: number; ram_used: number; ram_total: number };
export type SystemInfo = { cpu_name: string; cpu_threads: number; os: string };
export type TweakSummary = { applied: number; total: number }; // tweak_summary in lib.rs

// Cleanup page (cleanup.rs / lib.rs)
export type CleanupInfo = {
  id: string;
  name: string;
  description: string;
  selected: boolean; // checked by default
  bytes: number; // what cleaning would free now
  files: number;
  error: string | null;
};
export type CleanupResult = { id: string; freed: number; files: number; skipped: number; error: string | null };
// RAM lists in bytes (Memory in system.rs). cached = standby list.
export type Memory = { total: number; in_use: number; modified: number; cached: number; free: number };

// Game Session (session.rs / lib.rs)
export type SessionSettings = {
  power: boolean;
  clear_memory: boolean;
  close_apps: boolean;
  apps: string[]; // exe names
  reopen_apps: boolean;
  notifications: boolean;
  services: boolean;
  detect_games: boolean; // notice when a game starts and ends
  auto_session: boolean; // start/end a session with the game
  show_summary: boolean; // summary window after a game
  custom_games: CustomGame[];
};
export type SessionStep = { label: string; ok: boolean; detail: string };
export type SessionView = { settings: SessionSettings; active: { started: number; steps: SessionStep[] } | null };
export type SessionEnd = { duration: number; steps: SessionStep[] };
export type RunningApp = {
  name: string;
  path: string;
  memory: number;
  gaming: string | null; // "Voice chat", "Anti-cheat", ... (GAMING_APPS in session.rs)
};

// Windows restore points (RestorePoint in system.rs), newest first
export type RestorePoint = { id: number; created: number; description: string };

// PC Checkup (checkup.rs)
export type Fix =
  | { kind: "tweak"; id: string; admin: boolean }
  | { kind: "page"; page: Page }
  | { kind: "refresh"; device: string; hz: number }
  | { kind: "link"; url: string; label: string };
export type Finding = {
  id: string;
  status: "bad" | "warn" | "info" | "ok";
  title: string;
  summary: string;
  fix: Fix | null;
  fix_label: string | null;
};

// Game detection (games.rs)
export type CustomGame = { name: string; exe: string };
export type KnownGame = { name: string; dir: string; source: string };
export type GameStatus = { playing: string | null; started: number; games: number };
export type GameSummary = {
  game: string;
  started: number;
  duration: number; // seconds
  session: boolean;
  apps_closed: string[];
  ram_freed: number;
  services_paused: string[];
  restored: SessionStep[];
  peak_ram: number;
  ram_total: number;
  avg_cpu: number;
};
