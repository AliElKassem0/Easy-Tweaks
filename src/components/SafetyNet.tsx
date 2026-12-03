import { useEffect, useState } from "react";
import { motion } from "motion/react";
import { call } from "../api";
import { ago } from "../restorePoint";
import type { RestorePoint } from "../types";
import { cardIn } from "../anim";

// Dashboard panel: the newest Windows restore point and buttons around it.
// Easy Tweaks' own backups undo Easy Tweaks' changes; a restore point is Windows'
// snapshot of system files and settings, for everything else.
export function SafetyNet() {
  const [points, setPoints] = useState<RestorePoint[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);

  useEffect(() => {
    call<RestorePoint[]>("restore_points").then(setPoints, (e) => {
      setPoints([]);
      setMessage({ ok: false, text: String(e) });
    });
  }, []);

  async function create() {
    setBusy(true);
    setMessage(null);
    try {
      const list = await call<RestorePoint[]>("create_restore_point");
      setPoints(list);
      setMessage({ ok: true, text: "Restore point created" });
    } catch (e) {
      setMessage({ ok: false, text: String(e) });
    }
    setBusy(false);
  }

  const open = (tool: "system_restore" | "system_protection") =>
    call("open_windows_tool", { tool }).catch((e) => setMessage({ ok: false, text: String(e) }));

  const latest = points?.[0];
  const fresh = latest && Date.now() / 1000 - latest.created < 24 * 3600;

  return (
    <motion.div className={`panel safety ${fresh ? "fresh" : ""}`} variants={cardIn}>
      <div className="safety-shield" aria-hidden="true">
        <svg viewBox="0 0 24 24">
          <path d="M12 3l7.5 3v5.5c0 4.5-3.2 8.2-7.5 9.5-4.3-1.3-7.5-5-7.5-9.5V6z" />
          {fresh ? <path d="M9 12l2.2 2.2L15.5 10" /> : <path d="M12 8.5v4M12 15.5v.01" />}
        </svg>
      </div>
      <div className="safety-text">
        <div className="tile-label">Safety net</div>
        <div className="safety-title">
          {points === null ? "Checking restore points…" : latest ? `Last restore point ${ago(latest.created)}` : "No restore point yet"}
        </div>
        <div className="tile-sub">
          {latest ? `"${latest.description}" · ` : ""}
          Easy Tweaks' backups undo its own changes; a restore point lets Windows go back for everything else
        </div>
        {message && <div className={message.ok ? "safety-msg ok" : "safety-msg"}>{message.text}</div>}
      </div>
      <div className="safety-actions">
        <button className="btn-primary" onClick={create} disabled={busy}>
          <span className="btn-text">{busy ? "Creating…" : "Create restore point"}</span>
        </button>
        <div className="safety-links">
          <button className="btn-ghost" onClick={() => open("system_restore")}>System Restore</button>
          <button className="btn-ghost" onClick={() => open("system_protection")} title="Turn restore points on or off per drive">
            Protection
          </button>
        </div>
      </div>
    </motion.div>
  );
}
