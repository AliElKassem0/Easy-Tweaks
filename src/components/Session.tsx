import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { call } from "../api";
import type { RunningApp, SessionEnd, SessionSettings, SessionStep, SessionView } from "../types";
import { cardIn } from "./TweakCard";

const MB = 1024 ** 2;
const mem = (b: number) => (b >= 1024 * MB ? `${(b / 1024 / MB).toFixed(1)} GB` : `${Math.round(b / MB)} MB`);

// 3725 -> "1:02:05"
function clock(seconds: number) {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = Math.floor(seconds % 60);
  return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

// Counts up from `started` (Unix seconds) once per second
function Timer({ started }: { started: number }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  return <span className="session-timer">{clock(Math.max(0, now / 1000 - started))}</span>;
}

// The report lines ("Closed 3 apps (1.9 GB)"), checked off one after another
function Steps({ steps }: { steps: SessionStep[] }) {
  return (
    <motion.ul className="steps" initial="hidden" animate="show" variants={{ show: { transition: { staggerChildren: 0.12 } } }}>
      {steps.map((s, i) => (
        <motion.li
          key={i}
          className={s.ok ? "step ok" : "step fail"}
          variants={{ hidden: { opacity: 0, x: -16 }, show: { opacity: 1, x: 0 } }}
        >
          <span className="step-icon" aria-hidden="true">
            <svg viewBox="0 0 24 24">{s.ok ? <path className="draw" d="M6 12.5l4 4 8-9" /> : <path className="draw" d="M12 6.5v7M12 17.5v.01" />}</svg>
          </span>
          <span className="step-text">
            <b>{s.label}</b>
            {s.detail && <small>{s.detail}</small>}
          </span>
        </motion.li>
      ))}
    </motion.ul>
  );
}

// `onActive` tells App whether a session runs, for the dot in the sidebar
export function Session({ onActive }: { onActive: (started: number | null) => void }) {
  const [view, setView] = useState<SessionView | null>(null);
  const [apps, setApps] = useState<RunningApp[]>([]);
  const [busy, setBusy] = useState<"starting" | "ending" | null>(null);
  const [ended, setEnded] = useState<SessionEnd | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    call<SessionView>("session_status").then((v) => {
      setView(v);
      onActive(v.active?.started ?? null);
    });
    call<RunningApp[]>("list_running_apps").then(setApps, () => setApps([]));
  }, []);

  if (!view) return <p className="loading">Loading…</p>;
  const { settings, active } = view;

  // Every change is saved right away (session-settings.json)
  function update(patch: Partial<SessionSettings>) {
    const next = { ...settings, ...patch };
    setView((v) => v && { ...v, settings: next });
    call("save_session_settings", { settings: next }).catch((e) => setError(String(e)));
  }

  function toggleApp(name: string) {
    const has = settings.apps.some((a) => a.toLowerCase() === name.toLowerCase());
    update({ apps: has ? settings.apps.filter((a) => a.toLowerCase() !== name.toLowerCase()) : [...settings.apps, name] });
  }

  async function start() {
    setBusy("starting");
    setEnded(null);
    setError("");
    try {
      const v = await call<SessionView>("start_session");
      setView(v);
      onActive(v.active?.started ?? null);
    } catch (e) {
      setError(String(e));
    }
    setBusy(null);
  }

  async function end() {
    setBusy("ending");
    setError("");
    try {
      const r = await call<SessionEnd>("end_session");
      setEnded(r);
      setView((v) => v && { ...v, active: null });
      onActive(null);
      call<RunningApp[]>("list_running_apps").then(setApps, () => {});
    } catch (e) {
      setError(String(e));
    }
    setBusy(null);
  }

  // Running apps first (biggest first), then chosen apps that aren't running right now
  const notRunning = settings.apps.filter((a) => !apps.some((r) => r.name.toLowerCase() === a.toLowerCase()));
  const chosenRunning = apps.filter((r) => settings.apps.some((a) => a.toLowerCase() === r.name.toLowerCase()));
  const options: { key: keyof SessionSettings; label: string; detail: string }[] = [
    { key: "power", label: "Ultimate Performance power plan", detail: "No idle power saving for CPU and disks. Your plan comes back after" },
    { key: "clear_memory", label: "Clear cached memory", detail: "Empties the standby list once, at the start" },
    { key: "notifications", label: "Pause notifications", detail: "No pop-ups while you play" },
    { key: "services", label: "Pause Windows Search and SysMain", detail: "No file indexing or app preloading in the background" },
    { key: "close_apps", label: "Close background apps", detail: chosenRunning.length ? `${chosenRunning.length} chosen running now (${mem(chosenRunning.reduce((s, a) => s + a.memory, 0))})` : "Pick them below" },
  ];

  return (
    <motion.div
      className={`session ${active ? "live" : ""}`}
      initial="hidden"
      animate="show"
      variants={{ show: { transition: { staggerChildren: 0.1 } } }}
    >
      <motion.section className="panel session-hero" variants={cardIn}>
        <div className="session-status">
          <div className="tile-label">{active ? "Session running" : ended ? "Session ended" : "Ready"}</div>
          {active ? (
            <Timer started={active.started} />
          ) : ended ? (
            <span className="session-timer done">{clock(ended.duration)}</span>
          ) : (
            <span className="session-title">Game time?</span>
          )}
          <p className="tile-sub">
            {busy === "starting" && "Getting your PC ready…"}
            {busy === "ending" && "Putting everything back…"}
            {!busy && active && "Everything below is undone when you end the session"}
            {!busy && !active && ended && "Everything was put back"}
            {!busy && !active && !ended && "One click before you play, one after"}
          </p>
          {error && <p className="error-text">{error}</p>}
        </div>
        <button
          className={`reactor session-btn ${active ? "live" : ""} ${busy ? "scanning" : ""}`}
          onClick={active ? end : start}
          disabled={busy !== null}
        >
          <span className="reactor-ring" aria-hidden="true" />
          <span className="reactor-core">{busy ? "…" : active ? "End" : "Start"}</span>
        </button>
      </motion.section>

      <AnimatePresence mode="wait">
        {active && (
          <motion.section key="live" className="panel session-report" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }}>
            <div className="tile-label">What the session did</div>
            <Steps steps={active.steps} />
          </motion.section>
        )}
        {!active && ended && (
          <motion.section key="ended" className="panel session-report" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }}>
            <div className="tile-label">Restored</div>
            <Steps steps={ended.steps.length ? ended.steps : [{ label: "Nothing to restore", ok: true, detail: "" }]} />
          </motion.section>
        )}
      </AnimatePresence>

      {/* Full width when there's no report next to it */}
      <motion.section className={`panel session-settings ${active ? "locked" : ""} ${!active && !ended ? "wide" : ""}`} variants={cardIn}>
        <div className="tile-label">{active ? "Settings (locked while a session runs)" : "During a session"}</div>
        <ul className="clean-list">
          {options.map((o) => (
            <li key={o.key} className={`clean-item ${settings[o.key] ? "on" : ""}`}>
              <button
                className="check"
                role="checkbox"
                aria-checked={Boolean(settings[o.key])}
                aria-label={o.label}
                disabled={!!active || busy !== null}
                onClick={() => update({ [o.key]: !settings[o.key] })}
              >
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12.5l4 4 8-9" /></svg>
              </button>
              <div className="clean-text">
                <div className="clean-name">{o.label}</div>
                <div className="clean-desc">{o.detail}</div>
              </div>
            </li>
          ))}
        </ul>

        {settings.close_apps && (
          <div className="app-picker">
            <div className="picker-head">
              <span>Apps to close</span>
              <label className="picker-reopen">
                <input
                  type="checkbox"
                  checked={settings.reopen_apps}
                  disabled={!!active}
                  onChange={() => update({ reopen_apps: !settings.reopen_apps })}
                />
                Reopen them afterwards
              </label>
            </div>
            <p className="section-note">Unsaved work in these apps can be lost. Apps are asked to close first, and only forced if they don't.</p>
            <div className="picker-grid">
              {apps.map((a) => {
                const on = settings.apps.some((x) => x.toLowerCase() === a.name.toLowerCase());
                return (
                  <button key={a.name} className={`pick ${on ? "on" : ""}`} onClick={() => toggleApp(a.name)} disabled={!!active} title={a.path}>
                    <span className="pick-name">{a.name.replace(/\.exe$/i, "")}</span>
                    <span className="pick-mem">{mem(a.memory)}</span>
                  </button>
                );
              })}
              {notRunning.map((name) => (
                <button key={name} className="pick on idle" onClick={() => toggleApp(name)} disabled={!!active} title="Chosen, but not running right now">
                  <span className="pick-name">{name.replace(/\.exe$/i, "")}</span>
                  <span className="pick-mem">not running</span>
                </button>
              ))}
            </div>
          </div>
        )}
      </motion.section>
    </motion.div>
  );
}
