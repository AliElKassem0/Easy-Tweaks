// Shapes shared between the components. They match the structs Rust sends back.

export type Page = "dashboard" | "performance" | "input" | "visual" | "windows" | "debloat" | "services" | "tips";
export type TweakPage = Exclude<Page, "dashboard" | "tips">;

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
