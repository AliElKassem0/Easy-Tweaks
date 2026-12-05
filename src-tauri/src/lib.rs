mod backups;
mod checkup;
mod cleanup;
mod explorer;
mod games;
mod live;
mod registry;
mod session;
mod stats;
mod system;
mod tweaks;
#[cfg(windows)]
mod windows_registry;
#[cfg(windows)]
mod windows_system;

use backups::Backups;
use cleanup::{Base, Tally, Target, CLEANUPS};
use registry::{Hive, RegValue, Registry};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use system::{Memory, RestorePoint, System, WindowsTool, BALANCED, ULTIMATE_TEMPLATE};
use tauri::{Emitter, Manager};
use tweaks::*;

// Everything the app remembers while running
struct AppState {
    registry: Box<dyn Registry>,
    system: Box<dyn System>,
    backups: Backups,
    backup_path: PathBuf, // where backups.json lives
    build: Option<u32>,   // Windows build number; None = unknown -> show every tweak
    session: Option<session::Session>, // Some while a game session is running
    session_path: PathBuf,             // session.json (only exists during a session)
    settings: session::Settings,       // what a session does
    settings_path: PathBuf,            // session-settings.json
    tracker: Option<games::Tracker>,   // the game being played right now
    last_summary: Option<games::GameSummary>,
    games: Vec<games::KnownGame>,      // installed games, re-read every 5 minutes
    games_loaded: u64,
}

// What a tweak's backup holds: (slot, old value) pairs. A "slot" names one thing that was
// changed, e.g. "MenuShowDelay" or "service:SysMain"; None = it didn't exist before.
type Saved = Vec<(String, Option<RegValue>)>;

const SERVICES: &str = r"SYSTEM\CurrentControlSet\Services";

// ───────────────────────────── slots ─────────────────────────────
// Per-user registry values keep their plain value name as slot: that's what backups.json
// has always used, so backups made by older versions of Easy Tweaks still work.
fn reg_slot(hive: Hive, key: &str, name: &str) -> String {
    match hive {
        Hive::Cu => name.to_string(),
        _ => format!("{}\\{}\\{}", hive, key, name),
    }
}

fn service_key(name: &str) -> String {
    format!("{}\\{}", SERVICES, name)
}

// The old value stored for `slot`. Outer None = no such slot in the backup.
fn saved<'a>(saved: &'a Saved, slot: &str) -> Option<&'a Option<RegValue>> {
    saved.iter().find(|(s, _)| s == slot).map(|(_, v)| v)
}

fn set_saved(saved: &mut Saved, slot: &str, value: Option<RegValue>) {
    match saved.iter_mut().find(|(s, _)| s == slot) {
        Some(entry) => entry.1 = value,
        None => saved.push((slot.to_string(), value)),
    }
}

// Writes `old` back: Some = write it, None = it didn't exist -> delete it
fn put_back(reg: &mut dyn Registry, hive: Hive, key: &str, name: &str, old: &Option<RegValue>) -> Result<(), String> {
    match old {
        Some(v) => reg.write(hive, key, name, v),
        None => reg.delete(hive, key, name),
    }
}

// "plan,ac,dc" / "prev,created": several values in one slot, as text
fn parts(v: Option<&Option<RegValue>>) -> Vec<String> {
    match v {
        Some(Some(RegValue::Sz(s))) => s.split(',').map(String::from).collect(),
        _ => Vec::new(),
    }
}

// ───────────────────── the four steps for each kind of change ─────────────────────

// 1. Snapshot: what is there now, before we change anything
fn snapshot(reg: &dyn Registry, sys: &dyn System, c: &Change) -> Result<Saved, String> {
    Ok(match c {
        Change::Reg { hive, key, name, .. } => vec![(reg_slot(*hive, key, name), reg.read(*hive, key, name)?)],
        Change::EachSubkey { hive, parent, name, .. } => {
            let mut out = Vec::new();
            for sub in reg.subkeys(*hive, parent)? {
                let key = format!("{}\\{}", parent, sub);
                out.push((reg_slot(*hive, &key, name), reg.read(*hive, &key, name)?));
            }
            out
        }
        Change::Service { name, .. } => match reg.read(Hive::Lm, &service_key(name), "Start")? {
            Some(v) => vec![(format!("service:{}", name), Some(v))],
            None => return Err(format!("The {} service isn't installed on this PC", name)),
        },
        Change::Task { path } => {
            let state = sys.task_enabled(path)?.map(|on| RegValue::Dword(on as u32));
            vec![(format!("task:{}", path), state)]
        }
        Change::Power { group, setting, .. } => {
            let plan = sys.active_plan()?;
            let (ac, dc) = sys.power(&plan, group, setting)?;
            vec![(format!("power:{}", setting), Some(RegValue::Sz(format!("{},{},{}", plan, ac, dc))))]
        }
        Change::UltimatePlan => vec![("plan".into(), Some(RegValue::Sz(sys.active_plan()?)))],
        Change::Sys { setting, .. } => vec![(format!("sys:{:?}", setting), Some(RegValue::Dword(sys.get(*setting)?)))],
    })
}

// 2. Write the tweak's value. `backup` is mutable for UltimatePlan only: the new plan's
//    GUID is only known after it's created, and revert needs it to delete the plan again.
fn write_on(reg: &mut dyn Registry, sys: &mut dyn System, c: &Change, backup: &mut Saved) -> Result<(), String> {
    match c {
        Change::Reg { hive, key, name, on, .. } => reg.write(*hive, key, name, &on.to_reg()),
        Change::EachSubkey { hive, parent, name, on } => {
            for sub in reg.subkeys(*hive, parent)? {
                reg.write(*hive, &format!("{}\\{}", parent, sub), name, &on.to_reg())?;
            }
            Ok(())
        }
        Change::Service { name, start, .. } => {
            reg.write(Hive::Lm, &service_key(name), "Start", &RegValue::Dword(*start))?;
            if *start == 4 {
                // Best effort: stopping now means the change works before a restart too
                let _ = sys.stop_service(name);
            }
            Ok(())
        }
        Change::Task { path } => match sys.task_enabled(path)? {
            Some(_) => sys.set_task(path, false),
            None => Ok(()), // not on this PC: nothing to disable
        },
        Change::Power { group, setting, ac, dc } => {
            let plan = sys.active_plan()?;
            let (_, current_dc) = sys.power(&plan, group, setting)?;
            sys.set_power(&plan, group, setting, *ac, dc.unwrap_or(current_dc))
        }
        Change::UltimatePlan => {
            let p = parts(saved(backup, "plan"));
            let prev = p.first().cloned().unwrap_or_else(|| BALANCED.into());
            // Already created one earlier (backup kept after a failed revert)? Reuse it.
            let created = match p.get(1) {
                Some(g) if sys.plan_exists(g)? => g.clone(),
                _ => sys.duplicate_plan(ULTIMATE_TEMPLATE)?,
            };
            set_saved(backup, "plan", Some(RegValue::Sz(format!("{},{}", prev, created))));
            sys.set_active_plan(&created)
        }
        Change::Sys { setting, on, .. } => sys.set(*setting, *on),
    }
}

// 3. Is the tweak's value there right now? (errors count as "no")
fn is_on(reg: &dyn Registry, sys: &dyn System, c: &Change, backup: Option<&Saved>) -> bool {
    let check = || -> Result<bool, String> {
        Ok(match c {
            Change::Reg { hive, key, name, on, .. } => reg.read(*hive, key, name)? == Some(on.to_reg()),
            Change::EachSubkey { hive, parent, name, on } => {
                let mut all = true;
                for sub in reg.subkeys(*hive, parent)? {
                    all &= reg.read(*hive, &format!("{}\\{}", parent, sub), name)? == Some(on.to_reg());
                }
                all
            }
            Change::Service { name, start, .. } => {
                reg.read(Hive::Lm, &service_key(name), "Start")? == Some(RegValue::Dword(*start))
            }
            // A task that doesn't exist counts as done
            Change::Task { path } => sys.task_enabled(path)? != Some(true),
            Change::Power { group, setting, ac, dc } => {
                let (cur_ac, cur_dc) = sys.power(&sys.active_plan()?, group, setting)?;
                cur_ac == *ac && dc.is_none_or(|d| d == cur_dc)
            }
            Change::UltimatePlan => {
                let active = sys.active_plan()?;
                let created = backup.map(|b| parts(saved(b, "plan"))).and_then(|p| p.get(1).cloned());
                active == ULTIMATE_TEMPLATE || created.as_deref() == Some(active.as_str())
            }
            Change::Sys { setting, on, .. } => sys.get(*setting)? == *on,
        })
    };
    check().unwrap_or(false)
}

