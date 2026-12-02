import { useState } from "react";
import { AnimatePresence, motion } from "motion/react";

// The power switch on every tweak card.
//
// - The knob moves with a spring (`type: "spring"`), so it overshoots a little and
//   settles, like a physical switch. Pressing it squashes the knob (whileTap).
// - Turning it ON fires a "burst": a shockwave ring plus 10 sparks flying outwards.
//   Each burst gets its own number as `key`, so clicking fast starts a new one each time.
// - It's still a real <button role="switch">: keyboard and screen readers work as before.
const SPARKS = Array.from({ length: 10 }, (_, i) => (i / 10) * Math.PI * 2);

export function Toggle({ on, disabled, label, onToggle }: {
  on: boolean;
  disabled: boolean;
  label: string;
  onToggle: () => void;
}) {
  const [burst, setBurst] = useState(0); // 0 = none yet

  function click() {
    if (!on) setBurst((b) => b + 1); // only celebrate turning ON
    onToggle();
  }

  return (
    <button
      className={on ? "switch on" : "switch"}
      onClick={click}
      disabled={disabled}
      role="switch"
      aria-checked={on}
      aria-label={label}
    >
      <span className="switch-track" />
      <span className="switch-label" aria-hidden="true">{on ? "ON" : "OFF"}</span>
      <motion.span
        className="switch-knob"
        animate={{ x: on ? 32 : 0 }}
        whileTap={{ scaleX: 1.25 }}
        transition={{ type: "spring", stiffness: 600, damping: 28 }}
      />
      <AnimatePresence>
        {burst > 0 && on && (
          <motion.span key={burst} className="burst" aria-hidden="true" exit={{ opacity: 0 }}>
            <motion.span
              className="burst-ring"
              initial={{ scale: 0.4, opacity: 0.9 }}
              animate={{ scale: 2.6, opacity: 0 }}
              transition={{ duration: 0.6, ease: "easeOut" }}
            />
            {SPARKS.map((angle, i) => (
              <motion.span
                key={i}
                className="spark"
                initial={{ x: 0, y: 0, opacity: 1, scale: 1 }}
                animate={{
                  x: Math.cos(angle) * (26 + (i % 3) * 8),
                  y: Math.sin(angle) * (26 + (i % 3) * 8),
                  opacity: 0,
                  scale: 0.3,
                }}
                transition={{ duration: 0.55 + (i % 3) * 0.08, ease: [0.15, 0.8, 0.3, 1] }}
              />
            ))}
          </motion.span>
        )}
      </AnimatePresence>
    </button>
  );
}
