import { useState } from "react";
import { motion } from "motion/react";
import { call } from "../api";
import { plural, type Report } from "../report";

// The card in the bottom-right corner. While running (Apply all / Revert all): spinner + progress bar.
// When finished: check mark + summary, then it closes itself
// (the shrinking bar is a CSS animation; onAnimationEnd closes the toast,
// and hovering pauses it, so you get time to read).
// The logic is the same as before the redesign; only the look and the entrance changed.
export function Toast({ report, onClose }: { report: Report; onClose: () => void }) {
  const { name, apply, total, done, failed, explorer, app, signout, finished } = report;
  const ok = done - failed;
  const verb = apply ? "applied" : "reverted";

  // The Restart Explorer button is only offered when it's all that's left to do:
  // if some tweak needs a PC restart anyway, the button wouldn't finish the job.
  const [restart, setRestart] = useState<"idle" | "busy" | "done">("idle");
  const [restartError, setRestartError] = useState("");
  const offerExplorer = finished && failed === 0 && signout === 0 && explorer > 0;

  async function restartExplorer() {
    setRestart("busy");
    setRestartError("");
    try {
      await call("restart_explorer");
      setRestart("done");
    } catch (e) {
      setRestartError(String(e));
      setRestart("idle");
    }
  }

  let title: string;
  let sub: string;
  if (!finished) {
    title = `${apply ? "Applying" : "Reverting"} ${plural(total)}…`;
    sub = `${done} of ${total} done`;
  } else if (failed > 0) {
    title = name ? `Couldn't ${apply ? "apply" : "revert"} ${name}` : `${ok} of ${total} ${verb}`;
    sub = `See the message in ${failed === 1 ? "its card" : "their cards"}`;
  } else {
    title = name ? `${name} ${verb}` : `${plural(ok)} ${verb}`;
    sub =
      signout > 0 ? (apply ? "Please restart your PC to see the full changes" : "Please restart your PC to fully undo the changes")
      : explorer > 0 && restart !== "done" ? "Restart Explorer to see the changes now (open folders will close), or restart your PC"
      : app > 0 ? "Restart the browser to see the change"
      : "All changes are active now";
  }
  if (restartError) sub = restartError;

  const icon = !finished ? "spinner" : failed > 0 || restartError ? "warn" : "ok";
  return (
    // Springs in from the right; `layout` makes the height change smoothly when the
    // text or the Restart Explorer button appears.
    <motion.div
      layout
      className={`toast ${icon}`}
      role="status"
      aria-live="polite"
      initial={{ opacity: 0, x: 60, scale: 0.9, filter: "blur(8px)" }}
      animate={{ opacity: 1, x: 0, scale: 1, filter: "blur(0px)", transitionEnd: { filter: "none" } }}
      exit={{ opacity: 0, x: 40, scale: 0.95, filter: "blur(6px)", transition: { duration: 0.2 } }}
      transition={{ type: "spring", stiffness: 380, damping: 30 }}
    >
      <div className="toast-icon" aria-hidden="true">
        {icon === "spinner" && (
          <svg viewBox="0 0 24 24"><circle className="spin" cx="12" cy="12" r="9" /></svg>
        )}
        {icon === "ok" && (
          <svg viewBox="0 0 24 24"><path className="draw" d="M6 12.5l4 4 8-9" /></svg>
        )}
        {icon === "warn" && (
          <svg viewBox="0 0 24 24"><path className="draw" d="M12 6.5v7M12 17.5v.01" /></svg>
        )}
      </div>
      <div className="toast-text">
        <div className="toast-title">{title}</div>
        <div className="toast-sub">{sub}</div>
        {offerExplorer && restart !== "done" && (
          <button className="toast-action" onClick={restartExplorer} disabled={restart === "busy"}>
            {restart === "busy" ? "Restarting Explorer…" : "Restart Explorer"}
          </button>
        )}
      </div>
      <button className="toast-close" onClick={onClose} aria-label="Close">×</button>
      {/* key: a new element whenever the run finishes or the restart state changes,
          so the countdown starts fresh. Paused while Explorer restarts; 10 s instead
          of 5 s while the button waits for a click. */}
      {finished ? (
        <div
          key={`timer-${restart}`}
          className={restart === "busy" ? "toast-bar timer paused" : "toast-bar timer"}
          style={{ animationDuration: offerExplorer && restart === "idle" ? "10s" : "5s" }}
          onAnimationEnd={onClose}
        />
      ) : (
        <div key="progress" className="toast-bar" style={{ width: `${(done / total) * 100}%` }} />
      )}
    </motion.div>
  );
}
