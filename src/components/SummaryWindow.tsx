import { useEffect, useState } from "react";
import { motion } from "motion/react";
import { getCurrentWindow, Window } from "@tauri-apps/api/window";
import { call, inTauri } from "../api";
import type { GameSummary } from "../types";
import { AnimatedNumber } from "./Gauges";

const GB = 1024 ** 3;

// 6120 -> "1 h 42 min", 2520 -> "42 min", 45 -> "45 s"
function playtime(seconds: number) {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  if (h) return `${h} h ${m} min`;
  if (m) return `${m} min`;
  return `${seconds} s`;
}

const tile = {
  hidden: { opacity: 0, y: 16, scale: 0.95 },
  show: { opacity: 1, y: 0, scale: 1, transition: { type: "spring", stiffness: 300, damping: 24 } },
} as const;

// The small window that pops up after a game closes (lib.rs opens it, main.tsx shows this
// component in it). Only measured numbers: playtime, what the session closed and how much
// memory those apps used, and the PC's peak RAM and average CPU while playing.
export function SummaryWindow() {
  const [s, setS] = useState<GameSummary | null | undefined>(undefined); // undefined = loading

  useEffect(() => {
    call<GameSummary | null>("last_game_summary").then(setS, () => setS(null));
  }, []);

  async function close() {
    if (inTauri) await getCurrentWindow().close();
    else window.close();
  }

  // Bring the main window to the front, then close this one
  async function openApp() {
    if (inTauri) {
      const main = await Window.getByLabel("main");
      await main?.unminimize();
      await main?.show();
      await main?.setFocus();
    }
    await close();
  }

  if (s === undefined) return <div className="summary-win" />;
  if (s === null)
    return (
      <div className="summary-win">
        <p className="loading">No game played yet</p>
        <button className="btn-ghost sw-close" onClick={close}>Close</button>
      </div>
    );

  const peakPct = s.ram_total ? Math.round((s.peak_ram / s.ram_total) * 100) : 0;
  return (
    <div className="summary-win">
      <div className="sw-glow" aria-hidden="true" />
      <motion.div className="sw-body" initial="hidden" animate="show" variants={{ show: { transition: { staggerChildren: 0.08 } } }}>
        <motion.div variants={tile} className="kicker"><span className="kicker-dot" /> Game over</motion.div>
        <motion.h1 variants={tile} className="sw-game">{s.game}</motion.h1>
        <motion.div variants={tile} className="sw-time">
          played <b>{playtime(s.duration)}</b>
        </motion.div>

        <div className="sw-stats">
          <motion.div variants={tile} className="sw-tile">
            <span className="sw-label">Apps closed</span>
            <span className="sw-num"><AnimatedNumber value={s.apps_closed.length} /></span>
            <span className="sw-sub">{s.apps_closed.length ? s.apps_closed.join(", ") : s.session ? "None were running" : "No session ran"}</span>
          </motion.div>
          <motion.div variants={tile} className="sw-tile hot">
            <span className="sw-label">RAM freed</span>
            <span className="sw-num"><AnimatedNumber value={s.ram_freed / GB} decimals={1} /><small>GB</small></span>
            <span className="sw-sub">used by the apps that were closed</span>
          </motion.div>
          <motion.div variants={tile} className="sw-tile">
            <span className="sw-label">Peak RAM</span>
            <span className="sw-num"><AnimatedNumber value={s.peak_ram / GB} decimals={1} /><small>GB</small></span>
            <span className="sw-sub">{peakPct}% of {(s.ram_total / GB).toFixed(0)} GB while playing</span>
          </motion.div>
          <motion.div variants={tile} className="sw-tile">
            <span className="sw-label">Average CPU</span>
            <span className="sw-num"><AnimatedNumber value={s.avg_cpu} /><small>%</small></span>
            <span className="sw-sub">all cores, while playing</span>
          </motion.div>
        </div>

        {s.session ? (
          <motion.div variants={tile} className="sw-restored">
            {s.services_paused.length > 0 && <span>Paused: {s.services_paused.join(", ")}</span>}
            {s.restored.length > 0 ? <span>Everything was put back: {s.restored.map((r) => r.label).join(" · ")}</span> : <span>Your session is still running</span>}
          </motion.div>
        ) : (
          <motion.p variants={tile} className="sw-hint">
            No Game Session ran during this game. Turn on <b>Start a session automatically</b> on the Session page to also close
            background apps and free up RAM next time.
          </motion.p>
        )}

        <motion.div variants={tile} className="sw-actions">
          <button className="btn-ghost" onClick={openApp}>Open Easy Tweaks</button>
          <button className="btn-primary" onClick={close}><span className="btn-text">Done</span></button>
        </motion.div>
      </motion.div>
    </div>
  );
}
