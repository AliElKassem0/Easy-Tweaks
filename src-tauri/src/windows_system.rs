// The real version of system.rs: runs Windows' own tools (powercfg, schtasks, fsutil,
// sc, PowerShell) the same way you would in an admin Command Prompt.
// Only compiled on Windows (see `#[cfg(windows)] mod` in lib.rs).
//
// Language: Windows prints these tools' output in the PC's language ("Bereit" instead of
// "Ready"...). So we never match words, only things that look the same everywhere:
// GUIDs, hex numbers like 0x00000001, "= 0", and PowerShell values (True/False, numbers).
use crate::registry::{Hive, RegValue, Registry};
use crate::system::{find_guid, Sys, System};
use crate::windows_registry::WindowsRegistry;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETCLIENTAREAANIMATION,
    SPI_SETCLIENTAREAANIMATION,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000; // don't flash a console window

pub struct WindowsSystem;

// Runs a program and returns what it printed. A non-zero exit code is an error,
// with the tool's own message (so the card shows e.g. "Access is denied").
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    println!("[system] {} {}", program, args.join(" "));
    let out = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Can't run {}: {}", program, e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = if stderr.trim().is_empty() { stdout.trim() } else { stderr.trim() };
        Err(format!("{} failed: {}", program, msg))
    }
}

// PowerShell one-liner. $ErrorActionPreference = 'Stop' turns every error into a
// non-zero exit code, so `run` reports it instead of silently going on.
fn powershell(script: &str) -> Result<String, String> {
    let full = format!("$ErrorActionPreference = 'Stop'; {}", script);
    run("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &full])
        .map(|s| s.trim().to_string())
}

fn parse_number(text: &str, what: &str) -> Result<u32, String> {
    text.trim().parse().map_err(|_| format!("Unexpected {} output: {:?}", what, text.trim()))
}

fn parse_bool(text: &str, what: &str) -> Result<u32, String> {
    match text.trim() {
        "True" => Ok(1),
        "False" => Ok(0),
        other => Err(format!("Unexpected {} output: {:?}", what, other)),
    }
}

// "NTFS DisableDeleteNotify = 0  (Allowed)" -> 0
fn fsutil_value(output: &str) -> Result<u32, String> {
    output
        .lines()
        .find(|l| l.contains("NTFS"))
        .or_else(|| output.lines().next())
        .and_then(|l| l.split('=').nth(1))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| format!("Unexpected fsutil output: {:?}", output.trim()))
}

// Settings > Accessibility > Animation effects. Windows stores it itself (SPIF_UPDATEINIFILE).
fn client_animation() -> Result<u32, String> {
    let mut on: i32 = 0;
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) };
    if ok == 0 {
        return Err(format!("SystemParametersInfo failed: {}", std::io::Error::last_os_error()));
    }
    Ok((on != 0) as u32)
}

fn set_client_animation(on: u32) -> Result<(), String> {
    // For this setting the new value goes in pv_param itself, not behind a pointer
    let ok = unsafe {
        SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, on as usize as *mut c_void, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE)
    };
    if ok == 0 {
        return Err(format!("SystemParametersInfo failed: {}", std::io::Error::last_os_error()));
    }
    Ok(())
}

// Task files are XML, usually saved as UTF-16 (starts with the bytes FF FE)
fn decode(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).to_string()
    }
}

impl System for WindowsSystem {
    fn get(&self, s: Sys) -> Result<u32, String> {
        match s {
            // powercfg keeps the state here; missing on some PCs = hibernation available (on)
            Sys::Hibernate => match WindowsRegistry.read(Hive::Lm, r"SYSTEM\CurrentControlSet\Control\Power", "HibernateEnabled")? {
                Some(RegValue::Dword(n)) => Ok(n.min(1)),
                _ => Ok(1),
            },
            Sys::Trim => fsutil_value(&run("fsutil", &["behavior", "query", "DisableDeleteNotify"])?),
            Sys::MemoryCompression => parse_bool(&powershell("(Get-MMAgent).MemoryCompression")?, "Get-MMAgent"),
            Sys::DefenderCpu => parse_number(&powershell("(Get-MpPreference).ScanAvgCPULoadFactor")?, "Get-MpPreference"),
            Sys::ClientAnimation => client_animation(),
        }
    }

    fn set(&mut self, s: Sys, value: u32) -> Result<(), String> {
        match s {
            Sys::Hibernate => run("powercfg", &["/hibernate", if value == 0 { "off" } else { "on" }]).map(drop),
            Sys::Trim => run("fsutil", &["behavior", "set", "DisableDeleteNotify", &value.to_string()]).map(drop),
            Sys::MemoryCompression => {
                powershell(if value == 0 { "Disable-MMAgent -MemoryCompression" } else { "Enable-MMAgent -MemoryCompression" }).map(drop)
            }
            Sys::DefenderCpu => powershell(&format!("Set-MpPreference -ScanAvgCPULoadFactor {}", value)).map(drop),
            Sys::ClientAnimation => set_client_animation(value),
        }
    }

