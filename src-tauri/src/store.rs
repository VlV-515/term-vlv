//! Versioned JSON files (settings, session, library), written atomically.

use crate::error::{AppError, Result};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: u64 = 1;
/// `session`: tabs and their layout. `library`: favorites, groups and marked servers.
const NAMES: [&str; 3] = ["settings", "session", "library"];

pub struct Store {
    dir: PathBuf,
    lock: Mutex<()>,
}

impl Store {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf(), lock: Mutex::new(()) }
    }

    fn file(&self, name: &str) -> Result<PathBuf> {
        if !NAMES.contains(&name) {
            return Err(AppError::new("invalid", name));
        }
        Ok(self.dir.join(format!("{name}.json")))
    }

    /// Returns `None` on first run. An unreadable file is set aside, never overwritten.
    pub fn load(&self, name: &str) -> Result<Option<Value>> {
        let file = self.file(name)?;
        let _guard = self.lock.lock().unwrap();
        let bytes = match fs::read(&file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(value) if value["version"].as_u64() == Some(VERSION) => Ok(Some(value)),
            _ => {
                let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                fs::rename(file, self.dir.join(format!("{name}.unreadable-{stamp}.json")))?;
                Ok(None)
            }
        }
    }

    /// The menu is built before the interface starts, so its language is read here.
    pub fn spanish(&self) -> bool {
        self.load("settings").ok().flatten().is_some_and(|settings| settings["language"] == "es")
    }

    pub fn save(&self, name: &str, value: &Value) -> Result<()> {
        let file = self.file(name)?;
        if value["version"].as_u64() != Some(VERSION) {
            return Err(AppError::new("invalid", format!("{name} version")));
        }
        let _guard = self.lock.lock().unwrap();
        fs::create_dir_all(&self.dir)?;
        write(&file, &serde_json::to_vec_pretty(value).map_err(|e| AppError::new("invalid", e.to_string()))?)
    }
}

/// Replaces a file at once, readable only by the person.
pub fn write(file: &Path, bytes: &[u8]) -> Result<()> {
    let temp = file.with_extension("tmp");
    let mut out = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&temp)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    fs::rename(temp, file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn round_trip_and_unreadable_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(&dir.path().join("nested"));
        assert!(store.load("settings").unwrap().is_none());
        assert!(!store.spanish());
        let settings = json!({"version": 1, "language": "es"});
        store.save("settings", &settings).unwrap();
        assert_eq!(store.load("settings").unwrap(), Some(settings));
        assert!(store.spanish());
        assert!(store.load("session").unwrap().is_none());
        assert!(store.save("settings", &json!({"language": "en"})).is_err());
        assert!(store.save("../other", &json!({"version": 1})).is_err());
        fs::write(store.file("settings").unwrap(), "{broken").unwrap();
        assert!(store.load("settings").unwrap().is_none());
        assert_eq!(fs::read_dir(dir.path().join("nested")).unwrap().count(), 1);
    }
}
