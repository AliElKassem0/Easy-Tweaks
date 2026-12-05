import { useEffect, useState } from "react";
import { motion } from "motion/react";
import { listen } from "@tauri-apps/api/event";
import { call, inTauri } from "../api";
import { cardIn } from "../anim";
import type { GameStatus, GameSummary, KnownGame, RunningApp, SessionSettings } from "../types";

const isWindows = navigator.userAgent.includes("Windows");

// "Games" on the Session page: game detection status and options, games you added, and
// the last summary. The watcher itself runs in Rust (lib.rs) and tells this page about
// changes with "game" / "game-summary" events.
export function GamesPanel({ settings, update, apps, locked }: {
  settings: SessionSettings;
  update: (patch: Partial<SessionSettings>) => void;
  apps: RunningApp[]; // running apps, to add a game from
  locked: boolean; // a session is running
}) {
  const [status, setStatus] = useState<GameStatus | null>(null);
  const [library, setLibrary] = useState<KnownGame[]>([]);
  const [last, setLast] = useState<GameSummary | null>(null);
  const [pick, setPick] = useState("");
  const [now, setNow] = useState(Date.now());
  const [fakeOn, setFakeOn] = useState(false);

  useEffect(() => {
    call<GameStatus>("game_status").then(setStatus);
    call<KnownGame[]>("installed_games").then(setLibrary);
    call<GameSummary | null>("last_game_summary").then(setLast);
    const timer = setInterval(() => setNow(Date.now()), 15_000); // "playing for 12 min" ticks
    if (!inTauri) return () => clearInterval(timer);
    // Events from the watcher thread; listen() resolves to a function that stops listening
    const stops = [
      listen<GameStatus>("game", (e) => setStatus(e.payload)),
      listen<GameSummary>("game-summary", (e) => setLast(e.payload)),
    ];
    return () => {
      clearInterval(timer);
      stops.forEach((p) => p.then((stop) => stop()));
    };
  }, []);

  const custom = settings.custom_games;
  const known = new Set([...custom.map((c) => c.exe.toLowerCase())]);
  // Apps you could add as a game: running, not a known helper like Discord, not added yet
  const candidates = apps.filter((a) => !a.gaming && !known.has(a.name.toLowerCase()));
  const sources = library.reduce<Record<string, number>>((n, g) => ({ ...n, [g.source]: (n[g.source] ?? 0) + 1 }), {});

  function addGame() {
    const app = apps.find((a) => a.name === pick);
    if (!app) return;
    update({ custom_games: [...custom, { name: app.name.replace(/\.exe$/i, ""), exe: app.name }] });
    setPick("");
  }

  // macOS / browser preview only: pretend Counter-Strike 2 starts or closes
  async function simulate() {
    const next = !fakeOn;
    setFakeOn(next);
    await call("fake_game", { running: next });
    if (!inTauri) {
      setStatus(await call<GameStatus>("game_status"));
      setLast(await call<GameSummary | null>("last_game_summary"));
    }
  }

  const minutes = status?.playing ? Math.max(0, Math.floor((now / 1000 - status.started) / 60)) : 0;
  const options: { key: "detect_games" | "auto_session" | "show_summary"; label: string; detail: string }[] = [
    { key: "detect_games", label: "Detect games", detail: "Notices when a game from your Steam or Epic library (or one you added) starts and closes. Only reads the list of running programs" },
    { key: "auto_session", label: "Start a session automatically", detail: "Starts a Game Session when a game starts and ends it when the game closes, with the settings below" },
    { key: "show_summary", label: "Show a summary after each game", detail: "Playtime, apps closed, RAM freed, peak RAM and average CPU" },
  ];

  return (
    <motion.section className={`panel games-panel ${status?.playing ? "playing" : ""}`} variants={cardIn}>
      <div className="games-head">
        <div>
          <div className="tile-label">Games</div>
          <div className="games-status">
            {status?.playing ? (
              <><span className="live-dot static" /> Playing <b>{status.playing}</b>{minutes > 0 && ` · ${minutes} min`}</>
            ) : settings.detect_games ? (
              <>Watching <b>{status?.games ?? library.length}</b> games{Object.keys(sources).length > 0 && ` (${Object.entries(sources).map(([s, n]) => `${s} ${n}`).join(", ")})`}</>
            ) : (
              "Game detection is off"
            )}
          </div>
        </div>
        <div className="games-actions">
          {last && <button className="btn-ghost" onClick={() => call("open_game_summary").catch(() => window.open("/#summary", "_blank", "width=460,height=540"))}>Last summary</button>}
          {!isWindows && <button className="btn-ghost" onClick={simulate} title="Only on macOS and in the browser preview">{fakeOn ? "Close test game" : "Simulate a game"}</button>}
        </div>
      </div>

      <ul className="clean-list games-options">
        {options.map((o) => {
          const disabled = o.key !== "detect_games" && !settings.detect_games;
          return (
            <li key={o.key} className={`clean-item ${settings[o.key] && !disabled ? "on" : ""} ${disabled ? "empty" : ""}`}>
              <button
                className="check"
                role="checkbox"
                aria-checked={settings[o.key]}
                aria-label={o.label}
                disabled={disabled || locked}
                onClick={() => update({ [o.key]: !settings[o.key] })}
              >
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12.5l4 4 8-9" /></svg>
              </button>
              <div className="clean-text">
                <div className="clean-name">{o.label}</div>
                <div className="clean-desc">{o.detail}</div>
              </div>
            </li>
          );
        })}
      </ul>

      <div className="games-custom">
        <span className="games-custom-label">Games you added</span>
        {custom.map((c) => (
          <span key={c.exe} className="game-chip">
            {c.name}
            <button aria-label={`Remove ${c.name}`} onClick={() => update({ custom_games: custom.filter((x) => x.exe !== c.exe) })} disabled={locked}>×</button>
          </span>
        ))}
        <span className="games-add">
          <select value={pick} onChange={(e) => setPick(e.target.value)} disabled={locked} aria-label="Running app to add as a game">
            <option value="">Start the game, then pick it…</option>
            {candidates.map((a) => (
              <option key={a.name} value={a.name}>{a.name.replace(/\.exe$/i, "")}</option>
            ))}
          </select>
          <button className="btn-ghost" onClick={addGame} disabled={!pick || locked}>Add</button>
        </span>
      </div>
      <p className="section-note">For games outside Steam and Epic (Battle.net, Riot, emulators...). Steam and Epic games are found automatically.</p>
    </motion.section>
  );
}
