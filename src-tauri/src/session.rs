// Game Session mode: one click before playing, one after.
//
// start() makes temporary changes and writes down exactly what it changed (`Session`);
// end() undoes only those, in reverse order. The Session is saved to disk after every
// step (lib.rs passes a `save` function), so even if the PC crashes or restarts in the
// middle of a session, the next app start still knows what to restore.
use crate::registry::{Hive, RegValue, Registry};
use crate::system::{System, BALANCED, ULTIMATE_TEMPLATE};
use std::time::{SystemTime, UNIX_EPOCH};

// What a session does. Saved in session-settings.json; changed on the Session page.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)] // fields missing in an older file get their default value
pub struct Settings {
    pub power: bool,         // switch to Ultimate Performance
    pub clear_memory: bool,  // clear the standby list once at the start
    pub close_apps: bool,    // close the apps in `apps`
    pub apps: Vec<String>,   // exe names, e.g. "OneDrive.exe"
    pub reopen_apps: bool,   // start them again when the session ends
    pub notifications: bool, // pause notifications
    pub services: bool,      // pause Windows Search and SysMain
    // Game detection (games.rs + the watcher in lib.rs)
    pub detect_games: bool,  // notice when a game starts and ends (playtime + summary)
    pub auto_session: bool,  // start a session when a game starts, end it when it closes
    pub show_summary: bool,  // open the summary window after a game
    pub custom_games: Vec<crate::games::CustomGame>, // games added by hand
}

// Apps that usually only run in the background. Pre-checked the first time; the page
// shows every running app, so you can add others (or uncheck these).
pub const SUGGESTED_APPS: &[&str] = &[
    "OneDrive.exe",
    "ms-teams.exe",
    "Teams.exe",
    "Dropbox.exe",
    "GoogleDriveFS.exe",
    "Creative Cloud.exe",
    "PhoneExperienceHost.exe",
    "Widgets.exe",
];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            power: true,
            clear_memory: true,
            close_apps: true,
            apps: SUGGESTED_APPS.iter().map(|a| a.to_string()).collect(),
            reopen_apps: true,
            notifications: true,
            services: true,
            detect_games: true,
            // Off until you turn it on: a session changes the power plan and closes apps,
            // which nobody should be surprised by when starting a game
            auto_session: false,
            show_summary: true,
            custom_games: Vec::new(),
        }
    }
}

// Services paused during a session: background indexing and app preloading cause disk
// activity at random moments. They start again at the end (or at the next boot anyway).
pub const PAUSED_SERVICES: &[(&str, &str)] = &[("WSearch", "Windows Search"), ("SysMain", "SysMain")];

// HKCU\...\PushNotifications\ToastEnabled = 0: the "Notifications" master switch in Settings
const NOTIFICATIONS: &str = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";

// One line in the session's report, e.g. "Closed 3 apps (1.9 GB)"
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Step {
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ClosedApp {
    pub name: String,
    pub path: String,
}

// Everything a running session changed. Saved as session.json while a session is on.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Session {
    pub started: u64,                 // Unix time in seconds
    pub prev_plan: Option<String>,    // power plan to go back to
    pub created_plan: Option<String>, // the Ultimate Performance copy to delete at the end
    pub closed: Vec<ClosedApp>,
    pub reopen: bool,
    // Two fields instead of Option<Option<RegValue>>: in JSON, "not changed" and "changed,
    // didn't exist before" would both become null and look the same after a reload.
    pub notifications_changed: bool,
    pub notifications_old: Option<RegValue>, // None = ToastEnabled didn't exist
    pub stopped_services: Vec<String>,
    pub steps: Vec<Step>,
    pub freed_memory: u64,          // memory the closed apps used when they were closed
    pub auto_game: Option<String>,  // started by game detection for this game (it ends it too)
}

// A running app as the Session page lists it (all processes with that exe name added up)
#[derive(Clone, Debug, serde::Serialize)]
pub struct RunningApp {
    pub name: String,
    pub path: String,
    pub memory: u64,
    // Set for apps people need while gaming ("Voice chat", "Anti-cheat", ...): the page shows
    // them as "Keeps running" with a shield and asks before you add one to the close list
    pub gaming: Option<&'static str>,
}

impl RunningApp {
    pub fn new(name: String, path: String, memory: u64) -> Self {
        let gaming = gaming_kind(&name);
        RunningApp { name, path, memory, gaming }
    }
}

