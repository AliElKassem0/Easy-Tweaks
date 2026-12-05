// Everything a tweak changes that ISN'T a plain registry value: power plans and their
// settings, scheduled tasks, services, Defender, hibernation, built-in apps...
//
// Same idea as registry.rs: a trait, a real version (windows_system.rs, runs commands like
// powercfg / schtasks / PowerShell) and a fake one here that keeps everything in memory and
// prints what it would do. The fake is used on macOS and by the tests, so `cargo test`
// never changes a real setting, not even on the Windows CI machine.
use crate::checkup::{Display, Drive, Gpu, MemoryModule};
use crate::games::KnownGame;
use crate::cleanup::{Base, Tally};
use crate::session::RunningApp;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

// System settings that are a single number. `System::get/set` read and write them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sys {
    Hibernate,         // 1 = on, 0 = off (powercfg /hibernate)
    Trim,              // fsutil DisableDeleteNotify: 0 = TRIM on, 1 = TRIM off
    MemoryCompression, // 1 = on, 0 = off (Enable-/Disable-MMAgent)
    DefenderCpu,       // Defender's max average CPU % during scans (Set-MpPreference)
    ClientAnimation,   // Settings > Accessibility > Animation effects: 1 = on, 0 = off
}

// The hidden "Ultimate Performance" plan that ships with Windows (a template we copy)
pub const ULTIMATE_TEMPLATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
// "Balanced", the default plan. Used if a revert has no backup to go back to.
pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

pub trait System: Send {
    fn get(&self, s: Sys) -> Result<u32, String>;
    fn set(&mut self, s: Sys, value: u32) -> Result<(), String>;

    // Scheduled task by full path, e.g. \Microsoft\Windows\...\Consolidator.
    // Ok(None) = the task doesn't exist on this PC.
    fn task_enabled(&self, path: &str) -> Result<Option<bool>, String>;
    fn set_task(&mut self, path: &str, enabled: bool) -> Result<(), String>;

    // Power plans are identified by a GUID like 381b4222-f694-41f0-9685-ff5bb260df2e
    fn active_plan(&self) -> Result<String, String>;
    fn set_active_plan(&mut self, guid: &str) -> Result<(), String>;
    fn plan_exists(&self, guid: &str) -> Result<bool, String>;
    fn duplicate_plan(&mut self, template: &str) -> Result<String, String>; // returns the new GUID
    fn delete_plan(&mut self, guid: &str) -> Result<(), String>;
    // One setting of a plan: (plugged in, on battery)
    fn power(&self, plan: &str, group: &str, setting: &str) -> Result<(u32, u32), String>;
    fn set_power(&mut self, plan: &str, group: &str, setting: &str, ac: u32, dc: u32) -> Result<(), String>;

    // Services: the startup type lives in the registry (handled in lib.rs);
    // these only stop/start the running service so the change shows up sooner.
    fn stop_service(&mut self, name: &str) -> Result<(), String>;
    fn start_service(&mut self, name: &str) -> Result<(), String>;

    fn bitlocker_on(&self) -> Result<bool, String>; // is any drive protected by BitLocker?

    // Built-in Store apps by package name, e.g. Microsoft.BingWeather
    fn installed_apps(&self) -> Result<Vec<String>, String>;
    fn remove_app(&mut self, package: &str) -> Result<(), String>;

    // Opens Task Manager on its "Startup apps" tab
    fn open_startup_apps(&self) -> Result<(), String>;

    // Cleanup page: where a folder is on this PC (None = unknown), the Recycle Bin
    // (bytes + item count) and the RAM lists
    fn folder(&self, base: Base) -> Option<PathBuf>;
    fn recycle_bin(&self) -> Result<Tally, String>;
    fn empty_recycle_bin(&mut self) -> Result<(), String>;
    fn memory(&self) -> Result<Memory, String>;
    fn clear_standby(&mut self) -> Result<(), String>;

