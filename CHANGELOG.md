# Changelog

Each version's section becomes its GitHub release notes and the "What's new" dialog in the app
(the release workflow copies the part under `## vX.Y.Z`). Newest first.

## v0.3.2

### New
- **Game detection**: Easy Tweaks notices when a game from your Steam or Epic library starts and closes (it only reads the list of running programs, nothing touches the game). Other games can be added from the Session page
- **Automatic sessions** (optional): start a Game Session when a game starts and end it when the game closes
- **Game summary**: after a game, a small window shows how long you played, which apps were closed, how much RAM they used, and your peak RAM and average CPU while playing

### Better
- **Game Session: you decide which apps close.** The app list is now split into **Will close** and **Keeps running**: click an app to move it to the other side
- **Gaming apps are protected**: Discord, Steam, Epic, Battle.net, OBS, anti-cheat (Vanguard, FACEIT) and more are marked with a shield, never picked for you, and ask before you add one to the close list
- Before you press Start, a summary shows exactly what closes and what keeps running
- The option is now called "Close the apps I pick", because it never closed every background app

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
