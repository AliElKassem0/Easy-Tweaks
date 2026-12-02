import type { PointerEvent } from "react";
import { motion, useSpring } from "motion/react";
import type { TweakInfo } from "../types";
import { Toggle } from "./Toggle";
import { BoltIcon, PowerIcon, RefreshIcon, ShieldIcon, WarnIcon } from "./Icons";

// When a change shows up, as a small colored badge (effect comes from Rust)
const EFFECTS = {
  now: { label: "Live", Icon: BoltIcon },
  explorer: { label: "Explorer", Icon: RefreshIcon },
  app: { label: "Restart app", Icon: RefreshIcon },
  signout: { label: "Restart", Icon: PowerIcon },
} as const;

// Pop-in for the staggered entrance; TweakList's container tells each card when to start.
// transitionEnd removes the filter once the blur is gone: any `filter`, even blur(0px),
// would stop the card's frosted glass (backdrop-filter) from seeing the background.
export const cardIn = {
  hidden: { opacity: 0, y: 24, scale: 0.96, filter: "blur(6px)" },
  show: {
    opacity: 1, y: 0, scale: 1, filter: "blur(0px)",
    transition: { type: "spring", stiffness: 260, damping: 24 },
    transitionEnd: { filter: "none" },
  },
} as const;

// Mouse effects, both without React re-renders:
// - the cursor's position goes into two CSS variables (--mx, --my) for the spotlight glow
// - the card tilts a few degrees towards the cursor in 3D. rotateX/rotateY are "springs":
//   we set a target and motion eases the card there and back when the mouse leaves.
const TILT = 5; // max degrees
const tiltSpring = { stiffness: 220, damping: 18 };

// Only displays a tweak. The state lives in TweakList, which tells the card what to show.
export function TweakCard({ tweak, error, pending, disabled, onToggle }: {
  tweak: TweakInfo;
  error?: string;
  pending: boolean; // Rust is still working on it
  disabled: boolean;
  onToggle: () => void;
}) {
  const effect = EFFECTS[tweak.effect];
  const rotateX = useSpring(0, tiltSpring);
  const rotateY = useSpring(0, tiltSpring);

  function move(e: PointerEvent<HTMLElement>) {
    const el = e.currentTarget;
    const r = el.getBoundingClientRect();
    const x = (e.clientX - r.left) / r.width; // 0 = left edge, 1 = right edge
    const y = (e.clientY - r.top) / r.height;
    el.style.setProperty("--mx", `${x * 100}%`);
    el.style.setProperty("--my", `${y * 100}%`);
    rotateY.set((x - 0.5) * TILT * 2);
    rotateX.set((0.5 - y) * TILT * 2);
  }

  function leave() {
    rotateX.set(0);
    rotateY.set(0);
  }

  return (
    <motion.article
      variants={cardIn}
      className={`card ${tweak.applied ? "on" : ""} ${error ? "error" : ""} ${pending ? "pending" : ""}`}
      style={{ rotateX, rotateY, transformPerspective: 900 }}
      whileHover={{ y: -3 }}
      onPointerMove={move}
      onPointerLeave={leave}
    >
      <div className="card-glow" aria-hidden="true" />
      <div className="card-body">
        <div className="card-top">
          <span className={`effect effect-${tweak.effect}`} title="When the change shows up">
            <effect.Icon /> {effect.label}
          </span>
          {tweak.admin && (
            <span className="badge badge-admin" title="Changes a setting for the whole PC (needs admin), not only your account">
              <ShieldIcon size={11} /> System-wide
            </span>
          )}
          {tweak.warning && (
            <span className="badge badge-warn" title={tweak.warning}>
              <WarnIcon /> Read first
            </span>
          )}
          {tweak.already_set && !error && <span className="note">Already set on this PC</span>}
        </div>
        <h3 className="card-name">{tweak.name}</h3>
        <p className="card-desc">{error || tweak.description}</p>
      </div>
      <Toggle on={tweak.applied} disabled={disabled} label={tweak.name} onToggle={onToggle} />
    </motion.article>
  );
}