    // Game Session: running apps (outside the Windows folder, grouped by exe name),
    // closing one, starting one again as the normal user, and whether a service runs
    fn running_apps(&self) -> Result<Vec<RunningApp>, String>;
    fn close_app(&mut self, name: &str) -> Result<(), String>;
    fn launch_app(&mut self, path: &str) -> Result<(), String>;
    fn service_running(&self, name: &str) -> Result<bool, String>;

    // Windows restore points (newest first). Creating one can take up to a minute.
    // Restoring is done in Windows' own System Restore window, never by Easy Tweaks.
    fn restore_points(&self) -> Result<Vec<RestorePoint>, String>;
    fn create_restore_point(&mut self, description: &str) -> Result<(), String>;
    fn open_window(&self, window: WindowsTool) -> Result<(), String>;

    // PC Checkup facts
    fn displays(&self) -> Result<Vec<Display>, String>;
    fn set_refresh_rate(&mut self, device: &str, hz: u32) -> Result<(), String>;
    fn memory_modules(&self) -> Result<Vec<MemoryModule>, String>;
    fn drives(&self) -> Result<Vec<Drive>, String>;
    fn game_libraries(&self) -> Result<Vec<String>, String>; // Steam / Epic game folders
    fn gpus(&self) -> Result<Vec<Gpu>, String>;

    // Installed games (Steam + Epic) with their folders, for game detection
    fn installed_games(&self) -> Result<Vec<KnownGame>, String>;
    // macOS/tests only: pretend a game is running (the real system ignores this)
    fn set_fake_game(&mut self, _running: bool) {}
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct RestorePoint {
    pub id: u32,      // Windows' sequence number
    pub created: u64, // Unix time in seconds
    pub description: String,
}

// Windows windows the app can open for you
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowsTool {
    SystemRestore,    // rstrui.exe: pick a restore point and go back to it
    SystemProtection, // System Properties > System Protection: turn restore points on
}

// How RAM is used right now, in bytes (like RAMMap or Resource Monitor show it).
// cached = the "standby list": memory filled with recently used files and apps. Windows
// hands it out instantly when an app needs memory, so Task Manager counts it as available.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Memory {
    pub total: u64,
    pub in_use: u64,
    pub modified: u64, // changed data waiting to be written to disk
    pub cached: u64,
    pub free: u64,
}

// Finds the first GUID (8-4-4-4-12 hex digits) in a text, e.g. in powercfg's output.
// Matching the shape instead of the words around it works in every Windows language.
#[cfg_attr(not(windows), allow(dead_code))] // used by windows_system.rs
pub fn find_guid(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let shape = [8, 4, 4, 4, 12];
    'outer: for start in 0..b.len() {
        let mut i = start;
        for (n, len) in shape.iter().enumerate() {
            for _ in 0..*len {
                if i >= b.len() || !b[i].is_ascii_hexdigit() {
                    continue 'outer;
                }
                i += 1;
            }
            if n < 4 {
                if i >= b.len() || b[i] != b'-' {
                    continue 'outer;
                }
                i += 1;
            }
        }
        return Some(text[start..i].to_lowercase());
    }
    None
}

// ───────────────────────────── the fake ─────────────────────────────

#[cfg_attr(windows, allow(dead_code))]
pub struct FakeSystem {
    values: HashMap<Sys, u32>,
    tasks: HashMap<String, bool>,
    plans: HashSet<String>,
    active: String,
    power: HashMap<(String, String), (u32, u32)>, // (plan, setting) -> (ac, dc)
    apps: Vec<String>,
    next_plan: u32,
    folders: Option<PathBuf>, // fake Temp, AppData... folders (see with_fake_folders)
    recycle: Tally,
    memory: Memory,
    running: Vec<RunningApp>,
    services: HashSet<String>, // running services
    restore_points: Vec<RestorePoint>,
    displays: Vec<Display>,
}

