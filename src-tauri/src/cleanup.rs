// "Cleanup" page: what can be deleted to free disk space, and the code that measures and
// deletes it. The folder walking uses only the standard library (std::fs), so the same code
// runs on Windows, and on macOS against fake folders (see FakeSystem::folder), and the tests
// check it with real files.
//
// Safety rules for deleting:
// - Never follow symbolic links or junctions (a temp folder could point anywhere).
// - Files that are in use can't be deleted on Windows: they're skipped and counted.
// - Temp files from the last 24 hours are kept, an installer may still need them.
// - The listed folders themselves stay; only what's inside is removed.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

// Where a folder starts. Each system resolves it (Windows: environment variables).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Base {
    UserTemp,     // %TEMP%, e.g. C:\Users\Ali\AppData\Local\Temp
    LocalAppData, // %LOCALAPPDATA%
    Windows,      // %SystemRoot%, e.g. C:\Windows
    ProgramData,  // %ProgramData%, e.g. C:\ProgramData
}

pub enum Target {
    // Everything inside these folders (only files matching `pattern`, if given, and not
    // descending into subfolders then)
    Folders { paths: &'static [(Base, &'static str)], pattern: Option<&'static str>, min_age_hours: u64 },
    RecycleBin,
}

pub struct Cleanup {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub selected: bool, // checked by default
    pub target: Target,
}

pub const CLEANUPS: &[Cleanup] = &[
    Cleanup {
        id: "temp",
        name: "Temporary files",
        description: "Files apps and Windows left in the Temp folders. Files from the last 24 hours and files in use are kept",
        selected: true,
        target: Target::Folders { paths: &[(Base::UserTemp, ""), (Base::Windows, "Temp")], pattern: None, min_age_hours: 24 },
    },
    Cleanup {
        id: "recycle_bin",
        name: "Recycle Bin",
        description: "Empties the Recycle Bin on every drive. Deleted files can't be restored afterwards",
        selected: true,
        target: Target::RecycleBin,
    },
    Cleanup {
        id: "update_cache",
        name: "Downloaded Windows updates",
        description: "Update files Windows already downloaded (SoftwareDistribution\\Download). Updates that aren't installed yet are downloaded again",
        selected: true,
        target: Target::Folders { paths: &[(Base::Windows, r"SoftwareDistribution\Download")], pattern: None, min_age_hours: 0 },
    },
    Cleanup {
        id: "delivery_optimization",
        name: "Delivery Optimization cache",
        description: "Update pieces Windows keeps to share with other PCs",
        selected: true,
        target: Target::Folders {
            paths: &[(Base::Windows, r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache")],
            pattern: None,
            min_age_hours: 0,
        },
    },
    Cleanup {
        id: "error_reports",
        name: "Crash dumps and error reports",
        description: "Memory dumps and Windows Error Reporting files from past crashes. Only needed to investigate those crashes",
        selected: true,
        target: Target::Folders {
            paths: &[
                (Base::ProgramData, r"Microsoft\Windows\WER\ReportArchive"),
                (Base::ProgramData, r"Microsoft\Windows\WER\ReportQueue"),
                (Base::LocalAppData, "CrashDumps"),
                (Base::Windows, "Minidump"),
            ],
            pattern: None,
            min_age_hours: 0,
        },
    },
    Cleanup {
        id: "thumbnails",
        name: "Thumbnail cache",
        description: "Picture previews File Explorer saved. They're rebuilt when you open a folder again. Explorer keeps most of them in use: Restart Explorer first to clear all",
        selected: false,
        target: Target::Folders {
            paths: &[(Base::LocalAppData, r"Microsoft\Windows\Explorer")],
            pattern: Some("thumbcache_*.db"),
            min_age_hours: 0,
        },
    },
    Cleanup {
        id: "shader_cache",
        name: "GPU shader cache",
        description: "Compiled shaders from DirectX and your GPU driver. Games rebuild them, so the first launch after cleaning can stutter or load longer",
        selected: false,
        target: Target::Folders {
            paths: &[
                (Base::LocalAppData, "D3DSCache"),
                (Base::LocalAppData, r"NVIDIA\DXCache"),
                (Base::LocalAppData, r"NVIDIA\GLCache"),
                (Base::LocalAppData, r"AMD\DxCache"),
            ],
            pattern: None,
            min_age_hours: 0,
        },
    },
];

// Result of measuring or cleaning one place
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct Tally {
    pub bytes: u64,   // size found (scan) or freed (clean)
    pub files: u64,   // number of files
    pub skipped: u64, // files that couldn't be deleted (in use, no access) or are too new
}

impl std::ops::AddAssign for Tally {
    fn add_assign(&mut self, o: Tally) {
        self.bytes += o.bytes;
        self.files += o.files;
        self.skipped += o.skipped;
    }
}

// "thumbcache_*.db": one * in the middle, matched case-insensitively like Windows does
fn matches(name: &str, pattern: &str) -> bool {
    let (name, pattern) = (name.to_lowercase(), pattern.to_lowercase());
    match pattern.split_once('*') {
        Some((start, end)) => name.len() >= start.len() + end.len() && name.starts_with(start) && name.ends_with(end),
        None => name == pattern,
    }
}

fn old_enough(meta: &fs::Metadata, min_age: Duration) -> bool {
    if min_age.is_zero() {
        return true;
    }
    match meta.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok()) {
        Some(age) => age >= min_age,
        None => false, // unknown age: keep it, to be safe
    }
}

// Measures (delete = false) or empties (delete = true) one folder.
// Returns what it found/freed. A missing folder is simply 0.
pub fn sweep(dir: &Path, pattern: Option<&str>, min_age_hours: u64, delete: bool) -> Tally {
    let min_age = Duration::from_secs(min_age_hours * 3600);
    let mut tally = Tally::default();
    walk(dir, pattern, min_age, delete, &mut tally);
    tally
}

fn walk(dir: &Path, pattern: Option<&str>, min_age: Duration, delete: bool, tally: &mut Tally) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        // symlink_metadata looks at the link itself instead of where it points
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        let kind = meta.file_type();
        if kind.is_symlink() {
            continue; // never follow links or junctions
        }
        if kind.is_dir() {
            if pattern.is_none() {
                walk(&path, None, min_age, delete, tally);
                if delete {
                    let _ = fs::remove_dir(&path); // only works if it's empty now: fine either way
                }
            }
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if pattern.is_some_and(|p| !matches(&name, p)) {
            continue;
        }
        if !old_enough(&meta, min_age) {
            tally.skipped += 1;
            continue;
        }
        if !delete || fs::remove_file(&path).is_ok() {
            tally.bytes += meta.len();
            tally.files += 1;
        } else {
            tally.skipped += 1; // in use or access denied
        }
    }
}

