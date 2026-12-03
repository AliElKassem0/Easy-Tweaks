import { useEffect, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { call } from "../api";
import type { TweakInfo, TweakPage } from "../types";
import { AppList } from "./AppList";
import { useConfirm } from "./Confirm";
import { ensureRestorePoint } from "../restorePoint";
import { AnimatedNumber, PowerRing } from "./Gauges";
import { PageHeader } from "./PageHeader";
import { counted, type Report } from "../report";
import { Toast } from "./Toast";
import { TweakCard } from "./TweakCard";

// Holds all tweaks of one page: sections, the "X of N active" ring and Apply all / Revert all.
// Tweaks with a warning need a confirmation before they're applied, and Apply all skips them.
export function TweakList({ page, title }: { page: TweakPage; title: string }) {
  const [tweaks, setTweaks] = useState<TweakInfo[]>([]);
  const [errors, setErrors] = useState<Record<string, string>>({}); // tweak id -> error
  const [busy, setBusy] = useState(false); // true while Apply all / Revert all runs
  const [report, setReport] = useState<Report | null>(null); // null = no toast
  const [surge, setSurge] = useState<{ n: number; x: number; y: number } | null>(null);
  const runs = useRef(0); // counts runs; a ref because changing it shouldn't re-render
  const ringRef = useRef<HTMLDivElement>(null); // where the surge starts from
  // Tweaks waiting for Rust. Some commands take seconds (PowerShell, powercfg), so the
  // card's switch is locked meanwhile, or a second click would toggle it back.
  const [pending, setPending] = useState<Set<string>>(new Set());
  const [ask, dialog] = useConfirm();
  const [notice, setNotice] = useState<string | null>(null); // e.g. "Creating a restore point…"

  useEffect(() => {
    call<TweakInfo[]>("list_tweaks", { page }).then(setTweaks);
  }, [page]);

  // Apply or revert one tweak, then put Rust's answer into the list.
  // Returns the new state, or null if it failed.
  async function toggle(t: TweakInfo): Promise<TweakInfo | null> {
    try {
      const updated = await call<TweakInfo>(t.applied ? "revert_tweak" : "apply_tweak", { id: t.id });
      setTweaks((list) => list.map((x) => (x.id === updated.id ? updated : x)));
      setErrors(({ [t.id]: _, ...rest }) => rest); // clear this tweak's old error
      return updated;
    } catch (e) {
      setErrors((errs) => ({ ...errs, [t.id]: String(e) }));
      return null;
    }
  }

  // A single card's toggle: same as toggle(), plus a toast with the result.
  // Turning on a tweak with a warning asks first.
  async function toggleOne(t: TweakInfo) {
    if (!t.applied && t.warning && !(await ask({ title: t.name, body: t.warning, confirm: "Apply anyway" }))) return;
    if (!t.applied && t.admin && !(await ensureRestorePoint(ask, setNotice))) return;
    setPending((p) => new Set(p).add(t.id));
    const updated = await toggle(t);
    setPending((p) => {
      const next = new Set(p);
      next.delete(t.id);
      return next;
    });
    const start: Report = { run: ++runs.current, name: t.name, apply: !t.applied, total: 1, done: 0, failed: 0, explorer: 0, app: 0, signout: 0, finished: true };
    setReport(counted(start, updated));
  }

  // One after another (not all at once), so each card updates as it finishes.
  // A failing tweak shows its error in its own card and the rest keep going.
  // The toast follows along: `r` is updated after every tweak.
  // Apply all leaves out tweaks with a warning: those are always a conscious, single choice.
  async function toggleAll(apply: boolean) {
    const todo = tweaks.filter((t) => t.applied !== apply && !(apply && t.warning));
    if (apply && todo.some((t) => t.admin) && !(await ensureRestorePoint(ask, setNotice))) return;
    let r: Report = { run: ++runs.current, apply, total: todo.length, done: 0, failed: 0, explorer: 0, app: 0, signout: 0, finished: false };
    setReport(r);
    setBusy(true);
    for (const t of todo) {
      r = counted(r, await toggle(t));
      setReport(r);
    }
    setReport({ ...r, finished: true });
    setBusy(false);
    // Purely visual: a shockwave from the power ring when Apply all turned something on
    const rect = ringRef.current?.getBoundingClientRect();
    if (apply && r.done > r.failed && rect) {
      setSurge({ n: r.run, x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 });
    }
  }

  // Group cards by section, keeping the order from lib.rs
  const sections = [...new Set(tweaks.map((t) => t.section))];
  const active = tweaks.filter((t) => t.applied).length;
  const canApply = tweaks.some((t) => !t.applied && !t.warning);
  const skipped = tweaks.filter((t) => !t.applied && t.warning).length; // Apply all leaves these out
  const loaded = tweaks.length > 0;
  // Apply all's button fills up like a progress bar while it runs
  const applying = busy && report?.apply === true;
  const progress = applying && report && report.total > 0 ? report.done / report.total : 0;

  return (
    <>
      <PageHeader kicker={loaded ? `${tweaks.length} tweaks · ${sections.length} sections` : "Loading"} title={title}>
        {loaded && (
          <motion.div
            className="power"
            initial={{ opacity: 0, scale: 0.8 }}
            animate={{ opacity: 1, scale: 1 }}
            transition={{ type: "spring", stiffness: 220, damping: 20, delay: 0.15 }}
          >
            <div ref={ringRef}>
              <PowerRing value={active} total={tweaks.length} size={92}>
                <div className="ring-num"><AnimatedNumber value={active} /><span>/{tweaks.length}</span></div>
                <div className="ring-label">active</div>
              </PowerRing>
            </div>
            <div className="power-actions">
              <button
                className={applying ? "btn-primary running" : "btn-primary"}
                onClick={() => toggleAll(true)}
                disabled={busy || pending.size > 0 || !canApply}
                style={{ "--progress": progress } as CSSProperties}
              >
                <span className="btn-fill" aria-hidden="true" />
                <span className="btn-text">{applying ? "Applying…" : "Apply all"}</span>
              </button>
              <button className="btn-ghost" onClick={() => toggleAll(false)} disabled={busy || pending.size > 0 || active === 0}>
                Revert all
              </button>
              {skipped > 0 && (
                <div className="power-hint" title="Tweaks marked Read first are only applied one by one, after you confirm">
                  Skips {skipped} marked "Read first"
                </div>
              )}
            </div>
          </motion.div>
        )}
      </PageHeader>

      {!loaded && <p className="loading">Loading…</p>}

      {sections.map((section, si) => {
        const list = tweaks.filter((t) => t.section === section);
        const on = list.filter((t) => t.applied).length;
        return (
          // Each section's cards pop in one after another (staggerChildren),
          // and each section starts a bit after the previous one (delayChildren).
          <motion.section
            key={section}
            className="section"
            initial="hidden"
            animate="show"
            variants={{ show: { transition: { staggerChildren: 0.06, delayChildren: 0.1 + si * 0.12 } } }}
          >
            <h2 className="section-title">
              <span>{section}</span>
              <span className="section-line" />
              <span className={on === list.length ? "section-count full" : "section-count"}>{on}/{list.length}</span>
            </h2>
            <div className="grid">
              {list.map((t) => (
                <TweakCard
                  key={t.id}
                  tweak={t}
                  error={errors[t.id]}
                  pending={pending.has(t.id)}
                  disabled={busy || pending.has(t.id)}
                  onToggle={() => toggleOne(t)}
                />
              ))}
            </div>
          </motion.section>
        );
      })}

      {page === "debloat" && <AppList />}
      {dialog}

      {/* createPortal puts the toast and the surge directly into <body>. They use
          position: fixed, and the page wrapper animates `filter` (the blur in the page
          transition); a parent with a filter would make "fixed" mean "fixed to that
          parent" instead of "fixed to the window". Outside the page, that can't happen. */}
      {createPortal(
        <>
          <AnimatePresence>
            {notice && (
              <motion.div
                key="notice"
                className="notice"
                role="status"
                initial={{ opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: 10 }}
              >
                <span className="mini-spin" aria-hidden="true" />
                {notice}
              </motion.div>
            )}
          </AnimatePresence>

          <AnimatePresence>
            {/* The old toast plays a short exit animation while a new run's toast comes in.
                Only close the toast of the same run, so a leaving toast can't close the new one. */}
            {report && (
              <Toast
                key={report.run}
                report={report}
                onClose={() => setReport((cur) => (cur?.run === report.run ? null : cur))}
              />
            )}
          </AnimatePresence>

          <AnimatePresence>
            {surge && (
              <motion.div
                key={surge.n}
                className="surge"
                style={{ left: surge.x, top: surge.y }}
                initial={{ scale: 0, opacity: 0.9 }}
                animate={{ scale: 3, opacity: 0 }}
                transition={{ duration: 1.1, ease: [0.2, 0.7, 0.3, 1] }}
                onAnimationComplete={() => setSurge(null)}
                aria-hidden="true"
              />
            )}
          </AnimatePresence>
        </>,
        document.body,
      )}
    </>
  );
}
