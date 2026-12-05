// Game detection: which installed games exist (Steam, Epic, games you added), and is one of
// them running right now? Everything here only READS (folders, manifest files, the process
// list): no game is touched, so anti-cheat has nothing to complain about.
//
// The watcher thread in lib.rs calls `detect()` every few seconds; the summary window shows
// a `GameSummary` after the game closes.
use crate::session::{RunningApp, Step};

// An installed game: its name and the folder it lives in
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct KnownGame {
    pub name: String,
    pub dir: String,               // e.g. D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive
    pub source: &'static str,      // "Steam", "Epic" or "Added by you"
}

// A game you added by hand (for launchers we can't read): matched by its exe name
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CustomGame {
    pub name: String,
    pub exe: String, // e.g. "Overwatch.exe"
}

// Programs that live in game folders but aren't the game: crash reporters, installers of
// runtimes, anti-cheat helpers. Seeing one of these must not count as "a game started".
const NOT_GAMES: &[&str] = &[
    "unitycrashhandler64.exe",
    "unitycrashhandler32.exe",
    "crashreportclient.exe",
    "crashpad_handler.exe",
    "steamerrorreporter.exe",
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "easyanticheat_setup.exe",
    "beservice.exe",
    "beservice_x64.exe",
    "vc_redist.x64.exe",
    "vc_redist.x86.exe",
    "dxsetup.exe",
    "uninstall.exe",
];

// Steam's appmanifest_*.acf files look like
//     "name"		"Counter-Strike 2"
//     "installdir"		"Counter-Strike Global Offensive"
// Returns (name, installdir).
#[cfg_attr(not(windows), allow(dead_code))] // used by windows_system.rs
pub fn parse_acf(text: &str) -> Option<(String, String)> {
    let field = |key: &str| {
        text.lines()
            .map(str::trim)
            .find(|l| l.to_lowercase().starts_with(&format!("\"{}\"", key)))
            .and_then(|l| l.trim_end_matches('"').rsplit('"').next())
            .map(|v| v.replace("\\\\", "\\"))
            .filter(|v| !v.is_empty())
    };
    Some((field("name")?, field("installdir")?))
}

fn under(path: &str, dir: &str) -> bool {
    let (p, d) = (path.to_lowercase().replace('/', "\\"), dir.to_lowercase().replace('/', "\\"));
    let d = d.trim_end_matches('\\');
    p.len() > d.len() && p.starts_with(d) && p.as_bytes()[d.len()] == b'\\'
}

// The running game, if any: a process whose exe is inside an installed game's folder, or one
// of your added games. The biggest one wins (games use far more memory than any helper).
pub fn detect(running: &[RunningApp], games: &[KnownGame], custom: &[CustomGame]) -> Option<(String, String)> {
    running
        .iter()
        .filter(|app| !NOT_GAMES.contains(&app.name.to_lowercase().as_str()))
        .filter_map(|app| {
            let by_folder = games.iter().find(|g| under(&app.path, &g.dir)).map(|g| g.name.clone());
            let by_exe = custom.iter().find(|c| c.exe.eq_ignore_ascii_case(&app.name)).map(|c| c.name.clone());
            by_exe.or(by_folder).map(|name| (app.memory, name, app.name.clone()))
        })
        .max_by_key(|(memory, _, _)| *memory)
        .map(|(_, name, exe)| (name, exe))
}

// What the watcher remembers about the game being played
#[derive(Clone, Debug)]
pub struct Tracker {
    pub name: String,
    pub exe: String,
    pub started: u64,
    pub last_seen: u64, // last poll the game was running (playtime ends here, not at detection)
    pub missing: u32,   // polls in a row without the game (it has to be gone twice: no flicker)
    pub peak_ram: u64,  // highest "RAM in use" seen while playing
    pub cpu_sum: f64,   // for the average CPU
    pub samples: u32,
    pub auto_session: bool, // the watcher started a session for this game (so it ends it too)
}

// Shown in the summary window after the game closes. Only measured numbers.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct GameSummary {
    pub game: String,
    pub started: u64,
    pub duration: u64,             // seconds
    pub session: bool,             // a Game Session was running during the game
    pub apps_closed: Vec<String>,  // names, without .exe
    pub ram_freed: u64,            // memory the closed apps used when they were closed
    pub services_paused: Vec<String>,
    pub restored: Vec<Step>,       // what ending the session put back
    pub peak_ram: u64,
    pub ram_total: u64,
    pub avg_cpu: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, path: &str, mb: u64) -> RunningApp {
        RunningApp::new(name.into(), path.into(), mb << 20)
    }

    #[test]
    fn reads_steam_manifests() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"730\"\n\t\"name\"\t\t\"Counter-Strike 2\"\n\t\"installdir\"\t\t\"Counter-Strike Global Offensive\"\n}\n";
        assert_eq!(parse_acf(acf), Some(("Counter-Strike 2".into(), "Counter-Strike Global Offensive".into())));
        assert_eq!(parse_acf("\"AppState\" {}"), None);
    }

    #[test]
    fn detects_games_but_not_their_helpers() {
        let games = vec![KnownGame {
            name: "Counter-Strike 2".into(),
            dir: r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive".into(),
            source: "Steam",
        }];
        let base = r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive";
        let crash = app("UnityCrashHandler64.exe", &format!(r"{}\UnityCrashHandler64.exe", base), 5);
        let chrome = app("chrome.exe", r"C:\Program Files\Google\Chrome\chrome.exe", 900);
        assert_eq!(detect(&[crash.clone(), chrome.clone()], &games, &[]), None, "a crash handler is not a game");

        let cs2 = app("cs2.exe", &format!(r"{}\game\bin\win64\cs2.exe", base), 3200);
        assert_eq!(detect(&[crash, chrome.clone(), cs2], &games, &[]), Some(("Counter-Strike 2".into(), "cs2.exe".into())));

        // A folder that merely starts with the same letters doesn't count
        let other = app("x.exe", r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive 2\x.exe", 100);
        assert_eq!(detect(&[other], &games, &[]), None);

        // Games you added are matched by exe name, anywhere
        let custom = vec![CustomGame { name: "Overwatch".into(), exe: "Overwatch.exe".into() }];
        let ow = app("Overwatch.exe", r"C:\Games\Overwatch\_retail_\Overwatch.exe", 2500);
        assert_eq!(detect(&[chrome, ow], &games, &custom), Some(("Overwatch".into(), "Overwatch.exe".into())));
    }
}
