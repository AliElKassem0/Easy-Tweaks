import { useEffect, useState } from "react";
import { motion } from "motion/react";
import { call, openLink } from "../api";
import { cardIn } from "../anim";
import { appVersion, autoCheck, checkForUpdate, setAutoCheck, updatesSupported, type UpdateInfo } from "../updater";
import { useConfirm } from "./Confirm";
import { ReleaseNotes } from "./ReleaseNotes";
import { InstallButton, type RevertReport } from "./Updates";

const REPO = "https://github.com/AliElKassem0/Easy-Tweaks";

// `update` / `setUpdate` live in App, so the startup check and this page share one result
export function Settings({ update, setUpdate, lite, setLite }: {
  update: UpdateInfo | null;
  setUpdate: (u: UpdateInfo | null) => void;
  lite: boolean; // "Reduce effects" (state lives in App, which applies it)
  setLite: (on: boolean) => void;
}) {
  const [version, setVersion] = useState("");
  const [state, setState] = useState<"idle" | "checking" | "latest" | "error">("idle");
  const [error, setError] = useState("");
  const [auto, setAuto] = useState(autoCheck());
  const [report, setReport] = useState<RevertReport | null>(null);
  const [reverting, setReverting] = useState(false);
  const [ask, dialog] = useConfirm();

  useEffect(() => {
    appVersion().then(setVersion);
  }, []);

  async function checkNow() {
    setState("checking");
    setError("");
    try {
      const u = await checkForUpdate();
      setUpdate(u);
      setState(u ? "idle" : "latest");
    } catch (e) {
      setError(String(e));
      setState("error");
    }
  }

  async function revertAll() {
    const ok = await ask({
      title: "Revert every tweak?",
      body: "Every change Easy Tweaks made is put back the way it was, from your backups. Some take effect after a restart.",
      confirm: "Revert everything",
    });
    if (!ok) return;
    setReverting(true);
    setReport(await call<RevertReport>("revert_everything"));
    setReverting(false);
  }

  return (
    <motion.div className="settings" initial="hidden" animate="show" variants={{ show: { transition: { staggerChildren: 0.08 } } }}>
      <motion.section className={`panel settings-updates ${update ? "has-update" : ""}`} variants={cardIn}>
        <div className="updates-head">
          <div>
            <div className="tile-label">Updates</div>
            <div className="version-big">v{version || "…"}</div>
            <div className="tile-sub">
              {!updatesSupported && "Updates are published for Windows only"}
              {updatesSupported && state === "checking" && "Checking GitHub for a new version…"}
              {updatesSupported && state === "latest" && "You have the latest version"}
              {updatesSupported && state === "error" && "Couldn't check for updates"}
              {updatesSupported && state === "idle" && !update && "Installed version"}
              {updatesSupported && update && `v${update.version} is available${update.date ? ` · released ${new Date(update.date).toLocaleDateString()}` : ""}`}
            </div>
            {error && <p className="error-text">{error}</p>}
          </div>
          <button className={`reactor ${state === "checking" ? "scanning" : update ? "ready" : ""}`} onClick={checkNow} disabled={!updatesSupported || state === "checking"}>
            <span className="reactor-ring" aria-hidden="true" />
            <span className="reactor-core">{state === "checking" ? "…" : "Check"}</span>
          </button>
        </div>

        {update && (
          <div className="update-box">
            <div className="update-box-title">What's in v{update.version}</div>
            {update.notes ? <ReleaseNotes text={update.notes} /> : <p className="tile-sub">No release notes.</p>}
            <InstallButton update={update} />
            <p className="section-note">Your tweaks, backups and settings stay as they are. The app closes during the install and opens again.</p>
          </div>
        )}

        <div className={`clean-item auto-row ${auto ? "on" : ""}`}>
          <button
            className="check"
            role="checkbox"
            aria-checked={auto}
            aria-label="Check for updates at startup"
            onClick={() => {
              setAuto(!auto);
              setAutoCheck(!auto);
            }}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12.5l4 4 8-9" /></svg>
          </button>
          <div className="clean-text">
            <div className="clean-name">Check for updates at startup</div>
            <div className="clean-desc">Only reads a small file from GitHub. Nothing is downloaded or installed until you click Update</div>
          </div>
        </div>
      </motion.section>

      <motion.section className="panel settings-side" variants={cardIn}>
        <div className="tile-label">Performance</div>
        <div className={`clean-item side-row ${lite ? "on" : ""}`}>
          <button className="check" role="checkbox" aria-checked={lite} aria-label="Reduce effects" onClick={() => setLite(!lite)}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12.5l4 4 8-9" /></svg>
          </button>
          <div className="clean-text">
            <div className="clean-name">Reduce effects</div>
            <div className="clean-desc">Turns off the moving background, glows and most animations. For older PCs, or laptops on battery</div>
          </div>
        </div>

        <div className="tile-label side-gap">Undo everything</div>
        <p className="side-text">Put every setting Easy Tweaks changed back the way it was, from your backups. Good to do before uninstalling.</p>
        <button className="btn-ghost side-btn" onClick={revertAll} disabled={reverting}>{reverting ? "Reverting…" : "Revert everything"}</button>
        {report && (
          <p className={report.failed.length ? "error-text" : "required-ok"}>
            {report.reverted.length === 0 && !report.failed.length ? "Nothing to revert" : `${report.reverted.length} reverted`}
            {report.failed.length ? `, ${report.failed.length} failed: ${report.failed.map(([n, e]) => `${n} (${e})`).join("; ")}` : ""}
          </p>
        )}

        <div className="tile-label side-gap">About</div>
        <div className="about-links">
          <button className="btn-ghost" onClick={() => openLink(REPO)}>GitHub</button>
          <button className="btn-ghost" onClick={() => openLink(`${REPO}/releases`)}>Releases</button>
          <button className="btn-ghost" onClick={() => openLink(`${REPO}/blob/main/CHANGELOG.md`)}>Changelog</button>
          <button className="btn-ghost" onClick={() => openLink(`${REPO}/blob/main/ROADMAP.md`)}>Roadmap</button>
        </div>
        <p className="side-text small">Easy Tweaks v{version} · MIT license · made by Ali El Kassem</p>
      </motion.section>
      {dialog}
    </motion.div>
  );
}