// 4. Put back what the backup says. Slots missing from the backup are left alone.
fn restore(reg: &mut dyn Registry, sys: &mut dyn System, c: &Change, backup: &Saved) -> Result<(), String> {
    match c {
        Change::Reg { hive, key, name, .. } => match saved(backup, &reg_slot(*hive, key, name)) {
            Some(old) => put_back(reg, *hive, key, name, old),
            None => Ok(()),
        },
        Change::EachSubkey { hive, parent, name, .. } => {
            for sub in reg.subkeys(*hive, parent)? {
                let key = format!("{}\\{}", parent, sub);
                if let Some(old) = saved(backup, &reg_slot(*hive, &key, name)) {
                    put_back(reg, *hive, &key, name, old)?;
                }
            }
            Ok(())
        }
        Change::Service { name, .. } => match saved(backup, &format!("service:{}", name)) {
            Some(Some(RegValue::Dword(start))) => {
                reg.write(Hive::Lm, &service_key(name), "Start", &RegValue::Dword(*start))?;
                if *start == 2 {
                    let _ = sys.start_service(name); // best effort, it starts at boot anyway
                }
                Ok(())
            }
            _ => Ok(()),
        },
        Change::Task { path } => match saved(backup, &format!("task:{}", path)) {
            Some(Some(RegValue::Dword(1))) => sys.set_task(path, true),
            _ => Ok(()), // was disabled already, or doesn't exist
        },
        Change::Power { group, setting, .. } => {
            let p = parts(saved(backup, &format!("power:{}", setting)));
            if let [plan, ac, dc] = &p[..] {
                let num = |s: &str| s.parse::<u32>().map_err(|_| format!("Bad power backup: {:?}", p));
                // The plan may be gone (e.g. Ultimate Performance reverted first): nothing to restore
                if sys.plan_exists(plan)? {
                    sys.set_power(plan, group, setting, num(ac)?, num(dc)?)?;
                }
            }
            Ok(())
        }
        Change::UltimatePlan => {
            let p = parts(saved(backup, "plan"));
            let prev = match p.first() {
                Some(g) if sys.plan_exists(g)? => g.clone(),
                _ => BALANCED.to_string(),
            };
            sys.set_active_plan(&prev)?;
            if let Some(created) = p.get(1) {
                if sys.plan_exists(created)? {
                    sys.delete_plan(created)?;
                }
            }
            Ok(())
        }
        Change::Sys { setting, .. } => match saved(backup, &format!("sys:{:?}", setting)) {
            Some(Some(RegValue::Dword(n))) => sys.set(*setting, *n),
            _ => Ok(()),
        },
    }
}

// Revert without a backup (normally impossible: the toggle is only on when there is one,
// but backups.json could have been deleted). Windows defaults are the safest fallback.
fn restore_default(reg: &mut dyn Registry, sys: &mut dyn System, c: &Change) -> Result<(), String> {
    match c {
        Change::Reg { hive, key, name, default, .. } => {
            put_back(reg, *hive, key, name, &default.as_ref().map(Value::to_reg))
        }
        Change::EachSubkey { hive, parent, name, .. } => {
            for sub in reg.subkeys(*hive, parent)? {
                reg.delete(*hive, &format!("{}\\{}", parent, sub), name)?;
            }
            Ok(())
        }
        Change::Service { name, default, .. } => {
            reg.write(Hive::Lm, &service_key(name), "Start", &RegValue::Dword(*default))
        }
        Change::Task { path } => match sys.task_enabled(path)? {
            Some(_) => sys.set_task(path, true),
            None => Ok(()),
        },
        // The plan's own default isn't known: leave the setting as it is
        Change::Power { .. } => Ok(()),
        Change::UltimatePlan => sys.set_active_plan(BALANCED),
        Change::Sys { setting, default, .. } => sys.set(*setting, *default),
    }
}

// ───────────────────────────── tweaks ─────────────────────────────

// Does this tweak do something on this Windows version?
fn fits(tweak: &Tweak, build: Option<u32>) -> bool {
    match (tweak.windows, build) {
        (Any, _) | (_, None) => true,
        (Win10, Some(b)) => b < 22000,
        (Win11, Some(b)) => b >= 22000,
    }
}

// Can it be applied on this PC? Services must be installed; at least one task must exist.
fn available(s: &AppState, tweak: &Tweak) -> bool {
    let tasks: Vec<&str> = tweak
        .changes
        .iter()
        .filter_map(|c| match c {
            Change::Task { path } => Some(*path),
            _ => None,
        })
        .collect();
    let services_ok = tweak.changes.iter().all(|c| match c {
        Change::Service { name, .. } => matches!(s.registry.read(Hive::Lm, &service_key(name), "Start"), Ok(Some(_))),
        _ => true,
    });
    let tasks_ok = tasks.is_empty() || tasks.iter().any(|t| matches!(s.system.task_enabled(t), Ok(Some(_))));
    services_ok && tasks_ok
}

// Shown if it fits this PC, or if we changed it (so it can always be reverted,
// e.g. after an upgrade from Windows 10 to 11)
fn visible(s: &AppState, tweak: &Tweak) -> bool {
    (fits(tweak, s.build) && available(s, tweak)) || s.backups.contains_key(tweak.id)
}

fn find_tweak(id: &str) -> Result<&'static Tweak, String> {
    TWEAKS.iter().find(|t| t.id == id).ok_or(format!("Unknown tweak: {}", id))
}

// Does the PC currently have all of the tweak's values? (no matter who set them)
fn values_set(s: &AppState, tweak: &Tweak) -> bool {
    let backup = s.backups.get(tweak.id);
    tweak.changes.iter().all(|c| is_on(s.registry.as_ref(), s.system.as_ref(), c, backup))
}

// Needs admin = touches anything outside the user's own registry (HKCU)
fn needs_admin(tweak: &Tweak) -> bool {
    !tweak.changes.iter().all(|c| matches!(c, Change::Reg { hive: Hive::Cu, .. }))
}

// Make the change take effect right away, using the values now in the registry
// (so it works the same after apply and revert). Best effort: the registry is already
// correct, so if this fails the change still takes effect after sign-out.
fn push_live(tweak: &Tweak, registry: &dyn Registry) {
    let Now(live) = tweak.effect else { return };
    let numbers = tweak
        .changes
        .iter()
        .filter_map(|c| match c {
            Change::Reg { hive, key, name, .. } => Some((*hive, *key, *name)),
            _ => None,
        })
        .map(|(hive, key, name)| match registry.read(hive, key, name)? {
            Some(RegValue::Dword(n)) => Ok(n),
            Some(RegValue::Sz(s)) => s.parse().map_err(|_| format!("{} is not a number: {:?}", name, s)),
            _ => Err(format!("{} is missing or not a number", name)),
        })
        .collect::<Result<Vec<u32>, String>>();
    if let Err(e) = numbers.and_then(|n| live::push(live, &n)) {
        println!("[live] {} takes effect after sign-out: {}", tweak.id, e);
    }
}

// What the frontend gets for each card (serde turns it into JSON)
#[derive(serde::Serialize)]
struct TweakInfo {
    id: &'static str,
    section: &'static str,
    name: &'static str,
    description: &'static str,
    applied: bool,     // Easy Tweaks turned it on (has a backup) -> toggle on
    already_set: bool, // Windows already has these values, but not from us -> toggle off + note
    effect: &'static str, // "now" | "explorer" | "app" | "signout"
    admin: bool,          // system-wide (HKLM, services, power...) instead of only this user
    warning: Option<&'static str>,
}

fn effect_name(e: Effect) -> &'static str {
    match e {
        Now(_) | Instant => "now",
        Explorer => "explorer",
        App => "app",
        SignOut => "signout",
    }
}

