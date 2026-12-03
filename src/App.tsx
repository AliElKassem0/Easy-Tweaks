import { useEffect, useRef, useState, type CSSProperties } from "react";
import { AnimatePresence, MotionConfig, motion } from "motion/react";
import "./App.css";
import { call, inTauri } from "./api";
import type { Page, SessionView } from "./types";
import { Dashboard } from "./components/Dashboard";
import { TweakList } from "./components/TweakList";
import { PageHeader } from "./components/PageHeader";
import { BroomIcon, BulbIcon, CogIcon, GamepadIcon, GearIcon, PulseIcon, EyeIcon, GaugeIcon, MouseIcon, RocketIcon, ShieldIcon, WindowsIcon } from "./components/Icons";
import { Tips } from "./components/Tips";
import { Cleanup } from "./components/Cleanup";
import { Session } from "./components/Session";
import { Checkup } from "./components/Checkup";
import { Settings } from "./components/Settings";
import { RequiredUpdate, UpdatePill, WhatsNew } from "./components/Updates";
import { autoCheck, checkForUpdate, updatesSupported, whatsNew, type UpdateInfo } from "./updater";

// `hue` tints the animated background per page (an HSL hue, 0–360).
// The accent color of the controls stays crimson everywhere, so the app keeps one identity.
const pages: { id: Page; label: string; Icon: React.ComponentType<{ size?: number }>; hue: number }[] = [
  { id: "dashboard", label: "Dashboard", Icon: GaugeIcon, hue: 350 },
  { id: "checkup", label: "Checkup", Icon: PulseIcon, hue: 190 },
  { id: "session", label: "Session", Icon: GamepadIcon, hue: 140 },
  { id: "performance", label: "Performance", Icon: RocketIcon, hue: 8 },
  { id: "cleanup", label: "Cleanup", Icon: BroomIcon, hue: 160 },
  { id: "input", label: "Input", Icon: MouseIcon, hue: 330 },
  { id: "visual", label: "Visual", Icon: EyeIcon, hue: 28 },
  { id: "windows", label: "Windows", Icon: WindowsIcon, hue: 275 },
  { id: "debloat", label: "Debloat", Icon: ShieldIcon, hue: 195 },
  { id: "services", label: "Services", Icon: CogIcon, hue: 225 },
  { id: "tips", label: "Tips", Icon: BulbIcon, hue: 45 },
  { id: "settings", label: "Settings", Icon: GearIcon, hue: 260 }, // shown at the bottom of the rail
];

// The spotlight that follows the mouse. Mouse events can come 100+ times a second; this
// moves the glow at most once per frame (requestAnimationFrame) and with `transform`, so the
// GPU just shifts it. (It used to set CSS variables on the whole app, which made the
// browser recalculate the styles of every element on each mouse move.)
function useCursorLight() {
  const light = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let frame = 0;
    let x = 0;
    let y = 0;
    const onMove = (e: PointerEvent) => {
      x = e.clientX;
      y = e.clientY;
      if (!frame) {
        frame = requestAnimationFrame(() => {
          frame = 0;
          if (light.current) light.current.style.transform = `translate(${x}px, ${y}px)`;
        });
      }
    };
    window.addEventListener("pointermove", onMove);
    return () => {
      window.removeEventListener("pointermove", onMove);
      cancelAnimationFrame(frame);
    };
  }, []);
  return light;
}

