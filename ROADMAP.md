# Easy Tweaks: roadmap

Triage of the feature list taken from another app's screenshots. Every tweak was checked
against the project rules: real effect, honest label (HKCU vs HKLM), fully revertible.

## Keep: per-user (HKCU), fits the current design (step 1)
Plain registry values, no admin, revertible from backups.json.

| Page | Tweaks |
|---|---|
| Input | Narrator hotkey off · Hover time (`MouseHoverTime`) |
| Debloat | Suggested apps in Start · Silent app installs · Settings suggestions · Windows tips · Lock screen tips · Start recommendations (Win11) · Advertising ID · Tailored experiences · Feedback prompts |
| Visual | Window animations · Transparency · Aero Peek · Aero Shake · Menu delay |
| Windows | Taskbar search box · Task View button · Snap Assist · Show hidden files · Show file extensions · Recent file tracking · Program tracking · Startup app delay |
| Gaming | Game DVR (`GameDVR_Enabled`) · Game Bar capture · Game Bar startup panel |

## Admin mode (step 5, done)
Decision: the whole app runs as admin (`src-tauri/app.manifest`, UAC prompt on every start).
Added from a second feature list. Each tweak is still revertible from backups.json.

| Page | Tweaks |
|---|---|
| Performance | Ultimate Performance plan · Hibernation off · USB selective suspend · PCIe link power saving · Minimum processor state 100% (plugged in) · Power throttling · GPU hardware scheduling · Game Mode · MMCSS Games priority · SystemResponsiveness 10 · Memory compression · NTFS last access · TRIM · Storage Sense · Service shutdown timeout · Nagle · NetworkThrottlingIndex · Delivery Optimization · Defender scan CPU 20% · Memory integrity |
| Visual | "Best performance" visual effects (keeps font smoothing + thumbnails) · Animation effects |
| Windows | Widgets (Win11 policy) · News and Interests (Win10 policy) · Chat button (Win11) |
| Debloat | Activity history · Required diagnostic data only · Game DVR policy · Store apps in background · Edge startup boost / background / sleeping tabs · Chrome background · Remove built-in apps (one-off) |
| Services | DiagTrack + 4 telemetry tasks · SysMain · Windows Search · Print Spooler · MapsBroker · Fax · Remote Registry · Insider service · Touch keyboard · Geolocation · Xbox services · BitLocker service (refused while a drive is protected) |
| Settings | Signed auto-updates (tauri-plugin-updater, latest.json on the newest release), "What's new" from CHANGELOG.md after each update, "update available" pill, optional startup check, minimum version → "Update required" (never when offline, Revert everything always available), Revert everything, About links |
| Checkup | Scan with findings sorted by severity and a Fix button: monitor below its highest refresh rate (switches it), RAM probably without XMP (DDR4 ≤ 2666 / DDR5 ≤ 4800; Windows can't read the kit's rating), games on an HDD (Steam libraryfolders.vdf + Epic manifests), drives almost full, GPU driver > 6 months, Windows 10 out of support, Game DVR, Game Mode, GPU scheduling, memory integrity (trade-off, only shown when on), power plan |
| Dashboard | Safety net: newest Windows restore point, "Create restore point" (Checkpoint-Computer), open System Restore / System Protection. Before the first system-wide tweak per app start, offers to create one if none is from the last 24 h. Reports honestly when Windows skips it (one per 24 h, or protection off) |
| Session | Game Session mode: Start / End. During a session: Ultimate Performance plan, standby list cleared once, chosen background apps closed (reopened as the normal user at the end), notifications paused (`ToastEnabled`), Windows Search + SysMain stopped. State saved to session.json after every step, so a crash mid-session can still be ended |
| Cleanup | Scan + one-click clean: temp files (24 h+), Recycle Bin, downloaded updates, Delivery Optimization cache, crash dumps/error reports, thumbnail cache, GPU shader cache · RAM: in use / modified / cached / free, "Clear cached memory" (standby list, like ISLC/RAMMap, labeled honestly) |
| Tips | XMP/EXPO · Startup apps (opens Task Manager) · Browser settings · Free SSD space · Per-app background permissions · WinUtil / O&O links (never run from the app) · Measuring results |