// Apps a session should never close on its own: voice chat, game launchers, anti-cheat
// (closing Vanguard or FACEIT can kick you out of a match), recording and overlays.
// None of them is in SUGGESTED_APPS; you can still pick one deliberately.
pub const GAMING_APPS: &[(&str, &str)] = &[
    ("Discord.exe", "Voice chat"),
    ("DiscordPTB.exe", "Voice chat"),
    ("DiscordCanary.exe", "Voice chat"),
    ("TeamSpeak.exe", "Voice chat"),
    ("ts3client_win64.exe", "Voice chat"),
    ("mumble.exe", "Voice chat"),
    ("steam.exe", "Game launcher"),
    ("steamwebhelper.exe", "Game launcher"),
    ("EpicGamesLauncher.exe", "Game launcher"),
    ("Battle.net.exe", "Game launcher"),
    ("EADesktop.exe", "Game launcher"),
    ("upc.exe", "Game launcher"),
    ("UbisoftConnect.exe", "Game launcher"),
    ("GalaxyClient.exe", "Game launcher"),
    ("RiotClientServices.exe", "Game launcher"),
    ("XboxPcApp.exe", "Game launcher"),
    ("vgtray.exe", "Anti-cheat"),
    ("FACEIT.exe", "Anti-cheat"),
    ("EasyAntiCheat.exe", "Anti-cheat"),
    ("BEService.exe", "Anti-cheat"),
    ("obs64.exe", "Recording"),
    ("Medal.exe", "Recording"),
    ("NVIDIA Share.exe", "Recording"),
    ("NVIDIA app.exe", "Recording"),
    ("NVIDIA Overlay.exe", "Recording"),
    ("RadeonSoftware.exe", "Recording"),
    ("Overwolf.exe", "Overlay"),
];

pub fn gaming_kind(exe: &str) -> Option<&'static str> {
    GAMING_APPS.iter().find(|(n, _)| n.eq_ignore_ascii_case(exe)).map(|(_, kind)| *kind)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn gb(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    } else {
        format!("{} MB", bytes >> 20)
    }
}

fn step(ok: bool, label: impl Into<String>, detail: impl Into<String>) -> Step {
    Step { label: label.into(), ok, detail: detail.into() }
}

// `already_ultimate`: lib.rs knows if the Ultimate Performance tweak is on (then there's
// nothing to switch). `save` is called after every step with the session so far.
pub fn start(
    reg: &mut dyn Registry,
    sys: &mut dyn System,
    settings: &Settings,
    already_ultimate: bool,
    save: &mut dyn FnMut(&Session),
) -> Session {
    let mut s = Session { started: now(), reopen: settings.reopen_apps, ..Default::default() };
    save(&s); // from here on, a crash still leaves a session to end

    if settings.power {
        let r = match sys.active_plan() {
            Ok(active) if already_ultimate || active == ULTIMATE_TEMPLATE => Ok("Already active".to_string()),
            Ok(active) => sys.duplicate_plan(ULTIMATE_TEMPLATE).and_then(|created| {
                // Write down before switching, so End deletes it even if switching fails
                s.prev_plan = Some(active);
                s.created_plan = Some(created.clone());
                save(&s);
                sys.set_active_plan(&created).map(|_| "Power saving off for CPU and disks".to_string())
            }),
            Err(e) => Err(e),
        };
        s.steps.push(match r {
            Ok(d) => step(true, "Ultimate Performance power plan", d),
            Err(e) => step(false, "Ultimate Performance power plan", e),
        });
        save(&s);
    }

    if settings.clear_memory {
        let r = sys.memory().and_then(|before| {
            sys.clear_standby()?;
            Ok(sys.memory()?.free.saturating_sub(before.free))
        });
        s.steps.push(match r {
            Ok(freed) => step(true, format!("Freed {} of cached memory", gb(freed)), "Standby list cleared"),
            Err(e) => step(false, "Clear cached memory", e),
        });
        save(&s);
    }

    if settings.close_apps && !settings.apps.is_empty() {
        let running = sys.running_apps().unwrap_or_default();
        let mut freed = 0;
        let mut failed = Vec::new();
        for app in running.iter().filter(|r| settings.apps.iter().any(|a| a.eq_ignore_ascii_case(&r.name))) {
            match sys.close_app(&app.name) {
                Ok(()) => {
                    freed += app.memory;
                    s.freed_memory = freed;
                    s.closed.push(ClosedApp { name: app.name.clone(), path: app.path.clone() });
                    save(&s);
                }
                Err(e) => failed.push(format!("{}: {}", app.name, e)),
            }
        }
        let names: Vec<&str> = s.closed.iter().map(|c| c.name.trim_end_matches(".exe")).collect();
        s.steps.push(if !failed.is_empty() {
            step(false, format!("Closed {} of {} apps", s.closed.len(), s.closed.len() + failed.len()), failed.join("; "))
        } else if s.closed.is_empty() {
            step(true, "No apps to close", "None of the chosen apps were running")
        } else {
            step(true, format!("Closed {} app{} ({})", names.len(), if names.len() == 1 { "" } else { "s" }, gb(freed)), names.join(", "))
        });
        save(&s);
    }

    if settings.notifications {
        let r = reg.read(Hive::Cu, NOTIFICATIONS, "ToastEnabled").and_then(|old| {
            s.notifications_changed = true;
            s.notifications_old = old;
            save(&s);
            reg.write(Hive::Cu, NOTIFICATIONS, "ToastEnabled", &RegValue::Dword(0))
        });
        s.steps.push(match r {
            Ok(()) => step(true, "Notifications paused", "Back on when the session ends"),
            Err(e) => step(false, "Pause notifications", e),
        });
        save(&s);
    }

    if settings.services {
        let mut paused = Vec::new();
        let mut failed = Vec::new();
        for (name, label) in PAUSED_SERVICES {
            if sys.service_running(name).unwrap_or(false) {
                match sys.stop_service(name) {
                    Ok(()) => {
                        s.stopped_services.push(name.to_string());
                        paused.push(*label);
                        save(&s);
                    }
                    Err(e) => failed.push(format!("{}: {}", label, e)),
                }
            }
        }
        s.steps.push(if !failed.is_empty() {
            step(false, "Pause background services", failed.join("; "))
        } else if paused.is_empty() {
            step(true, "Background services already stopped", "Windows Search and SysMain weren't running")
        } else {
            step(true, format!("Paused {}", paused.join(" and ")), "No indexing or preloading while you play")
        });
        save(&s);
    }
    s
}

