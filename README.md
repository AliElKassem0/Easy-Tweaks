<div align="center">

<img src="docs/banner.svg" alt="Easy Tweaks: Windows tweaks for gamers. Every change can be undone." width="100%">

<br>

[![Latest release](https://img.shields.io/github/v/release/AliElKassem0/Easy-Tweaks?style=for-the-badge&color=ff2d55&labelColor=1a0610&label=release)](https://github.com/AliElKassem0/Easy-Tweaks/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/AliElKassem0/Easy-Tweaks/build-windows.yml?branch=main&style=for-the-badge&labelColor=1a0610&label=build)](https://github.com/AliElKassem0/Easy-Tweaks/actions/workflows/build-windows.yml)
[![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-ff6b3d?style=for-the-badge&labelColor=1a0610)](#-download)
[![MIT license](https://img.shields.io/badge/license-MIT-ff3dc8?style=for-the-badge&labelColor=1a0610)](LICENSE)

**Find what's holding your PC back, fix it in one click, and undo anything you don't like.**<br>
No fake FPS promises. No mystery scripts. Every change is backed up first.

<br>

[![Download Easy Tweaks](https://img.shields.io/badge/⬇_Download-Easy_Tweaks_for_Windows-ff2d55?style=for-the-badge&labelColor=ff3dc8)](https://github.com/AliElKassem0/Easy-Tweaks/releases/latest)

<br>

<img src="docs/screenshots/checkup.jpg" alt="PC Checkup: a score ring and findings like 'Monitor runs at 60 Hz instead of 165 Hz' with a fix button" width="88%">

</div>

<br>

## ✦ Why Easy Tweaks

Most "Windows booster" tools flip dozens of registry values at once, half of them myths, and good luck undoing them. Easy Tweaks does it the other way around:

- ↩️ **Everything is revertible.** Before anything changes, the old value is saved to `backups.json`. Turning a toggle off puts back exactly what was there, even after an update or a reboot.
- 🔍 **Honest labels.** Each tweak says what it really does and when it takes effect. Myths (Nagle, MMCSS, ...) are labeled "no measured gain in games" instead of promising FPS.
- 🛡️ **Asks before risky stuff.** Tweaks that trade security or stability (memory integrity, BitLocker service, ...) need a confirmation and are skipped by *Apply all*. System-wide changes offer a **restore point** first.
- 🧠 **Checks before it touches.** It only shows tweaks that exist on your Windows version, refuses the BitLocker tweak while a drive is encrypted, and tells you when Windows silently skipped something.

<br>

## ✦ What's inside

<table>
<tr>
<td width="50%" valign="top">

### 🩺 PC Checkup
Scans for problems that really cost performance, each with a **Fix** button:

- Monitor below its refresh rate *("60 Hz instead of 165 Hz")*: switches it
- RAM probably running without **XMP/EXPO**
- Games installed on a **hard drive** (finds your Steam and Epic folders)
- Drives almost full, **GPU driver** older than 6 months
- Game DVR, Game Mode, GPU scheduling, power plan

</td>
<td width="50%" valign="top">

### 🎮 Game Session
**One click before you play, one after.** While a session runs:

- Ultimate Performance power plan
- Cached memory cleared once
- Background apps you choose closed (OneDrive, Teams, ...)
- Notifications paused, Windows Search and SysMain paused

**End** restores everything, reopens your apps (as your normal user, not admin), and still works after a crash.

</td>
</tr>
<tr>
<td valign="top">

### 🧹 Cleanup
Scan first, see the size of each item, clean in one click: temp files, Recycle Bin, old Windows update downloads, Delivery Optimization cache, crash dumps, thumbnail and shader caches. Files in use and temp files from the last 24 hours are kept, and links are never followed.

Plus an honest **RAM** panel: in use / cached / free, and *Clear cached memory* (like ISLC / RAMMap), with a plain explanation of when that helps and when it doesn't.

</td>
<td valign="top">

### ⚙️ 79 tweaks on 6 pages
Each one is a single toggle. Badges show **when** it takes effect (live / Explorer restart / PC restart) and whether it's **system-wide**.

- **Performance:** Ultimate plan, hibernation, USB suspend, HAGS, Defender CPU cap
- **Input:** mouse acceleration, Sticky Keys shortcut, key repeat delay
- **Visual:** animations, transparency, "best performance" effects
- **Windows:** taskbar clutter, Widgets, file extensions
- **Debloat:** ads, tips, telemetry, Edge/Chrome background, built-in apps
- **Services:** DiagTrack, SysMain, Search, Xbox, telemetry tasks

</td>
</tr>
</table>

<div align="center">

| 🎮 Game Session | 🧹 Cleanup |
|:---:|:---:|
| <img src="docs/screenshots/session.jpg" alt="Game Session running with a timer and a report of what it changed"> | <img src="docs/screenshots/cleanup.jpg" alt="Cleanup page with sizes per category and a RAM panel"> |
| **⚙️ Performance tweaks** | **📊 Dashboard** |
| <img src="docs/screenshots/performance.jpg" alt="Performance page with tweak cards and Apply all"> | <img src="docs/screenshots/dashboard.jpg" alt="Dashboard with CPU and RAM gauges and the restore point panel"> |

<sub>Screenshots use the app's built-in demo data.</sub>

</div>

<br>

## ✦ Download

1. Grab **`Easy Tweaks_x.y.z_x64-setup.exe`** from the [latest release](https://github.com/AliElKassem0/Easy-Tweaks/releases/latest) (Windows 10 / 11, 64-bit).
2. **"Windows protected your PC"?** The app isn't code-signed (that needs a paid certificate), so SmartScreen warns about it. Click **More info → Run anyway**.
3. **Click Yes** at the admin prompt. Easy Tweaks runs as administrator so it can change system-wide settings, services and power plans; Windows asks every time it starts.

**Updating:** from v0.3.0 on, the app updates itself. **Settings → Check for updates** (or the green pill when a new version is out) downloads the new version, checks its signature and installs it; afterwards a *What's new* dialog shows the changes. Coming from v0.2.0 or older? Install v0.3.0 once by hand.

> [!TIP]
> Start with **Checkup**. On many PCs the biggest win isn't a tweak at all: it's a monitor stuck at 60 Hz or RAM running without XMP.

<br>

## ✦ What it won't do

- **No in-game overlays or injection** (nothing that could trip anti-cheat).
- **No scripts from the internet.** Tools like WinUtil run `irm … | iex` as admin; Easy Tweaks never downloads and runs code. The Tips page links to them, with a heads-up.
- **No BIOS changes.** It can tell you XMP is probably off, but turning it on is up to you.
- **No made-up numbers.** If a tweak has no measured effect in games, its description says so.

<br>

## ✦ Under the hood

Built with **[Tauri 2](https://tauri.app)** (a Rust backend with a web UI: a download of a few MB instead of a 100 MB Electron app), **Rust** and **React + TypeScript**, animated with **[Motion](https://motion.dev)**.

```mermaid
flowchart LR
    UI["React UI<br/>src/"] -- "Tauri commands<br/>apply_tweak, run_checkup, ..." --> Engine
    subgraph Rust["Rust backend · src-tauri/src/"]
        Engine["Engine<br/>lib.rs"] --> Table["tweaks.rs<br/>79 tweaks as data"]
        Engine --> Backups[("backups.json")]
        Engine --> Reg["trait Registry"]
        Engine --> Sys["trait System"]
    end
    Reg --> WinReg["Windows registry<br/>(winreg)"]
    Reg -. "macOS & tests" .-> FakeReg["FakeRegistry"]
    Sys --> WinSys["powercfg · schtasks · sc<br/>PowerShell · Win32 APIs"]
    Sys -. "macOS & tests" .-> FakeSys["FakeSystem"]
```

- **A tweak is data, not code.** Each entry in `tweaks.rs` lists its *changes* (registry value in any hive, service startup type, scheduled task, power setting, ...). The engine does the same four steps for every kind: **back up → write → check → restore**.
- **Two traits, two implementations.** `Registry` and `System` have a real Windows version and an in-memory fake. On macOS the whole app runs against the fakes, and the tests never touch real settings, not even on the Windows CI machine.
- **Language-proof.** Windows tools print in your PC's language, so the app never parses words, only GUIDs, numbers and PowerShell values.
- **Tested.** `cargo test` applies and reverts *every* tweak against the fakes and checks the PC ends up exactly as before. It also simulates a crash in the middle of a game session.

<details>
<summary><b>Project structure</b></summary>

<br>

| Path | What it does |
|---|---|
| `src-tauri/src/tweaks.rs` | The tweak table and the built-in apps list |
| `src-tauri/src/lib.rs` | The engine (backup / write / check / restore) and every command the UI calls |
| `src-tauri/src/checkup.rs` | PC Checkup: turns hardware facts into findings |
| `src-tauri/src/session.rs` | Game Session start / end, saved to disk after every step |
| `src-tauri/src/cleanup.rs` | What Cleanup can delete, and the safe folder sweeper |
| `src-tauri/src/system.rs` · `windows_system.rs` | Everything that isn't a registry value (fake / real) |
| `src-tauri/src/registry.rs` · `windows_registry.rs` | Registry access (fake / real) |
| `src-tauri/src/live.rs` | Pushes 8 settings live via `SystemParametersInfo` |
| `src-tauri/app.manifest` | Makes the app start as administrator |
| `src/updater.ts` · `src/components/Updates.tsx` | Update check, install, *What's new* and *Update required* |
| `CHANGELOG.md` · `MINIMUM_VERSION` | Release notes per version, and the oldest version still allowed to run |
| `src/components/` | The React pages and widgets |
| `src/mock.ts` · `src/mock-tweaks.json` | Fake backend for the browser preview |

</details>

<br>

## ✦ Build it yourself

You need [Node.js](https://nodejs.org/) 22+, [Rust](https://rustup.rs/) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```bash
npm install
npm run dev           # UI in the browser at localhost:1420, with demo data (fast for design work)
npm run tauri dev     # the real app window (on macOS: against the fake registry and system)
npm run tauri build   # the installer (on Windows)
cargo test --manifest-path src-tauri/Cargo.toml
```

> [!NOTE]
> After changing `tweaks.rs`, run `UPDATE_MOCK=1 cargo test` in `src-tauri` so the browser preview gets the same tweaks. CI fails if you forget.

Every push to `main` is built and tested on Windows by GitHub Actions.

**Releasing a new version**
1. Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
2. Add a `## vX.Y.Z` section to [CHANGELOG.md](CHANGELOG.md): it becomes the release notes and the in-app *What's new*.
3. Only if older versions must not be used anymore: put the new version in `MINIMUM_VERSION` (they then show *Update required*, with *Revert everything* still available).
4. `git tag vX.Y.Z && git push origin vX.Y.Z`. CI builds, signs the installer and publishes the release with `latest.json`, which the app's updater reads.

Signing needs two repository secrets, `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (made with `npm run tauri signer generate`). The matching public key is in `tauri.conf.json`; the app refuses any update not signed with that key.

<br>

## ✦ Roadmap

Which tweaks made it in, which were dropped as myths or harmful, and what's next: **[ROADMAP.md](ROADMAP.md)**.

<br>

<div align="center">

**[MIT License](LICENSE)** · Made by [Ali El Kassem](https://github.com/AliElKassem0)

</div>
