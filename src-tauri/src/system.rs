// Everything a tweak changes that ISN'T a plain registry value: power plans and their
// settings, scheduled tasks, services, Defender, hibernation, built-in apps...
//
// Same idea as registry.rs: a trait, a real version (windows_system.rs, runs commands like
// powercfg / schtasks / PowerShell) and a fake one here that keeps everything in memory and
// prints what it would do. The fake is used on macOS and by the tests, so `cargo test`
// never changes a real setting, not even on the Windows CI machine.
use std::collections::{HashMap, HashSet};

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
        }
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
        Ok(())
    }

    fn start_service(&mut self, name: &str) -> Result<(), String> {
        println!("[fake system] start service {}", name);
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