fn info(s: &AppState, tweak: &'static Tweak) -> TweakInfo {
    let set = values_set(s, tweak);
    let ours = s.backups.contains_key(tweak.id);
    TweakInfo {
        id: tweak.id,
        section: tweak.section,
        name: tweak.name,
        description: tweak.description,
        applied: set && ours,
        already_set: set && !ours,
        effect: effect_name(tweak.effect),
        admin: needs_admin(tweak),
        warning: tweak.warning,
    }
}

fn check_guard(s: &AppState, tweak: &Tweak) -> Result<(), String> {
    match tweak.guard {
        Some(Guard::BitLockerOff) => match s.system.bitlocker_on() {
            Ok(false) => Ok(()),
            Ok(true) => Err("BitLocker protects a drive on this PC, so its service must stay on".into()),
            Err(e) => Err(format!("Couldn't check BitLocker, so nothing was changed: {}", e)),
        },
        None => Ok(()),
    }
}

// Turn a tweak on. Plain function (no Tauri types), so it can be tested on its own.
fn apply(s: &mut AppState, tweak: &Tweak) -> Result<(), String> {
    check_guard(s, tweak)?;

    // 1. Back up the old state (only the first time) and save it to disk.
    //    This happens BEFORE changing anything: if saving fails, nothing is changed.
    if !s.backups.contains_key(tweak.id) {
        let mut old = Saved::new();
        for c in tweak.changes {
            old.extend(snapshot(s.registry.as_ref(), s.system.as_ref(), c)?);
        }
        s.backups.insert(tweak.id.to_string(), old);
        if let Err(e) = backups::save(&s.backup_path, &s.backups) {
            s.backups.remove(tweak.id); // keep memory in sync with the file
            return Err(e);
        }
    }

    // 2. Make the changes. If one fails halfway (e.g. access denied), undo the ones
    //    already made so the tweak isn't left half-applied.
    //    Destructuring borrows the registry, the system and the backup separately.
    let AppState { registry, system, backups, backup_path, .. } = s;
    let mut backup = backups[tweak.id].clone();
    for (i, c) in tweak.changes.iter().enumerate() {
        if let Err(e) = write_on(registry.as_mut(), system.as_mut(), c, &mut backup) {
            for done in tweak.changes[..=i].iter().rev() {
                let _ = restore(registry.as_mut(), system.as_mut(), done, &backup);
            }
            return Err(e);
        }
    }
    // UltimatePlan added the new plan's GUID: save it, revert needs it
    if backups[tweak.id] != backup {
        backups.insert(tweak.id.to_string(), backup);
        backups::save(backup_path, backups)?;
    }

    // 3. Make it take effect now
    push_live(tweak, s.registry.as_ref());
    Ok(())
}

// Turn a tweak off
fn revert(s: &mut AppState, tweak: &Tweak) -> Result<(), String> {
    // 1. Undo the changes in reverse order. If this fails, the backup is kept so you can try again.
    let AppState { registry, system, backups, .. } = s;
    match backups.get(tweak.id) {
        // Normal case: put back exactly what was there before the app changed it
        Some(old) => {
            for c in tweak.changes.iter().rev() {
                restore(registry.as_mut(), system.as_mut(), c, old)?;
            }
        }
        None => {
            for c in tweak.changes.iter().rev() {
                restore_default(registry.as_mut(), system.as_mut(), c)?;
            }
        }
    }
    push_live(tweak, s.registry.as_ref());

    // 2. Only now forget the backup, so it's never lost before the restore is done
    if s.backups.remove(tweak.id).is_some() {
        backups::save(&s.backup_path, &s.backups)?;
    }
    Ok(())
}

// ───────────────────────────── commands ─────────────────────────────
// The commands React calls. `async` runs them on a background thread: some run
// powercfg or PowerShell (up to a few seconds), and the window must stay responsive.

#[tauri::command(async)]
fn list_tweaks(page: &str, state: tauri::State<Mutex<AppState>>) -> Vec<TweakInfo> {
    let s = state.lock().unwrap();
    TWEAKS
        .iter()
        .filter(|t| t.page == page && visible(&s, t))
        .map(|t| info(&s, t))
        .collect()
}

// For the Dashboard: how many tweaks Easy Tweaks has turned on.
// Counts backups instead of checking every tweak, which would run several slow commands.
#[derive(serde::Serialize)]
struct TweakSummary {
    applied: usize,
    total: usize,
}

#[tauri::command(async)]
fn tweak_summary(state: tauri::State<Mutex<AppState>>) -> TweakSummary {
    let s = state.lock().unwrap();
    let shown: Vec<_> = TWEAKS.iter().filter(|t| visible(&s, t)).collect();
    TweakSummary {
        applied: shown.iter().filter(|t| s.backups.contains_key(t.id)).count(),
        total: shown.len(),
    }
}

// Apply/revert return the tweak's new state so the card shows what Rust sees
#[tauri::command(async)]
fn apply_tweak(id: &str, state: tauri::State<Mutex<AppState>>) -> Result<TweakInfo, String> {
    let tweak = find_tweak(id)?;
    let mut s = state.lock().unwrap();
    apply(&mut s, tweak)?;
    Ok(info(&s, tweak))
}

#[tauri::command(async)]
fn revert_tweak(id: &str, state: tauri::State<Mutex<AppState>>) -> Result<TweakInfo, String> {
    let tweak = find_tweak(id)?;
    let mut s = state.lock().unwrap();
    revert(&mut s, tweak)?;
    Ok(info(&s, tweak))
}

// Restarts explorer.exe. Takes a few seconds, so it runs on a background thread.
#[tauri::command(async)]
fn restart_explorer() -> Result<(), String> {
    explorer::restart()
}

// Built-in apps (one-off removal, see APPS in tweaks.rs)
#[derive(serde::Serialize)]
struct AppInfo {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    installed: bool,
}

fn app_info(app: &'static StoreApp, installed: &[String]) -> AppInfo {
    AppInfo {
        id: app.id,
        name: app.name,
        description: app.description,
        installed: app.packages.iter().any(|p| installed.iter().any(|i| i == p)),
    }
}

#[tauri::command(async)]
fn list_apps(state: tauri::State<Mutex<AppState>>) -> Result<Vec<AppInfo>, String> {
    let s = state.lock().unwrap();
    let installed = s.system.installed_apps()?;
    Ok(APPS.iter().map(|a| app_info(a, &installed)).collect())
}

// The frontend only sends an id; the package names come from APPS, never from the UI
#[tauri::command(async)]
fn remove_app(id: &str, state: tauri::State<Mutex<AppState>>) -> Result<AppInfo, String> {
    let app = APPS.iter().find(|a| a.id == id).ok_or(format!("Unknown app: {}", id))?;
    let mut s = state.lock().unwrap();
    let installed = s.system.installed_apps()?;
    for package in app.packages.iter().filter(|p| installed.iter().any(|i| i == *p)) {
        s.system.remove_app(package)?;
    }
    Ok(app_info(app, &s.system.installed_apps()?))
}

#[tauri::command(async)]
fn open_startup_apps(state: tauri::State<Mutex<AppState>>) -> Result<(), String> {
    state.lock().unwrap().system.open_startup_apps()
}

// ───────────────────────────── cleanup ─────────────────────────────
// Walking big folders can take seconds. So the commands only hold the state lock to look up
// the folder paths (fast), then release it and walk the folders without it: toggling a
// tweak meanwhile still works.

type Folders = HashMap<Base, Option<PathBuf>>;

fn folders_of(sys: &dyn System) -> Folders {
    [Base::UserTemp, Base::LocalAppData, Base::Windows, Base::ProgramData]
        .into_iter()
        .map(|b| (b, sys.folder(b)))
        .collect()
}

#[derive(serde::Serialize)]
struct CleanupInfo {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    selected: bool, // checked by default
    bytes: u64,     // what cleaning would free right now
    files: u64,
    error: Option<String>,
}