// While the window is minimized or hidden, every CSS animation pauses (html.idle in App.css)
// and the timers check document.hidden. The app then costs next to nothing in the background.
function usePauseWhenHidden() {
  useEffect(() => {
    const update = () => document.documentElement.classList.toggle("idle", document.hidden);
    update();
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
}

// "Reduce effects" (Settings): a lighter look for weaker PCs. Saved in localStorage, applied
// as html.lite (App.css turns off the moving background, glows and loops) and by telling the
// motion library to skip movement.
const liteKey = "et-lite";

function Background() {
  const light = useCursorLight();
  // All decoration, no content: color clouds drifting around, a perspective grid "floor"
  // scrolling towards you, film grain on top. Everything that moves is animated with
  // transform only, which the GPU does without repainting.
  return (
    <div className="bg" aria-hidden="true">
      <div className="blob b1" />
      <div className="blob b2" />
      <div className="blob b3" />
      <div className="floor" />
      <div className="cursor-light" ref={light} />
      <div className="grain" />
    </div>
  );
}

function App() {
  const [page, setPage] = useState<Page>("dashboard");
  const current = pages.find((p) => p.id === page)!;
  usePauseWhenHidden();
  const [lite, setLite] = useState(() => localStorage.getItem(liteKey) === "1");
  useEffect(() => {
    document.documentElement.classList.toggle("lite", lite);
    localStorage.setItem(liteKey, lite ? "1" : "0");
  }, [lite]);
  // Start time of a running game session (null = none). Asked once at startup, so a
  // session left over from a crash shows its dot in the sidebar right away.
  const [session, setSession] = useState<number | null>(null);
  useEffect(() => {
    call<SessionView>("session_status").then((v) => setSession(v.active?.started ?? null), () => {});
  }, []);

  // Updates. At startup: show "What's new" once after an update, then (unless turned off in
  // Settings) look for a newer version. A failed check (offline...) is simply ignored:
  // the app never blocks because it couldn't reach GitHub.
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [notes, setNotes] = useState<{ version: string; notes: string } | null>(null);
  useEffect(() => {
    whatsNew().then(setNotes, () => {});
    if (autoCheck() && updatesSupported) checkForUpdate().then(setUpdate, () => {});
  }, []);

  return (
    // reducedMotion="user": if Windows' "Animation effects" is off, motion skips the
    // movement and only fades. The CSS animations check the same setting (bottom of App.css).
    <MotionConfig reducedMotion={lite ? "always" : "user"}>
      <div className="app" style={{ "--hue": current.hue } as CSSProperties}>
        <Background />

        <nav className="rail" aria-label="Pages">
          <div className="logo" title="Easy Tweaks">
            <div className="logo-ring" />
            <span>ET</span>
          </div>
          {pages.filter((p) => p.id !== "settings").map((p) => (
            <button
              key={p.id}
              className={`rail-item ${page === p.id ? "active" : ""} ${p.id === "session" && session ? "live" : ""}`}
              onClick={() => setPage(p.id)}
              aria-current={page === p.id ? "page" : undefined}
            >
              {/* layoutId: there is only ever one .rail-glow. When the active page
                  changes, motion animates it from the old button to the new one. */}
              {page === p.id && (
                <motion.span className="rail-glow" layoutId="rail-glow" transition={{ type: "spring", stiffness: 420, damping: 32 }} />
              )}
              <span className="rail-icon"><p.Icon /></span>
              {p.id === "session" && session && <span className="live-dot" aria-label="Session running" />}
              <span className="rail-label">{p.label}</span>
            </button>
          ))}
          <div className="rail-spacer" />
          {/* Settings sits at the bottom, with a dot when an update is waiting */}
          <button
            className={`rail-item rail-settings ${page === "settings" ? "active" : ""}`}
            onClick={() => setPage("settings")}
            aria-current={page === "settings" ? "page" : undefined}
          >
            {page === "settings" && (
              <motion.span className="rail-glow" layoutId="rail-glow" transition={{ type: "spring", stiffness: 420, damping: 32 }} />
            )}
            <span className="rail-icon"><GearIcon /></span>
            <span className="rail-label">Settings</span>
            {update && <span className="live-dot update" aria-label="Update available" />}
          </button>
          {!inTauri && <div className="preview-badge" title="Running in a browser: data comes from src/mock.ts">Preview</div>}
        </nav>

        <main className="content">
          {/* mode="wait": the old page finishes leaving before the new one comes in.
              key={page} tells AnimatePresence it's a different element per page. */}
          <AnimatePresence mode="wait">
            <motion.div
              key={page}
              className="page"
              initial={{ opacity: 0, y: 18, filter: "blur(10px)" }}
              animate={{ opacity: 1, y: 0, filter: "blur(0px)", transitionEnd: { filter: "none" } }}
              exit={{ opacity: 0, y: -12, filter: "blur(8px)" }}
              transition={{ duration: 0.28, ease: [0.2, 0.7, 0.3, 1] }}
            >
              {page === "dashboard" ? (
                <>
                  <PageHeader kicker="System online" title="Dashboard" />
                  <Dashboard />
                </>
              ) : page === "settings" ? (
                <>
                  <PageHeader kicker="Updates and more" title="Settings" />
                  <Settings update={update} setUpdate={setUpdate} lite={lite} setLite={setLite} />
                </>
              ) : page === "checkup" ? (
                <>
                  <PageHeader kicker="Find what's holding your PC back" title="Checkup" />
                  <Checkup onNavigate={setPage} />
                </>
              ) : page === "session" ? (
                <>
                  <PageHeader kicker={session ? "Session running" : "One click before you play"} title="Session" />
                  <Session onActive={setSession} />
                </>
              ) : page === "cleanup" ? (
                <>
                  <PageHeader kicker="Free up space and memory" title="Cleanup" />
                  <Cleanup />
                </>
              ) : page === "tips" ? (
                <>
                  <PageHeader kicker="Things only you can do" title="Tips" />
                  <Tips />
                </>
              ) : (
                <TweakList page={page} title={current.label} />
              )}
            </motion.div>
          </AnimatePresence>
        </main>
      </div>
      {/* The pill hides on the Settings page, which shows the update itself */}
      <UpdatePill update={page === "settings" ? null : update} onOpen={() => setPage("settings")} />
      <WhatsNew info={notes} onClose={() => setNotes(null)} />
      <RequiredUpdate update={update} />
    </MotionConfig>
  );
}

export default App;
