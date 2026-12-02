use std::collections::HashMap;
use std::fmt;

// A registry value can have different types. We support the three the tweaks need.
// `untagged` = in JSON a string becomes Sz, a number becomes Dword and a list of
// numbers becomes Binary, so backups.json stays readable: "400", 0 or [144, 18, 3].
// Old backups.json files (only "..." and numbers) still load unchanged.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum RegValue {
    Sz(String),      // REG_SZ: text
    Dword(u32),      // REG_DWORD: 32-bit number
    Binary(Vec<u8>), // REG_BINARY: raw bytes (e.g. UserPreferencesMask)
}

// How a value is printed in the terminal
impl fmt::Display for RegValue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            RegValue::Sz(s) => write!(f, "\"{}\" (REG_SZ)", s),
            RegValue::Dword(n) => write!(f, "{} (REG_DWORD)", n),
            RegValue::Binary(b) => {
                let hex: Vec<String> = b.iter().map(|x| format!("{:02x}", x)).collect();
                write!(f, "{} (REG_BINARY)", hex.join(" "))
            }
        }
    }
}

// The top-level part of a registry path ("hive").
// HKCU = settings of the signed-in user; HKLM = the whole PC (needs admin);
// HKU = all user profiles, used for the Network Service account (Delivery Optimization).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hive {
    Cu,    // HKEY_CURRENT_USER
    Lm,    // HKEY_LOCAL_MACHINE
    Users, // HKEY_USERS
}

impl fmt::Display for Hive {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Hive::Cu => "HKCU",
            Hive::Lm => "HKLM",
            Hive::Users => "HKU",
        })
    }
}

// What every registry (fake or real) must be able to do.
// read: Ok(None) = the value doesn't exist, Err = something went wrong (e.g. unsupported type).
// subkeys: names of the keys directly under `key` (empty if `key` doesn't exist).
pub trait Registry: Send {
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RegValue>, String>;
    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RegValue) -> Result<(), String>;
    fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), String>;
    fn subkeys(&self, hive: Hive, key: &str) -> Result<Vec<String>, String>;
}

// The fake one: just a list in memory. Used on macOS and by the tests.
#[cfg_attr(windows, allow(dead_code))]
pub struct FakeRegistry {
    data: HashMap<String, RegValue>, // "HKCU\key\name" -> value
}

#[cfg_attr(windows, allow(dead_code))]
impl FakeRegistry {
    // Starts with the given (hive, key, name, value) list. lib.rs passes the Windows
    // defaults from TWEAKS, so they're only written down once.
    pub fn new<'a>(defaults: impl IntoIterator<Item = (Hive, &'a str, &'a str, RegValue)>) -> Self {
        let data = defaults
            .into_iter()
            .map(|(hive, key, name, value)| (Self::path(hive, key, name), value))
            .collect();
        Self { data }
    }

    fn path(hive: Hive, key: &str, name: &str) -> String {
        format!("{}\\{}\\{}", hive, key, name)
    }
}

impl Registry for FakeRegistry {
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RegValue>, String> {
        Ok(self.data.get(&Self::path(hive, key, name)).cloned())
    }

    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RegValue) -> Result<(), String> {
        println!("[fake registry] {}\\{}\\{} = {}", hive, key, name, value);
        self.data.insert(Self::path(hive, key, name), value.clone());
        Ok(())
    }

    fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), String> {
        println!("[fake registry] delete {}\\{}\\{}", hive, key, name);
        self.data.remove(&Self::path(hive, key, name));
        Ok(())
    }

    // A key "exists" in the fake if some value is stored below it
    fn subkeys(&self, hive: Hive, key: &str) -> Result<Vec<String>, String> {
        let prefix = format!("{}\\{}\\", hive, key);
        let mut names: Vec<String> = self
            .data
            .keys()
            .filter_map(|path| path.strip_prefix(&prefix))
            .filter_map(|rest| rest.split_once('\\').map(|(sub, _)| sub.to_string()))
            .collect();
        names.sort();
        names.dedup();
        Ok(names)
    }
}
