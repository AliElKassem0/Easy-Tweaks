import { useEffect, useState, type CSSProperties } from "react";
import { AnimatePresence, motion } from "motion/react";
import { call } from "../api";
import type { CleanupInfo, CleanupResult, Memory } from "../types";
import { useConfirm } from "./Confirm";
import { AnimatedNumber } from "./Gauges";
import { cardIn } from "../anim";

const GB = 1024 ** 3;
const MB = 1024 ** 2;

// 1536 MB -> "1.5 GB", 300 MB -> "300 MB"
function size(bytes: number) {
  if (bytes >= GB) return `${(bytes / GB).toFixed(1)} GB`;
  if (bytes >= MB) return `${Math.round(bytes / MB)} MB`;
  if (bytes > 0) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return "0 MB";
}

// A number that counts up in GB with one decimal (or MB when small)
function BigSize({ bytes }: { bytes: number }) {
  const gb = bytes >= GB;
  return (
    <span className="big-size">
      <AnimatedNumber value={gb ? bytes / GB : bytes / MB} decimals={gb ? 1 : 0} />
      <small>{gb ? "GB" : "MB"}</small>
    </span>
  );
}

export function Cleanup() {
  return (
    <motion.div className="cleanup" initial="hidden" animate="show" variants={{ show: { transition: { staggerChildren: 0.1 } } }}>
      <Storage />
      <Ram />
    </motion.div>
  );
}

// ───────────────────────────── storage ─────────────────────────────