Some items were on the Dropped list below. They're in now because the user asked for them,
with honest descriptions (no gain claims). Tweaks with a real risk have a warning: the app
asks before applying them and Apply all skips them (memory compression, memory integrity,
touch keyboard service, Xbox services, BitLocker service).

To confirm on Windows: Checkup facts (EnumDisplaySettings refresh rates, Get-PhysicalDisk MediaType per drive, Win32_PhysicalMemory ConfiguredClockSpeed), `ToastEnabled` = 0 pausing notifications without an Explorer restart, `explorer.exe <path>` reopening apps non-elevated, `TaskbarMn` / Widgets policy on 24H2, Defender's
`ScanAvgCPULoadFactor` with Tamper Protection on, `powercfg -duplicatescheme` on Modern
Standby laptops, `TabletInputService` name on Windows 11.

## Keep later: needs new engine work
| Needs | Items |
|---|---|
| Commands | DNS → Cloudflare (browsing/privacy, not game ping) |
| Sliders | Cursor speed · Double-click speed · Cursor blink rate · Menu delay |
| One-off actions (label "can't be undone") | Flush DNS · Windows component cleanup (`DISM /StartComponentCleanup`, takes minutes) · Windows.old |

## Dropped (myth, already default, or harmful)
| Item | Why |
|---|---|
| TDR Delay 60s, Disable TDR Recovery | A GPU hang freezes the whole PC instead of recovering. No FPS gain. |
| Disable Memory Compression | Worse when RAM runs low (added anyway with a warning, see Admin mode) |
| Disable Dynamic Tick | Boot config change, more power use, no proven gain |
| SystemResponsiveness, MMCSS Games, Foreground Quanta / Priority Boost | Only apps that opt into MMCSS (mostly audio); no measured gain in games (first two added anyway, labeled) |
| Mouse / Keyboard Driver Queue | Buffer size, not latency |
| Nagle, NetworkThrottlingIndex, QoS 20%, DNS cache, TTL, MaxUserPorts, TimeWait | Ping myths; games use UDP or already disable Nagle; some are server-only (first two added anyway, labeled) |
| TCP Auto-Tuning / Heuristics / Timestamps, NTFS Last-Access | Already the Windows default, or removed (NTFS Last-Access added anyway: makes the default permanent) |
| NIC Interrupt Moderation / EEE / Flow Control / Power Saving | Different per network driver, can't revert reliably |
| Mouse Trails, Snap To Default, Max Repeat Speed, Game Mode | Already the default (Game Mode added anyway: shows "Already set" on most PCs) |
| Drag threshold, Active Window Tracking | No gaming benefit; the latter only applies to an optional feature that's off by default |
| Fullscreen Optimizations, Honor FSE | Usually neutral or better on modern Windows |
| Cortana, People Bar | Removed in Windows 11, or blocked for outside apps (News & Interests now works through its Win10 policy) |
| Proxy auto-detect | Binary blob value; can break work/school networks |
| Polling rate, "USB Stack", Safe Mode status, Last Sync, Profile | Windows can't set polling rate; the rest has no clear meaning or backend |

## Order
0. ~~Commit + push toggle fix and Dashboard~~
1. ~~HKCU toggles above + page structure (Visual / Windows pages, sections, Apply all / Revert all, "X of N active", active count on Dashboard)~~
2. ~~Engine: apply now (`SystemParametersInfo`) instead of after sign-out, Restart Explorer button, hide tweaks that don't apply to the running Windows version (10 vs 11), tweaks that write to more than one key~~
3. Sliders
4. Dashboard extras (uptime, disk, network, history chart, quick actions), Storage page, custom title bar
5. ~~Admin tweaks: whole app as admin~~ (see Admin mode above). Next: test them all on Windows
