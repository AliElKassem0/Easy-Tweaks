import { useState, type ReactNode } from "react";
import { motion } from "motion/react";
import { call, openLink } from "../api";
import { ExternalIcon } from "./Icons";
import { cardIn } from "./TweakCard";

// Things that help but that Easy Tweaks can't (or shouldn't) change itself:
// BIOS settings, choices only you can make, and other tools.
type Tip = { title: string; tag: string; body: ReactNode; action?: ReactNode };

function StartupButton() {
  const [error, setError] = useState("");
  return (
    <>
      <button className="btn-ghost tip-btn" onClick={() => call("open_startup_apps").catch((e) => setError(String(e)))}>
        Open Startup apps
      </button>
      {error && <p className="tip-error">{error}</p>}
    </>
  );
}

const Link = ({ url, children }: { url: string; children: ReactNode }) => (
  <button className="btn-ghost tip-btn" onClick={() => openLink(url)}>
    {children} <ExternalIcon />
  </button>
);

const TIPS: Tip[] = [
  {
    title: "Turn on XMP / EXPO in the BIOS",
    tag: "BIOS",
    body: (
      <>
        Without it, RAM runs at a slower default speed (JEDEC), not the speed on the box. Restart, press <kbd>Del</kbd> or{" "}
        <kbd>F2</kbd> while the PC starts, and enable <b>XMP</b> (Intel) or <b>EXPO</b> / <b>DOCP</b> (AMD). Apps can't
        change BIOS settings, so this one is up to you.
      </>
    ),
  },
  {
    title: "Choose your startup apps",
    tag: "Your choice",
    body: (
      <>
        Fewer apps starting with Windows means less RAM in use and a faster boot. Disable what you don't need right away;
        keep audio, mouse/keyboard and security software. Only you know which ones you need, so Easy Tweaks opens the list
        for you instead of deciding.
      </>
    ),
    action: <StartupButton />,
  },
  {
    title: "Browser settings",
    tag: "Browsers",
    body: (
      <>
        Startup boost, running after closing and Edge's sleeping tabs are on the <b>Debloat</b> page. In Chrome, also turn on{" "}
        <b>Memory Saver</b> (Settings &gt; Performance).
      </>
    ),
  },
  {
    title: "Keep 15–20% of your SSD free",
    tag: "Storage",
    body: (
      <>
        SSDs get slower to write when they're almost full. <b>Storage Sense</b> on the Performance page cleans up temporary
        files on its own; Settings &gt; System &gt; Storage shows what takes the most space.
      </>
    ),
  },
  {
    title: "Background permissions per app",
    tag: "Apps",
    body: (
      <>
        The Debloat page stops all Store apps running in the background at once. To allow it for a few: Settings &gt; Apps
        &gt; Installed apps &gt; ⋯ &gt; Advanced options &gt; Background apps permissions.
      </>
    ),
  },
  {
    title: "Other debloat tools",
    tag: "Tools",
    body: (
      <>
        WinUtil and O&amp;O ShutUp10++ cover more settings. Easy Tweaks never downloads and runs scripts from the internet
        (that's what WinUtil's <code>irm … | iex</code> command does, with admin rights). If you use it, read its page first.
      </>
    ),
    action: (
      <div className="tip-links">
        <Link url="https://github.com/ChrisTitusTech/winutil">WinUtil</Link>
        <Link url="https://www.oo-software.com/en/shutup10">O&amp;O ShutUp10++</Link>
      </div>
    ),
  },
  {
    title: "Check what changed",
    tag: "Measure",
    body: (
      <>
        Restart, wait a minute, then look at Task Manager &gt; Performance &gt; CPU: it shows how many processes are running.
        Compare it with the number before your changes, and test your games the same way, instead of trusting promised numbers.
      </>
    ),
  },
];

export function Tips() {
  return (
    <motion.div className="tips" initial="hidden" animate="show" variants={{ show: { transition: { staggerChildren: 0.06 } } }}>
      {TIPS.map((t) => (
        <motion.article key={t.title} variants={cardIn} className="card tip">
          <div className="card-body">
            <div className="card-top">
              <span className="badge badge-tip">{t.tag}</span>
            </div>
            <h3 className="card-name">{t.title}</h3>
            <p className="card-desc">{t.body}</p>
            {t.action && <div className="tip-action">{t.action}</div>}
          </div>
        </motion.article>
      ))}
    </motion.div>
  );
}