    // Reads C:\Windows\System32\Tasks\<path>, the task's XML definition. A disabled task
    // has <Enabled>false</Enabled> in its <Settings> part. Much faster than PowerShell,
    // and no translated words to parse.
    fn task_enabled(&self, path: &str) -> Result<Option<bool>, String> {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let file = format!(r"{}\System32\Tasks{}", root, path);
        let bytes = match std::fs::read(&file) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("Can't read {}: {}", file, e)),
        };
        let xml = decode(&bytes);
        let settings = match (xml.find("<Settings>"), xml.find("</Settings>")) {
            (Some(a), Some(b)) if a < b => &xml[a..b],
            _ => &xml[..],
        };
        Ok(Some(!settings.contains("<Enabled>false</Enabled>")))
    }

    fn set_task(&mut self, path: &str, enabled: bool) -> Result<(), String> {
        run("schtasks", &["/Change", "/TN", path, if enabled { "/ENABLE" } else { "/DISABLE" }]).map(drop)
    }

    fn active_plan(&self) -> Result<String, String> {
        let out = run("powercfg", &["/getactivescheme"])?;
        find_guid(&out).ok_or_else(|| format!("Unexpected powercfg output: {:?}", out.trim()))
    }

    fn set_active_plan(&mut self, guid: &str) -> Result<(), String> {
        run("powercfg", &["/setactive", guid]).map(drop)
    }

    fn plan_exists(&self, guid: &str) -> Result<bool, String> {
        Ok(run("powercfg", &["/list"])?.to_lowercase().contains(&guid.to_lowercase()))
    }

    fn duplicate_plan(&mut self, template: &str) -> Result<String, String> {
        let out = run("powercfg", &["-duplicatescheme", template])?;
        find_guid(&out).ok_or_else(|| format!("Unexpected powercfg output: {:?}", out.trim()))
    }

    fn delete_plan(&mut self, guid: &str) -> Result<(), String> {
        run("powercfg", &["/delete", guid]).map(drop)
    }

    // powercfg /query prints the setting's range and then, last, the two current values:
    // "...AC Power Setting Index: 0x00000001" and "...DC Power Setting Index: 0x00000001"
    fn power(&self, plan: &str, group: &str, setting: &str) -> Result<(u32, u32), String> {
        let out = run("powercfg", &["/query", plan, group, setting])?;
        let hex: Vec<u32> = out
            .split_whitespace()
            .filter_map(|w| w.strip_prefix("0x"))
            .filter_map(|h| u32::from_str_radix(h, 16).ok())
            .collect();
        match hex[..] {
            [.., ac, dc] => Ok((ac, dc)),
            _ => Err(format!("Unexpected powercfg output for setting {}", setting)),
        }
    }

    fn set_power(&mut self, plan: &str, group: &str, setting: &str, ac: u32, dc: u32) -> Result<(), String> {
        run("powercfg", &["/setacvalueindex", plan, group, setting, &ac.to_string()])?;
        run("powercfg", &["/setdcvalueindex", plan, group, setting, &dc.to_string()])?;
        // Changes to the active plan only apply after it's activated again
        if self.active_plan()? == plan.to_lowercase() {
            run("powercfg", &["/setactive", plan])?;
        }
        Ok(())
    }

    fn stop_service(&mut self, name: &str) -> Result<(), String> {
        run("sc", &["stop", name]).map(drop)
    }

    fn start_service(&mut self, name: &str) -> Result<(), String> {
        run("sc", &["start", name]).map(drop)
    }

    fn bitlocker_on(&self) -> Result<bool, String> {
        let n = powershell("@(Get-BitLockerVolume | Where-Object ProtectionStatus -eq 'On').Count")?;
        Ok(parse_number(&n, "Get-BitLockerVolume")? > 0)
    }

    fn installed_apps(&self) -> Result<Vec<String>, String> {
        let out = powershell("Get-AppxPackage | ForEach-Object Name")?;
        Ok(out.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
    }

    // `package` only ever comes from the APPS list in lib.rs, never from the frontend,
    // so nothing typed in the UI can end up inside this PowerShell command.
    fn remove_app(&mut self, package: &str) -> Result<(), String> {
        powershell(&format!("Get-AppxPackage -Name '{}' | Remove-AppxPackage", package)).map(drop)
    }

    fn open_startup_apps(&self) -> Result<(), String> {
        Command::new("taskmgr")
            .args(["/0", "/startup"])
            .spawn()
            .map(drop)
            .map_err(|e| format!("Can't open Task Manager: {}", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fsutil() {
        let out = "NTFS DisableDeleteNotify = 0  (Allowed)\r\nReFS DisableDeleteNotify = 0  (Allowed)\r\n";
        assert_eq!(fsutil_value(out), Ok(0));
        assert_eq!(fsutil_value("NTFS DisableDeleteNotify = 1  (Deaktiviert)"), Ok(1));
    }

    #[test]
    fn decodes_utf16_task_files() {
        let text = "<Settings><Enabled>false</Enabled></Settings>";
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
        assert_eq!(decode(&bytes), text);
    }
}
