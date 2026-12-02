// Shapes shared between the components. They match the structs Rust sends back.

export type Page = "dashboard" | "input" | "visual" | "windows" | "debloat";

// Same shape as TweakInfo in lib.rs
export type TweakInfo = {
  id: string;
  section: string;
  name: string;
  description: string;
  applied: boolean; // Easy Tweaks turned it on
  already_set: boolean; // Windows already has it, but not from us
  effect: "now" | "explorer" | "signout"; // when the change shows up (Effect in lib.rs)
};

// Same shapes as LiveStats / SystemInfo in stats.rs
export type LiveStats = { cpu_usage: number; ram_used: number; ram_total: number };
export type SystemInfo = { cpu_name: string; cpu_threads: number; os: string };
export type TweakSummary = { applied: number; total: number }; // tweak_summary in lib.rs
