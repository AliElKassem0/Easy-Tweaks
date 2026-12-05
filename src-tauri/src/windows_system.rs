// The real version of system.rs: runs Windows' own tools (powercfg, schtasks, fsutil,
// sc, PowerShell) the same way you would in an admin Command Prompt.
// Only compiled on Windows (see `#[cfg(windows)] mod` in lib.rs).
//
// Language: Windows prints these tools' output in the PC's language ("Bereit" instead of
// "Ready"...). So we never match words, only things that look the same everywhere:
// GUIDs, hex numbers like 0x00000001, "= 0", and PowerShell values (True/False, numbers).
use crate::checkup::{steam_libraries, Display, Drive, Gpu, MemoryModule};
use crate::games::{parse_acf, KnownGame};
use crate::cleanup::{Base, Tally};
use crate::registry::{Hive, RegValue, Registry};
use crate::session::RunningApp;
use crate::system::{find_guid, Memory, RestorePoint, Sys, System, WindowsTool};
use crate::windows_registry::WindowsRegistry;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows_sys::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsW, CDS_UPDATEREGISTRY, DEVMODEW, DISPLAY_DEVICEW,
    DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, ENUM_CURRENT_SETTINGS,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::{
    SHEmptyRecycleBinW, SHQueryRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHQUERYRBINFO,
};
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

// ── RAM lists ──
// The standby list can only be read and cleared through two undocumented-but-stable ntdll
// functions (the same ones RAMMap and ISLC use). They aren't in windows-sys, so we declare
// them ourselves. `raw-dylib` = Rust links them directly, no ntdll.lib file needed.
#[link(name = "ntdll", kind = "raw-dylib")]
extern "system" {
    fn NtQuerySystemInformation(class: i32, info: *mut c_void, len: u32, ret_len: *mut u32) -> i32;
    fn NtSetSystemInformation(class: i32, info: *mut c_void, len: u32) -> i32;
}

const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80; // the "information class" for memory lists
const MEMORY_PURGE_STANDBY_LIST: i32 = 4; // the command that empties the standby list
const PAGE: u64 = 4096; // memory page size on x64 Windows

// Layout Windows fills in (counts are in pages)
#[repr(C)]
#[derive(Default)]
struct MemoryLists {
    zero_pages: usize,
    free_pages: usize,
    modified_pages: usize,
    modified_no_write_pages: usize,
    bad_pages: usize,
    standby_by_priority: [usize; 8],
    repurposed_by_priority: [usize; 8],
    modified_page_file_pages: usize,
}

// Even admins have this privilege switched off by default; a program must switch it on
// for itself before touching the memory lists.
fn enable_privilege(name: &str) -> Result<(), String> {
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) == 0 {
            return Err(format!("Can't open process token: {}", std::io::Error::last_os_error()));
        }
        let mut luid = LUID { LowPart: 0, HighPart: 0 };
        let found = LookupPrivilegeValueW(std::ptr::null(), wide.as_ptr(), &mut luid);
        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
        };
        let ok = found != 0 && AdjustTokenPrivileges(token, 0, &privileges, 0, std::ptr::null_mut(), std::ptr::null_mut()) != 0;
        // AdjustTokenPrivileges "succeeds" even when the privilege wasn't granted: check the error too
        let err = std::io::Error::last_os_error();
        CloseHandle(token);
        if !ok || err.raw_os_error() == Some(1300) {
            return Err(format!("Can't enable {}: {}", name, err));
        }
    }
    Ok(())
}

fn memory_lists() -> Result<MemoryLists, String> {
    enable_privilege("SeProfileSingleProcessPrivilege")?;
    let mut lists = MemoryLists::default();
    let status = unsafe {
        NtQuerySystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            (&mut lists as *mut MemoryLists).cast(),
            std::mem::size_of::<MemoryLists>() as u32,
            std::ptr::null_mut(),
        )
    };
    if status < 0 {
        return Err(format!("Can't read memory lists (NTSTATUS 0x{:08X})", status as u32));
    }
    Ok(lists)
}

