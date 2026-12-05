// Fake backend for the browser preview only (see api.ts). Never used inside Tauri.
//
// The tweak table comes from mock-tweaks.json, which a Rust test generates from
// TWEAKS in src-tauri/src/tweaks.rs (`UPDATE_MOCK=1 cargo test`), so the preview
// always shows the same tweaks as the real app. It pretends to be Windows 11, so
// Windows 10-only tweaks are hidden, like `visible()` does in Rust.
// Nothing here touches a registry.
import data from "./mock-tweaks.json";
import type { AppInfo, CleanupInfo, Finding, GameStatus, GameSummary, CleanupResult, Memory, RestorePoint, RunningApp, SessionSettings, SessionStep, TweakInfo } from "./types";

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

// Game Session. gaming_apps comes from GAMING_APPS in session.rs (via mock-tweaks.json).
function gamingKind(exe: string): string | null {
  const hit = (data.gaming_apps as [string, string][]).find(([n]) => n.toLowerCase() === exe.toLowerCase());
  return hit ? hit[1] : null;
}
let sessionSettings: SessionSettings = {
  power: true, clear_memory: true, close_apps: true, reopen_apps: true, notifications: true, services: true,
  detect_games: true, auto_session: false, show_summary: true, custom_games: [],
  apps: ["OneDrive.exe", "ms-teams.exe", "Teams.exe", "Dropbox.exe", "GoogleDriveFS.exe", "Creative Cloud.exe", "PhoneExperienceHost.exe", "Widgets.exe"],
};
let running: RunningApp[] = [
  ["chrome.exe", 1350], ["ms-teams.exe", 640], ["Discord.exe", 410], ["Spotify.exe", 320],
  ["steam.exe", 260], ["Creative Cloud.exe", 230], ["OneDrive.exe", 180], ["obs64.exe", 150],
  ["PhoneExperienceHost.exe", 95], ["vgtray.exe", 20],
].map(([name, mb]) => ({ name: name as string, path: `C:\\Program Files\\${name}`, memory: (mb as number) * 1024 ** 2, gaming: gamingKind(name as string) }));
let session: { started: number; steps: SessionStep[]; closed: RunningApp[] } | null = null;

// Restore points: one from a Windows update 3 days ago. Like Windows, one per 24 hours.
const restorePoints: RestorePoint[] = [{ id: 41, created: Date.now() / 1000 - 3 * 86400, description: "Windows Modules Installer" }];

// PC Checkup: the same "problem PC" as FakeSystem in Rust. Fixes change the result.
let refreshFixed = false;
function findings(): Finding[] {
  const list: Finding[] = [
    refreshFixed
      ? { id: "refresh", status: "ok", title: "Monitors at their highest refresh rate", summary: "165 Hz", fix: null, fix_label: null }
      : { id: "refresh:1", status: "bad", title: "Monitor runs at 60 Hz instead of 165 Hz", summary: "ASUS VG27AQ (2560×1440) supports up to 165 Hz. A higher refresh rate means smoother motion and less input lag in every game", fix: { kind: "refresh", device: "\\\\.\\DISPLAY1", hz: 165 }, fix_label: "Switch to 165 Hz" },
    { id: "ram", status: "warn", title: "RAM probably runs at its default speed", summary: "32 GB DDR4 at 2133 MT/s. Gaming RAM is usually rated faster (DDR4-3200 to 3600 is common), but only runs that fast with XMP/EXPO turned on in the BIOS. Part number: F4-3600C16-16GVKC", fix: { kind: "page", page: "tips" }, fix_label: "How to turn on XMP" },
    { id: "games_hdd", status: "warn", title: "Games on a hard drive", summary: "1 game folder on D: (HDD). Games on an SSD load much faster and stutter less when streaming in new areas. Steam can move games: Properties > Installed Files > Move install folder", fix: null, fix_label: null },
    { id: "space:C", status: "warn", title: "Drive C: is almost full", summary: "38 GB free of 476 GB (8%). Windows updates and the page file need room here, and SSDs slow down when nearly full", fix: { kind: "page", page: "cleanup" }, fix_label: "Free up space" },
    { id: "gpu_driver", status: "warn", title: "GPU driver is 8 months old", summary: "NVIDIA GeForce RTX 3070, driver 32.0.15.6094. New drivers often fix bugs and improve performance in recent games", fix: { kind: "link", url: "https://www.nvidia.com/en-us/drivers/", label: "NVIDIA" }, fix_label: "Get the NVIDIA driver" },
    applied.has("game_dvr_master_off")
      ? { id: "game_dvr", status: "ok", title: "Game DVR is off", summary: "", fix: null, fix_label: null }
      : { id: "game_dvr", status: "warn", title: "Game DVR can record in the background", summary: "Windows' built-in game recording is on. If you don't use it, turning it off saves some GPU and disk work", fix: { kind: "tweak", id: "game_dvr_master_off", admin: false }, fix_label: "Turn off Game DVR" },
    applied.has("hags_on")
      ? { id: "hags", status: "ok", title: "GPU scheduling is on", summary: "", fix: null, fix_label: null }
      : { id: "hags", status: "info", title: "Hardware-accelerated GPU scheduling is off", summary: "Can lower latency on supported GPUs (GeForce 10 / Radeon RX 5000 and newer); results differ per game", fix: { kind: "tweak", id: "hags_on", admin: true }, fix_label: "Turn on" },
    { id: "power", status: "info", title: "Balanced power plan", summary: "Fine for most PCs. Ultimate Performance removes idle power saving, mainly useful on desktops", fix: { kind: "tweak", id: "ultimate_performance_plan", admin: true }, fix_label: "Use Ultimate Performance" },
    { id: "windows", status: "ok", title: "Windows 11", summary: "Build 22631", fix: null, fix_label: null },
    { id: "game_mode", status: "ok", title: "Game Mode is on", summary: "", fix: null, fix_label: null },
  ];
  const order = { bad: 0, warn: 1, info: 2, ok: 3 };
  return list.sort((a, b) => order[a.status] - order[b.status]);
}

