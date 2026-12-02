import { useEffect, useState } from "react";
import { motion } from "motion/react";
import { call } from "../api";
import type { AppInfo } from "../types";
import { useConfirm } from "./Confirm";
import { TrashIcon } from "./Icons";
import { cardIn } from "./TweakCard";

// Built-in apps you can remove (APPS in tweaks.rs). Not toggles: removing can't be
// undone from a backup, so each one asks first and says how to get the app back.
export function AppList() {
  const [apps, setApps] = useState<AppInfo[] | null>(null);
  const [loadError, setLoadError] = useState("");
  const [busy, setBusy] = useState<string | null>(null); // id being removed
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [ask, dialog] = useConfirm();

  useEffect(() => {
    call<AppInfo[]>("list_apps").then(setApps, (e) => setLoadError(String(e)));
  }, []);

  async function remove(app: AppInfo) {
    const ok = await ask({
      title: `Remove ${app.name}?`,
      body: `Easy Tweaks can't put it back. To get ${app.name} again, install it from the Microsoft Store.`,
      confirm: "Remove",
    });
    if (!ok) return;
    setBusy(app.id);
    try {
      const updated = await call<AppInfo>("remove_app", { id: app.id });
      setApps((list) => list && list.map((a) => (a.id === updated.id ? updated : a)));
      setErrors(({ [app.id]: _, ...rest }) => rest);
    } catch (e) {
      setErrors((errs) => ({ ...errs, [app.id]: String(e) }));
    }
    setBusy(null);
  }

  const installed = apps?.filter((a) => a.installed).length ?? 0;

  return (
    <motion.section
      className="section"
      initial="hidden"
      animate={apps ? "show" : "hidden"}
      variants={{ show: { transition: { staggerChildren: 0.04, delayChildren: 0.3 } } }}
    >
      <h2 className="section-title">
        <span>Built-in apps</span>
        <span className="section-line" />
        {apps && <span className="section-count">{installed} installed</span>}
      </h2>
      <p className="section-note">One-time removal, not a toggle: there's no backup to revert to. Reinstall from the Microsoft Store if you change your mind.</p>
      {loadError && <p className="section-note error-text">Couldn't list apps: {loadError}</p>}
      {!apps && !loadError && <p className="loading">Checking installed apps…</p>}
      <div className="grid apps">
        {apps?.map((a) => (
          <motion.article key={a.id} variants={cardIn} className={`card app-card ${a.installed ? "" : "gone"}`}>
            <div className="card-body">
              <h3 className="card-name">{a.name}</h3>
              <p className="card-desc">{errors[a.id] || a.description}</p>
            </div>
            {a.installed ? (
              <button className="btn-remove" onClick={() => remove(a)} disabled={busy !== null}>
                {busy === a.id ? <span className="mini-spin" aria-hidden="true" /> : <TrashIcon />}
                {busy === a.id ? "Removing" : "Remove"}
              </button>
            ) : (
              <span className="app-gone">Not installed</span>
            )}
          </motion.article>
        ))}
      </div>
      {dialog}
    </motion.section>
  );
}
