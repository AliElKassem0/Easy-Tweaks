import { useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { call, openLink } from "../api";
import type { UpdateInfo } from "../updater";
import { ReleaseNotes } from "./ReleaseNotes";

const RELEASES = "https://github.com/AliElKassem0/Easy-Tweaks/releases";

export type RevertReport = { reverted: string[]; failed: [string, string][] };

// Download + install with a progress bar. Used on the Settings page and the required screen.
export function InstallButton({ update }: { update: UpdateInfo }) {
  const [progress, setProgress] = useState<number | null | undefined>(undefined); // undefined = not started
  const [error, setError] = useState("");

  async function go() {
    setError("");
    setProgress(0);
    try {
      await update.install(setProgress);
    } catch (e) {
      setError(String(e));
      setProgress(undefined);
    }
  }

  const busy = progress !== undefined;
  return (
    <div className="install">
      <button className={busy ? "btn-primary running install-btn" : "btn-primary install-btn"} onClick={go} disabled={busy}>
        <span className="btn-fill" style={{ transform: `scaleX(${(progress ?? 0) / 100})` }} aria-hidden="true" />
        <span className="btn-text">
          {!busy ? `Update to v${update.version}` : progress === 100 ? "Installing… the app restarts" : progress === null ? "Downloading…" : `Downloading ${Math.round(progress)}%`}
        </span>
      </button>
      {error && <p className="error-text install-error">{error}</p>}
    </div>
  );
}

// Small glowing pill in the top-right corner when an update is out
export function UpdatePill({ update, onOpen }: { update: UpdateInfo | null; onOpen: () => void }) {
  return createPortal(
    <AnimatePresence>
      {update && (
        <motion.button
          className="update-pill"
          onClick={onOpen}
          initial={{ opacity: 0, y: -12, scale: 0.9 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: -8 }}
          transition={{ type: "spring", stiffness: 380, damping: 26 }}
        >
          <span className="update-dot" aria-hidden="true" />
          v{update.version} is available
          <b>View</b>
        </motion.button>
      )}
    </AnimatePresence>,
    document.body,
  );
}

// Shown once after an update: the release notes of the version you now have
export function WhatsNew({ info, onClose }: { info: { version: string; notes: string } | null; onClose: () => void }) {
  return createPortal(
    <AnimatePresence>
      {info && (
        <motion.div className="modal-backdrop" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} onClick={onClose}>
          <motion.div
            className="modal whats-new"
            role="dialog"
            aria-modal="true"
            aria-labelledby="wn-title"
            initial={{ opacity: 0, scale: 0.9, y: 24 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.95 }}
            transition={{ type: "spring", stiffness: 360, damping: 28 }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="wn-burst" aria-hidden="true" />
            <div className="kicker"><span className="kicker-dot" /> Updated</div>
            <h2 id="wn-title" className="wn-title">What's new in v{info.version}</h2>
            {info.notes ? <ReleaseNotes text={info.notes} /> : <p className="modal-body">Couldn't load the release notes. They're on the Releases page.</p>}
            <div className="modal-actions">
              <button className="btn-ghost" onClick={() => openLink(`${RELEASES}/tag/v${info.version}`)}>On GitHub</button>
              <button className="btn-primary" onClick={onClose} autoFocus><span className="btn-text">Let's go</span></button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}

// "Update required": covers the app when the installed version is older than the release's
// minimum_version. Updating is the main action, but undoing your tweaks always stays
// possible, and this screen only appears after a successful check (never when offline).
export function RequiredUpdate({ update }: { update: UpdateInfo | null }) {
  const [report, setReport] = useState<RevertReport | null>(null);
  const [reverting, setReverting] = useState(false);

  async function revertAll() {
    setReverting(true);
    setReport(await call<RevertReport>("revert_everything"));
    setReverting(false);
  }

  return createPortal(
    <AnimatePresence>
      {update?.required && (
        <motion.div className="required" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
          <motion.div className="required-card" initial={{ y: 30, scale: 0.95 }} animate={{ y: 0, scale: 1 }} transition={{ type: "spring", stiffness: 260, damping: 24 }}>
            <div className="kicker"><span className="kicker-dot" /> Important update</div>
            <h2 className="wn-title">Update required</h2>
            <p className="modal-body">
              v{update.current} has a problem that v{update.version} fixes, so this version can't be used anymore. Updating takes
              a few seconds and keeps all your settings and backups.
            </p>
            {update.notes && <ReleaseNotes text={update.notes} />}
            <InstallButton update={update} />
            <div className="required-revert">
              <span>Prefer to undo your tweaks first?</span>
              <button className="btn-ghost" onClick={revertAll} disabled={reverting}>
                {reverting ? "Reverting…" : "Revert everything"}
              </button>
            </div>
            {report && (
              <p className={report.failed.length ? "error-text" : "required-ok"}>
                {report.reverted.length} tweak{report.reverted.length === 1 ? "" : "s"} reverted
                {report.failed.length ? `, ${report.failed.length} failed: ${report.failed.map(([n, e]) => `${n} (${e})`).join("; ")}` : ""}
              </p>
            )}
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}
