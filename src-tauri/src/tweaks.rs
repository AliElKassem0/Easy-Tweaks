// The tweak table: WHAT each tweak changes. lib.rs has the engine (HOW to apply,
// back up and revert). Adding a tweak = adding an entry here; the tests in lib.rs
// check every entry and run apply -> revert on all of them against the fakes.
//
// Rules (from the project notes):
// - Tweak IDs never change: backups.json is keyed by ID.
// - Never add a change to an existing tweak (old backups wouldn't have it):
//   make a new tweak with a new ID instead.
// - Honest descriptions: say what really changes, no made-up FPS or ping numbers.
use crate::live::Live;
use crate::registry::{Hive, RegValue};
use crate::system::Sys;
use Hive::{Cu, Lm, Users};

// The value a tweak writes. Same as RegValue, but with &'static instead of String / Vec,
// because a `const` can't allocate memory.
pub enum Value {
    Sz(&'static str),
    Dword(u32),
    Bin(&'static [u8]),
}
pub use Value::{Bin, Dword, Sz};

impl Value {
    pub fn to_reg(&self) -> RegValue {
        match self {
            Sz(s) => RegValue::Sz(s.to_string()),
            Dword(n) => RegValue::Dword(*n),
            Bin(b) => RegValue::Binary(b.to_vec()),
        }
    }
}

// One thing a tweak changes. A tweak can have several, of different kinds.
pub enum Change {
    // A registry value. default = the Windows default (None = doesn't exist on a fresh
    // install). Only used if a revert has no backup to go back to.
    Reg { hive: Hive, key: &'static str, name: &'static str, on: Value, default: Option<Value> },
    // The same value under every subkey of `parent` (e.g. every network adapter)
    EachSubkey { hive: Hive, parent: &'static str, name: &'static str, on: Value },
    // A service's startup type: 2 = Automatic, 3 = Manual, 4 = Disabled.
    // Stored in HKLM\SYSTEM\CurrentControlSet\Services\<name>\Start, like `sc config` does.
    Service { name: &'static str, start: u32, default: u32 },
    // A scheduled task the tweak disables. Missing on this PC = skipped.
    Task { path: &'static str },
    // A setting of the ACTIVE power plan (group + setting GUID). dc None = battery unchanged.
    Power { group: &'static str, setting: &'static str, ac: u32, dc: Option<u32> },
    // Copy the hidden Ultimate Performance plan and switch to it
    UltimatePlan,
    // A system setting that's one number (see system.rs)
    Sys { setting: Sys, on: u32, default: u32 },
}

// Short constructors, so the table below stays readable
pub const fn cu(key: &'static str, name: &'static str, on: Value, default: Option<Value>) -> Change {
    Change::Reg { hive: Cu, key, name, on, default }
}
pub const fn lm(key: &'static str, name: &'static str, on: Value, default: Option<Value>) -> Change {
    Change::Reg { hive: Lm, key, name, on, default }
}
pub const fn service(name: &'static str, start: u32, default: u32) -> Change {
    Change::Service { name, start, default }
}
pub const fn task(path: &'static str) -> Change {
    Change::Task { path }
}
pub const fn power(group: &'static str, setting: &'static str, ac: u32, dc: Option<u32>) -> Change {
    Change::Power { group, setting, ac, dc }
}
pub const fn sys(setting: Sys, on: u32, default: u32) -> Change {
    Change::Sys { setting, on, default }
}

// When a change becomes visible
#[derive(Clone, Copy)]
pub enum Effect {
    Now(Live), // right away: live.rs pushes the registry values into the running session
    Instant,   // right away by itself (powercfg, schtasks, ... act immediately)
    Explorer,  // after Explorer restarts (the toast offers a button) or a PC restart
    App,       // after restarting the app it's about (browser policies)
    SignOut,   // after signing out or restarting the PC
}
pub use Effect::{App, Explorer, Instant, Now, SignOut};

// Which Windows versions a tweak does something on
#[derive(Clone, Copy, PartialEq)]
pub enum Version {
    Any,
    Win10, // builds below 22000
    Win11, // builds 22000 and up
}
pub use Version::{Any, Win10, Win11};

// Something that must be true before a tweak may be applied
#[derive(Clone, Copy)]
pub enum Guard {
    BitLockerOff, // no drive is protected by BitLocker
}

pub struct Tweak {
    pub id: &'static str,
    pub page: &'static str,    // sidebar page: see PAGES
    pub section: &'static str, // heading it's grouped under on that page
    pub name: &'static str,
    pub description: &'static str,
    pub changes: &'static [Change],
    pub effect: Effect,
    pub windows: Version,
    // Shown before applying; the frontend asks to confirm, and Apply all skips the tweak
    pub warning: Option<&'static str>,
    pub guard: Option<Guard>,
}

#[cfg_attr(not(test), allow(dead_code))] // checked by the tests
pub const PAGES: &[&str] = &["performance", "input", "visual", "windows", "debloat", "services"];

// Defaults for the fields most tweaks don't set. `..T` at the end of an entry fills them in
// ("struct update syntax").
const T: Tweak = Tweak {
    id: "",
    page: "",
    section: "",
    name: "",
    description: "",
    changes: &[],
    effect: SignOut,
    windows: Any,
    warning: None,
    guard: None,
};

// Keys used by several tweaks
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const SYSTEM_PROFILE: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";
const GAMES_TASK: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games";
const INTERFACES: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
const EDGE: &str = r"SOFTWARE\Policies\Microsoft\Edge";

// Power setting GUIDs (powercfg /query lists them all)
const USB_GROUP: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
const USB_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226"; // 0 = disabled, 1 = enabled
const PCIE_GROUP: &str = "501a4d13-42af-4429-9fd1-a8218c268e20";
const PCIE_ASPM: &str = "ee12f906-d277-404b-b6da-e5fa1a576df5"; // 0 = off, 1 = moderate, 2 = maximum
const CPU_GROUP: &str = "54533251-82be-4824-96c1-47b60b740d00";
const CPU_MIN: &str = "893dee8e-2bef-41e0-89c6-b55d0929964c"; // percent

pub const TWEAKS: &[Tweak] = &[
    // ───────────── Performance ─────────────
    Tweak {
        id: "ultimate_performance_plan",
        page: "performance",
        section: "Power plan",
        name: "Ultimate Performance Power Plan",
        description: "Adds Windows' hidden Ultimate Performance plan and switches to it (no idle power saving for CPU and disks). Uses more power, meant for desktops. Revert switches back and deletes it. Apply this before the power settings below: they change the active plan",
        changes: &[Change::UltimatePlan],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "hibernation_off",
        page: "performance",
        section: "Power plan",
        name: "Disable Hibernation",
        description: "Turns off hibernation and Fast Startup and deletes hiberfil.sys, which frees several GB on the system drive. Shutting down becomes a full shutdown",
        changes: &[sys(Sys::Hibernate, 0, 1)],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "usb_suspend_off",
        page: "performance",
        section: "Power plan",
        name: "Disable USB Selective Suspend",
        description: "USB devices (mouse, headset, audio interface) are never put to sleep to save power. Changes the active power plan",
        changes: &[power(USB_GROUP, USB_SUSPEND, 0, Some(0))],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "pcie_power_saving_off",
        page: "performance",
        section: "Power plan",
        name: "Disable PCIe Link Power Saving",
        description: "PCIe devices (GPU, NVMe SSD) keep their link at full power instead of dropping into power-saving states (Link State Power Management: Off). Changes the active power plan",
        changes: &[power(PCIE_GROUP, PCIE_ASPM, 0, Some(0))],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "min_cpu_state_100",
        page: "performance",
        section: "Power plan",
        name: "Minimum Processor State 100%",
        description: "While plugged in, the CPU never lowers its clock to save power. More heat and power use, meant for desktops. The battery setting stays as it is. Changes the active power plan",
        changes: &[power(CPU_GROUP, CPU_MIN, 100, None)],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "power_throttling_off",
        page: "performance",
        section: "Power plan",
        name: "Disable Power Throttling",
        description: "Windows no longer slows down background apps to save power. Mostly matters on laptops",
        changes: &[lm(r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", "PowerThrottlingOff", Dword(1), None)],
        ..T
    },
    Tweak {
        id: "hags_on",
        page: "performance",
        section: "GPU & games",
        name: "Hardware-Accelerated GPU Scheduling",
        description: "The GPU schedules its own memory work instead of Windows. Needs a supported GPU and driver (GeForce 10 / Radeon RX 5000 and newer); results differ per game",
        // 2 = on, 1 = off
        changes: &[lm(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", Dword(2), None)],
        ..T
    },
    Tweak {
        id: "game_mode_on",
        page: "performance",
        section: "GPU & games",
        name: "Game Mode On",
        description: "While you play, Windows Update doesn't install updates or drivers and the game gets priority. On by default on most PCs",
        // missing = on
        changes: &[cu(r"Software\Microsoft\GameBar", "AutoGameModeEnabled", Dword(1), None)],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "mmcss_games_priority",
        page: "performance",
        section: "GPU & games",
        name: "High Priority for the \"Games\" Multimedia Task",
        description: "Sets the Games task of the multimedia scheduler (MMCSS) to High priority. Only apps that register with MMCSS use it, mostly audio apps: no measured gain in games",
        changes: &[
            lm(GAMES_TASK, "GPU Priority", Dword(8), Some(Dword(8))),
            lm(GAMES_TASK, "Priority", Dword(6), Some(Dword(2))),
            lm(GAMES_TASK, "Scheduling Category", Sz("High"), Some(Sz("Medium"))),
        ],
        ..T
    },
    Tweak {
        id: "system_responsiveness",
        page: "performance",
        section: "GPU & games",
        name: "System Responsiveness 10%",
        description: "Apps that use the multimedia scheduler (mostly audio) leave 10% CPU for background work instead of 20%. 10 instead of 0 keeps audio stable; no measured gain in games",
        changes: &[lm(SYSTEM_PROFILE, "SystemResponsiveness", Dword(10), Some(Dword(20)))],
        ..T
    },
    Tweak {
        id: "memory_compression_off",
        page: "performance",
        section: "Memory & storage",
        name: "Disable Memory Compression",
        description: "Windows stops compressing memory pages, which saves some CPU work. Only for 32 GB of RAM or more: with less, Windows uses the much slower page file sooner",
        changes: &[sys(Sys::MemoryCompression, 0, 1)],
        warning: Some("Only do this with 32 GB of RAM or more. With 8–16 GB the PC can get slower when memory runs low."),
        ..T
    },
    Tweak {
        id: "last_access_off",
        page: "performance",
        section: "Memory & storage",
        name: "Disable NTFS Last Access Time",
        description: "Windows stops saving when each file was last opened. Most PCs already have this off (Windows decides by drive size); this makes it permanent",
        // 0x80000002 = "system managed, off"; 0x80000001 = "user set, off" (what fsutil writes)
        changes: &[lm(r"SYSTEM\CurrentControlSet\Control\FileSystem", "NtfsDisableLastAccessUpdate", Dword(0x8000_0001), Some(Dword(0x8000_0002)))],
        ..T
    },
    Tweak {
        id: "trim_on",
        page: "performance",
        section: "Memory & storage",
        name: "SSD TRIM On",
        description: "Windows tells the SSD which blocks are free, which keeps write speed up. On by default; this turns it back on if something disabled it",
        changes: &[sys(Sys::Trim, 0, 0)],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "storage_sense_on",
        page: "performance",
        section: "Memory & storage",
        name: "Turn On Storage Sense",
        description: "Windows empties the Recycle Bin and deletes temporary files on its own when the drive runs low on space",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "01", Dword(1), None)],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "service_shutdown_fast",
        page: "performance",
        section: "Memory & storage",
        name: "Faster Service Shutdown",
        description: "When shutting down, Windows waits 2 seconds instead of 5 for services to stop. Only affects how long shutdown takes",
        changes: &[lm(r"SYSTEM\CurrentControlSet\Control", "WaitToKillServiceTimeout", Sz("2000"), Some(Sz("5000")))],
        ..T
    },
    Tweak {
        id: "nagle_off",
        page: "performance",
        section: "Network",
        name: "Disable Nagle's Algorithm",
        description: "Small TCP packets are sent right away instead of being grouped (TcpAckFrequency and TCPNoDelay on every network adapter). Most games use UDP or already do this, so only some older TCP games benefit",
        changes: &[
            Change::EachSubkey { hive: Lm, parent: INTERFACES, name: "TcpAckFrequency", on: Dword(1) },
            Change::EachSubkey { hive: Lm, parent: INTERFACES, name: "TCPNoDelay", on: Dword(1) },
        ],
        ..T
    },
    Tweak {
        id: "network_throttling_off",
        page: "performance",
        section: "Network",
        name: "Disable Network Throttling",
        description: "Windows stops limiting network packet processing while media plays. Meant for media playback; no measured gain in game ping",
        changes: &[lm(SYSTEM_PROFILE, "NetworkThrottlingIndex", Dword(0xFFFF_FFFF), Some(Dword(10)))],
        ..T
    },
    Tweak {
        id: "delivery_optimization_off",
        page: "performance",
        section: "Network",
        name: "Stop Sharing Updates With Other PCs",
        description: "Windows Update stops downloading updates from, and uploading them to, other PCs (Delivery Optimization > Allow downloads from other PCs: Off)",
        // HKU\S-1-5-20 = the Network Service account, where Settings saves this switch
        changes: &[Change::Reg {
            hive: Users,
            key: r"S-1-5-20\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings",
            name: "DownloadMode",
            on: Dword(0),
            default: None,
        }],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "defender_cpu_cap",
        page: "performance",
        section: "Security trade-offs",
        name: "Limit Defender Scans to 20% CPU",
        description: "Microsoft Defender stays on, but background scans use about 20% CPU on average at most, instead of 50%. Scans take longer",
        changes: &[sys(Sys::DefenderCpu, 20, 50)],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "memory_integrity_off",
        page: "performance",
        section: "Security trade-offs",
        name: "Disable Memory Integrity",
        description: "Turns off Core isolation > Memory integrity (virtualization-based security). Can improve CPU performance and frame pacing in games, but removes a protection against malicious drivers",
        changes: &[lm(r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", "Enabled", Dword(0), None)],
        warning: Some("Lowers security: malicious or vulnerable drivers become easier to abuse. Windows Security will show a warning until you turn it back on."),
        ..T
    },
    // ───────────── Input ─────────────
    Tweak {
        id: "mouse_accel_off",
        page: "input",
        section: "Mouse",
        name: "Disable Mouse Acceleration",
        description: "Linear 1:1 cursor movement (turns off \"Enhance pointer precision\")",
        changes: &[
            cu(r"Control Panel\Mouse", "MouseSpeed", Sz("0"), Some(Sz("1"))),
            cu(r"Control Panel\Mouse", "MouseThreshold1", Sz("0"), Some(Sz("6"))),
            cu(r"Control Panel\Mouse", "MouseThreshold2", Sz("0"), Some(Sz("10"))),
        ],
        effect: Now(Live::Mouse),
        windows: Any,
        ..T
    },
    Tweak {
        id: "mouse_hover_fast",
        page: "input",
        section: "Mouse",
        name: "Faster Hover Detection",
        description: "Apps that react to the cursor resting on something do so after 100 ms instead of 400 ms",
        changes: &[cu(r"Control Panel\Mouse", "MouseHoverTime", Sz("100"), Some(Sz("400")))], // milliseconds
        effect: Now(Live::HoverTime),
        windows: Any,
        ..T
    },
    // The 3 accessibility "Flags" values are bit fields.
    // Bit 0x4 = "the keyboard shortcut is active". Each tweak clears only that bit.
    Tweak {
        id: "sticky_keys_shortcut_off",
        page: "input",
        section: "Keyboard",
        name: "Disable Sticky Keys Shortcut",
        description: "Pressing Shift 5 times no longer opens the Sticky Keys popup",
        // 510 = 0x1FE -> 506 = 0x1FA
        changes: &[cu(r"Control Panel\Accessibility\StickyKeys", "Flags", Sz("506"), Some(Sz("510")))],
        effect: Now(Live::StickyKeys),
        windows: Any,
        ..T
    },
    Tweak {
        id: "filter_keys_shortcut_off",
        page: "input",
        section: "Keyboard",
        name: "Disable Filter Keys Shortcut",
        description: "Holding right Shift for 8 seconds no longer turns on Filter Keys",
        // 126 = 0x7E -> 122 = 0x7A
        changes: &[cu(r"Control Panel\Accessibility\Keyboard Response", "Flags", Sz("122"), Some(Sz("126")))],
        effect: Now(Live::FilterKeys),
        windows: Any,
        ..T
    },
    Tweak {
        id: "toggle_keys_shortcut_off",
        page: "input",
        section: "Keyboard",
        name: "Disable Toggle Keys Shortcut",
        description: "Holding Num Lock for 5 seconds no longer turns on Toggle Keys",
        // 62 = 0x3E -> 58 = 0x3A
        changes: &[cu(r"Control Panel\Accessibility\ToggleKeys", "Flags", Sz("58"), Some(Sz("62")))],
        effect: Now(Live::ToggleKeys),
        windows: Any,
        ..T
    },
    Tweak {
        id: "narrator_hotkey_off",
        page: "input",
        section: "Keyboard",
        name: "Disable Narrator Shortcut",
        description: "Win + Ctrl + Enter no longer starts Narrator by accident",
        changes: &[cu(r"Software\Microsoft\Narrator\NoRoam", "WinEnterLaunchEnabled", Dword(0), None)],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "keyboard_delay_min",
        page: "input",
        section: "Keyboard",
        name: "Shortest Key Repeat Delay",
        description: "A held key starts repeating after ~250 ms instead of ~500 ms",
        // scale 0-3 (0 = ~250 ms, 3 = ~1 s)
        changes: &[cu(r"Control Panel\Keyboard", "KeyboardDelay", Sz("0"), Some(Sz("1")))],
        effect: Now(Live::KeyboardDelay),
        windows: Any,
        ..T
    },
    // ───────────── Visual ─────────────
    Tweak {
        id: "window_animations_off",
        page: "visual",
        section: "Effects",
        name: "Disable Window Animations",
        description: "Windows minimize and maximize instantly, without the zoom animation",
        changes: &[cu(r"Control Panel\Desktop\WindowMetrics", "MinAnimate", Sz("0"), Some(Sz("1")))],
        effect: Now(Live::MinAnimate),
        windows: Any,
        ..T
    },
    Tweak {
        id: "transparency_off",
        page: "visual",
        section: "Effects",
        name: "Disable Transparency",
        description: "Taskbar, Start and Settings use solid colors instead of see-through blur",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", Dword(0), Some(Dword(1)))],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "aero_peek_off",
        page: "visual",
        section: "Effects",
        name: "Disable Peek",
        description: "Hovering the far corner of the taskbar no longer makes all windows see-through",
        changes: &[cu(r"Software\Microsoft\Windows\DWM", "EnableAeroPeek", Dword(0), Some(Dword(1)))],
        effect: Explorer,
        windows: Any,
        ..T
    },
    Tweak {
        id: "menu_delay_off",
        page: "visual",
        section: "Speed",
        name: "Instant Menus",
        description: "Submenus open immediately instead of after a 400 ms hover delay",
        // milliseconds
        changes: &[cu(r"Control Panel\Desktop", "MenuShowDelay", Sz("0"), Some(Sz("400")))],
        effect: Now(Live::MenuDelay),
        windows: Any,
        ..T
    },
    Tweak {
        id: "startup_delay_off",
        page: "visual",
        section: "Speed",
        name: "Remove Startup App Delay",
        description: "Startup apps launch right after sign-in instead of after Windows' built-in delay",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec", Dword(0), None)],
        effect: SignOut,
        windows: Any,
        ..T
    },
    // ───────────── Windows ─────────────
    // Most Explorer settings live in the same key
    Tweak {
        id: "taskbar_search_off",
        page: "windows",
        section: "Taskbar",
        name: "Hide Taskbar Search",
        description: "Removes the search box from the taskbar. Press Win and type to search, as before",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Search", "SearchboxTaskbarMode", Dword(0), None)],
        effect: Explorer,
        windows: Any,
        ..T
    },
    Tweak {
        id: "task_view_button_off",
        page: "windows",
        section: "Taskbar",
        name: "Hide Task View Button",
        description: "Removes the Task View button from the taskbar. Win + Tab still works",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowTaskViewButton", Dword(0), None)],
        effect: Explorer,
        windows: Any,
        ..T
    },
    Tweak {
        id: "show_file_extensions",
        page: "windows",
        section: "File Explorer",
        name: "Show File Extensions",
        description: "File Explorer shows .exe, .txt, etc., so files like photo.jpg.exe are easy to spot",
        // 1 = hide, 0 = show
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideFileExt", Dword(0), Some(Dword(1)))],
        effect: Explorer,
        windows: Any,
        ..T
    },
    Tweak {
        id: "show_hidden_files",
        page: "windows",
        section: "File Explorer",
        name: "Show Hidden Files",
        description: "File Explorer shows hidden files and folders, like AppData",
        // 1 = show, 2 = hide
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Hidden", Dword(1), Some(Dword(2)))],
        effect: Explorer,
        windows: Any,
        ..T
    },
    Tweak {
        id: "snap_assist_off",
        page: "windows",
        section: "Windows",
        name: "Disable Snap Assist",
        description: "Snapping a window to a side no longer suggests windows to fill the other side",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "SnapAssist", Dword(0), None)],
        effect: Explorer,
        windows: Any,
        ..T
    },
    Tweak {
        id: "aero_shake_off",
        page: "windows",
        section: "Windows",
        name: "Disable Shake to Minimize",
        description: "Shaking a window by its title bar no longer minimizes all others (already off by default on Windows 11)",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "DisallowShaking", Dword(1), None)],
        effect: Explorer,
        windows: Any,
        ..T
    },
    Tweak {
        id: "recent_files_off",
        page: "windows",
        section: "Activity history",
        name: "Don't Track Recent Files",
        description: "Start, Jump Lists and File Explorer stop listing recently opened files",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackDocs", Dword(0), None)],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "app_tracking_off",
        page: "windows",
        section: "Activity history",
        name: "Don't Track App Launches",
        description: "Windows stops counting which apps you open, so Start shows no \"Most used\" list",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", Dword(0), None)],
        effect: SignOut,
        windows: Any,
        ..T
    },
    // ───────────── Debloat ─────────────
    // "SubscribedContent-<number>Enabled" are the switches behind
    // Settings > Privacy > General and Settings > Notifications > Additional settings
    Tweak {
        id: "start_suggestions_off",
        page: "debloat",
        section: "Suggestions & ads",
        name: "Disable App Suggestions in Start",
        description: "Start no longer shows promoted apps from the Microsoft Store (Windows 10)",
        changes: &[
            cu(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338388Enabled", Dword(0), Some(Dword(1))),
            cu(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SystemPaneSuggestionsEnabled", Dword(0), Some(Dword(1))),
        ],
        effect: SignOut,
        windows: Win10,
        ..T
    },
    Tweak {
        id: "start_recommendations_off",
        page: "debloat",
        section: "Suggestions & ads",
        name: "Disable Start Recommendations",
        description: "Start no longer recommends tips, shortcuts and new apps (Windows 11)",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_IrisRecommendations", Dword(0), None)],
        effect: SignOut,
        windows: Win11,
        ..T
    },
    Tweak {
        id: "settings_suggestions_off",
        page: "debloat",
        section: "Suggestions & ads",
        name: "Disable Suggestions in Settings",
        description: "The Settings app no longer shows suggested content",
        changes: &[
            cu(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338393Enabled", Dword(0), Some(Dword(1))),
            cu(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353694Enabled", Dword(0), Some(Dword(1))),
            cu(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353696Enabled", Dword(0), Some(Dword(1))),
        ],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "windows_tips_off",
        page: "debloat",
        section: "Suggestions & ads",
        name: "Disable Tips Notifications",
        description: "No more \"tips and suggestions\" notifications while using Windows",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338389Enabled", Dword(0), Some(Dword(1)))],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "lock_screen_tips_off",
        page: "debloat",
        section: "Suggestions & ads",
        name: "Disable Lock Screen Tips",
        description: "The lock screen no longer shows fun facts, tips and promotions",
        changes: &[
            cu(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenOverlayEnabled", Dword(0), Some(Dword(1))),
            cu(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338387Enabled", Dword(0), Some(Dword(1))),
        ],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "silent_installs_off",
        page: "debloat",
        section: "Suggestions & ads",
        name: "Stop Silent App Installs",
        description: "Windows stops installing suggested apps in the background (doesn't remove ones already installed)",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SilentInstalledAppsEnabled", Dword(0), Some(Dword(1)))],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "bing_search_off",
        page: "debloat",
        section: "Suggestions & ads",
        name: "Disable Web Results in Start Search",
        description: "Start menu search shows only local results, no Bing web results (mainly Windows 10; newer Windows 11 builds may ignore it)",
        // missing = web results on
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Search", "BingSearchEnabled", Dword(0), None)],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "advertising_id_off",
        page: "debloat",
        section: "Privacy",
        name: "Disable Advertising ID",
        description: "Apps can no longer use your advertising ID to show personalized ads",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", Dword(0), Some(Dword(1)))],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "tailored_experiences_off",
        page: "debloat",
        section: "Privacy",
        name: "Disable Tailored Experiences",
        description: "Microsoft stops using your diagnostic data for personalized tips and ads",
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", Dword(0), Some(Dword(1)))],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "feedback_prompts_off",
        page: "debloat",
        section: "Privacy",
        name: "Disable Feedback Prompts",
        description: "Windows stops asking you for feedback (Feedback frequency: Never)",
        changes: &[cu(r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", Dword(0), None)],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "game_dvr_master_off",
        page: "debloat",
        section: "Xbox Game Bar",
        name: "Disable Game DVR",
        description: "Turns off Game DVR, Windows' built-in game recording",
        changes: &[cu(r"System\GameConfigStore", "GameDVR_Enabled", Dword(0), Some(Dword(1)))],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "game_dvr_off", // older ID kept on purpose: backups.json is keyed by ID
        page: "debloat",
        section: "Xbox Game Bar",
        name: "Disable Game Bar Capture",
        description: "Turns off recording clips and screenshots with Xbox Game Bar",
        // doesn't exist until changed in Settings; missing = capture allowed
        changes: &[cu(r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", Dword(0), None)],
        effect: SignOut,
        windows: Any,
        ..T
    },
    Tweak {
        id: "game_bar_tips_off",
        page: "debloat",
        section: "Xbox Game Bar",
        name: "Disable Game Bar Tips",
        description: "Game Bar no longer shows its tips panel when it opens",
        changes: &[cu(r"Software\Microsoft\GameBar", "ShowStartupPanel", Dword(0), None)],
        effect: SignOut,
        windows: Any,
        ..T
    },
    // ───────────── Visual (added with admin mode) ─────────────
    Tweak {
        id: "visual_best_performance",
        page: "visual",
        section: "Effects",
        name: "Visual Effects: Best Performance",
        description: "Like \"Adjust for best performance\" in System Properties (no fading, sliding, shadows or taskbar animations), but keeps smooth fonts and thumbnails",
        changes: &[
            // Each bit is one effect; 90 12 03 80 is "best performance" (see System Properties)
            cu(r"Control Panel\Desktop", "UserPreferencesMask", Bin(&[0x90, 0x12, 0x03, 0x80, 0x10, 0x00, 0x00, 0x00]), Some(Bin(&[0x9E, 0x1E, 0x07, 0x80, 0x12, 0x00, 0x00, 0x00]))),
            cu(r"Control Panel\Desktop", "DragFullWindows", Sz("0"), Some(Sz("1"))),
            cu(ADVANCED, "ListviewAlphaSelect", Dword(0), None),
            cu(ADVANCED, "ListviewShadow", Dword(0), None),
            cu(ADVANCED, "TaskbarAnimations", Dword(0), None),
            // 3 = "Custom" in System Properties
            cu(r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects", "VisualFXSetting", Dword(3), None),
        ],
        effect: SignOut,
        ..T
    },
    Tweak {
        id: "animation_effects_off",
        page: "visual",
        section: "Effects",
        name: "Disable Animation Effects",
        description: "Same as Settings > Accessibility > Visual effects > Animation effects: Windows and apps skip most interface animations",
        changes: &[sys(Sys::ClientAnimation, 0, 1)],
        effect: Instant,
        ..T
    },
    // ───────────── Windows (added with admin mode) ─────────────
    Tweak {
        id: "widgets_off",
        page: "windows",
        section: "Taskbar",
        name: "Disable Widgets",
        description: "Removes the Widgets button and board from the taskbar (Windows 11 policy, for all users)",
        changes: &[lm(r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", Dword(0), None)],
        windows: Win11,
        ..T
    },
    Tweak {
        id: "news_interests_off",
        page: "windows",
        section: "Taskbar",
        name: "Disable News and Interests",
        description: "Removes the weather and news button from the taskbar (Windows 10 policy, for all users)",
        changes: &[lm(r"SOFTWARE\Policies\Microsoft\Windows\Windows Feeds", "EnableFeeds", Dword(0), None)],
        windows: Win10,
        ..T
    },
    Tweak {
        id: "chat_icon_off",
        page: "windows",
        section: "Taskbar",
        name: "Hide Chat Button",
        description: "Removes the Teams Chat button from the taskbar (Windows 11 before 23H2; newer versions don't have it)",
        changes: &[cu(ADVANCED, "TaskbarMn", Dword(0), None)],
        effect: Explorer,
        windows: Win11,
        ..T
    },
    // ───────────── Debloat (added with admin mode) ─────────────
    Tweak {
        id: "activity_history_off",
        page: "debloat",
        section: "Privacy",
        name: "Disable Activity History",
        description: "Windows stops collecting and uploading the apps, files and websites you use (Activity history policy)",
        changes: &[
            lm(r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableActivityFeed", Dword(0), None),
            lm(r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", Dword(0), None),
            lm(r"SOFTWARE\Policies\Microsoft\Windows\System", "UploadUserActivities", Dword(0), None),
        ],
        ..T
    },
    Tweak {
        id: "diagnostic_data_required",
        page: "debloat",
        section: "Privacy",
        name: "Required Diagnostic Data Only",
        description: "Turns off optional diagnostic data with a policy. Settings will then say \"Some settings are managed by your organization\"",
        // 1 = Required (basic). 0 only works on Enterprise/Education.
        changes: &[lm(r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", Dword(1), None)],
        ..T
    },
    Tweak {
        id: "game_dvr_policy_off",
        page: "debloat",
        section: "Xbox Game Bar",
        name: "Block Game DVR for All Users",
        description: "Policy that turns off Game DVR for every account on this PC, not just yours",
        changes: &[lm(r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR", Dword(0), None)],
        ..T
    },
    Tweak {
        id: "background_apps_off",
        page: "debloat",
        section: "Background apps",
        name: "Stop Store Apps Running in the Background",
        description: "Microsoft Store apps (Weather, Phone Link, ...) can no longer run in the background, for all users. Apps that need it only send notifications while open",
        // 2 = force deny
        changes: &[lm(r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy", "LetAppsRunInBackground", Dword(2), None)],
        ..T
    },
    Tweak {
        id: "edge_startup_boost_off",
        page: "debloat",
        section: "Browsers",
        name: "Edge: Disable Startup Boost",
        description: "Edge no longer starts hidden when you sign in. Edge will show \"Your browser is managed by your organization\"",
        changes: &[lm(EDGE, "StartupBoostEnabled", Dword(0), None)],
        effect: App,
        ..T
    },
    Tweak {
        id: "edge_background_off",
        page: "debloat",
        section: "Browsers",
        name: "Edge: Stop Running After Closing",
        description: "Edge extensions and apps stop running in the background after you close Edge",
        changes: &[lm(EDGE, "BackgroundModeEnabled", Dword(0), None)],
        effect: App,
        ..T
    },
    Tweak {
        id: "edge_sleeping_tabs_on",
        page: "debloat",
        section: "Browsers",
        name: "Edge: Sleeping Tabs On",
        description: "Edge puts tabs you haven't used for a while to sleep, which frees memory and CPU",
        changes: &[lm(EDGE, "SleepingTabsEnabled", Dword(1), None)],
        effect: App,
        ..T
    },
    Tweak {
        id: "chrome_background_off",
        page: "debloat",
        section: "Browsers",
        name: "Chrome: Stop Running After Closing",
        description: "Chrome extensions and apps stop running in the background after you close Chrome. Chrome will show \"Managed by your organization\"",
        changes: &[lm(r"SOFTWARE\Policies\Google\Chrome", "BackgroundModeEnabled", Dword(0), None)],
        effect: App,
        ..T
    },
    // ───────────── Services ─────────────
    // Startup type 4 = Disabled. The default is what a fresh Windows install has.
    // The tweak is hidden if the service isn't installed (see `available` in lib.rs).
    Tweak {
        id: "diagtrack_off",
        page: "services",
        section: "Telemetry",
        name: "Disable Telemetry Service",
        description: "Connected User Experiences and Telemetry (DiagTrack) stops sending diagnostic data to Microsoft",
        changes: &[service("DiagTrack", 4, 2)],
        ..T
    },
    Tweak {
        id: "telemetry_tasks_off",
        page: "services",
        section: "Telemetry",
        name: "Disable Telemetry Scheduled Tasks",
        description: "Disables Microsoft Compatibility Appraiser, ProgramDataUpdater, Consolidator and UsbCeip, which collect compatibility and usage data. Tasks this PC doesn't have are skipped",
        changes: &[
            task(r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser"),
            task(r"\Microsoft\Windows\Application Experience\ProgramDataUpdater"),
            task(r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator"),
            task(r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip"),
        ],
        effect: Instant,
        ..T
    },
    Tweak {
        id: "sysmain_off",
        page: "services",
        section: "Performance",
        name: "Disable SysMain (Superfetch)",
        description: "Windows stops preloading your apps into RAM. Frees memory and avoids disk activity spikes; apps you use a lot may start a bit slower",
        changes: &[service("SysMain", 4, 2)],
        ..T
    },
    Tweak {
        id: "windows_search_off",
        page: "services",
        section: "Performance",
        name: "Disable Windows Search Indexing",
        description: "Files are no longer indexed in the background. Start still finds apps and settings, but searching files in Start and File Explorer gets slower, and Outlook search can stop working",
        changes: &[service("WSearch", 4, 2)],
        ..T
    },
    Tweak {
        id: "print_spooler_off",
        page: "services",
        section: "Features you may not use",
        name: "Disable Print Spooler",
        description: "Only if you never print: printing and \"Microsoft Print to PDF\" stop working",
        changes: &[service("Spooler", 4, 2)],
        ..T
    },
    Tweak {
        id: "maps_broker_off",
        page: "services",
        section: "Features you may not use",
        name: "Disable Downloaded Maps Manager",
        description: "Offline maps for the Maps app are no longer downloaded or updated",
        changes: &[service("MapsBroker", 4, 2)],
        ..T
    },
    Tweak {
        id: "fax_off",
        page: "services",
        section: "Features you may not use",
        name: "Disable Fax",
        description: "Sending and receiving faxes from this PC stops working",
        changes: &[service("Fax", 4, 3)],
        ..T
    },
    Tweak {
        id: "remote_registry_off",
        page: "services",
        section: "Features you may not use",
        name: "Disable Remote Registry",
        description: "Nobody can edit this PC's registry over the network. Already disabled on a fresh install",
        changes: &[service("RemoteRegistry", 4, 4)],
        ..T
    },
    Tweak {
        id: "insider_service_off",
        page: "services",
        section: "Features you may not use",
        name: "Disable Windows Insider Service",
        description: "Only if you don't use Windows Insider preview builds",
        changes: &[service("wisvc", 4, 3)],
        ..T
    },
    Tweak {
        id: "touch_keyboard_off",
        page: "services",
        section: "Features you may not use",
        name: "Disable Touch Keyboard and Handwriting",
        description: "For PCs without a touchscreen or pen: the on-screen touch keyboard and handwriting panel stop working",
        changes: &[service("TabletInputService", 4, 3)],
        warning: Some("On some PCs typing in Start search, the emoji panel (Win + .) or Store apps stops working. Revert this if it happens."),
        ..T
    },
    Tweak {
        id: "geolocation_off",
        page: "services",
        section: "Features you may not use",
        name: "Disable Geolocation Service",
        description: "Windows and apps can no longer find your location (weather, maps, Find my device, automatic time zone)",
        changes: &[service("lfsvc", 4, 3)],
        ..T
    },
    Tweak {
        id: "xbox_services_off",
        page: "services",
        section: "Xbox",
        name: "Disable Xbox Services",
        description: "Xbox Accessory Management, Live Auth Manager, Live Game Save and Live Networking. Only if you never use Game Pass, the Xbox app or Microsoft Store games",
        changes: &[
            service("XboxGipSvc", 4, 3),
            service("XblAuthManager", 4, 3),
            service("XblGameSave", 4, 3),
            service("XboxNetApiSvc", 4, 3),
        ],
        warning: Some("Game Pass and Microsoft Store games can't sign in or sync saves until you revert this. Xbox controllers' firmware updates also stop."),
        ..T
    },
    Tweak {
        id: "bitlocker_service_off",
        page: "services",
        section: "Encryption",
        name: "Disable BitLocker Service",
        description: "Only if BitLocker is off on every drive. Easy Tweaks checks this first and refuses if any drive is protected",
        changes: &[service("BDESVC", 4, 3)],
        warning: Some("If a drive gets encrypted later (BitLocker or device encryption), Windows can't unlock or manage it while this service is disabled."),
        guard: Some(Guard::BitLockerOff),
        ..T
    },
];

// Built-in apps that can be removed with one click. Not a toggle: removing can't be
// undone from a backup, the app has to be reinstalled from the Microsoft Store.
pub struct StoreApp {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub packages: &'static [&'static str], // Appx package names (Get-AppxPackage)
}

pub const APPS: &[StoreApp] = &[
    StoreApp { id: "weather", name: "Weather", description: "MSN Weather", packages: &["Microsoft.BingWeather"] },
    StoreApp { id: "news", name: "News", description: "Microsoft News / MSN", packages: &["Microsoft.BingNews"] },
    StoreApp { id: "get_help", name: "Get Help", description: "Microsoft's support chat app", packages: &["Microsoft.GetHelp"] },
    StoreApp { id: "tips", name: "Tips", description: "Windows tips and getting-started guide", packages: &["Microsoft.Getstarted"] },
    StoreApp { id: "solitaire", name: "Solitaire Collection", description: "Microsoft Solitaire Collection (has ads)", packages: &["Microsoft.MicrosoftSolitaireCollection"] },
    StoreApp { id: "people", name: "People", description: "Windows 10 contacts app", packages: &["Microsoft.People"] },
    StoreApp { id: "feedback_hub", name: "Feedback Hub", description: "Sends feedback to Microsoft", packages: &["Microsoft.WindowsFeedbackHub"] },
    StoreApp { id: "phone_link", name: "Phone Link", description: "Connects an Android phone or iPhone to the PC", packages: &["Microsoft.YourPhone"] },
    StoreApp { id: "clipchamp", name: "Clipchamp", description: "Video editor", packages: &["Clipchamp.Clipchamp"] },
    StoreApp {
        id: "teams",
        name: "Microsoft Teams",
        description: "Both Teams apps, including the one used for work or school accounts",
        packages: &["MicrosoftTeams", "MSTeams"],
    },
];
