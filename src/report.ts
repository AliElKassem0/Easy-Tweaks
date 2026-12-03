// Progress of one run (a single toggle, or Apply all / Revert all), shown in the Toast.
// In its own file because a .tsx file that exports components should export only
// components, or Vite's hot reload can't update it in place.
import type { TweakInfo } from "./types";

export type Report = {
  run: number; // new number per run, so each run gets a fresh toast (and countdown)
  name?: string; // set for a single toggle: the toast shows the tweak's name
  apply: boolean; // apply (true) or revert (false)
  total: number; // how many tweaks this run changes
  done: number; // finished so far, ok or failed
  failed: number;
  explorer: number; // succeeded, shows up after an Explorer restart
  app: number; // succeeded, shows up after restarting the browser it's about
  signout: number; // succeeded, shows up after a PC restart
  finished: boolean;
};

// Adds one finished tweak (null = it failed) to the report
export function counted(r: Report, updated: TweakInfo | null): Report {
  return {
    ...r,
    done: r.done + 1,
    failed: r.failed + (updated ? 0 : 1),
    explorer: r.explorer + (updated?.effect === "explorer" ? 1 : 0),
    app: r.app + (updated?.effect === "app" ? 1 : 0),
    signout: r.signout + (updated?.effect === "signout" ? 1 : 0),
  };
}

export const plural = (n: number) => `${n} tweak${n === 1 ? "" : "s"}`;
