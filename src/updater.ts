// Updates, in one place. Inside Tauri on Windows this uses the official updater plugin:
// it downloads latest.json from the newest GitHub release, compares versions, downloads the
// installer, checks its signature against the public key in tauri.conf.json, installs it
// and restarts. In the browser preview everything is simulated (see the bottom).
import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { inTauri } from "./api";

export type UpdateInfo = {
  version: string; // the new version, e.g. "0.3.0"
  current: string; // the installed one
  notes: string; // release notes (Markdown, from CHANGELOG.md)
  date?: string;
  // true = this version is older than the release's "minimum_version": the update fixes
  // something important, so the app asks harder (but never blocks reverting)
  required: boolean;
  install: (onProgress: (percent: number | null) => void) => Promise<void>;
};

// Releases only contain a Windows installer, so the real check only makes sense there
export const updatesSupported = !inTauri || navigator.userAgent.includes("Windows");

const KEYS = {
  auto: "et-auto-update", // "0" = don't check at startup
  last: "et-last-version", // version the "What's new" dialog was last shown for
  pending: "et-pending-notes", // notes saved right before installing, shown after the restart
};

export const autoCheck = () => localStorage.getItem(KEYS.auto) !== "0";
export const setAutoCheck = (on: boolean) => localStorage.setItem(KEYS.auto, on ? "1" : "0");

// "0.10.0" > "0.9.3": compare number by number, not as text
export function newer(a: string, b: string) {
  const pa = a.split(".").map(Number);
  const pb = b.split(".").map(Number);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    if ((pa[i] ?? 0) !== (pb[i] ?? 0)) return (pa[i] ?? 0) > (pb[i] ?? 0);
  }
  return false;
}

export async function appVersion(): Promise<string> {
  return inTauri ? getVersion() : MOCK_CURRENT;
}

// null = up to date. Throws if the check itself failed (offline, GitHub down, ...);
// callers treat that as "unknown", never as "update required".
export async function checkForUpdate(): Promise<UpdateInfo | null> {
  if (!inTauri) return mockCheck();
  if (!updatesSupported) return null;
  const update = await check();
  if (!update) return null;
  const minimum = typeof update.rawJson.minimum_version === "string" ? update.rawJson.minimum_version : "0.0.0";
  return {
    version: update.version,
    current: update.currentVersion,
    notes: update.body ?? "",
    date: update.date,
    required: newer(minimum, update.currentVersion),
    install: async (onProgress) => {
      // Remember the notes, so "What's new" can show them after the restart, offline too
      localStorage.setItem(KEYS.pending, JSON.stringify({ version: update.version, notes: update.body ?? "" }));
      let total = 0;
      let done = 0;
      await update.downloadAndInstall((e) => {
        if (e.event === "Started") total = e.data.contentLength ?? 0;
        if (e.event === "Progress") {
          done += e.data.chunkLength;
          onProgress(total ? Math.min(100, (done / total) * 100) : null);
        }
        if (e.event === "Finished") onProgress(100);
      });
      // On Windows the installer closes the app itself; relaunch covers the other cases
      await relaunch();
    },
  };
}

// Called at startup. Returns the notes to show if the app was updated since the last start
// (null otherwise). The first start ever shows nothing.
// The result is computed once and reused: React's StrictMode runs startup effects twice in
// development, and the 2nd run would otherwise see "already seen" and hide the dialog.
let whatsNewOnce: Promise<{ version: string; notes: string } | null> | null = null;
export function whatsNew() {
  whatsNewOnce ??= computeWhatsNew();
  return whatsNewOnce;
}

async function computeWhatsNew(): Promise<{ version: string; notes: string } | null> {
  const current = await appVersion();
  const last = localStorage.getItem(KEYS.last);
  localStorage.setItem(KEYS.last, current);
  if (!last || !newer(current, last)) return null;

  const pending = JSON.parse(localStorage.getItem(KEYS.pending) ?? "null") as { version: string; notes: string } | null;
  localStorage.removeItem(KEYS.pending);
  if (pending?.version === current && pending.notes) return pending;
  // Updated by running the installer by hand: ask GitHub for this release's notes
  try {
    const res = await fetch(`https://api.github.com/repos/AliElKassem0/Easy-Tweaks/releases/tags/v${current}`);
    if (res.ok) return { version: current, notes: ((await res.json()) as { body?: string }).body ?? "" };
  } catch {
    // offline: show the dialog with a link instead of notes
  }
  return { version: current, notes: "" };
}

// ───────────── browser preview ─────────────
// Pretends 0.2.0 is installed and 0.3.0 is out. Add ?required to the URL to see the
// "update required" screen.
const MOCK_CURRENT = "0.2.0";

async function mockCheck(): Promise<UpdateInfo> {
  await new Promise((r) => setTimeout(r, 1200));
  return {
    version: "0.3.0",
    current: MOCK_CURRENT,
    date: new Date().toISOString(),
    required: location.search.includes("required"),
    notes:
      "### New\n- **Check for updates** in the new Settings page, with signed automatic updates\n- **What's new** dialog after every update\n- **Revert everything**: undo every tweak at once\n\n### Better\n- Pages are centered on big and fullscreen windows",
    install: async (onProgress) => {
      for (let p = 0; p <= 100; p += 4) {
        onProgress(p);
        await new Promise((r) => setTimeout(r, 70));
      }
      localStorage.setItem(KEYS.pending, JSON.stringify({ version: "0.3.0", notes: "(preview) This is where the release notes appear after the restart." }));
      console.log("[mock] would install 0.3.0 and restart");
    },
  };
}