fn scan_list(folders: &Folders, recycle: Result<Tally, String>) -> Vec<CleanupInfo> {
    CLEANUPS
        .iter()
        .map(|c| {
            let (tally, error) = match &c.target {
                Target::Folders { paths, pattern, min_age_hours } => {
                    (cleanup::sweep_target(paths, *pattern, *min_age_hours, false, |b| folders[&b].clone()), None)
                }
                Target::RecycleBin => match &recycle {
                    Ok(t) => (*t, None),
                    Err(e) => (Tally::default(), Some(e.clone())),
                },
            };
            CleanupInfo {
                id: c.id,
                name: c.name,
                description: c.description,
                selected: c.selected,
                bytes: tally.bytes,
                files: tally.files,
                error,
            }
        })
        .collect()
}

#[tauri::command(async)]
fn scan_cleanup(state: tauri::State<Mutex<AppState>>) -> Vec<CleanupInfo> {
    let (folders, recycle) = {
        let s = state.lock().unwrap();
        (folders_of(s.system.as_ref()), s.system.recycle_bin())
    }; // lock released here
    scan_list(&folders, recycle)
}

#[derive(serde::Serialize)]
struct CleanupResult {
    id: &'static str,
    freed: u64,
    files: u64,
    skipped: u64, // in use, no access, or too new
    error: Option<String>,
}

#[tauri::command(async)]
fn run_cleanup(ids: Vec<String>, state: tauri::State<Mutex<AppState>>) -> Vec<CleanupResult> {
    let folders = folders_of(state.lock().unwrap().system.as_ref());
    CLEANUPS
        .iter()
        .filter(|c| ids.iter().any(|id| id == c.id)) // only ids from our own list
        .map(|c| {
            let (tally, error) = match &c.target {
                Target::Folders { paths, pattern, min_age_hours } => {
                    (cleanup::sweep_target(paths, *pattern, *min_age_hours, true, |b| folders[&b].clone()), None)
                }
                Target::RecycleBin => {
                    let mut s = state.lock().unwrap();
                    match s.system.recycle_bin().and_then(|before| s.system.empty_recycle_bin().map(|_| before)) {
                        Ok(before) => (before, None),
                        Err(e) => (Tally::default(), Some(e)),
                    }
                }
            };
            CleanupResult { id: c.id, freed: tally.bytes, files: tally.files, skipped: tally.skipped, error }
        })
        .collect()
}

#[tauri::command(async)]
fn memory_info(state: tauri::State<Mutex<AppState>>) -> Result<Memory, String> {
    state.lock().unwrap().system.memory()
}

// Returns the memory lists after clearing, so the page can show the difference
#[tauri::command(async)]
fn clear_standby(state: tauri::State<Mutex<AppState>>) -> Result<Memory, String> {
    let mut s = state.lock().unwrap();
    s.system.clear_standby()?;
    s.system.memory()
}

// ───────────────────────────── game session ─────────────────────────────

#[derive(serde::Serialize)]
struct ActiveSession {
    started: u64, // Unix seconds; the page counts the timer up from here
    steps: Vec<session::Step>,
}

#[derive(serde::Serialize)]
struct SessionView {
    settings: session::Settings,
    active: Option<ActiveSession>,
}

fn session_view(s: &AppState) -> SessionView {
    SessionView {
        settings: s.settings.clone(),
        active: s.session.as_ref().map(|x| ActiveSession { started: x.started, steps: x.steps.clone() }),
    }
}

#[tauri::command(async)]
fn session_status(state: tauri::State<Mutex<AppState>>) -> SessionView {
    session_view(&state.lock().unwrap())
}

#[tauri::command(async)]
fn save_session_settings(settings: session::Settings, state: tauri::State<Mutex<AppState>>) -> Result<(), String> {
    let mut s = state.lock().unwrap();
    backups::save_json(&s.settings_path, &settings)?;
    s.settings = settings;
    Ok(())
}

#[tauri::command(async)]
fn list_running_apps(state: tauri::State<Mutex<AppState>>) -> Result<Vec<session::RunningApp>, String> {
    state.lock().unwrap().system.running_apps()
}

fn start_session_in(s: &mut AppState) -> Result<(), String> {
    if s.session.is_some() {
        return Err("A session is already running".into());
    }
    // Ultimate Performance tweak already on = nothing to switch during the session
    let ultimate = find_tweak("ultimate_performance_plan")?;
    let already_ultimate = s.backups.contains_key(ultimate.id) && values_set(s, ultimate);
    let settings = s.settings.clone();
    let path = s.session_path.clone();
    let AppState { registry, system, .. } = s;
    let started = session::start(registry.as_mut(), system.as_mut(), &settings, already_ultimate, &mut |sess| {
        if let Err(e) = backups::save_json(&path, sess) {
            println!("[session] couldn't save {}: {}", path.display(), e);
        }
    });
    s.session = Some(started);
    Ok(())
}

#[derive(serde::Serialize)]
struct SessionEnd {
    duration: u64, // seconds
    steps: Vec<session::Step>,
}

fn end_session_in(s: &mut AppState) -> Result<SessionEnd, String> {
    let sess = s.session.clone().ok_or("No session is running")?;
    let steps = session::end(s.registry.as_mut(), s.system.as_mut(), &sess);
    let _ = std::fs::remove_file(&s.session_path);
    s.session = None;
    Ok(SessionEnd { duration: session::duration(&sess), steps })
}

#[tauri::command(async)]
fn start_session(state: tauri::State<Mutex<AppState>>) -> Result<SessionView, String> {
    let mut s = state.lock().unwrap();
    start_session_in(&mut s)?;
    Ok(session_view(&s))
}

#[tauri::command(async)]
fn end_session(state: tauri::State<Mutex<AppState>>) -> Result<SessionEnd, String> {
    end_session_in(&mut state.lock().unwrap())
}

// ───────────────────────────── revert everything ─────────────────────────────

