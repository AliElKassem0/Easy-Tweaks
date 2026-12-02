// Fake backend for the browser preview only (see api.ts). Never used inside Tauri.
//
// The tweak table comes from mock-tweaks.json, which a Rust test generates from
// TWEAKS in src-tauri/src/tweaks.rs (`UPDATE_MOCK=1 cargo test`), so the preview
// always shows the same tweaks as the real app. It pretends to be Windows 11, so
// Windows 10-only tweaks are hidden, like `visible()` does in Rust.
// Nothing here touches a registry.
import data from "./mock-tweaks.json";
import type { AppInfo, TweakInfo } from "./types";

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