// Measures or cleans every folder of a Folders target. `folder` turns a Base into a path.
pub fn sweep_target(
    paths: &[(Base, &str)],
    pattern: Option<&str>,
    min_age_hours: u64,
    delete: bool,
    folder: impl Fn(Base) -> Option<PathBuf>,
) -> Tally {
    let mut total = Tally::default();
    for (base, rel) in paths {
        if let Some(root) = folder(*base) {
            let dir = if rel.is_empty() { root } else { root.join(rel.replace('\\', std::path::MAIN_SEPARATOR_STR)) };
            total += sweep(&dir, pattern, min_age_hours, delete);
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("easy-tweaks-sweep-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn file(path: &Path, size: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0u8; size]).unwrap();
    }

    #[test]
    fn sweeps_folders_but_keeps_the_root() {
        let dir = temp_dir("basic");
        file(&dir.join("a.tmp"), 100);
        file(&dir.join("sub/b.log"), 50);
        file(&dir.join("sub/deeper/c.bin"), 25);

        assert_eq!(sweep(&dir, None, 0, false), Tally { bytes: 175, files: 3, skipped: 0 });
        assert!(dir.join("sub/deeper/c.bin").exists(), "a scan must not delete anything");

        assert_eq!(sweep(&dir, None, 0, true), Tally { bytes: 175, files: 3, skipped: 0 });
        assert!(dir.exists() && fs::read_dir(&dir).unwrap().next().is_none(), "root kept, contents gone");
        assert_eq!(sweep(&dir.join("missing"), None, 0, false), Tally::default());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn pattern_only_matches_files_in_that_folder() {
        let dir = temp_dir("pattern");
        file(&dir.join("thumbcache_256.db"), 10);
        file(&dir.join("THUMBCACHE_idx.DB"), 5);
        file(&dir.join("iconcache_16.db"), 7);
        file(&dir.join("sub/thumbcache_1.db"), 3);
        assert_eq!(sweep(&dir, Some("thumbcache_*.db"), 0, true), Tally { bytes: 15, files: 2, skipped: 0 });
        assert!(dir.join("iconcache_16.db").exists() && dir.join("sub/thumbcache_1.db").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn new_files_are_kept() {
        let dir = temp_dir("age");
        file(&dir.join("fresh.tmp"), 10);
        // just written = younger than 24 hours
        assert_eq!(sweep(&dir, None, 24, true), Tally { bytes: 0, files: 0, skipped: 1 });
        assert!(dir.join("fresh.tmp").exists());
        assert!(old_enough(&fs::metadata(dir.join("fresh.tmp")).unwrap(), Duration::ZERO));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn links_are_never_followed() {
        let dir = temp_dir("link");
        let outside = temp_dir("link-outside");
        file(&outside.join("precious.txt"), 10);
        std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
        sweep(&dir, None, 0, true);
        assert!(outside.join("precious.txt").exists(), "deleted through a link!");
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }
}