fn total_ram() -> Result<u64, String> {
    let mut status = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return Err(format!("Can't read total memory: {}", std::io::Error::last_os_error()));
    }
    Ok(status.ullTotalPhys)
}

// ── Monitors ──
// Windows' text fields are fixed-size UTF-16 arrays ending in 0
fn wide_to_string(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn new_devmode() -> DEVMODEW {
    let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
    dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    dm
}

// Every refresh rate Windows offers for this output at the given resolution
fn refresh_rates(device: &[u16], width: u32, height: u32) -> Vec<u32> {
    let mut rates = Vec::new();
    let mut mode = 0;
    loop {
        let mut dm = new_devmode();
        if unsafe { EnumDisplaySettingsW(device.as_ptr(), mode, &mut dm) } == 0 {
            break;
        }
        if dm.dmPelsWidth == width && dm.dmPelsHeight == height && !rates.contains(&dm.dmDisplayFrequency) {
            rates.push(dm.dmDisplayFrequency);
        }
        mode += 1;
    }
    rates
}

fn list_displays() -> Vec<Display> {
    let mut out = Vec::new();
    for i in 0.. {
        let mut adapter: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        adapter.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut adapter, 0) } == 0 {
            break;
        }
        if adapter.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
            continue; // not in use
        }
        let device = adapter.DeviceName; // e.g. \\.\DISPLAY1
        let mut current = new_devmode();
        if unsafe { EnumDisplaySettingsW(device.as_ptr(), ENUM_CURRENT_SETTINGS, &mut current) } == 0 {
            continue;
        }
        // Asking again with the output's name gives the monitor connected to it
        let mut monitor: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        monitor.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        let name = if unsafe { EnumDisplayDevicesW(device.as_ptr(), 0, &mut monitor, 0) } != 0 {
            wide_to_string(&monitor.DeviceString)
        } else {
            wide_to_string(&adapter.DeviceString)
        };
        let (w, h) = (current.dmPelsWidth, current.dmPelsHeight);
        let max_hz = refresh_rates(&device, w, h).into_iter().max().unwrap_or(current.dmDisplayFrequency);
        out.push(Display { device: wide_to_string(&device), name, width: w, height: h, hz: current.dmDisplayFrequency, max_hz });
    }
    out
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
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

    fn folder(&self, base: Base) -> Option<PathBuf> {
        match base {
            Base::UserTemp => env_path("TEMP"),
            Base::LocalAppData => env_path("LOCALAPPDATA"),
            Base::Windows => env_path("SystemRoot"),
            Base::ProgramData => env_path("ProgramData"),
        }
    }

    // null root path = all drives
    fn recycle_bin(&self) -> Result<Tally, String> {
        let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
        if hr < 0 {
            return Err(format!("Can't read the Recycle Bin (HRESULT 0x{:08X})", hr as u32));
        }
        Ok(Tally { bytes: info.i64Size.max(0) as u64, files: info.i64NumItems.max(0) as u64, skipped: 0 })
    }

    fn empty_recycle_bin(&mut self) -> Result<(), String> {
        if self.recycle_bin()?.files == 0 {
            return Ok(()); // emptying an empty bin reports an error, so don't
        }
        let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
        let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), flags) };
        if hr < 0 {
            return Err(format!("Can't empty the Recycle Bin (HRESULT 0x{:08X})", hr as u32));
        }
        Ok(())
    }

    fn memory(&self) -> Result<Memory, String> {
        let l = memory_lists()?;
        let total = total_ram()?;
        let cached = l.standby_by_priority.iter().sum::<usize>() as u64 * PAGE;
        let free = (l.zero_pages + l.free_pages) as u64 * PAGE;
        let modified = (l.modified_pages + l.modified_no_write_pages) as u64 * PAGE;
        Ok(Memory { total, in_use: total.saturating_sub(cached + free + modified), modified, cached, free })
    }

    fn clear_standby(&mut self) -> Result<(), String> {
        enable_privilege("SeProfileSingleProcessPrivilege")?;
        let mut command = MEMORY_PURGE_STANDBY_LIST;
        let status = unsafe {
            NtSetSystemInformation(SYSTEM_MEMORY_LIST_INFORMATION, (&mut command as *mut i32).cast(), 4)
        };
        if status < 0 {
            return Err(format!("Can't clear the standby list (NTSTATUS 0x{:08X})", status as u32));
        }
        Ok(())
    }

    // Every process outside the Windows folder, grouped by exe name (Chrome runs as
    // dozens of chrome.exe processes: shown once, memory added up), biggest first
    fn running_apps(&self) -> Result<Vec<RunningApp>, String> {
        let windows_dir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase();
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let me = std::process::id();
        let mut apps: Vec<RunningApp> = Vec::new();
        for p in sys.processes().values() {
            let Some(exe) = p.exe() else { continue };
            let path = exe.to_string_lossy().to_string();
            if p.pid().as_u32() == me || path.to_lowercase().starts_with(&windows_dir) {
                continue;
            }
            let name = p.name().to_string_lossy().to_string();
            match apps.iter_mut().find(|a| a.name.eq_ignore_ascii_case(&name)) {
                Some(a) => a.memory += p.memory(),
                None => apps.push(RunningApp::new(name, path, p.memory())),
            }
        }
        apps.sort_by(|a, b| b.memory.cmp(&a.memory));
        Ok(apps)
    }

    // First ask nicely (taskkill without /f sends a "close" message, so apps can save),
    // wait up to 3 s, then force it for whatever is still running.
    fn close_app(&mut self, name: &str) -> Result<(), String> {
        let _ = run("taskkill", &["/im", name, "/t"]); // fails for tray-only apps: fine
        let still_running = |s: &Self| s.running_apps().map(|a| a.iter().any(|x| x.name.eq_ignore_ascii_case(name))).unwrap_or(false);
        for _ in 0..30 {
            if !still_running(self) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        run("taskkill", &["/f", "/im", name, "/t"]).map(drop)
    }

    // We run as admin, and a program started directly by us would run as admin too
    // (OneDrive or Discord as admin cause problems). Asking explorer.exe to open the exe
    // starts it like a double-click: as the normal, non-admin user.
    fn launch_app(&mut self, path: &str) -> Result<(), String> {
        Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map(drop)
            .map_err(|e| format!("Can't start {}: {}", path, e))
    }

    // Get-Service's Status is "Running" in every Windows language (sc query's text isn't)
    fn service_running(&self, name: &str) -> Result<bool, String> {
        Ok(powershell(&format!("(Get-Service -Name '{}').Status", name))? == "Running")
    }

    // One line per point: "41|1764720000|Windows Modules Installer"
    // (sequence number, Unix time, description), so nothing language-specific is parsed
    fn restore_points(&self) -> Result<Vec<RestorePoint>, String> {
        let out = powershell(
            "Get-ComputerRestorePoint | ForEach-Object { '{0}|{1}|{2}' -f $_.SequenceNumber, \
             ([DateTimeOffset]$_.ConvertToDateTime($_.CreationTime)).ToUnixTimeSeconds(), $_.Description }",
        )?;
        let mut points: Vec<RestorePoint> = out
            .lines()
            .filter_map(|line| {
                let mut parts = line.trim().splitn(3, '|');
                Some(RestorePoint {
                    id: parts.next()?.parse().ok()?,
                    created: parts.next()?.parse().ok()?,
                    description: parts.next().unwrap_or("").to_string(),
                })
            })
            .collect();
        points.sort_by(|a, b| b.id.cmp(&a.id));
        Ok(points)
    }

    // Checkpoint-Computer only warns (no error) when Windows skips it because one was made
    // in the last 24 hours; lib.rs compares the newest point before and after to notice.
    fn create_restore_point(&mut self, description: &str) -> Result<(), String> {
        // `description` only ever comes from lib.rs (a fixed text), never from the UI
        powershell(&format!(
            "Checkpoint-Computer -Description '{}' -RestorePointType MODIFY_SETTINGS -WarningAction SilentlyContinue",
            description.replace('\'', "")
        ))
        .map(drop)
    }

    fn displays(&self) -> Result<Vec<Display>, String> {
        Ok(list_displays())
    }

    // Same as Settings > Display > Advanced display > Refresh rate. Only rates Windows
    // itself lists for this monitor at the current resolution are accepted.
    fn set_refresh_rate(&mut self, device: &str, hz: u32) -> Result<(), String> {
        let d = list_displays().into_iter().find(|d| d.device == device).ok_or("Unknown monitor")?;
        let name = wide(device);
        if !refresh_rates(&name, d.width, d.height).contains(&hz) {
            return Err(format!("{} doesn't offer {} Hz at {}×{}", d.name, hz, d.width, d.height));
        }
        let mut dm = new_devmode();
        unsafe { EnumDisplaySettingsW(name.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) };
        dm.dmDisplayFrequency = hz;
        dm.dmFields = DM_DISPLAYFREQUENCY; // change only the refresh rate
        let r = unsafe { ChangeDisplaySettingsExW(name.as_ptr(), &dm, std::ptr::null_mut(), CDS_UPDATEREGISTRY, std::ptr::null()) };
        if r != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("Windows refused the change (code {})", r));
        }
        Ok(())
    }

    // SMBIOSMemoryType: 24 = DDR3, 26 = DDR4, 30 = LPDDR4, 34 = DDR5, 35 = LPDDR5
    fn memory_modules(&self) -> Result<Vec<MemoryModule>, String> {
        let out = powershell(
            "Get-CimInstance Win32_PhysicalMemory | ForEach-Object { '{0}|{1}|{2}|{3}' -f \
             $_.Capacity, $_.ConfiguredClockSpeed, $_.SMBIOSMemoryType, \"$($_.PartNumber)\".Trim() }",
        )?;
        Ok(out
            .lines()
            .filter_map(|l| {
                let p: Vec<&str> = l.trim().splitn(4, '|').collect();
                Some(MemoryModule {
                    capacity: p.first()?.parse().ok()?,
                    configured_mts: p.get(1)?.parse().unwrap_or(0),
                    kind: match p.get(2)?.parse::<u32>().unwrap_or(0) {
                        24 => "DDR3",
                        26 => "DDR4",
                        30 => "LPDDR4",
                        34 => "DDR5",
                        35 => "LPDDR5",
                        _ => "",
                    }
                    .into(),
                    part: p.get(3).unwrap_or(&"").to_string(),
                })
            })
            .collect())
    }

    // Fixed drives with a letter: size, free space, and SSD or HDD (MediaType is
    // "SSD" / "HDD" / "Unspecified" in every language)
    fn drives(&self) -> Result<Vec<Drive>, String> {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).trim_end_matches(':').to_uppercase();
        let out = powershell(
            "Get-Volume | Where-Object { $_.DriveLetter -and $_.DriveType -eq 'Fixed' } | ForEach-Object { \
               $media = try { $n = (Get-Partition -DriveLetter $_.DriveLetter).DiskNumber; \
                 (Get-PhysicalDisk | Where-Object DeviceId -eq \"$n\").MediaType } catch { '' }; \
               '{0}|{1}|{2}|{3}' -f $_.DriveLetter, $_.Size, $_.SizeRemaining, $media }",
        )?;
        Ok(out
            .lines()
            .filter_map(|l| {
                let p: Vec<&str> = l.trim().splitn(4, '|').collect();
                let letter = p.first()?.to_uppercase();
                Some(Drive {
                    system: letter == system,
                    letter,
                    size: p.get(1)?.parse().ok()?,
                    free: p.get(2)?.parse().ok()?,
                    ssd: match p.get(3).map(|m| m.trim()) {
                        Some("SSD") => Some(true),
                        Some("HDD") => Some(false),
                        _ => None,
                    },
                })
            })
            .collect())
    }

    // Steam: SteamPath in the registry, then steamapps\libraryfolders.vdf lists every library.
    // Epic: one small JSON file per game in ProgramData\Epic\...\Manifests.
    fn game_libraries(&self) -> Result<Vec<String>, String> {
        let mut libs = Vec::new();
        if let Ok(Some(RegValue::Sz(steam))) = WindowsRegistry.read(Hive::Cu, r"Software\Valve\Steam", "SteamPath") {
            let vdf = PathBuf::from(steam.replace('/', "\\")).join(r"steamapps\libraryfolders.vdf");
            if let Ok(text) = std::fs::read_to_string(vdf) {
                libs.extend(steam_libraries(&text));
            }
        }
        if let Some(data) = env_path("ProgramData") {
            let manifests = data.join(r"Epic\EpicGamesLauncher\Data\Manifests");
            for entry in std::fs::read_dir(manifests).into_iter().flatten().flatten() {
                let json = std::fs::read_to_string(entry.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
                if let Some(loc) = json.as_ref().and_then(|j| j["InstallLocation"].as_str()) {
                    libs.push(loc.to_string());
                }
            }
        }
        Ok(libs)
    }

    // Steam: every library from libraryfolders.vdf, then each steamapps\appmanifest_*.acf
    // (name + installdir -> steamapps\common\<installdir>). Epic: each manifest .item file
    // (DisplayName + InstallLocation). Only files are read.
    fn installed_games(&self) -> Result<Vec<KnownGame>, String> {
        let mut games = Vec::new();
        if let Ok(Some(RegValue::Sz(steam))) = WindowsRegistry.read(Hive::Cu, r"Software\Valve\Steam", "SteamPath") {
            let steam = PathBuf::from(steam.replace('/', "\\"));
            let mut libraries = vec![steam.to_string_lossy().to_string()];
            if let Ok(text) = std::fs::read_to_string(steam.join(r"steamapps\libraryfolders.vdf")) {
                libraries.extend(steam_libraries(&text));
            }
            libraries.sort();
            libraries.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
            for lib in libraries {
                let apps = PathBuf::from(&lib).join("steamapps");
                for entry in std::fs::read_dir(&apps).into_iter().flatten().flatten() {
                    let file = entry.file_name().to_string_lossy().to_lowercase();
                    if !(file.starts_with("appmanifest_") && file.ends_with(".acf")) {
                        continue;
                    }
                    let parsed = std::fs::read_to_string(entry.path()).ok().and_then(|t| parse_acf(&t));
                    if let Some((name, dir)) = parsed {
                        // Steamworks Common Redistributables is a "game" in Steam's eyes only
                        if !name.starts_with("Steamworks") {
                            games.push(KnownGame { name, dir: apps.join("common").join(dir).to_string_lossy().to_string(), source: "Steam" });
                        }
                    }
                }
            }
        }
        if let Some(data) = env_path("ProgramData") {
            for entry in std::fs::read_dir(data.join(r"Epic\EpicGamesLauncher\Data\Manifests")).into_iter().flatten().flatten() {
                let json = std::fs::read_to_string(entry.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
                if let Some(j) = json {
                    if let (Some(name), Some(dir)) = (j["DisplayName"].as_str(), j["InstallLocation"].as_str()) {
                        games.push(KnownGame { name: name.into(), dir: dir.into(), source: "Epic" });
                    }
                }
            }
        }
        Ok(games)
    }

    fn gpus(&self) -> Result<Vec<Gpu>, String> {
        let out = powershell(
            "Get-CimInstance Win32_VideoController | ForEach-Object { '{0}|{1}|{2}' -f $_.Name, $_.DriverVersion, \
             $(if ($_.DriverDate) { ([DateTimeOffset]$_.DriverDate).ToUnixTimeSeconds() } else { 0 }) }",
        )?;
        Ok(out
            .lines()
            .filter_map(|l| {
                let p: Vec<&str> = l.trim().splitn(3, '|').collect();
                Some(Gpu { name: p.first()?.to_string(), driver: p.get(1)?.to_string(), driver_date: p.get(2)?.parse().unwrap_or(0) })
            })
            .collect())
    }

    fn open_window(&self, window: WindowsTool) -> Result<(), String> {
        let exe = match window {
            WindowsTool::SystemRestore => "rstrui.exe",
            WindowsTool::SystemProtection => "SystemPropertiesProtection.exe",
        };
        Command::new(exe).spawn().map(drop).map_err(|e| format!("Can't open {}: {}", exe, e))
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
