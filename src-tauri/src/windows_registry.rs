// The real Windows registry, using the `winreg` crate.
// This whole file is only compiled on Windows (see `#[cfg(windows)] mod` in lib.rs).
// HKLM and HKU need admin rights; the app always runs as admin (see app.manifest).
use crate::registry::{Hive, RegValue, Registry};
use std::borrow::Cow;
use std::io::ErrorKind;
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, HKEY_USERS, KEY_READ, KEY_SET_VALUE};
use winreg::types::FromRegValue;
use winreg::RegKey;

// No fields: Windows itself holds the data, we just talk to it
pub struct WindowsRegistry;

fn root(hive: Hive) -> RegKey {
    RegKey::predef(match hive {
        Hive::Cu => HKEY_CURRENT_USER,
        Hive::Lm => HKEY_LOCAL_MACHINE,
        Hive::Users => HKEY_USERS,
    })
}

impl Registry for WindowsRegistry {
    fn read(&self, hive: Hive, key: &str, name: &str) -> Result<Option<RegValue>, String> {
        let k = match root(hive).open_subkey_with_flags(key, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None), // key doesn't exist
            Err(e) => return Err(format!("Can't open {}\\{}: {}", hive, key, e)),
        };
        let raw = match k.get_raw_value(name) {
            Ok(raw) => raw,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None), // value doesn't exist
            Err(e) => return Err(format!("Can't read {}\\{}\\{}: {}", hive, key, name, e)),
        };
        // Convert the raw bytes based on the value's type
        let err = |e: std::io::Error| format!("Can't read {}\\{}\\{}: {}", hive, key, name, e);
        match raw.vtype {
            RegType::REG_SZ => Ok(Some(RegValue::Sz(String::from_reg_value(&raw).map_err(err)?))),
            RegType::REG_DWORD => Ok(Some(RegValue::Dword(u32::from_reg_value(&raw).map_err(err)?))),
            RegType::REG_BINARY => Ok(Some(RegValue::Binary(raw.bytes.into_owned()))),
            // Refuse instead of returning None: None would mean "didn't exist",
            // and reverting would then DELETE a value we just don't understand.
            other => Err(format!("{}\\{}\\{} has unsupported type {:?}", hive, key, name, other)),
        }
    }

    fn write(&mut self, hive: Hive, key: &str, name: &str, value: &RegValue) -> Result<(), String> {
        println!("[registry] {}\\{}\\{} = {}", hive, key, name, value);
        // create_subkey opens the key, or creates it if it's missing
        let (k, _) = root(hive)
            .create_subkey(key)
            .map_err(|e| format!("Can't open {}\\{}: {}", hive, key, e))?;
        let result = match value {
            RegValue::Sz(s) => k.set_value(name, s),
            RegValue::Dword(n) => k.set_value(name, n),
            RegValue::Binary(b) => {
                k.set_raw_value(name, &winreg::RegValue { bytes: Cow::Borrowed(b), vtype: RegType::REG_BINARY })
            }
        };
        result.map_err(|e| format!("Can't write {}\\{}\\{}: {}", hive, key, name, e))
    }

    fn delete(&mut self, hive: Hive, key: &str, name: &str) -> Result<(), String> {
        println!("[registry] delete {}\\{}\\{}", hive, key, name);
        let result = root(hive)
            .open_subkey_with_flags(key, KEY_SET_VALUE)
            .and_then(|k| k.delete_value(name));
        match result {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()), // already gone = goal reached
            Err(e) => Err(format!("Can't delete {}\\{}\\{}: {}", hive, key, name, e)),
        }
    }

    fn subkeys(&self, hive: Hive, key: &str) -> Result<Vec<String>, String> {
        let k = match root(hive).open_subkey_with_flags(key, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("Can't open {}\\{}: {}", hive, key, e)),
        };
        k.enum_keys()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Can't list {}\\{}: {}", hive, key, e))
    }
}

// Runs on the Windows GitHub Actions machine (`cargo test`), against a throwaway key,
// so the real registry code is tested without touching any real setting.
#[cfg(test)]
mod tests {
    use super::*;

    const TEST_KEY: &str = r"Software\EasyTweaksTest";

    #[test]
    fn read_write_delete() {
        let mut r = WindowsRegistry;
        let cu = Hive::Cu;
        let _ = root(cu).delete_subkey_all(TEST_KEY); // clean leftovers from a failed run

        // Missing key and missing value both read as None
        assert_eq!(r.read(cu, TEST_KEY, "Text").unwrap(), None);

        // All three types round-trip (write creates the key)
        r.write(cu, TEST_KEY, "Text", &RegValue::Sz("400".into())).unwrap();
        r.write(cu, TEST_KEY, "Number", &RegValue::Dword(1)).unwrap();
        r.write(cu, TEST_KEY, "Bytes", &RegValue::Binary(vec![0x90, 0x12, 0x03])).unwrap();
        assert_eq!(r.read(cu, TEST_KEY, "Text").unwrap(), Some(RegValue::Sz("400".into())));
        assert_eq!(r.read(cu, TEST_KEY, "Number").unwrap(), Some(RegValue::Dword(1)));
        assert_eq!(r.read(cu, TEST_KEY, "Bytes").unwrap(), Some(RegValue::Binary(vec![0x90, 0x12, 0x03])));
        assert_eq!(r.read(cu, TEST_KEY, "Missing").unwrap(), None);

        // Subkeys are listed; a missing key has none
        r.write(cu, &format!(r"{}\Child", TEST_KEY), "x", &RegValue::Dword(0)).unwrap();
        assert_eq!(r.subkeys(cu, TEST_KEY).unwrap(), vec!["Child".to_string()]);
        assert!(r.subkeys(cu, r"Software\EasyTweaksTest\NoSuchKey").unwrap().is_empty());

        // Delete works, and deleting again is not an error
        r.delete(cu, TEST_KEY, "Text").unwrap();
        assert_eq!(r.read(cu, TEST_KEY, "Text").unwrap(), None);
        r.delete(cu, TEST_KEY, "Text").unwrap();
        r.delete(cu, r"Software\EasyTweaksTest\NoSuchKey", "x").unwrap();

        // A type we don't support (REG_QWORD) is an error, not None
        root(cu).open_subkey_with_flags(TEST_KEY, KEY_SET_VALUE).unwrap().set_value("Big", &5u64).unwrap();
        assert!(r.read(cu, TEST_KEY, "Big").is_err());

        root(cu).delete_subkey_all(TEST_KEY).unwrap();
    }
}
