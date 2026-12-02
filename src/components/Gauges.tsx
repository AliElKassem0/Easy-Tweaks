import { useEffect, useId, type CSSProperties, type ReactNode } from "react";
import { motion, useSpring, useTransform } from "motion/react";

// A number that counts up/down to its new value instead of jumping.
// useSpring follows `value` with spring physics; useTransform rounds it for display.
// motion.span can render a motion value directly, so React doesn't re-render per frame.
export function AnimatedNumber({ value, decimals = 0 }: { value: number; decimals?: number }) {
  const spring = useSpring(value, { stiffness: 90, damping: 20 });
  const text = useTransform(spring, (v) => v.toFixed(decimals));
  useEffect(() => spring.set(value), [spring, value]);
  return <motion.span>{text}</motion.span>;
}

// useId() gives a unique id per component, but it can contain characters like ":" or "«"
// that break `url(#id)` references in SVG. Keep only safe characters.
const safeId = (id: string) => "g" + id.replace(/[^a-zA-Z0-9_-]/g, "");

// --- Radial gauge (CPU, RAM) -------------------------------------------------------
// A 270° arc. The trick: an SVG circle's outline can be drawn as dashes.
// stroke-dasharray "ARC CIRC" = one dash as long as the arc, then a gap for the rest.
// stroke-dashoffset slides that dash back so only `percent` of it is visible.
// CSS transitions the offset, so the arc glides between the 1-second updates.
const R = 50;
const CIRC = 2 * Math.PI * R; // ≈ 314
const ARC = CIRC * 0.75; // 270°
const TICKS = 28;

export function RadialGauge({ percent, label, children }: {
  percent: number;
  label: string;
  children: ReactNode; // the text in the middle
}) {
  const id = safeId(useId()); // unique gradient id, since several gauges share the page
  const p = Math.min(100, Math.max(0, percent));
  return (
    <div className="gauge" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(p)}>
      <svg viewBox="0 0 120 120">
        <defs>
          <linearGradient id={id} x1="0" y1="1" x2="1" y2="0">
            <stop offset="0%" stopColor="var(--hot-a)" />
            <stop offset="60%" stopColor="var(--hot-b)" />
            <stop offset="100%" stopColor="var(--hot-c)" />
          </linearGradient>
        </defs>
        {/* tick marks around the arc; the ones below the value light up */}
        {Array.from({ length: TICKS }, (_, i) => {
          const a = ((135 + (i / (TICKS - 1)) * 270) * Math.PI) / 180;
          const lit = (i / (TICKS - 1)) * 100 <= p;
          return (
            <line
              key={i}
              className={lit ? "tick lit" : "tick"}
              x1={60 + Math.cos(a) * 58}
              y1={60 + Math.sin(a) * 58}
              x2={60 + Math.cos(a) * 55}
              y2={60 + Math.sin(a) * 55}
            />
          );
        })}
        <circle className="gauge-track" cx="60" cy="60" r={R} strokeDasharray={`${ARC} ${CIRC}`} />
        <circle
          className="gauge-value"
          cx="60"
          cy="60"
          r={R}
          stroke={`url(#${id})`}
          strokeDasharray={`${ARC} ${CIRC}`}
          strokeDashoffset={ARC * (1 - p / 100)}
        />
      </svg>
      <div className="gauge-center">{children}</div>
    </div>
  );
}

// --- Segmented power ring ("X of N active") ----------------------------------------
// One small arc per tweak. Lit segments glow; each one has a slightly later
// transition-delay, so applying several makes the light run around the ring.
export function PowerRing({ value, total, size = 96, children }: {
  value: number;
  total: number;
  size?: number;
  children?: ReactNode;
}) {
  const r = 42;
  const c = 2 * Math.PI * r;
  const n = Math.max(total, 1);
  const seg = c / n;
  const gap = Math.min(4, seg * 0.35);
  return (
    // --frac (0–1) controls how strongly the glow behind the ring shines
    <div className="ring" style={{ width: size, height: size, "--frac": value / n } as CSSProperties} role="meter" aria-label="Active tweaks" aria-valuemin={0} aria-valuemax={total} aria-valuenow={value}>
      <svg viewBox="0 0 100 100">
        {Array.from({ length: n }, (_, i) => (
          <circle
            key={i}
            className={i < value ? "ring-seg lit" : "ring-seg"}
            cx="50"
            cy="50"
            r={r}
            strokeDasharray={`${seg - gap} ${c}`}
            strokeDashoffset={-i * seg}
            // --t (0–1) shifts each lit segment's color from crimson towards magenta
            style={{ transitionDelay: `${i * 25}ms`, "--t": i / Math.max(n - 1, 1) } as CSSProperties}
          />
        ))}
      </svg>
      <div className="ring-center">{children}</div>
    </div>
  );
}

// --- CPU history chart --------------------------------------------------------------
// The last 60 samples as a glowing line with a gradient area under it.
// Points are spread over the full width; y = 100 - percent (SVG's y goes down).
export function Sparkline({ samples, max = 60 }: { samples: number[]; max?: number }) {
  const id = safeId(useId());
  const w = 300;
  const h = 80;
  const pts = samples.map((v, i) => [w - (samples.length - 1 - i) * (w / (max - 1)), h - (v / 100) * (h - 6) - 3]);
  const line = pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  const area = pts.length ? `${line} L${w},${h} L${pts[0][0].toFixed(1)},${h} Z` : "";
  const last = pts[pts.length - 1];
  // The SVG stretches to fill its box (preserveAspectRatio="none"), which would turn a
  // circle into an oval, so the "now" dot is a plain HTML span placed in percent.
  return (
    <div className="sparkline">
      <svg viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" aria-hidden="true">
        <defs>
          <linearGradient id={`${id}a`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--hot-a)" stopOpacity="0.45" />
            <stop offset="100%" stopColor="var(--hot-a)" stopOpacity="0" />
          </linearGradient>
          <linearGradient id={`${id}l`} x1="0" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor="var(--hot-c)" stopOpacity="0.2" />
            <stop offset="100%" stopColor="var(--hot-b)" />
          </linearGradient>
        </defs>
        {[0.25, 0.5, 0.75].map((f) => (
          <line key={f} className="spark-grid" x1="0" x2={w} y1={h * f} y2={h * f} />
        ))}
        <path d={area} fill={`url(#${id}a)`} />
        <path className="spark-line" d={line} stroke={`url(#${id}l)`} />
      </svg>
      {last && <span className="spark-dot" style={{ left: `${(last[0] / w) * 100}%`, top: `${(last[1] / h) * 100}%` }} />}
    </div>
  );
}