// Game detection: fake_game(true) "starts" Counter-Strike 2, fake_game(false) ends it and
// opens the summary in a new browser window (/#summary)
const library = [
  { name: "Counter-Strike 2", dir: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Counter-Strike Global Offensive", source: "Steam" },
  { name: "Elden Ring", dir: "D:\\SteamLibrary\\steamapps\\common\\ELDEN RING", source: "Steam" },
  { name: "Cyberpunk 2077", dir: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077", source: "Steam" },
  { name: "Fortnite", dir: "E:\\Epic Games\\Fortnite", source: "Epic" },
];
let playing: { name: string; started: number } | null = null;
let lastSummary: GameSummary | null = JSON.parse(localStorage.getItem("mock-summary") ?? "null");
const gameStatus = (): GameStatus => ({ playing: playing?.name ?? null, started: playing?.started ?? 0, games: library.length + sessionSettings.custom_games.length });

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
    case "run_checkup":
      await sleep(2200);
      return findings() as T;
    case "set_refresh_rate":
      await sleep(800);
      refreshFixed = true;
      return undefined as T;
    case "revert_everything": {
      await sleep(900);
      const names = data.tweaks.filter((t) => applied.has(t.id)).map((t) => t.name);
      applied.clear();
      return { reverted: names, failed: [] } as T;
    }
    case "game_status":
      return gameStatus() as T;
    case "installed_games":
      return library as T;
    case "last_game_summary":
      return (JSON.parse(localStorage.getItem("mock-summary") ?? "null") ?? lastSummary) as T;
    case "open_game_summary":
      window.open("/#summary", "_blank", "width=460,height=540");
      return undefined as T;
    case "fake_game": {
      if (args.running) {
        playing = { name: "Counter-Strike 2", started: Date.now() / 1000 - 102 * 60 }; // pretend it ran 1 h 42 min
      } else if (playing) {
        const auto = sessionSettings.auto_session;
        lastSummary = {
          game: playing.name,
          started: playing.started,
          duration: Math.round(Date.now() / 1000 - playing.started),
          session: auto,
          apps_closed: auto ? ["ms-teams", "Creative Cloud", "OneDrive", "PhoneExperienceHost"] : [],
          ram_freed: auto ? 1.1 * 1024 ** 3 : 0,
          services_paused: auto ? ["Windows Search", "SysMain"] : [],
          restored: auto ? [{ label: "Windows Search running again", ok: true, detail: "" }, { label: "Reopened ms-teams, Creative Cloud, OneDrive", ok: true, detail: "" }, { label: "Previous power plan back", ok: true, detail: "" }] : [],
          peak_ram: 14.6 * 1024 ** 3,
          ram_total: 32 * 1024 ** 3,
          avg_cpu: 41,
        };
        localStorage.setItem("mock-summary", JSON.stringify(lastSummary)); // the summary tab reads it
        playing = null;
        if (sessionSettings.show_summary) window.open("/#summary", "_blank", "width=460,height=540");
      }
      return undefined as T;
    }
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