#[cfg_attr(windows, allow(dead_code))]
impl FakeSystem {
    // A fresh Windows 11 PC: hibernation and memory compression on, TRIM on,
    // Defender at its default 50 %, Balanced plan active, the telemetry tasks enabled.
    pub fn new(tasks: &[&str], apps: &[&str]) -> Self {
        let values = HashMap::from([
            (Sys::Hibernate, 1),
            (Sys::Trim, 0),
            (Sys::MemoryCompression, 1),
            (Sys::DefenderCpu, 50),
            (Sys::ClientAnimation, 1),
        ]);
        Self {
            values,
            tasks: tasks.iter().map(|t| (t.to_string(), true)).collect(),
            plans: HashSet::from([BALANCED.to_string()]),
            active: BALANCED.to_string(),
            power: HashMap::new(),
            apps: apps.iter().map(|a| a.to_string()).collect(),
            next_plan: 1,
            folders: None,
            recycle: Tally { bytes: 1_840_000_000, files: 214, skipped: 0 },
            memory: Memory {
                total: 32 << 30,
                in_use: 11_200 << 20,
                modified: 300 << 20,
                cached: 17_400 << 20,
                free: 3_868 << 20,
            },
            running: [
                ("chrome.exe", r"C:\Program Files\Google\Chrome\Application\chrome.exe", 1_350u64 << 20),
                ("ms-teams.exe", r"C:\Program Files\WindowsApps\MSTeams\ms-teams.exe", 640 << 20),
                ("Discord.exe", r"C:\Users\Ali\AppData\Local\Discord\app-1.0.9170\Discord.exe", 410 << 20),
                ("Spotify.exe", r"C:\Users\Ali\AppData\Roaming\Spotify\Spotify.exe", 320 << 20),
                ("steam.exe", r"C:\Program Files (x86)\Steam\steam.exe", 260 << 20),
                ("Creative Cloud.exe", r"C:\Program Files\Adobe\Adobe Creative Cloud\ACC\Creative Cloud.exe", 230 << 20),
                ("OneDrive.exe", r"C:\Users\Ali\AppData\Local\Microsoft\OneDrive\OneDrive.exe", 180 << 20),
                ("PhoneExperienceHost.exe", r"C:\Program Files\WindowsApps\Microsoft.YourPhone\PhoneExperienceHost.exe", 95 << 20),
            ]
            .into_iter()
            .map(|(name, path, memory)| RunningApp::new(name.into(), path.into(), memory))
            .collect(),
            services: HashSet::from(["WSearch".to_string(), "SysMain".to_string()]),
            // One from a Windows update three days ago
            restore_points: vec![RestorePoint {
                id: 41,
                created: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() - 3 * 24 * 3600)
                    .unwrap_or(0),
                description: "Windows Modules Installer".into(),
            }],
            // A 165 Hz monitor left at 60 Hz: the classic
            displays: vec![Display {
                device: r"\\.\DISPLAY1".into(),
                name: "ASUS VG27AQ".into(),
                width: 2560,
                height: 1440,
                hz: 60,
                max_hz: 165,
            }],
        }
    }

    // Gives the fake real folders under `root`, filled with demo files, so the Cleanup page
    // on macOS runs the same folder code as Windows. The files are "sparse": they report a
    // size but take no disk space. They're only created where a folder is empty, so each
    // app start has something to clean again.
    pub fn with_fake_folders(mut self, root: PathBuf) -> Self {
        use std::time::{Duration, SystemTime};
        let three_days_ago = SystemTime::now() - Duration::from_secs(3 * 24 * 3600);
        let demo: &[(&str, &str, u64, bool)] = &[
            // (folder, file name, size, old)
            ("UserTemp", "setup_8f2a.tmp", 412 << 20, true),
            ("UserTemp", "chrome_installer.log", 38 << 20, true),
            ("UserTemp", "running_installer.tmp", 64 << 20, false), // too new: kept
            ("Windows/Temp", "cab_4412_2.cab", 186 << 20, true),
            ("Windows/SoftwareDistribution/Download/5f1c", "windows11.0-kb5044284-x64.cab", 1_240 << 20, true),
            ("Windows/ServiceProfiles/NetworkService/AppData/Local/Microsoft/Windows/DeliveryOptimization/Cache/a1", "piece.bin", 655 << 20, true),
            ("ProgramData/Microsoft/Windows/WER/ReportArchive/AppCrash_game.exe", "Report.wer", 2 << 20, true),
            ("Windows/Minidump", "120226-10234-01.dmp", 1 << 20, true),
            ("LocalAppData/Microsoft/Windows/Explorer", "thumbcache_256.db", 96 << 20, true),
            ("LocalAppData/D3DSCache/3a9d", "shaders.idx", 310 << 20, true),
            ("LocalAppData/NVIDIA/DXCache", "nv_cache.bin", 128 << 20, true),
        ];
        // Decide per folder BEFORE creating anything (otherwise its 2nd file would see the 1st)
        let is_empty = |dir: &std::path::Path| std::fs::read_dir(dir).map(|mut d| d.next().is_none()).unwrap_or(true);
        let empty: HashSet<&str> = demo.iter().map(|d| d.0).filter(|d| is_empty(&root.join(d))).collect();
        for (dir, name, size, old) in demo {
            if !empty.contains(dir) {
                continue;
            }
            let dir = root.join(dir);
            if std::fs::create_dir_all(&dir).is_err() {
                continue;
            }
            if let Ok(f) = std::fs::File::create(dir.join(name)) {
                let _ = f.set_len(*size);
                if *old {
                    let _ = f.set_modified(three_days_ago);
                }
            }
        }
        self.folders = Some(root);
        self
    }
}

