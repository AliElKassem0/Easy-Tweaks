// PC Checkup: looks for real, measurable problems and says how to fix them.
//
// Two halves:
// - collecting facts (monitors, RAM, drives, game folders, GPU drivers) goes through the
//   System trait, so Windows and the fake each provide them;
// - `evaluate()` turns the facts into findings. It's a plain function of its inputs, so the
//   tests can feed it any situation ("60 Hz on a 165 Hz monitor") and check the result.
use crate::registry::{Hive, RegValue, Registry};
use crate::system::{BALANCED, ULTIMATE_TEMPLATE};

#[derive(Clone, Debug, serde::Serialize)]
pub struct Display {
    pub device: String, // e.g. \\.\DISPLAY1 (what Windows calls the output)
    pub name: String,   // monitor name, e.g. "ASUS VG27AQ" (often "Generic PnP Monitor")
    pub width: u32,
    pub height: u32,
    pub hz: u32,     // current refresh rate
    pub max_hz: u32, // highest Windows offers at this resolution
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct MemoryModule {
    pub capacity: u64,       // bytes
    pub configured_mts: u32, // speed it runs at right now, MT/s
    pub kind: String,        // "DDR4", "DDR5", ... ("" if unknown)
    pub part: String,        // part number, e.g. F4-3600C16-8GVKC
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Drive {
    pub letter: String,    // "C"
    pub ssd: Option<bool>, // None = Windows doesn't know
    pub size: u64,
    pub free: u64,
    pub system: bool, // Windows is installed here
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Gpu {
    pub name: String,
    pub driver: String,
    pub driver_date: u64, // Unix seconds, 0 = unknown
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Bad,  // costs you performance, easy to fix
    Warn, // worth a look
    Info, // a trade-off, your call
    Ok,
}

// What the "Fix" button does. `tag = "kind"` = JSON like {"kind": "tweak", "id": "..."}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Fix {
    Tweak { id: &'static str, admin: bool }, // apply one of our tweaks (admin: lib.rs fills it in)
    Page { page: &'static str },            // open a page of the app
    Refresh { device: String, hz: u32 },    // switch a monitor's refresh rate
    Link { url: &'static str, label: String }, // open a website
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Finding {
    pub id: String,
    pub status: Status,
    pub title: String,
    pub summary: String,
    pub fix: Option<Fix>,
    pub fix_label: Option<String>,
}

pub struct Facts {
    pub displays: Vec<Display>,
    pub memory: Vec<MemoryModule>,
    pub drives: Vec<Drive>,
    pub libraries: Vec<String>, // game folders (Steam, Epic)
    pub gpus: Vec<Gpu>,
    pub build: Option<u32>,
    pub active_plan: Option<String>,
    pub now: u64, // Unix seconds (passed in so tests can pick the date)
}

const POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const DAY: u64 = 86_400;

fn gb(bytes: u64) -> String {
    let g = bytes as f64 / (1u64 << 30) as f64;
    // 32.0 -> "32 GB", 37.6 -> "37.6 GB", 476.3 -> "476 GB"
    if g >= 100.0 || (g - g.round()).abs() < 0.05 { format!("{:.0} GB", g) } else { format!("{:.1} GB", g) }
}

fn finding(id: &str, status: Status, title: impl Into<String>, summary: impl Into<String>) -> Finding {
    Finding { id: id.into(), status, title: title.into(), summary: summary.into(), fix: None, fix_label: None }
}

impl Finding {
    fn fix(mut self, fix: Fix, label: impl Into<String>) -> Self {
        self.fix = Some(fix);
        self.fix_label = Some(label.into());
        self
    }
}

fn read_dword(reg: &dyn Registry, hive: Hive, key: &str, name: &str) -> Option<u32> {
    match reg.read(hive, key, name) {
        Ok(Some(RegValue::Dword(n))) => Some(n),
        _ => None,
    }
}

pub fn evaluate(f: &Facts, reg: &dyn Registry) -> Vec<Finding> {
    let mut out = Vec::new();

    // 1. Monitors below their highest refresh rate (very common after a new monitor or cable)
    let slow: Vec<&Display> = f.displays.iter().filter(|d| d.max_hz > d.hz + 1).collect();
    for d in &slow {
        out.push(
            finding(
                &format!("refresh:{}", d.device),
                Status::Bad,
                format!("Monitor runs at {} Hz instead of {} Hz", d.hz, d.max_hz),
                format!(
                    "{} ({}×{}) supports up to {} Hz. A higher refresh rate means smoother motion and less input lag in every game",
                    d.name, d.width, d.height, d.max_hz
                ),
            )
            .fix(Fix::Refresh { device: d.device.clone(), hz: d.max_hz }, format!("Switch to {} Hz", d.max_hz)),
        );
    }
    if slow.is_empty() && !f.displays.is_empty() {
        let rates: Vec<String> = f.displays.iter().map(|d| format!("{} Hz", d.hz)).collect();
        out.push(finding("refresh", Status::Ok, "Monitors at their highest refresh rate", rates.join(", ")));
    }

    // 2. RAM speed. Windows reports the speed the RAM runs at, not the rating on the box, so
    //    this can only say "probably": JEDEC defaults are DDR4 ≤ 2666 and DDR5 ≤ 4800.
    if let Some(speed) = f.memory.iter().map(|m| m.configured_mts).filter(|&s| s > 0).min() {
        let total: u64 = f.memory.iter().map(|m| m.capacity).sum();
        let kind = f.memory.iter().map(|m| m.kind.as_str()).find(|k| !k.is_empty()).unwrap_or("");
        let part = f.memory.iter().map(|m| m.part.as_str()).find(|p| !p.is_empty()).unwrap_or("unknown");
        let slow = (kind == "DDR4" && speed <= 2666) || (kind == "DDR5" && speed <= 4800);
        let label = format!("{} {} at {} MT/s", gb(total), kind, speed).replace("  ", " ");
        out.push(if slow {
            finding(
                "ram",
                Status::Warn,
                "RAM probably runs at its default speed",
                format!(
                    "{}. Gaming RAM is usually rated faster ({}), but only runs that fast with XMP/EXPO turned on in the BIOS. Part number: {}",
                    label,
                    if kind == "DDR5" { "DDR5-6000 is common" } else { "DDR4-3200 to 3600 is common" },
                    part
                ),
            )
            .fix(Fix::Page { page: "tips" }, "How to turn on XMP")
        } else {
            finding("ram", Status::Ok, "RAM speed looks right", label)
        });
    }

    // 3. Game folders on a hard disk
    let letter = |path: &str| path.chars().next().map(|c| c.to_ascii_uppercase().to_string());
    let on_hdd: Vec<&String> = f
        .libraries
        .iter()
        .filter(|lib| f.drives.iter().any(|d| d.ssd == Some(false) && letter(lib).as_deref() == Some(d.letter.as_str())))
        .collect();
    if !on_hdd.is_empty() {
        let mut letters: Vec<String> = on_hdd.iter().filter_map(|l| letter(l)).map(|l| format!("{}:", l)).collect();
        letters.dedup();
        out.push(finding(
            "games_hdd",
            Status::Warn,
            "Games on a hard drive",
            format!(
                "{} game folder{} on {} (HDD). Games on an SSD load much faster and stutter less when streaming in new areas. Steam can move games: Properties > Installed Files > Move install folder",
                on_hdd.len(),
                if on_hdd.len() == 1 { "" } else { "s" },
                letters.join(", ")
            ),
        ));
    } else if !f.libraries.is_empty() {
        out.push(finding("games_hdd", Status::Ok, "Your games are on SSDs", format!("{} game folder(s) found", f.libraries.len())));
    }

    // 4. Drives running out of space (Windows itself needs room on the system drive)
    let mut full = false;
    for d in f.drives.iter().filter(|d| d.size > 0) {
        let pct = d.free as f64 / d.size as f64 * 100.0;
        let limit = if d.system { 15.0 } else { 10.0 };
        if pct < limit {
            full = true;
            let mut x = finding(
                &format!("space:{}", d.letter),
                Status::Warn,
                format!("Drive {}: is almost full", d.letter),
                format!(
                    "{} free of {} ({:.0}%).{}",
                    gb(d.free),
                    gb(d.size),
                    pct,
                    if d.system { " Windows updates and the page file need room here, and SSDs slow down when nearly full" } else { " SSDs slow down when nearly full" }
                ),
            );
            if d.system {
                x = x.fix(Fix::Page { page: "cleanup" }, "Free up space");
            }
            out.push(x);
        }
    }
    if !full && !f.drives.is_empty() {
        out.push(finding("space", Status::Ok, "Enough free space on all drives", ""));
    }

    // 5. Old GPU driver (new drivers often fix bugs and improve performance in recent games)
    for g in f.gpus.iter().filter(|g| g.driver_date > 0 && !g.name.contains("Microsoft Basic")) {
        let days = f.now.saturating_sub(g.driver_date) / DAY;
        let lower = g.name.to_lowercase();
        let (url, vendor) = if lower.contains("nvidia") {
            ("https://www.nvidia.com/en-us/drivers/", "NVIDIA")
        } else if lower.contains("amd") || lower.contains("radeon") {
            ("https://www.amd.com/en/support/download/drivers.html", "AMD")
        } else {
            ("https://www.intel.com/content/www/us/en/download-center/home.html", "Intel")
        };
        out.push(if days > 180 {
            finding(
                "gpu_driver",
                Status::Warn,
                format!("GPU driver is {} months old", days / 30),
                format!("{}, driver {}. New drivers often fix bugs and improve performance in recent games", g.name, g.driver),
            )
            .fix(Fix::Link { url, label: vendor.into() }, format!("Get the {} driver", vendor))
        } else {
            finding("gpu_driver", Status::Ok, "GPU driver is recent", format!("{}, driver {} ({} days old)", g.name, g.driver, days))
        });
    }

    // 6. Windows 10 is out of support
    if let Some(b) = f.build {
        out.push(if b < 22000 {
            finding(
                "windows",
                Status::Warn,
                "Windows 10 no longer gets security updates",
                "Free support ended on 14 October 2025. Windows 11 is free on PCs that meet its requirements",
            )
            .fix(Fix::Link { url: "https://www.microsoft.com/windows/windows-11", label: "Windows 11".into() }, "About Windows 11")
        } else {
            finding("windows", Status::Ok, "Windows 11", format!("Build {}", b))
        });
    }

    // 7. Settings we have tweaks for
    let dvr = read_dword(reg, Hive::Cu, r"System\GameConfigStore", "GameDVR_Enabled").unwrap_or(1);
    out.push(if dvr != 0 {
        finding("game_dvr", Status::Warn, "Game DVR can record in the background", "Windows' built-in game recording is on. If you don't use it, turning it off saves some GPU and disk work")
            .fix(Fix::Tweak { id: "game_dvr_master_off", admin: false }, "Turn off Game DVR")
    } else {
        finding("game_dvr", Status::Ok, "Game DVR is off", "")
    });

    let game_mode = read_dword(reg, Hive::Cu, r"Software\Microsoft\GameBar", "AutoGameModeEnabled").unwrap_or(1);
    out.push(if game_mode == 0 {
        finding("game_mode", Status::Warn, "Game Mode is off", "With Game Mode on, Windows Update doesn't install updates while you play")
            .fix(Fix::Tweak { id: "game_mode_on", admin: false }, "Turn on Game Mode")
    } else {
        finding("game_mode", Status::Ok, "Game Mode is on", "")
    });

    let hags = read_dword(reg, Hive::Lm, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode");
    out.push(if hags == Some(2) {
        finding("hags", Status::Ok, "GPU scheduling is on", "")
    } else {
        finding("hags", Status::Info, "Hardware-accelerated GPU scheduling is off", "Can lower latency on supported GPUs (GeForce 10 / Radeon RX 5000 and newer); results differ per game")
            .fix(Fix::Tweak { id: "hags_on", admin: false }, "Turn on")
    });

    // Memory integrity: only mentioned when on, as a trade-off. Never praised for being off.
    let hvci = read_dword(reg, Hive::Lm, r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", "Enabled");
    if hvci == Some(1) {
        out.push(
            finding("hvci", Status::Info, "Memory integrity is on", "Protects against malicious drivers, but can cost some performance in games. It's a security trade-off: your call")
                .fix(Fix::Page { page: "performance" }, "See the option"),
        );
    }

    // 8. Power plan
    if let Some(plan) = &f.active_plan {
        out.push(if plan == POWER_SAVER {
            finding("power", Status::Bad, "Power saver plan is active", "The CPU is held back to save power")
                .fix(Fix::Tweak { id: "ultimate_performance_plan", admin: false }, "Use Ultimate Performance")
        } else if plan == BALANCED {
            finding("power", Status::Info, "Balanced power plan", "Fine for most PCs. Ultimate Performance removes idle power saving, mainly useful on desktops")
                .fix(Fix::Tweak { id: "ultimate_performance_plan", admin: false }, "Use Ultimate Performance")
        } else if plan == HIGH_PERFORMANCE || plan == ULTIMATE_TEMPLATE {
            finding("power", Status::Ok, "High performance power plan", "")
        } else {
            finding("power", Status::Ok, "Custom power plan", "")
        });
    }

    // Worst first: bad, warn, info, ok (stable sort keeps the order above within a group)
    out.sort_by_key(|x| x.status as u8);
    out
}

// Steam's library list (steamapps/libraryfolders.vdf) has lines like
//     "path"		"D:\\SteamLibrary"
// Returns those paths, with the doubled backslashes made single.
#[cfg_attr(not(windows), allow(dead_code))] // used by windows_system.rs
pub fn steam_libraries(vdf: &str) -> Vec<String> {
    vdf.lines()
        .filter(|l| l.trim_start().starts_with("\"path\""))
        .filter_map(|l| l.trim().trim_end_matches('"').rsplit('"').next().map(|p| p.replace("\\\\", "\\")))
        .filter(|p| !p.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::FakeRegistry;

    fn facts() -> Facts {
        Facts {
            displays: vec![],
            memory: vec![],
            drives: vec![],
            libraries: vec![],
            gpus: vec![],
            build: None,
            active_plan: None,
            now: 1_800_000_000,
        }
    }

    #[test]
    fn slow_monitor_is_the_worst_finding() {
        let mut f = facts();
        f.displays.push(Display { device: r"\\.\DISPLAY1".into(), name: "VG27AQ".into(), width: 2560, height: 1440, hz: 60, max_hz: 165 });
        let out = evaluate(&f, &FakeRegistry::new([]));
        assert_eq!(out[0].status, Status::Bad);
        assert_eq!(out[0].title, "Monitor runs at 60 Hz instead of 165 Hz");
        assert_eq!(out[0].fix, Some(Fix::Refresh { device: r"\\.\DISPLAY1".into(), hz: 165 }));
        // and an exact 59.94/60 difference isn't flagged
        f.displays[0].max_hz = 61;
        assert!(evaluate(&f, &FakeRegistry::new([])).iter().any(|x| x.id == "refresh" && x.status == Status::Ok));
    }

    #[test]
    fn ram_and_drives() {
        let mut f = facts();
        f.memory = vec![MemoryModule { capacity: 16 << 30, configured_mts: 2133, kind: "DDR4".into(), part: "F4-3600C16".into() }; 2];
        f.drives = vec![
            Drive { letter: "C".into(), ssd: Some(true), size: 500 << 30, free: 40 << 30, system: true },
            Drive { letter: "D".into(), ssd: Some(false), size: 2000 << 30, free: 900 << 30, system: false },
        ];
        f.libraries = vec![r"D:\SteamLibrary".into(), r"C:\Program Files (x86)\Steam".into()];
        let out = evaluate(&f, &FakeRegistry::new([]));
        let get = |id: &str| out.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("no {}", id));
        assert_eq!(get("ram").status, Status::Warn);
        assert!(get("ram").summary.starts_with("32 GB DDR4 at 2133 MT/s"));
        assert_eq!(get("games_hdd").status, Status::Warn);
        assert!(get("games_hdd").summary.contains("D:"));
        assert_eq!(get("space:C").fix, Some(Fix::Page { page: "cleanup" })); // 8% < 15% on the system drive
        assert!(out.iter().all(|x| x.id != "space:D"));

        f.memory[0].configured_mts = 3600;
        f.memory[1].configured_mts = 3600;
        assert_eq!(evaluate(&f, &FakeRegistry::new([])).iter().find(|x| x.id == "ram").unwrap().status, Status::Ok);
    }

    #[test]
    fn registry_based_checks() {
        let mut reg = FakeRegistry::new([]);
        let f = facts();
        let out = evaluate(&f, &reg);
        assert!(out.iter().any(|x| x.id == "game_dvr" && x.status == Status::Warn), "missing GameDVR_Enabled = on");
        assert!(out.iter().all(|x| x.id != "hvci"), "memory integrity off is never listed");
        reg.write(Hive::Cu, r"System\GameConfigStore", "GameDVR_Enabled", &RegValue::Dword(0)).unwrap();
        reg.write(Hive::Lm, r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", "Enabled", &RegValue::Dword(1)).unwrap();
        let out = evaluate(&f, &reg);
        assert!(out.iter().any(|x| x.id == "game_dvr" && x.status == Status::Ok));
        assert!(out.iter().any(|x| x.id == "hvci" && x.status == Status::Info));
    }

    #[test]
    fn old_driver_and_windows_10() {
        let mut f = facts();
        f.gpus.push(Gpu { name: "NVIDIA GeForce RTX 3070".into(), driver: "31.0.15.3623".into(), driver_date: f.now - 240 * DAY });
        f.build = Some(19045);
        let out = evaluate(&f, &FakeRegistry::new([]));
        let driver = out.iter().find(|x| x.id == "gpu_driver").unwrap();
        assert_eq!(driver.title, "GPU driver is 8 months old");
        assert!(matches!(driver.fix, Some(Fix::Link { url, .. }) if url.contains("nvidia")));
        assert_eq!(out.iter().find(|x| x.id == "windows").unwrap().status, Status::Warn);
    }

    #[test]
    fn parses_steam_library_file() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}\n";
        assert_eq!(steam_libraries(vdf), vec![r"C:\Program Files (x86)\Steam".to_string(), r"D:\SteamLibrary".to_string()]);
    }
}
