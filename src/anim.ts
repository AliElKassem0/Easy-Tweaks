// Shared motion presets. Kept out of the .tsx component files so Vite's hot reload
// can update those in place (a component file should only export components).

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