#[derive(serde::Serialize)]
struct RevertReport {
    reverted: Vec<&'static str>,      // tweak names
    failed: Vec<(&'static str, String)>, // tweak name, error
}

// Undo every tweak Easy Tweaks has applied (= every tweak with a backup). Used on the
// Settings page and on the "update required" screen, so you can always undo your changes,
// whether or not you update.
fn revert_everything_in(s: &mut AppState) -> RevertReport {
    let mut report = RevertReport { reverted: Vec::new(), failed: Vec::new() };
    let ids: Vec<String> = s.backups.keys().cloned().collect();
    for id in ids {
        let Ok(tweak) = find_tweak(&id) else { continue };
        match revert(s, tweak) {
            Ok(()) => report.reverted.push(tweak.name),
            Err(e) => report.failed.push((tweak.name, e)),
        }
    }
    report.reverted.sort();
    report
}

#[tauri::command(async)]
fn revert_everything(state: tauri::State<Mutex<AppState>>) -> RevertReport {
    revert_everything_in(&mut state.lock().unwrap())
}

// ───────────────────────────── game detection ─────────────────────────────
// A background thread (watch_games) calls game_tick every 5 seconds. game_tick is a plain
// function of the state, so the tests can play a whole game through it.

const GAME_POLL_SECS: u64 = 5;

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

enum GameEvent {
    Started { name: String, started: u64 },
    Ended(games::GameSummary),
}

// One check. `ram_used` / `ram_total` / `cpu` are the PC's numbers right now (the thread
// measures them), kept for "peak RAM" and "average CPU" in the summary.
fn game_tick(s: &mut AppState, now: u64, ram_used: u64, ram_total: u64, cpu: f32) -> Option<GameEvent> {
    if !s.settings.detect_games {
        s.tracker = None;
        return None;
    }
    if s.games.is_empty() || now.saturating_sub(s.games_loaded) > 300 {
        s.games = s.system.installed_games().unwrap_or_default();
        s.games_loaded = now;
    }
    let running = s.system.running_apps().unwrap_or_default();
    let found = games::detect(&running, &s.games, &s.settings.custom_games);

    match (s.tracker.take(), found) {
        // A game started
        (None, Some((name, exe))) => {
            let mut t = games::Tracker {
                name: name.clone(),
                exe,
                started: now,
                last_seen: now,
                missing: 0,
                peak_ram: ram_used,
                cpu_sum: cpu as f64,
                samples: 1,
                auto_session: false,
            };
            if s.settings.auto_session && s.session.is_none() && start_session_in(s).is_ok() {
                if let Some(sess) = &mut s.session {
                    sess.auto_game = Some(name.clone());
                    let _ = backups::save_json(&s.session_path, sess);
                }
                t.auto_session = true;
            }
            println!("[games] {} started ({})", name, t.exe);
            s.tracker = Some(t);
            Some(GameEvent::Started { name, started: now })
        }
        // Still playing: just measure
        (Some(mut t), Some(_)) => {
            t.missing = 0;
            t.last_seen = now;
            t.peak_ram = t.peak_ram.max(ram_used);
            t.cpu_sum += cpu as f64;
            t.samples += 1;
            s.tracker = Some(t);
            None
        }
        // Gone? Only after two checks in a row, so a game restarting itself doesn't end it
        (Some(mut t), None) => {
            t.missing += 1;
            if t.missing < 2 {
                s.tracker = Some(t);
                return None;
            }
            let mut summary = games::GameSummary {
                game: t.name.clone(),
                started: t.started,
                duration: t.last_seen.saturating_sub(t.started),
                peak_ram: t.peak_ram,
                ram_total,
                avg_cpu: (t.cpu_sum / t.samples.max(1) as f64) as f32,
                ..Default::default()
            };
            if let Some(sess) = s.session.clone() {
                summary.session = true;
                summary.apps_closed = sess.closed.iter().map(|c| c.name.trim_end_matches(".exe").to_string()).collect();
                summary.ram_freed = sess.freed_memory;
                summary.services_paused = sess
                    .stopped_services
                    .iter()
                    .map(|n| session::PAUSED_SERVICES.iter().find(|(id, _)| id == n).map(|(_, l)| l.to_string()).unwrap_or(n.clone()))
                    .collect();
                // Only end a session this watcher started; a session you started yourself stays
                if t.auto_session && sess.auto_game.as_deref() == Some(t.name.as_str()) {
                    if let Ok(end) = end_session_in(s) {
                        summary.restored = end.steps;
                    }
                }
            }
            println!("[games] {} closed after {} s", t.name, summary.duration);
            s.last_summary = Some(summary.clone());
            Some(GameEvent::Ended(summary))
        }
        (None, None) => None,
    }
}

#[derive(Clone, serde::Serialize)]
struct GameStatus {
    playing: Option<String>,
    started: u64,
    games: usize, // installed games being watched
}

fn game_status_of(s: &AppState) -> GameStatus {
    GameStatus {
        playing: s.tracker.as_ref().map(|t| t.name.clone()),
        started: s.tracker.as_ref().map(|t| t.started).unwrap_or(0),
        games: s.games.len() + s.settings.custom_games.len(),
    }
}

// The summary is its own small window that pops up over the desktop. The page knows it's
// the summary because of the window's label ("summary"), see main.tsx.
fn open_summary_window(app: &tauri::AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Some(w) = app.get_webview_window("summary") {
            let _ = w.eval("location.reload()"); // show the newest summary
            let _ = w.set_focus();
            return;
        }
        let built = tauri::WebviewWindowBuilder::new(&app, "summary", tauri::WebviewUrl::App("index.html".into()))
            .title("Game summary")
            .inner_size(460.0, 540.0)
            .resizable(false)
            .always_on_top(true)
            .center()
            .focused(true)
            .build();
        if let Err(e) = built {
            println!("[games] can't open the summary window: {}", e);
        }
    });
}

fn watch_games(app: tauri::AppHandle) {
    let mut sys = sysinfo::System::new();
    loop {
        std::thread::sleep(std::time::Duration::from_secs(GAME_POLL_SECS));
        sys.refresh_memory();
        sys.refresh_cpu_usage();
        let (event, status, show) = {
            let state = app.state::<Mutex<AppState>>();
            let mut s = state.lock().unwrap();
            let e = game_tick(&mut s, unix_now(), sys.used_memory(), sys.total_memory(), sys.global_cpu_usage());
            (e, game_status_of(&s), s.settings.show_summary)
        };
        match event {
            Some(GameEvent::Started { name, started }) => {
                let _ = app.emit("game", GameStatus { playing: Some(name), started, games: status.games });
            }
            Some(GameEvent::Ended(summary)) => {
                let _ = app.emit("game", status);
                // The main window uses this to offer "Show last summary"
                let _ = app.emit("game-summary", summary);
                if show {
                    open_summary_window(&app);
                }
            }
            None => {}
        }
    }
}

#[tauri::command(async)]
fn game_status(state: tauri::State<Mutex<AppState>>) -> GameStatus {
    game_status_of(&state.lock().unwrap())
}

#[tauri::command(async)]
fn installed_games(state: tauri::State<Mutex<AppState>>) -> Vec<games::KnownGame> {
    let mut s = state.lock().unwrap();
    if s.games.is_empty() {
        s.games = s.system.installed_games().unwrap_or_default();
        s.games_loaded = unix_now();
    }
    s.games.clone()
}

#[tauri::command(async)]
fn last_game_summary(state: tauri::State<Mutex<AppState>>) -> Option<games::GameSummary> {
    state.lock().unwrap().last_summary.clone()
}

#[tauri::command(async)]
fn open_game_summary(app: tauri::AppHandle) {
    open_summary_window(&app);
}

// macOS only: pretend Counter-Strike 2 is running, to try detection without Windows
#[tauri::command(async)]
fn fake_game(running: bool, state: tauri::State<Mutex<AppState>>) {
    state.lock().unwrap().system.set_fake_game(running);
}

// ───────────────────────────── restore points ─────────────────────────────

#[tauri::command(async)]
fn restore_points(state: tauri::State<Mutex<AppState>>) -> Result<Vec<RestorePoint>, String> {
    state.lock().unwrap().system.restore_points()
}

// Windows silently skips a new restore point if one was made in the last 24 hours (and
// fails if System Protection is off). Comparing the newest point before and after makes
// sure the page never claims a restore point that doesn't exist.
fn create_restore_point_in(sys: &mut dyn System) -> Result<Vec<RestorePoint>, String> {
    let newest = |sys: &dyn System| sys.restore_points().ok().and_then(|p| p.first().map(|p| p.id));
    let before = newest(sys);
    sys.create_restore_point("Easy Tweaks")?;
    if newest(sys) == before {
        return Err("Windows didn't create a new restore point: it allows only one per 24 hours, \
                    or System Protection is off for the system drive"
            .into());
    }
    sys.restore_points()
}

#[tauri::command(async)]
fn create_restore_point(state: tauri::State<Mutex<AppState>>) -> Result<Vec<RestorePoint>, String> {
    create_restore_point_in(state.lock().unwrap().system.as_mut())
}

#[tauri::command(async)]
fn open_windows_tool(tool: WindowsTool, state: tauri::State<Mutex<AppState>>) -> Result<(), String> {
    state.lock().unwrap().system.open_window(tool)
}

// ───────────────────────────── PC Checkup ─────────────────────────────

fn checkup_in(s: &AppState) -> Vec<checkup::Finding> {
    let sys = s.system.as_ref();
    // A fact Windows can't give us is simply left out (its checks then don't appear)
    let facts = checkup::Facts {
        displays: sys.displays().unwrap_or_default(),
        memory: sys.memory_modules().unwrap_or_default(),
        drives: sys.drives().unwrap_or_default(),
        libraries: sys.game_libraries().unwrap_or_default(),
        gpus: sys.gpus().unwrap_or_default(),
        build: s.build,
        active_plan: sys.active_plan().ok(),
        now: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
    };
    let mut findings = checkup::evaluate(&facts, s.registry.as_ref());
    // Tell the page which fixes are system-wide: those offer a restore point first
    for f in &mut findings {
        if let Some(checkup::Fix::Tweak { id, admin }) = &mut f.fix {
            *admin = find_tweak(id).map(needs_admin).unwrap_or(true);
        }
    }
    findings
}

// Takes a few seconds (several PowerShell queries): runs on a background thread
#[tauri::command(async)]
fn run_checkup(state: tauri::State<Mutex<AppState>>) -> Vec<checkup::Finding> {
    checkup_in(&state.lock().unwrap())
}

#[tauri::command(async)]
fn set_refresh_rate(device: String, hz: u32, state: tauri::State<Mutex<AppState>>) -> Result<(), String> {
    state.lock().unwrap().system.set_refresh_rate(&device, hz)
}

// ───────────────────────────── startup ─────────────────────────────

