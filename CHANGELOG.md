# Changelog

Each version's section becomes its GitHub release notes and the "What's new" dialog in the app
(the release workflow copies the part under `## vX.Y.Z`). Newest first.

## v0.3.1

### New
- **App icon**: Easy Tweaks finally has its own icon, on the taskbar, desktop, Start menu and installer
- **Reduce effects** (Settings): turns off the moving background, glows and looping animations, for older PCs or laptops on battery

### Faster and lighter
- When the window is minimized or hidden, all animations pause and the Dashboard stops polling: next to no CPU or GPU use in the background
- Every moving effect (background grid, cursor light, switch glow) is now handled by the graphics card alone, without redrawing the page every frame
- Cards no longer blur the moving background behind them, which was redone every frame
- The glowing border on active tweaks only animates while you point at it
- 220 KB less to load: only the font files the app actually uses are included

### Fixed
- The "update available" pill no longer covers the Apply all button

## v0.3.0

### New
- **Check for updates** in the new **Settings** page. Updates download, verify their signature and install with one click
- **What's new** dialog after every update, showing these notes
- **Revert everything**: undo every tweak Easy Tweaks made, in one click (Settings)
- A small "update available" pill when a new version is out (can be turned off)

### Better
- Pages are centered and capped in width on big and fullscreen windows

## v0.2.0

### New
- **PC Checkup**: finds a monitor below its refresh rate, RAM probably without XMP, games on a hard drive, full drives, old GPU drivers and more, each with a Fix button
- **Game Session**: one click before you play (Ultimate Performance plan, cached memory cleared, background apps closed, notifications and indexing paused), one click to restore everything
- **Cleanup**: one-click cleaning of temp files, Recycle Bin, old update downloads and caches, plus an honest RAM panel
- **46 new tweaks** (79 in total): power plans, services, scheduled tasks, policies, browser settings, built-in app removal
- **Restore points**: a Safety net panel on the Dashboard, and an offer to create one before the first system-wide tweak
- **Tips** page for things only you can do (XMP in the BIOS, startup apps, ...)

### Changed
- The app now runs as administrator (Windows asks on every start), so it can change system-wide settings
- Brand-new look: animated glass interface, power switches, gauges and page transitions
