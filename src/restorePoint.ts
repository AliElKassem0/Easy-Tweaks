import { call } from "./api";
import type { Ask } from "./components/Confirm";
import type { RestorePoint } from "./types";

// "When was this?" for a Unix time in seconds: "today at 01:38", "yesterday", "3 days ago"
export function ago(unix: number) {
  const date = new Date(unix * 1000);
  const days = Math.floor((Date.now() - date.getTime()) / 86_400_000);
  const time = date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  if (days <= 0 && date.getDate() === new Date().getDate()) return `today at ${time}`;
  if (days <= 1) return `yesterday at ${time}`;
  return `${days} days ago`;
}

// Asked at most once per app start (a plain module variable lives as long as the page)
let asked = false;

// Before the first system-wide tweak: if there's no restore point from the last 24 hours,
// offer to make one. Returns false only if you decide not to apply after all.
// `status` shows a message while the (slow) restore point is created.
export async function ensureRestorePoint(
  ask: (a: Ask) => Promise<boolean>,
  status: (text: string | null) => void,
): Promise<boolean> {
  if (asked) return true;
  asked = true;
  const points = await call<RestorePoint[]>("restore_points").catch(() => [] as RestorePoint[]);
  if (points[0] && Date.now() / 1000 - points[0].created < 24 * 3600) return true; // recent one exists

  const create = await ask({
    title: "Create a restore point first?",
    body: `Recommended before system-wide changes: Windows can then go back to this moment if anything goes wrong. Takes up to a minute. ${points[0] ? `Your last one is from ${ago(points[0].created)}.` : "This PC has no restore point yet."}`,
    confirm: "Create restore point",
    cancel: "Skip",
  });
  if (!create) return true;

  status("Creating a restore point… this can take a minute");
  try {
    await call<RestorePoint[]>("create_restore_point");
    status(null);
    return true;
  } catch (e) {
    status(null);
    return ask({ title: "No restore point was created", body: `${e}. Apply the tweak anyway?`, confirm: "Apply anyway" });
  }
}