// Windows defaults of the power settings the tweaks use (all three: USB suspend on,
// PCIe power saving "moderate" = 1, minimum CPU 5 %)
#[cfg_attr(windows, allow(dead_code))]
fn fake_power_default(setting: &str) -> (u32, u32) {
    match setting {
        "893dee8e-2bef-41e0-89c6-b55d0929964c" => (5, 5), // minimum processor state
        _ => (1, 1),
    }
}

impl System for FakeSystem {
    fn get(&self, s: Sys) -> Result<u32, String> {
        Ok(self.values[&s])
    }

    fn set(&mut self, s: Sys, value: u32) -> Result<(), String> {
        println!("[fake system] {:?} = {}", s, value);
        self.values.insert(s, value);
        Ok(())
    }

    fn task_enabled(&self, path: &str) -> Result<Option<bool>, String> {
        Ok(self.tasks.get(path).copied())
    }

    fn set_task(&mut self, path: &str, enabled: bool) -> Result<(), String> {
        println!("[fake system] task {} enabled = {}", path, enabled);
        match self.tasks.get_mut(path) {
            Some(t) => *t = enabled,
            None => return Err(format!("Task {} doesn't exist", path)),
        }
        Ok(())
    }

    fn active_plan(&self) -> Result<String, String> {
        Ok(self.active.clone())
    }

    fn set_active_plan(&mut self, guid: &str) -> Result<(), String> {
        println!("[fake system] activate power plan {}", guid);
        if !self.plans.contains(guid) {
            return Err(format!("Power plan {} doesn't exist", guid));
        }
        self.active = guid.to_string();
        Ok(())
    }

    fn plan_exists(&self, guid: &str) -> Result<bool, String> {
        Ok(self.plans.contains(guid))
    }

    fn duplicate_plan(&mut self, template: &str) -> Result<String, String> {
        let guid = format!("00000000-0000-0000-0000-{:012}", self.next_plan);
        self.next_plan += 1;
        println!("[fake system] copy power plan {} -> {}", template, guid);
        self.plans.insert(guid.clone());
        Ok(guid)
    }

