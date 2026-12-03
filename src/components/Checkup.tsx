import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { call, openLink } from "../api";
import { ensureRestorePoint } from "../restorePoint";
import type { Finding, Page, TweakInfo } from "../types";
import { useConfirm } from "./Confirm";

const LABEL = { bad: "Fix this", warn: "Worth a look", info: "Your call", ok: "Good" } as const;

// One ring segment per check, colored by its result. Same dash trick as PowerRing:
// each segment is the circle's outline drawn as a single short dash, rotated into place.
function ScoreRing({ findings, scanning }: { findings: Finding[]; scanning: boolean }) {
  const r = 42;
  const c = 2 * Math.PI * r;
  const n = Math.max(findings.length, 1);
  const seg = c / n;
  const gap = Math.min(4, seg * 0.3);
  const issues = findings.filter((f) => f.status === "bad" || f.status === "warn").length;
  return (
    <div className={`score ${scanning ? "scanning" : ""}`}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        {findings.length === 0 && <circle className="score-seg" cx="50" cy="50" r={r} />}
        {findings.map((f, i) => (
          <circle
            key={f.id}
            className={`score-seg s-${f.status}`}
            cx="50"
            cy="50"
            r={r}
            strokeDasharray={`${seg - gap} ${c}`}
            strokeDashoffset={-i * seg}
            style={{ transitionDelay: `${i * 40}ms` }}
          />
        ))}
      </svg>
      <div className="score-radar" aria-hidden="true" />
      <div className="score-center">
        {scanning ? (
          <span className="score-scan">Scanning</span>
        ) : (
          <>
            <span className="score-num">{issues}</span>
            <span className="score-label">{issues === 1 ? "issue" : "issues"}</span>
          </>
        )}
      </div>
    </div>
  );
}

export function Checkup({ onNavigate }: { onNavigate: (p: Page) => void }) {
  const [findings, setFindings] = useState<Finding[]>([]);
  const [scanning, setScanning] = useState(true);
  const [fixing, setFixing] = useState<string | null>(null);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [notice, setNotice] = useState<string | null>(null);
  const [ask, dialog] = useConfirm();

  async function scan() {
    setScanning(true);
    const list = await call<Finding[]>("run_checkup").catch(() => [] as Finding[]);
    setFindings(list);
    setScanning(false);
  }

  useEffect(() => {
    scan();
  }, []);

  async function fix(f: Finding) {
    const x = f.fix;
    if (!x) return;
    if (x.kind === "page") return onNavigate(x.page);
    if (x.kind === "link") return openLink(x.url);

    setFixing(f.id);
    setErrors(({ [f.id]: _, ...rest }) => rest);
    try {
      if (x.kind === "refresh") {
        const ok = await ask({
          title: `Switch to ${x.hz} Hz?`,
          body: "The screen may go black for a second while it switches. You can change it back in Settings > Display > Advanced display.",
          confirm: `Switch to ${x.hz} Hz`,
        });
        if (ok) await call("set_refresh_rate", { device: x.device, hz: x.hz });
      } else if (x.kind === "tweak") {
        // Same rule as the tweak pages: system-wide changes offer a restore point first
        if (!x.admin || (await ensureRestorePoint(ask, setNotice))) await call<TweakInfo>("apply_tweak", { id: x.id });
      }
      await scan(); // show the new state
    } catch (e) {
      setErrors((all) => ({ ...all, [f.id]: String(e) }));
    }
    setFixing(null);
  }

  const counts = (s: Finding["status"]) => findings.filter((f) => f.status === s).length;
  const issues = counts("bad") + counts("warn");

  return (
    <div className="checkup">
      <motion.section className="panel checkup-hero" initial={{ opacity: 0, y: 16 }} animate={{ opacity: 1, y: 0 }}>
        <ScoreRing findings={findings} scanning={scanning} />
        <div className="checkup-text">
          <div className="tile-label">PC Checkup</div>
          <div className="checkup-title">
            {scanning ? "Looking for problems…" : issues === 0 ? "No problems found" : `${issues} thing${issues === 1 ? "" : "s"} to look at`}
          </div>
          <div className="tile-sub">
            {scanning
              ? "Monitors, RAM, drives, game folders, GPU driver and Windows settings"
              : `${counts("ok")} checks passed${counts("info") ? `, ${counts("info")} up to you` : ""}`}
          </div>
          <div className="checkup-legend">
            {(["bad", "warn", "info", "ok"] as const).map((s) => (
              <span key={s}><i className={`dot s-${s}`} /> {LABEL[s]} <b>{counts(s)}</b></span>
            ))}
          </div>
        </div>
        <button className={`reactor ${scanning ? "scanning" : "ready"}`} onClick={scan} disabled={scanning || fixing !== null}>
          <span className="reactor-ring" aria-hidden="true" />
          <span className="reactor-core">{scanning ? "…" : "Rescan"}</span>
        </button>
      </motion.section>

      <motion.ul
        className="findings"
        key={scanning ? "scanning" : findings.map((f) => f.id + f.status).join()}
        initial="hidden"
        animate="show"
        variants={{ show: { transition: { staggerChildren: 0.06 } } }}
      >
        {!scanning &&
          findings.map((f) => (
            <motion.li
              key={f.id}
              className={`finding s-${f.status}`}
              variants={{ hidden: { opacity: 0, y: 14 }, show: { opacity: 1, y: 0 } }}
            >
              <span className="finding-icon" aria-hidden="true">
                <svg viewBox="0 0 24 24">
                  {f.status === "ok" ? <path d="M6 12.5l4 4 8-9" /> : f.status === "info" ? <path d="M12 11v6M12 7.5v.01" /> : <path d="M12 6.5v7M12 17.5v.01" />}
                </svg>
              </span>
              <div className="finding-text">
                <div className="finding-top">
                  <span className={`finding-tag s-${f.status}`}>{LABEL[f.status]}</span>
                  <h3>{f.title}</h3>
                </div>
                {(errors[f.id] || f.summary) && <p className={errors[f.id] ? "error-text" : ""}>{errors[f.id] || f.summary}</p>}
              </div>
              {f.fix && f.status !== "ok" && (
                <button className={f.status === "bad" ? "btn-primary finding-fix" : "btn-ghost finding-fix"} onClick={() => fix(f)} disabled={fixing !== null}>
                  <span className="btn-text">{fixing === f.id ? "Working…" : f.fix_label}</span>
                </button>
              )}
            </motion.li>
          ))}
      </motion.ul>

      {/* In <body>, like the toast: position: fixed inside the animated page could misplace it */}
      {createPortal(
        <AnimatePresence>
          {notice && (
            <motion.div className="notice" role="status" initial={{ opacity: 0, y: 20 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }}>
              <span className="mini-spin" aria-hidden="true" />
              {notice}
            </motion.div>
          )}
        </AnimatePresence>,
        document.body,
      )}
      {dialog}
    </div>
  );
}