// Undo everything the session changed, newest first. Best effort: one failure doesn't
// stop the rest, and each result is reported.
pub fn end(reg: &mut dyn Registry, sys: &mut dyn System, s: &Session) -> Vec<Step> {
    let mut steps = Vec::new();

    for name in s.stopped_services.iter().rev() {
        let label = PAUSED_SERVICES.iter().find(|(n, _)| n == name).map(|(_, l)| *l).unwrap_or(name);
        steps.push(match sys.start_service(name) {
            Ok(()) => step(true, format!("{} running again", label), ""),
            Err(e) => step(false, format!("Start {}", label), e),
        });
    }

    if s.notifications_changed {
        let r = match &s.notifications_old {
            Some(v) => reg.write(Hive::Cu, NOTIFICATIONS, "ToastEnabled", v),
            None => reg.delete(Hive::Cu, NOTIFICATIONS, "ToastEnabled"),
        };
        steps.push(match r {
            Ok(()) => step(true, "Notifications back on", ""),
            Err(e) => step(false, "Turn notifications back on", e),
        });
    }

    if s.reopen && !s.closed.is_empty() {
        let running = sys.running_apps().unwrap_or_default();
        let mut opened = Vec::new();
        let mut failed = Vec::new();
        for app in &s.closed {
            if running.iter().any(|r| r.name.eq_ignore_ascii_case(&app.name)) {
                continue; // you already started it yourself
            }
            match sys.launch_app(&app.path) {
                Ok(()) => opened.push(app.name.trim_end_matches(".exe").to_string()),
                Err(e) => failed.push(format!("{}: {}", app.name, e)),
            }
        }
        if !opened.is_empty() {
            steps.push(step(true, format!("Reopened {}", opened.join(", ")), ""));
        }
        if !failed.is_empty() {
            steps.push(step(false, "Reopen apps", failed.join("; ")));
        }
    }

    if let Some(created) = &s.created_plan {
        let r = (|| -> Result<(), String> {
            let prev = match &s.prev_plan {
                Some(p) if sys.plan_exists(p)? => p.clone(),
                _ => BALANCED.to_string(),
            };
            sys.set_active_plan(&prev)?;
            if sys.plan_exists(created)? {
                sys.delete_plan(created)?;
            }
            Ok(())
        })();
        steps.push(match r {
            Ok(()) => step(true, "Previous power plan back", ""),
            Err(e) => step(false, "Restore power plan", e),
        });
    }
    steps
}

// How long the session lasted, in seconds (for the summary at the end)
pub fn duration(s: &Session) -> u64 {
    now().saturating_sub(s.started)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaming_apps_are_recognized_and_never_suggested() {
        assert_eq!(gaming_kind("discord.exe"), Some("Voice chat")); // any upper/lower case
        assert_eq!(gaming_kind("vgtray.exe"), Some("Anti-cheat"));
        assert_eq!(gaming_kind("OneDrive.exe"), None);
        assert!(SUGGESTED_APPS.iter().all(|a| gaming_kind(a).is_none()), "a gaming app is pre-selected");
    }
}