    fn delete_plan(&mut self, guid: &str) -> Result<(), String> {
        println!("[fake system] delete power plan {}", guid);
        if self.active == guid {
            return Err("Can't delete the active power plan".into());
        }
        self.plans.remove(guid);
        Ok(())
    }

    fn power(&self, plan: &str, _group: &str, setting: &str) -> Result<(u32, u32), String> {
        Ok(*self
            .power
            .get(&(plan.to_string(), setting.to_string()))
            .unwrap_or(&fake_power_default(setting)))
    }

    fn set_power(&mut self, plan: &str, _group: &str, setting: &str, ac: u32, dc: u32) -> Result<(), String> {
        println!("[fake system] power plan {} setting {} = {} / {}", plan, setting, ac, dc);
        self.power.insert((plan.to_string(), setting.to_string()), (ac, dc));
        Ok(())
    }

    fn stop_service(&mut self, name: &str) -> Result<(), String> {
        println!("[fake system] stop service {}", name);
        self.services.remove(name);
        Ok(())
    }

    fn start_service(&mut self, name: &str) -> Result<(), String> {
        println!("[fake system] start service {}", name);
        self.services.insert(name.to_string());
        Ok(())
    }

    fn bitlocker_on(&self) -> Result<bool, String> {
        Ok(false)
    }

    fn installed_apps(&self) -> Result<Vec<String>, String> {
        Ok(self.apps.clone())
    }

    fn remove_app(&mut self, package: &str) -> Result<(), String> {
        println!("[fake system] remove app {}", package);
        self.apps.retain(|a| a != package);
        Ok(())
    }

    fn open_startup_apps(&self) -> Result<(), String> {
        println!("[fake system] open Task Manager > Startup apps");
        Ok(())
    }

    fn folder(&self, base: Base) -> Option<PathBuf> {
        let root = self.folders.as_ref()?;
        Some(match base {
            Base::UserTemp => root.join("UserTemp"),
            Base::LocalAppData => root.join("LocalAppData"),
            Base::Windows => root.join("Windows"),
            Base::ProgramData => root.join("ProgramData"),
        })
    }

    fn recycle_bin(&self) -> Result<Tally, String> {
        Ok(self.recycle)
    }

    fn empty_recycle_bin(&mut self) -> Result<(), String> {
        println!("[fake system] empty Recycle Bin");
        self.recycle = Tally::default();
        Ok(())
    }

    fn memory(&self) -> Result<Memory, String> {
        Ok(self.memory)
    }

    fn running_apps(&self) -> Result<Vec<RunningApp>, String> {
        Ok(self.running.clone())
    }

    fn close_app(&mut self, name: &str) -> Result<(), String> {
        println!("[fake system] close {}", name);
        self.running.retain(|a| !a.name.eq_ignore_ascii_case(name));
        Ok(())
    }

    fn launch_app(&mut self, path: &str) -> Result<(), String> {
        println!("[fake system] start {} (as the normal user)", path);
        let name = path.rsplit(['\\', '/']).next().unwrap_or(path).to_string();
        self.running.push(RunningApp::new(name, path.into(), 150 << 20));
        Ok(())
    }

    fn service_running(&self, name: &str) -> Result<bool, String> {
        Ok(self.services.contains(name))
    }

    fn restore_points(&self) -> Result<Vec<RestorePoint>, String> {
        Ok(self.restore_points.clone())
    }

