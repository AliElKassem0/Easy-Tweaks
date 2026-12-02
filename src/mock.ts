// Fake backend for the browser preview only (see api.ts). Never used inside Tauri.
//
// It copies the tweak table from lib.rs (id, page, section, name, description,
// effect, windows) and pretends to be Windows 11, so the Windows 10-only tweak is
// hidden, like `visible()` does in Rust. Nothing here touches a registry.
// If you add a tweak in lib.rs, the real app shows it right away; add it here
// only if you want to see it in the browser preview too.
import type { TweakInfo } from "./types";

type MockTweak = Omit<TweakInfo, "applied" | "already_set"> & {
  page: string;
  windows: "any" | "win10" | "win11";
};

const t = (
  id: string, page: string, section: string, name: string, description: string,
  effect: TweakInfo["effect"], windows: MockTweak["windows"] = "any",
): MockTweak => ({ id, page, section, name, description, effect, windows });

const TWEAKS: MockTweak[] = [
  t("mouse_accel_off", "input", "Mouse", "Disable Mouse Acceleration", "Linear 1:1 cursor movement (turns off \"Enhance pointer precision\")", "now"),
  t("mouse_hover_fast", "input", "Mouse", "Faster Hover Detection", "Apps that react to the cursor resting on something do so after 100 ms instead of 400 ms", "now"),
  t("sticky_keys_shortcut_off", "input", "Keyboard", "Disable Sticky Keys Shortcut", "Pressing Shift 5 times no longer opens the Sticky Keys popup", "now"),
  t("filter_keys_shortcut_off", "input", "Keyboard", "Disable Filter Keys Shortcut", "Holding right Shift for 8 seconds no longer turns on Filter Keys", "now"),
  t("toggle_keys_shortcut_off", "input", "Keyboard", "Disable Toggle Keys Shortcut", "Holding Num Lock for 5 seconds no longer turns on Toggle Keys", "now"),
  t("narrator_hotkey_off", "input", "Keyboard", "Disable Narrator Shortcut", "Win + Ctrl + Enter no longer starts Narrator by accident", "signout"),
  t("keyboard_delay_min", "input", "Keyboard", "Shortest Key Repeat Delay", "A held key starts repeating after ~250 ms instead of ~500 ms", "now"),
  t("window_animations_off", "visual", "Effects", "Disable Window Animations", "Windows minimize and maximize instantly, without the zoom animation", "now"),
  t("transparency_off", "visual", "Effects", "Disable Transparency", "Taskbar, Start and Settings use solid colors instead of see-through blur", "signout"),
  t("aero_peek_off", "visual", "Effects", "Disable Peek", "Hovering the far corner of the taskbar no longer makes all windows see-through", "explorer"),
  t("menu_delay_off", "visual", "Speed", "Instant Menus", "Submenus open immediately instead of after a 400 ms hover delay", "now"),
  t("startup_delay_off", "visual", "Speed", "Remove Startup App Delay", "Startup apps launch right after sign-in instead of after Windows' built-in delay", "signout"),
  t("taskbar_search_off", "windows", "Taskbar", "Hide Taskbar Search", "Removes the search box from the taskbar. Press Win and type to search, as before", "explorer"),
  t("task_view_button_off", "windows", "Taskbar", "Hide Task View Button", "Removes the Task View button from the taskbar. Win + Tab still works", "explorer"),
  t("show_file_extensions", "windows", "File Explorer", "Show File Extensions", "File Explorer shows .exe, .txt, etc., so files like photo.jpg.exe are easy to spot", "explorer"),
  t("show_hidden_files", "windows", "File Explorer", "Show Hidden Files", "File Explorer shows hidden files and folders, like AppData", "explorer"),
  t("snap_assist_off", "windows", "Windows", "Disable Snap Assist", "Snapping a window to a side no longer suggests windows to fill the other side", "explorer"),
  t("aero_shake_off", "windows", "Windows", "Disable Shake to Minimize", "Shaking a window by its title bar no longer minimizes all others (already off by default on Windows 11)", "explorer"),
  t("recent_files_off", "windows", "Activity history", "Don't Track Recent Files", "Start, Jump Lists and File Explorer stop listing recently opened files", "signout"),
  t("app_tracking_off", "windows", "Activity history", "Don't Track App Launches", "Windows stops counting which apps you open, so Start shows no \"Most used\" list", "signout"),
  t("start_suggestions_off", "debloat", "Suggestions & ads", "Disable App Suggestions in Start", "Start no longer shows promoted apps from the Microsoft Store (Windows 10)", "signout", "win10"),
  t("start_recommendations_off", "debloat", "Suggestions & ads", "Disable Start Recommendations", "Start no longer recommends tips, shortcuts and new apps (Windows 11)", "signout", "win11"),
  t("settings_suggestions_off", "debloat", "Suggestions & ads", "Disable Suggestions in Settings", "The Settings app no longer shows suggested content", "signout"),
  t("windows_tips_off", "debloat", "Suggestions & ads", "Disable Tips Notifications", "No more \"tips and suggestions\" notifications while using Windows", "signout"),
  t("lock_screen_tips_off", "debloat", "Suggestions & ads", "Disable Lock Screen Tips", "The lock screen no longer shows fun facts, tips and promotions", "signout"),
  t("silent_installs_off", "debloat", "Suggestions & ads", "Stop Silent App Installs", "Windows stops installing suggested apps in the background (doesn't remove ones already installed)", "signout"),
  t("bing_search_off", "debloat", "Suggestions & ads", "Disable Web Results in Start Search", "Start menu search shows only local results, no Bing web results (mainly Windows 10; newer Windows 11 builds may ignore it)", "signout"),
  t("advertising_id_off", "debloat", "Privacy", "Disable Advertising ID", "Apps can no longer use your advertising ID to show personalized ads", "signout"),
  t("tailored_experiences_off", "debloat", "Privacy", "Disable Tailored Experiences", "Microsoft stops using your diagnostic data for personalized tips and ads", "signout"),
  t("feedback_prompts_off", "debloat", "Privacy", "Disable Feedback Prompts", "Windows stops asking you for feedback (Feedback frequency: Never)", "signout"),
  t("game_dvr_master_off", "debloat", "Xbox Game Bar", "Disable Game DVR", "Turns off Game DVR, Windows' built-in game recording", "signout"),
  t("game_dvr_off", "debloat", "Xbox Game Bar", "Disable Game Bar Capture", "Turns off recording clips and screenshots with Xbox Game Bar", "signout"),
  t("game_bar_tips_off", "debloat", "Xbox Game Bar", "Disable Game Bar Tips", "Game Bar no longer shows its tips panel when it opens", "signout"),
];

// Some state so the preview doesn't start completely empty
const applied = new Set(["mouse_accel_off", "menu_delay_off", "keyboard_delay_min"]);
const alreadySet = new Set(["show_file_extensions"]);
const visible = TWEAKS.filter((x) => x.windows !== "win10"); // pretend Windows 11

const info = ({ page: _p, windows: _w, ...rest }: MockTweak): TweakInfo => ({
  ...rest,
  applied: applied.has(rest.id),
  already_set: !applied.has(rest.id) && alreadySet.has(rest.id),
});

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let cpu = 18;

export async function mockInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const find = () => {
    const tweak = TWEAKS.find((x) => x.id === args.id);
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