function Storage() {
  const [items, setItems] = useState<CleanupInfo[] | null>(null);
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const [phase, setPhase] = useState<"scanning" | "ready" | "cleaning" | "done">("scanning");
  const [current, setCurrent] = useState<string | null>(null); // id being cleaned
  const [freed, setFreed] = useState(0);
  const [results, setResults] = useState<Record<string, CleanupResult>>({});
  const [ask, dialog] = useConfirm();

  async function scan(first = false) {
    setPhase("scanning");
    const list = await call<CleanupInfo[]>("scan_cleanup");
    setItems(list);
    if (first) setChecked(new Set(list.filter((i) => i.selected).map((i) => i.id)));
    setPhase((p) => (p === "scanning" ? "ready" : p));
  }

  useEffect(() => {
    scan(true);
  }, []);

  const chosen = (items ?? []).filter((i) => checked.has(i.id) && i.bytes > 0);
  const total = chosen.reduce((sum, i) => sum + i.bytes, 0);
  const found = (items ?? []).reduce((sum, i) => sum + i.bytes, 0);
  const biggest = Math.max(1, ...(items ?? []).map((i) => i.bytes));

  function toggle(id: string) {
    setChecked((c) => {
      const next = new Set(c);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  // One category at a time, so the progress ring and the "freed" counter move as it goes
  async function clean() {
    const ok = await ask({
      title: `Delete ${size(total)}?`,
      body: `Deleted files can't be restored. This cleans: ${chosen.map((i) => i.name).join(", ")}.`,
      confirm: "Clean",
    });
    if (!ok) return;
    setPhase("cleaning");
    setFreed(0);
    setResults({});
    let sum = 0;
    for (const item of chosen) {
      setCurrent(item.id);
      const [r] = await call<CleanupResult[]>("run_cleanup", { ids: [item.id] });
      if (r) {
        sum += r.freed;
        setFreed(sum);
        setResults((all) => ({ ...all, [r.id]: r }));
      }
    }
    setCurrent(null);
    setPhase("done");
    const list = await call<CleanupInfo[]>("scan_cleanup"); // new sizes
    setItems(list);
  }

  const busy = phase === "scanning" || phase === "cleaning";
  const progress = phase === "cleaning" && chosen.length ? Object.keys(results).length / chosen.length : phase === "done" ? 1 : 0;

  return (
    <motion.section className="panel clean-panel" variants={cardIn}>
      <div className="clean-hero">
        <div>
          <div className="tile-label">{phase === "done" ? "Freed" : "Ready to free"}</div>
          <BigSize bytes={phase === "done" || phase === "cleaning" ? freed : total} />
          <div className="tile-sub">
            {phase === "scanning" && "Scanning your drives…"}
            {phase === "ready" && `${size(found)} found in ${(items ?? []).filter((i) => i.bytes > 0).length} places`}
            {phase === "cleaning" && `Cleaning ${items?.find((i) => i.id === current)?.name ?? ""}…`}
            {phase === "done" && "Done. Files in use were skipped"}
          </div>
        </div>
        {/* The big round button. --p (0–1) fills its progress ring while cleaning. */}
        <button
          className={`reactor ${phase}`}
          style={{ "--p": progress } as CSSProperties}
          onClick={phase === "done" ? () => scan() : clean}
          disabled={busy || (phase === "ready" && total === 0)}
        >
          <span className="reactor-ring" aria-hidden="true" />
          <span className="reactor-core">
            {phase === "scanning" ? "Scan" : phase === "cleaning" ? `${Math.round(progress * 100)}%` : phase === "done" ? "Rescan" : "Clean"}
          </span>
        </button>
      </div>

      <ul className="clean-list">
        {(items ?? []).map((i) => {
          const r = results[i.id];
          const empty = i.bytes === 0 && !r;
          return (
            <li key={i.id} className={`clean-item ${checked.has(i.id) ? "on" : ""} ${empty ? "empty" : ""} ${current === i.id ? "active" : ""}`}>
              <button
                className="check"
                role="checkbox"
                aria-checked={checked.has(i.id)}
                aria-label={i.name}
                onClick={() => toggle(i.id)}
                disabled={busy}
              >
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12.5l4 4 8-9" /></svg>
              </button>
              <div className="clean-text">
                <div className="clean-name">
                  {i.name}
                  <span className="clean-size">
                    {r ? `−${size(r.freed)}` : size(i.bytes)}
                  </span>
                </div>
                <div className="clean-desc">
                  {i.error ?? (r ? `${r.files} files deleted${r.skipped ? `, ${r.skipped} skipped (in use or new)` : ""}` : i.description)}
                </div>
                <div className="clean-bar" aria-hidden="true">
                  <span style={{ width: `${(i.bytes / biggest) * 100}%` }} />
                </div>
              </div>
            </li>
          );
        })}
      </ul>
      {!items && <p className="loading">Scanning…</p>}
      {dialog}
    </motion.section>
  );
}

// ───────────────────────────── RAM ─────────────────────────────

const PARTS = [
  { key: "in_use", label: "In use", hint: "Apps and Windows" },
  { key: "modified", label: "Modified", hint: "Waiting to be saved to disk" },
  { key: "cached", label: "Cached", hint: "Recently used files, handed out instantly when needed" },
  { key: "free", label: "Free", hint: "Not used at all" },
] as const;

function Ram() {
  const [mem, setMem] = useState<Memory | null>(null);
  const [error, setError] = useState("");
  const [result, setResult] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const update = () => !document.hidden && call<Memory>("memory_info").then(setMem, (e) => setError(String(e)));
    update();
    const timer = setInterval(update, 2000);
    return () => clearInterval(timer);
  }, []);

  async function clear() {
    if (!mem) return;
    setBusy(true);
    setResult(null);
    try {
      const after = await call<Memory>("clear_standby");
      setResult(`${size(Math.max(0, mem.cached - after.cached))} moved from cached to free`);
      setMem(after);
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }

  return (
    <motion.section className="panel ram-panel" variants={cardIn}>
      <div className="tile-label">Memory</div>
      {mem ? (
        <>
          <div className="ram-head">
            <BigSize bytes={mem.in_use} />
            <span className="tile-sub">in use of {size(mem.total)}</span>
          </div>
          {/* One bar, four parts. flex-grow = bytes, so widths follow the numbers and animate. */}
          <div className="ram-bar">
            {PARTS.map((p) => (
              <span key={p.key} className={`ram-seg seg-${p.key}`} style={{ flexGrow: mem[p.key] }} title={`${p.label}: ${size(mem[p.key])}`} />
            ))}
          </div>
          <ul className="ram-legend">
            {PARTS.map((p) => (
              <li key={p.key} title={p.hint}>
                <span className={`dot seg-${p.key}`} />
                {p.label}
                <b>{size(mem[p.key])}</b>
              </li>
            ))}
          </ul>
          <button className="btn-primary ram-btn" onClick={clear} disabled={busy}>
            <span className="btn-text">{busy ? "Clearing…" : "Clear cached memory"}</span>
          </button>
          <AnimatePresence>
            {result && (
              <motion.p className="ram-result" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }}>
                {result}
              </motion.p>
            )}
          </AnimatePresence>
          <p className="ram-note">
            Cached memory isn't wasted: Windows hands it to apps instantly and Task Manager already counts it as available,
            so "In use" won't drop. Clearing it only helps the few games that stutter when free memory runs out (what ISLC
            and RAMMap do). Windows fills it again as you use the PC.
          </p>
        </>
      ) : (
        <p className="loading">{error || "Reading memory…"}</p>
      )}
      {error && mem && <p className="error-text ram-note">{error}</p>}
    </motion.section>
  );
}
