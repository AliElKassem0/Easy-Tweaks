import { useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";

export type Ask = {
  title: string;
  body: string;
  confirm: string; // label of the "yes" button
  cancel?: string; // label of the "no" button (default "Cancel")
};

// A confirm dialog you can `await`:
//
//   const [ask, dialog] = useConfirm();
//   if (!(await ask({ title, body, confirm: "Apply" }))) return;
//   ...
//   return <>{...}{dialog}</>;
//
// `ask` returns a Promise. We keep its `resolve` function in state, and the buttons call
// it with true or false: that's what makes the `await` above continue.
export function useConfirm(): [(a: Ask) => Promise<boolean>, ReactNode] {
  const [open, setOpen] = useState<{ ask: Ask; resolve: (ok: boolean) => void } | null>(null);

  const ask = (a: Ask) => new Promise<boolean>((resolve) => setOpen({ ask: a, resolve }));
  const answer = (ok: boolean) => {
    open?.resolve(ok);
    setOpen(null);
  };

  const dialog = createPortal(
    <AnimatePresence>{open && <Dialog key="confirm" ask={open.ask} onAnswer={answer} />}</AnimatePresence>,
    document.body,
  );
  return [ask, dialog];
}

function Dialog({ ask, onAnswer }: { ask: Ask; onAnswer: (ok: boolean) => void }) {
  const cancel = useRef<HTMLButtonElement>(null);
  // Latest onAnswer in a ref, so the effect below runs only once (on open) and doesn't
  // re-focus "Cancel" every time the parent re-renders
  const answerRef = useRef(onAnswer);
  answerRef.current = onAnswer;

  // Focus "Cancel" first (the safe choice), and let Esc cancel
  useEffect(() => {
    cancel.current?.focus();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && answerRef.current(false);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <motion.div
      className="modal-backdrop"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      onClick={() => onAnswer(false)}
    >
      <motion.div
        className="modal"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="modal-title"
        aria-describedby="modal-body"
        initial={{ opacity: 0, scale: 0.9, y: 20 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        exit={{ opacity: 0, scale: 0.95, y: 10 }}
        transition={{ type: "spring", stiffness: 420, damping: 30 }}
        onClick={(e) => e.stopPropagation()} // clicks inside don't reach the backdrop
      >
        <div className="modal-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24"><path d="M12 3.5 22 20.5H2z" /><path d="M12 10v4.5M12 17.5v.01" /></svg>
        </div>
        <h2 id="modal-title" className="modal-title">{ask.title}</h2>
        <p id="modal-body" className="modal-body">{ask.body}</p>
        <div className="modal-actions">
          <button ref={cancel} className="btn-ghost" onClick={() => onAnswer(false)}>{ask.cancel ?? "Cancel"}</button>
          <button className="btn-danger" onClick={() => onAnswer(true)}>{ask.confirm}</button>
        </div>
      </motion.div>
    </motion.div>
  );
}