// Windows build number, e.g. 19045 (Windows 10 22H2) or 22631 (Windows 11 23H2).
// sysinfo reads it from HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\CurrentBuildNumber.
#[cfg(windows)]
fn windows_build() -> Option<u32> {
    sysinfo::System::kernel_version()?.parse().ok()
}

// On macOS: pretend Windows 11, or test Windows 10 with
// EASY_TWEAKS_FAKE_BUILD=19045 npm run tauri dev
#[cfg(not(windows))]
fn windows_build() -> Option<u32> {
    let fake = std::env::var("EASY_TWEAKS_FAKE_BUILD").ok().and_then(|b| b.parse().ok());
    Some(fake.unwrap_or(22631))
}

// Pick the real registry/system at compile time on Windows, the fakes everywhere else
#[cfg(windows)]
fn make_backends() -> (Box<dyn Registry>, Box<dyn System>) {
    (Box::new(windows_registry::WindowsRegistry), Box::new(windows_system::WindowsSystem))
}

// On macOS the Cleanup page works on demo folders in the temp folder (see with_fake_folders)
#[cfg(not(windows))]
fn make_backends() -> (Box<dyn Registry>, Box<dyn System>) {
    let demo = std::env::temp_dir().join("easy-tweaks-fake");
    (Box::new(fake_registry()), Box::new(fake_system().with_fake_folders(demo)))
}

