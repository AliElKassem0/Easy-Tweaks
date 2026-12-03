// Fake backend for the browser preview only (see api.ts). Never used inside Tauri.
//
// The tweak table comes from mock-tweaks.json, which a Rust test generates from
// TWEAKS in src-tauri/src/tweaks.rs (`UPDATE_MOCK=1 cargo test`), so the preview
// always shows the same tweaks as the real app. It pretends to be Windows 11, so
// Windows 10-only tweaks are hidden, like `visible()` does in Rust.
// Nothing here touches a registry.
import data from "./mock-tweaks.json";
import type { AppInfo, CleanupInfo, CleanupResult, Memory, RestorePoint, RunningApp, SessionSettings, SessionStep, TweakInfo } from "./types";

type MockTweak = (typeof data.tweaks)[number];

// Some state so the preview doesn't start completely empty
const applied = new Set(["mouse_accel_off", "menu_delay_off", "keyboard_delay_min", "usb_suspend_off", "diagtrack_off"]);
// Things a fresh Windows already has (shows "Already set on this PC")
const alreadySet = new Set(["show_file_extensions", "game_mode_on", "trim_on", "remote_registry_off", "last_access_off"]);
const removed = new Set<string>(["people"]); // People isn't on Windows 11
const visible = data.tweaks.filter((x) => x.windows !== "win10"); // pretend Windows 11

const info = ({ page: _p, windows: _w, ...rest }: MockTweak): TweakInfo => ({
  ...rest,
  effect: rest.effect as TweakInfo["effect"],
  applied: applied.has(rest.id),
  already_set: !applied.has(rest.id) && alreadySet.has(rest.id),
});

const app = (a: (typeof data.apps)[number]): AppInfo => ({ ...a, installed: !removed.has(a.id) });

// Cleanup page: pretend sizes in MB, set to 0 when cleaned (until the page reloads)
const junk: Record<string, number> = {
  temp: 636, recycle_bin: 1755, update_cache: 1240, delivery_optimization: 655,
  error_reports: 3, thumbnails: 96, shader_cache: 438,
};
const memory: Memory = { total: 32 * 1024 ** 3, in_use: 11.2 * 1024 ** 3, modified: 0.3 * 1024 ** 3, cached: 17 * 1024 ** 3, free: 3.5 * 1024 ** 3 };
const cleanupInfo = (c: (typeof data.cleanups)[number]): CleanupInfo => ({
  ...c,
  bytes: (junk[c.id] ?? 0) * 1024 ** 2,
  files: junk[c.id] ? Math.ceil(junk[c.id] / 7) : 0,
  error: null,
});

// Game Session
let sessionSettings: SessionSettings = {
  power: true, clear_memory: true, close_apps: true, reopen_apps: true, notifications: true, services: true,
  apps: ["OneDrive.exe", "ms-teams.exe", "Teams.exe", "Dropbox.exe", "GoogleDriveFS.exe", "Creative Cloud.exe", "PhoneExperienceHost.exe", "Widgets.exe"],
};
let running: RunningApp[] = [
  ["chrome.exe", 1350], ["ms-teams.exe", 640], ["Discord.exe", 410], ["Spotify.exe", 320],
  ["steam.exe", 260], ["Creative Cloud.exe", 230], ["OneDrive.exe", 180], ["PhoneExperienceHost.exe", 95],
].map(([name, mb]) => ({ name: name as string, path: `C:\\Program Files\\${name}`, memory: (mb as number) * 1024 ** 2 }));
let session: { started: number; steps: SessionStep[]; closed: RunningApp[] } | null = null;

// Restore points: one from a Windows update 3 days ago. Like Windows, one per 24 hours.
const restorePoints: RestorePoint[] = [{ id: 41, created: Date.now() / 1000 - 3 * 86400, description: "Windows Modules Installer" }];

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let cpu = 18;