    // Like Windows: at most one per 24 hours, extra ones are silently skipped
    fn create_restore_point(&mut self, description: &str) -> Result<(), String> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        if self.restore_points.first().is_some_and(|p| now - p.created < 24 * 3600) {
            println!("[fake system] restore point skipped (one already today)");
            return Ok(());
        }
        println!("[fake system] create restore point {:?}", description);
        let id = self.restore_points.first().map(|p| p.id + 1).unwrap_or(1);
        self.restore_points.insert(0, RestorePoint { id, created: now, description: description.into() });
        Ok(())
    }

    fn open_window(&self, window: WindowsTool) -> Result<(), String> {
        println!("[fake system] open {:?}", window);
        Ok(())
    }

    // A typical "problem PC": slow monitor setting, RAM without XMP, games on an HDD,
    // full system drive, 8-month-old GPU driver
    fn displays(&self) -> Result<Vec<Display>, String> {
        Ok(self.displays.clone())
    }

    fn set_refresh_rate(&mut self, device: &str, hz: u32) -> Result<(), String> {
        println!("[fake system] {} -> {} Hz", device, hz);
        let d = self.displays.iter_mut().find(|d| d.device == device).ok_or("Unknown monitor")?;
        d.hz = hz;
        Ok(())
    }

    fn memory_modules(&self) -> Result<Vec<MemoryModule>, String> {
        let stick = MemoryModule { capacity: 16 << 30, configured_mts: 2133, kind: "DDR4".into(), part: "F4-3600C16-16GVKC".into() };
        Ok(vec![stick.clone(), stick])
    }

    fn drives(&self) -> Result<Vec<Drive>, String> {
        Ok(vec![
            Drive { letter: "C".into(), ssd: Some(true), size: 476 << 30, free: 38 << 30, system: true },
            Drive { letter: "D".into(), ssd: Some(false), size: 1863 << 30, free: 712 << 30, system: false },
            Drive { letter: "E".into(), ssd: Some(true), size: 931 << 30, free: 402 << 30, system: false },
        ])
    }

    fn game_libraries(&self) -> Result<Vec<String>, String> {
        Ok(vec![r"C:\Program Files (x86)\Steam".into(), r"D:\SteamLibrary".into(), r"E:\Epic Games".into()])
    }

    fn installed_games(&self) -> Result<Vec<KnownGame>, String> {
        let game = |name: &str, dir: &str, source| KnownGame { name: name.into(), dir: dir.into(), source };
        Ok(vec![
            game("Counter-Strike 2", r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive", "Steam"),
            game("Elden Ring", r"D:\SteamLibrary\steamapps\common\ELDEN RING", "Steam"),
            game("Cyberpunk 2077", r"D:\SteamLibrary\steamapps\common\Cyberpunk 2077", "Steam"),
            game("Fortnite", r"E:\Epic Games\Fortnite", "Epic"),
        ])
    }

    fn set_fake_game(&mut self, running: bool) {
        let exe = r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe";
        self.running.retain(|a| a.name != "cs2.exe");
        if running {
            println!("[fake system] cs2.exe started");
            self.running.push(RunningApp::new("cs2.exe".into(), exe.into(), 3_400 << 20));
        } else {
            println!("[fake system] cs2.exe closed");
        }
    }

    fn gpus(&self) -> Result<Vec<Gpu>, String> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        Ok(vec![Gpu { name: "NVIDIA GeForce RTX 3070".into(), driver: "32.0.15.6094".into(), driver_date: now - 240 * 86_400 }])
    }

    fn clear_standby(&mut self) -> Result<(), String> {
        println!("[fake system] clear standby list");
        let m = &mut self.memory;
        let kept = m.cached / 12; // Windows starts refilling right away
        m.free += m.cached - kept;
        m.cached = kept;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::find_guid;

    #[test]
    fn finds_guid_in_any_language() {
        let en = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)";
        let de = "GUID des Energieschemas: 381B4222-F694-41F0-9685-FF5BB260DF2E  (Ausbalanciert)";
        assert_eq!(find_guid(en).as_deref(), Some("381b4222-f694-41f0-9685-ff5bb260df2e"));
        assert_eq!(find_guid(de).as_deref(), Some("381b4222-f694-41f0-9685-ff5bb260df2e"));
        assert_eq!(find_guid("no guid here 1234-5678"), None);
    }
}