// The fake registry starts like a fresh install: every tweak's Windows default,
// every service's default startup type, and one network adapter (for nagle_off).
// Also used by the tests (on Windows too).
#[cfg(any(not(windows), test))]
fn fake_registry() -> registry::FakeRegistry {
    let adapter = format!(r"{}\{{00000000-0000-0000-0000-000000000001}}", r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces");
    let service_keys: Vec<(String, u32)> = TWEAKS
        .iter()
        .flat_map(|t| t.changes)
        .filter_map(|c| match c {
            Change::Service { name, default, .. } => Some((service_key(name), *default)),
            _ => None,
        })
        .collect();
    let mut defaults: Vec<(Hive, &str, &str, RegValue)> = TWEAKS
        .iter()
        .flat_map(|t| t.changes)
        .filter_map(|c| match c {
            Change::Reg { hive, key, name, default: Some(d), .. } => Some((*hive, *key, *name, d.to_reg())),
            _ => None,
        })
        .collect();
    defaults.extend(service_keys.iter().map(|(k, d)| (Hive::Lm, k.as_str(), "Start", RegValue::Dword(*d))));
    defaults.push((Hive::Lm, adapter.as_str(), "EnableDHCP", RegValue::Dword(1)));
    registry::FakeRegistry::new(defaults)
}

#[cfg(any(not(windows), test))]
fn fake_system() -> system::FakeSystem {
    let tasks: Vec<&str> = TWEAKS
        .iter()
        .flat_map(|t| t.changes)
        .filter_map(|c| match c {
            Change::Task { path } => Some(*path),
            _ => None,
        })
        .collect();
    let apps: Vec<&str> = APPS.iter().flat_map(|a| a.packages.iter().copied()).collect();
    system::FakeSystem::new(&tasks, &apps)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // Updates: checks latest.json on GitHub, verifies the signature, installs.
        // process: lets the page restart the app after an update.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(stats::Stats::new())
        // setup runs once at startup. We need the app handle to find the app data folder,
        // so the state is created here instead of before the Builder.
        .setup(|app| {
            let backup_path = app.path().app_data_dir()?.join("backups.json");
            println!("[backups] using {}", backup_path.display());
            let build = windows_build();
            println!("[windows] build {:?}", build);
            let (registry, system) = make_backends();
            // A session.json left over = the PC crashed or restarted during a session:
            // load it, so the Session page offers to end it and restore everything.
            let data = backup_path.parent().map(PathBuf::from).unwrap_or_default();
            let session_path = data.join("session.json");
            let settings_path = data.join("session-settings.json");
            let state = AppState {
                registry,
                system,
                backups: backups::load(&backup_path),
                backup_path,
                build,
                session: backups::load_json(&session_path),
                session_path,
                settings: backups::load_json(&settings_path).unwrap_or_default(),
                settings_path,
                tracker: None,
                last_summary: None,
                games: Vec::new(),
                games_loaded: 0,
            };
            app.manage(Mutex::new(state));
            // Game detection runs in the background for as long as the app is open
            let handle = app.handle().clone();
            std::thread::spawn(move || watch_games(handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_tweaks,
            apply_tweak,
            revert_tweak,
            tweak_summary,
            restart_explorer,
            list_apps,
            remove_app,
            open_startup_apps,
            scan_cleanup,
            run_cleanup,
            memory_info,
            clear_standby,
            session_status,
            save_session_settings,
            list_running_apps,
            start_session,
            end_session,
            restore_points,
            create_restore_point,
            open_windows_tool,
            run_checkup,
            set_refresh_rate,
            revert_everything,
            game_status,
            installed_games,
            last_game_summary,
            open_game_summary,
            fake_game,
            stats::live_stats,
            stats::system_info
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    // A fresh state with the fakes and its own backups.json in the temp folder
    fn state(test: &str, build: Option<u32>) -> AppState {
        let file = |kind: &str| std::env::temp_dir().join(format!("easy-tweaks-{}-{}-{}.json", test, kind, std::process::id()));
        let (backup_path, session_path, settings_path) = (file("backups"), file("session"), file("settings"));
        for p in [&backup_path, &session_path, &settings_path] {
            let _ = std::fs::remove_file(p);
        }
        AppState {
            registry: Box::new(fake_registry()),
            system: Box::new(fake_system()),
            backups: Backups::new(),
            backup_path,
            build,
            session: None,
            session_path,
            settings: session::Settings::default(),
            settings_path,
            tracker: None,
            last_summary: None,
            games: Vec::new(),
            games_loaded: 0,
        }
    }

    // Every slot a tweak would back up, in a fresh fake PC
    fn slots(s: &AppState, t: &Tweak) -> Vec<String> {
        t.changes
            .iter()
            .flat_map(|c| snapshot(s.registry.as_ref(), s.system.as_ref(), c).unwrap())
            .map(|(slot, _)| slot)
            .collect()
    }

    #[test]
    fn tweak_table_is_valid() {
        let s = state("table", None);
        let mut ids = HashSet::new();
        for t in TWEAKS {
            assert!(ids.insert(t.id), "duplicate id {}", t.id);
            assert!(PAGES.contains(&t.page), "{}: bad page", t.id);
            assert!(!t.changes.is_empty() && !t.name.is_empty() && !t.description.is_empty(), "{}: empty field", t.id);
            // backups.json stores old values by slot, so slots must be unique within a tweak
            let all = slots(&s, t);
            let unique: HashSet<_> = all.iter().collect();
            assert_eq!(unique.len(), all.len(), "{}: duplicate slot in {:?}", t.id, all);
            // Live tweaks: push_live needs the right number of values, all numbers
            if let Now(live) = t.effect {
                let expected = if matches!(live, live::Live::Mouse) { 3 } else { 1 };
                assert_eq!(t.changes.len(), expected, "{}: wrong value count for {:?}", t.id, live);
                for c in t.changes {
                    let Change::Reg { hive: Hive::Cu, on, default, .. } = c else {
                        panic!("{}: live tweaks must only change per-user registry values", t.id)
                    };
                    for value in [Some(on), default.as_ref()].into_iter().flatten() {
                        if let Sz(text) = value {
                            assert!(text.parse::<u32>().is_ok(), "{}: {} is not a number", t.id, text);
                        }
                    }
                }
            }
        }
    }

    // Older versions of Easy Tweaks saved per-user values by their plain name.
    // Those backups must still revert correctly.
    #[test]
    fn old_backups_still_work() {
        let mut s = state("old-backup", None);
        let menu = find_tweak("menu_delay_off").unwrap();
        s.registry.write(Hive::Cu, r"Control Panel\Desktop", "MenuShowDelay", &RegValue::Sz("0".into())).unwrap();
        let old: Backups = serde_json::from_str(r#"{"menu_delay_off": [["MenuShowDelay", "250"]]}"#).unwrap();
        s.backups = old;
        assert!(info(&s, menu).applied);
        revert(&mut s, menu).unwrap();
        assert_eq!(s.registry.read(Hive::Cu, r"Control Panel\Desktop", "MenuShowDelay"), Ok(Some(RegValue::Sz("250".into()))));
        let _ = std::fs::remove_file(&s.backup_path);
    }

    // Every tweak that doesn't push into the live session: apply it, check it shows as
    // applied, revert it, and check the fake PC is exactly as before. (Now tweaks are
    // skipped so the Windows CI machine's real mouse/keyboard settings never change.)
    #[test]
    fn every_tweak_applies_and_reverts_cleanly() {
        let mut s = state("all", None);
        for t in TWEAKS.iter().filter(|t| !matches!(t.effect, Now(_))) {
            // Everything this tweak touches, as (slot, value) pairs
            let state_of = |s: &AppState| -> Saved {
                t.changes.iter().flat_map(|c| snapshot(s.registry.as_ref(), s.system.as_ref(), c).unwrap()).collect()
            };
            let before = state_of(&s);
            let was_set = values_set(&s, t);

            apply(&mut s, t).unwrap_or_else(|e| panic!("{}: apply failed: {}", t.id, e));
            assert!(info(&s, t).applied, "{}: not shown as applied", t.id);
            revert(&mut s, t).unwrap_or_else(|e| panic!("{}: revert failed: {}", t.id, e));

            let after = state_of(&s);
            assert_eq!(before, after, "{}: revert didn't restore the old state", t.id);
            assert_eq!(values_set(&s, t), was_set, "{}", t.id);
            assert!(!s.backups.contains_key(t.id), "{}: backup not removed", t.id);
        }
        let _ = std::fs::remove_file(&s.backup_path);
    }

    #[test]
    fn ultimate_plan_is_created_and_deleted_again() {
        let mut s = state("plan", None);
        let t = find_tweak("ultimate_performance_plan").unwrap();
        apply(&mut s, t).unwrap();
        let created = s.system.active_plan().unwrap();
        assert_ne!(created, BALANCED);
        // Power settings now change the new plan, and revert puts them back
        let usb = find_tweak("usb_suspend_off").unwrap();
        apply(&mut s, usb).unwrap();
        revert(&mut s, usb).unwrap();
        revert(&mut s, t).unwrap();
        assert_eq!(s.system.active_plan().unwrap(), BALANCED);
        assert!(!s.system.plan_exists(&created).unwrap());
        let _ = std::fs::remove_file(&s.backup_path);
    }

    #[test]
    fn missing_service_hides_the_tweak() {
        let mut s = state("service", None);
        let t = find_tweak("fax_off").unwrap();
        assert!(visible(&s, t));
        s.registry.delete(Hive::Lm, &service_key("Fax"), "Start").unwrap();
        assert!(!visible(&s, t));
        assert!(apply(&mut s, t).is_err()); // and applying it anyway changes nothing
        assert!(!s.backups.contains_key(t.id));
        let _ = std::fs::remove_file(&s.backup_path);
    }

    #[test]
    fn version_only_tweaks_are_hidden_on_the_other_version() {
        let win10 = find_tweak("start_suggestions_off").unwrap();
        let win11 = find_tweak("start_recommendations_off").unwrap();

        let s = state("win11", Some(22631));
        assert!(!visible(&s, win10) && visible(&s, win11));
        let s = state("win10", Some(19045));
        assert!(visible(&s, win10) && !visible(&s, win11));
        let s = state("unknown", None);
        assert!(visible(&s, win10) && visible(&s, win11));
    }

    // Applied on Windows 10, then upgraded to 11: still shown, so it can be reverted
    #[test]
    fn backed_up_tweak_stays_visible() {
        let win10 = find_tweak("start_suggestions_off").unwrap();
        let mut s = state("upgrade", Some(19045));
        apply(&mut s, win10).unwrap();
        s.build = Some(22631);
        assert!(visible(&s, win10));
        let _ = std::fs::remove_file(&s.backup_path);
    }

    // The Cleanup page against the fake's demo folders: scan finds the old files, cleaning
    // frees exactly that, the fresh temp file survives, and a second scan finds nothing.
    #[test]
    fn cleanup_scans_and_cleans_demo_folders() {
        let root = std::env::temp_dir().join(format!("easy-tweaks-cleanup-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut sys = fake_system().with_fake_folders(root.clone());
        let folders = folders_of(&sys);

        let before = scan_list(&folders, sys.recycle_bin());
        let temp = before.iter().find(|c| c.id == "temp").unwrap();
        assert_eq!(temp.bytes, (412 + 38 + 186) << 20); // the 64 MB file is too new
        assert!(before.iter().all(|c| c.bytes > 0), "every demo folder has something to clean");

        for c in CLEANUPS {
            if let Target::Folders { paths, pattern, min_age_hours } = &c.target {
                let freed = cleanup::sweep_target(paths, *pattern, *min_age_hours, true, |b| folders[&b].clone());
                assert_eq!(freed.bytes, before.iter().find(|i| i.id == c.id).unwrap().bytes, "{}", c.id);
            }
        }
        sys.empty_recycle_bin().unwrap();
        let after = scan_list(&folders, sys.recycle_bin());
        assert!(after.iter().all(|c| c.bytes == 0), "nothing left: {:?}", after.iter().map(|c| (c.id, c.bytes)).collect::<Vec<_>>());
        assert!(root.join("UserTemp/running_installer.tmp").exists(), "the fresh temp file must stay");
        std::fs::remove_dir_all(&root).unwrap();
    }

    // A whole game session against the fakes. Halfway through, the app "crashes": a new
    // state loads session.json from disk, and ending the session from there must still
    // put everything back.
    #[test]
    fn session_ends_cleanly_even_after_a_crash() {
        let mut s = state("session", None);
        let toast = |s: &AppState| {
            s.registry.read(Hive::Cu, r"Software\Microsoft\Windows\CurrentVersion\PushNotifications", "ToastEnabled").unwrap()
        };
        let names = |s: &AppState| {
            let mut n: Vec<String> = s.system.running_apps().unwrap().into_iter().map(|a| a.name).collect();
            n.sort();
            n
        };
        let apps_before = names(&s);

        start_session_in(&mut s).unwrap();
        let sess = s.session.clone().unwrap();
        assert!(sess.steps.iter().all(|st| st.ok), "{:?}", sess.steps);
        let created = s.system.active_plan().unwrap();
        assert_ne!(created, BALANCED);
        assert!(!names(&s).iter().any(|n| n == "ms-teams.exe" || n == "OneDrive.exe"));
        assert!(names(&s).iter().any(|n| n == "Discord.exe"), "apps that weren't chosen stay open");
        assert!(!s.system.service_running("WSearch").unwrap());
        assert_eq!(toast(&s), Some(RegValue::Dword(0)));
        assert!(start_session_in(&mut s).is_err(), "only one session at a time");

        // "Crash": forget the session in memory, load it back from session.json
        s.session = backups::load_json(&s.session_path);
        assert!(s.session.is_some(), "session.json must exist during a session");

        let end = end_session_in(&mut s).unwrap();
        assert!(end.steps.iter().all(|st| st.ok), "{:?}", end.steps);
        assert_eq!(s.system.active_plan().unwrap(), BALANCED);
        assert!(!s.system.plan_exists(&created).unwrap(), "the session's plan is deleted");
        assert_eq!(names(&s), apps_before, "closed apps are reopened");
        assert!(s.system.service_running("WSearch").unwrap() && s.system.service_running("SysMain").unwrap());
        assert_eq!(toast(&s), None, "ToastEnabled didn't exist before, so it's removed again");
        assert!(!s.session_path.exists());
    }

    // With the Ultimate Performance tweak already on, a session leaves the plan alone
    #[test]
    fn session_keeps_an_existing_ultimate_plan() {
        let mut s = state("session-ultimate", None);
        let t = find_tweak("ultimate_performance_plan").unwrap();
        apply(&mut s, t).unwrap();
        let plan = s.system.active_plan().unwrap();
        start_session_in(&mut s).unwrap();
        assert_eq!(s.system.active_plan().unwrap(), plan);
        assert!(s.session.as_ref().unwrap().created_plan.is_none());
        end_session_in(&mut s).unwrap();
        assert_eq!(s.system.active_plan().unwrap(), plan, "still the tweak's plan after the session");
        let _ = std::fs::remove_file(&s.backup_path);
    }

    // A restore point is reported only if Windows really made one: the fake (like Windows)
    // skips a second one on the same day, and that must come back as an error.
    #[test]
    fn restore_point_is_only_reported_when_created() {
        let mut sys = fake_system();
        let before = sys.restore_points().unwrap().len();
        let points = create_restore_point_in(&mut sys).unwrap();
        assert_eq!(points.len(), before + 1);
        assert_eq!(points[0].description, "Easy Tweaks");
        assert!(create_restore_point_in(&mut sys).is_err(), "second one on the same day is skipped by Windows");
        assert_eq!(sys.restore_points().unwrap().len(), before + 1);
    }

    // The checkup against the fake "problem PC", then fixing the worst finding
    #[test]
    fn checkup_finds_and_fixes_the_slow_monitor() {
        let mut s = state("checkup", Some(22631));
        let out = checkup_in(&s);
        assert_eq!(out[0].title, "Monitor runs at 60 Hz instead of 165 Hz");
        for id in ["ram", "games_hdd", "space:C", "gpu_driver", "game_dvr"] {
            assert!(out.iter().any(|f| f.id == id && f.status == checkup::Status::Warn), "expected a warning for {}", id);
        }
        let Some(checkup::Fix::Refresh { device, hz }) = out[0].fix.clone() else { panic!("no refresh fix") };
        s.system.set_refresh_rate(&device, hz).unwrap();
        let out = checkup_in(&s);
        assert!(out.iter().any(|f| f.id == "refresh" && f.status == checkup::Status::Ok));
        // System-wide fixes are marked, so the page offers a restore point for those only
        let admin_of = |id: &str| {
            out.iter().find_map(|f| match &f.fix {
                Some(checkup::Fix::Tweak { id: t, admin }) if *t == id => Some(*admin),
                _ => None,
            })
        };
        assert_eq!(admin_of("game_dvr_master_off"), Some(false));
        assert_eq!(admin_of("hags_on"), Some(true));
        // Fix buttons that apply a tweak must name a real one
        for f in &out {
            if let Some(checkup::Fix::Tweak { id, .. }) = &f.fix {
                assert!(find_tweak(id).is_ok(), "{} points to unknown tweak {}", f.id, id);
            }
        }
    }

    // "Revert everything" undoes every applied tweak and leaves no backups behind
    #[test]
    fn revert_everything_undoes_all_tweaks() {
        let mut s = state("revert-all", None);
        let before = fake_registry().read(Hive::Cu, r"Control Panel\Desktop", "MenuShowDelay").unwrap();
        for id in ["menu_delay_off", "show_file_extensions", "sysmain_off", "ultimate_performance_plan"] {
            apply(&mut s, find_tweak(id).unwrap()).unwrap();
        }
        let report = revert_everything_in(&mut s);
        assert_eq!(report.reverted.len(), 4, "{:?}", report.failed);
        assert!(s.backups.is_empty());
        assert_eq!(s.registry.read(Hive::Cu, r"Control Panel\Desktop", "MenuShowDelay").unwrap(), before);
        assert_eq!(s.system.active_plan().unwrap(), BALANCED);
        let _ = std::fs::remove_file(&s.backup_path);
    }

    // A whole game, played through game_tick: detected, a session starts by itself, the game
    // closes, and the summary has the playtime, the closed apps and the RAM they used
    #[test]
    fn game_detection_runs_a_session_and_sums_it_up() {
        let mut s = state("game", None);
        s.settings.auto_session = true;
        let gb = 1u64 << 30;
        assert!(game_tick(&mut s, 1000, 8 * gb, 32 * gb, 10.0).is_none(), "no game yet");

        s.system.set_fake_game(true);
        assert!(matches!(game_tick(&mut s, 1005, 9 * gb, 32 * gb, 20.0), Some(GameEvent::Started { ref name, .. }) if name == "Counter-Strike 2"));
        assert_eq!(s.session.as_ref().unwrap().auto_game.as_deref(), Some("Counter-Strike 2"));
        assert!(game_tick(&mut s, 1010, 14 * gb, 32 * gb, 60.0).is_none(), "still playing");

        s.system.set_fake_game(false);
        assert!(game_tick(&mut s, 1015, 7 * gb, 32 * gb, 5.0).is_none(), "gone once: wait for a second check");
        let Some(GameEvent::Ended(sum)) = game_tick(&mut s, 1020, 7 * gb, 32 * gb, 5.0) else { panic!("game didn't end") };
        assert_eq!(sum.game, "Counter-Strike 2");
        assert_eq!(sum.duration, 5, "playtime ends at the last check the game was seen");
        assert_eq!(sum.peak_ram, 14 * gb);
        assert!((sum.avg_cpu - 40.0).abs() < 0.01);
        assert!(sum.session && sum.apps_closed.contains(&"ms-teams".to_string()));
        assert!(!sum.apps_closed.iter().any(|a| a == "Discord" || a == "cs2"), "never closes Discord or the game");
        assert!(sum.ram_freed > 0 && !sum.restored.is_empty());
        assert!(s.session.is_none(), "the auto-started session ended with the game");
    }

    // Without auto-session it only tracks playtime, and a session you started yourself stays on
    #[test]
    fn game_detection_leaves_manual_sessions_alone() {
        let mut s = state("game-manual", None);
        start_session_in(&mut s).unwrap();
        s.system.set_fake_game(true);
        game_tick(&mut s, 100, 0, 1, 0.0);
        s.system.set_fake_game(false);
        game_tick(&mut s, 105, 0, 1, 0.0);
        let Some(GameEvent::Ended(sum)) = game_tick(&mut s, 110, 0, 1, 0.0) else { panic!() };
        assert!(sum.session && sum.restored.is_empty());
        assert!(s.session.is_some(), "a session you started yourself keeps running");
        end_session_in(&mut s).unwrap();
    }

    // The browser preview (src/mock.ts) reads the tweak table from src/mock-tweaks.json.
    // This test keeps that file in sync with TWEAKS: if it fails, run
    //   UPDATE_MOCK=1 cargo test
    // in src-tauri and commit the updated JSON.
    #[test]
    fn mock_data_is_current() {
        #[derive(serde::Serialize)]
        struct MockTweak {
            id: &'static str,
            page: &'static str,
            section: &'static str,
            name: &'static str,
            description: &'static str,
            effect: &'static str,
            windows: &'static str,
            admin: bool,
            warning: Option<&'static str>,
        }
        #[derive(serde::Serialize)]
        struct MockApp {
            id: &'static str,
            name: &'static str,
            description: &'static str,
        }
        let tweaks: Vec<MockTweak> = TWEAKS
            .iter()
            .map(|t| MockTweak {
                id: t.id,
                page: t.page,
                section: t.section,
                name: t.name,
                description: t.description,
                effect: effect_name(t.effect),
                windows: match t.windows {
                    Any => "any",
                    Win10 => "win10",
                    Win11 => "win11",
                },
                admin: needs_admin(t),
                warning: t.warning,
            })
            .collect();
        let apps: Vec<MockApp> = APPS.iter().map(|a| MockApp { id: a.id, name: a.name, description: a.description }).collect();
        let cleanups: Vec<serde_json::Value> = CLEANUPS
            .iter()
            .map(|c| serde_json::json!({ "id": c.id, "name": c.name, "description": c.description, "selected": c.selected }))
            .collect();
        let gaming: Vec<serde_json::Value> = session::GAMING_APPS.iter().map(|(n, k)| serde_json::json!([n, k])).collect();
        let json = serde_json::to_string_pretty(
            &serde_json::json!({ "tweaks": tweaks, "apps": apps, "cleanups": cleanups, "gaming_apps": gaming }),
        )
        .unwrap()
            + "\n";

        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/mock-tweaks.json");
        if std::env::var("UPDATE_MOCK").is_ok() {
            std::fs::write(path, &json).unwrap();
        }
        // Git on Windows may check the file out with \r\n line endings
        let current = std::fs::read_to_string(path).unwrap_or_default().replace("\r\n", "\n");
        assert!(current == json, "src/mock-tweaks.json is outdated: run `UPDATE_MOCK=1 cargo test` in src-tauri");
    }
}