export async function mockInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const find = () => {
    const tweak = data.tweaks.find((x) => x.id === args.id);
    if (!tweak) throw `Unknown tweak: ${args.id}`;
    return tweak;
  };
  switch (cmd) {
    case "list_tweaks":
      await sleep(120);
      return visible.filter((x) => x.page === args.page).map(info) as T;
    case "apply_tweak": {
      await sleep(140 + Math.random() * 160);
      const tweak = find();
      applied.add(tweak.id);
      return info(tweak) as T;
    }
    case "revert_tweak": {
      await sleep(140 + Math.random() * 160);
      const tweak = find();
      applied.delete(tweak.id);
      return info(tweak) as T;
    }
    case "tweak_summary":
      return { applied: visible.filter((x) => applied.has(x.id)).length, total: visible.length } as T;
    case "list_apps":
      await sleep(300);
      return data.apps.map(app) as T;
    case "remove_app": {
      await sleep(900);
      const a = data.apps.find((x) => x.id === args.id);
      if (!a) throw `Unknown app: ${args.id}`;
      removed.add(a.id);
      return app(a) as T;
    }
    case "scan_cleanup":
      await sleep(900);
      return data.cleanups.map(cleanupInfo) as T;
    case "run_cleanup": {
      const ids = args.ids as string[];
      const results: CleanupResult[] = [];
      for (const id of ids) {
        await sleep(500 + Math.random() * 500);
        const mb = junk[id] ?? 0;
        const kept = id === "temp" ? 64 : id === "thumbnails" ? 70 : 0; // files in use / too new
        junk[id] = 0;
        results.push({ id, freed: (mb - kept) * 1024 ** 2, files: Math.ceil(mb / 7), skipped: kept ? 3 : 0, error: null });
      }
      return results as T;
    }
    case "memory_info":
      // a little movement, like a real PC
      memory.in_use += (Math.random() - 0.5) * 50 * 1024 ** 2;
      return { ...memory } as T;
    case "clear_standby": {
      await sleep(600);
      const kept = memory.cached / 12;
      memory.free += memory.cached - kept;
      memory.cached = kept;
      return { ...memory } as T;
    }
    case "session_status":
      return { settings: sessionSettings, active: session && { started: session.started, steps: session.steps } } as T;
    case "save_session_settings":
      sessionSettings = args.settings as SessionSettings;
      return undefined as T;
    case "list_running_apps":
      return [...running] as T;
    case "start_session": {
      await sleep(1600);
      const s = sessionSettings;
      const closed = s.close_apps ? running.filter((r) => s.apps.some((a) => a.toLowerCase() === r.name.toLowerCase())) : [];
      running = running.filter((r) => !closed.includes(r));
      const steps: SessionStep[] = [];
      if (s.power) steps.push({ label: "Ultimate Performance power plan", ok: true, detail: "Power saving off for CPU and disks" });
      if (s.clear_memory) steps.push({ label: "Freed 15.2 GB of cached memory", ok: true, detail: "Standby list cleared" });
      if (s.close_apps)
        steps.push(closed.length
          ? { label: `Closed ${closed.length} apps (${(closed.reduce((t, a) => t + a.memory, 0) / 1024 ** 3).toFixed(1)} GB)`, ok: true, detail: closed.map((c) => c.name.replace(".exe", "")).join(", ") }
          : { label: "No apps to close", ok: true, detail: "None of the chosen apps were running" });
      if (s.notifications) steps.push({ label: "Notifications paused", ok: true, detail: "Back on when the session ends" });
      if (s.services) steps.push({ label: "Paused Windows Search and SysMain", ok: true, detail: "No indexing or preloading while you play" });
      session = { started: Date.now() / 1000, steps, closed };
      return { settings: s, active: { started: session.started, steps } } as T;
    }
    case "end_session": {
      if (!session) throw "No session is running";
      await sleep(1200);
      const s = session;
      const steps: SessionStep[] = [];
      if (sessionSettings.services) steps.push({ label: "SysMain running again", ok: true, detail: "" }, { label: "Windows Search running again", ok: true, detail: "" });
      if (sessionSettings.notifications) steps.push({ label: "Notifications back on", ok: true, detail: "" });
      if (sessionSettings.reopen_apps && s.closed.length) {
        running = [...running, ...s.closed];
        steps.push({ label: `Reopened ${s.closed.map((c) => c.name.replace(".exe", "")).join(", ")}`, ok: true, detail: "" });
      }
      if (sessionSettings.power) steps.push({ label: "Previous power plan back", ok: true, detail: "" });
      session = null;
      return { duration: Math.round(Date.now() / 1000 - s.started), steps } as T;
    }
    case "restore_points":
      return [...restorePoints] as T;
    case "create_restore_point": {
      await sleep(2500);
      if (Date.now() / 1000 - restorePoints[0].created < 86400)
        throw "Windows didn't create a new restore point: it allows only one per 24 hours, or System Protection is off for the system drive";
      restorePoints.unshift({ id: restorePoints[0].id + 1, created: Date.now() / 1000, description: "Easy Tweaks" });
      return [...restorePoints] as T;
    }
    case "open_windows_tool":
      console.log("[mock] would open", args.tool);
      return undefined as T;
    case "open_startup_apps":
      console.log("[mock] would open Task Manager > Startup apps");
      return undefined as T;
    case "live_stats":
      // random walk, so the gauges and the history chart move like a real PC
      cpu = Math.min(96, Math.max(4, cpu + (Math.random() - 0.48) * 14));
      return { cpu_usage: cpu, ram_used: (11.2 + Math.random() * 0.4) * 1024 ** 3, ram_total: 32 * 1024 ** 3 } as T;
    case "system_info":
      return { cpu_name: "Browser preview CPU", cpu_threads: 16, os: "Windows 11 (preview data)" } as T;
    case "restart_explorer":
      await sleep(1400);
      return undefined as T;
    default:
      throw `mock: unknown command ${cmd}`;
  }
}
