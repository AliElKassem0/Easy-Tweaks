import type { ReactNode } from "react";
import { motion } from "motion/react";

// Big page title. Each letter flies in on its own (staggerChildren), and a light
// sweep runs across the gradient text now and then (.title-shine in App.css).
// The faint giant word behind it is pure decoration (aria-hidden).
export function PageHeader({ kicker, title, children }: {
  kicker: string;
  title: string;
  children?: ReactNode; // right side: power ring and buttons on tweak pages
}) {
  return (
    <header className="page-head">
      <div className="page-head-text">
        <motion.div
          className="kicker"
          initial={{ opacity: 0, x: -12 }}
          animate={{ opacity: 1, x: 0 }}
          transition={{ duration: 0.4 }}
        >
          <span className="kicker-dot" /> {kicker}
        </motion.div>
        <motion.h1
          className="title"
          aria-label={title}
          initial="hidden"
          animate="show"
          variants={{ show: { transition: { staggerChildren: 0.035, delayChildren: 0.05 } } }}
        >
          {[...title].map((ch, i) => (
            <motion.span
              key={i}
              aria-hidden="true"
              className="title-char"
              variants={{
                hidden: { opacity: 0, y: 28, rotateX: -80, filter: "blur(8px)" },
                show: { opacity: 1, y: 0, rotateX: 0, filter: "blur(0px)", transition: { type: "spring", stiffness: 300, damping: 22 } },
              }}
            >
              {ch === " " ? " " : ch}
            </motion.span>
          ))}
          <span className="title-shine" aria-hidden="true">{title}</span>
        </motion.h1>
        <div className="title-ghost" aria-hidden="true">{title}</div>
      </div>
      {children}
    </header>
  );
}
