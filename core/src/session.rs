//! What was open, with the text that was not saved yet, so that a crash loses nothing.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::files::{Format, Stamp};
use crate::samples::Samples;
use crate::snippets::FileKind;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tab {
    /// `None` for a new file that has no name yet.
    pub path: Option<PathBuf>,
    /// What it is for, while it has no name.
    pub kind: FileKind,
    /// The text, when it is not what is on the disk.
    pub unsaved: Option<String>,
    pub format: Format,
    /// The file that `unsaved` was typed into.
    pub stamp: Option<Stamp>,
    pub cursor: usize,
    /// Only of a new file, because the others have theirs beside them.
    pub tests: Option<Samples>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub folder: Option<PathBuf>,
    pub tabs: Vec<Tab>,
    pub active: usize,
}

/// The file with one window's session. Each open RustBlock has its own, so that two of them never
/// write over each other's unsaved text.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    /// Locked until RustBlock ends, also by a crash.
    _lock: File,
}

impl Store {
    pub fn open(data: &Path) -> io::Result<Self> {
        let folder = data.join("sessions");
        fs::create_dir_all(&folder)?;
        for number in 1..100 {
            let lock = File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(folder.join(format!("{number}.lock")))?;
            if lock.try_lock().is_ok() {
                return Ok(Self { path: folder.join(format!("{number}.json")), _lock: lock });
            }
        }
        Err(io::ErrorKind::AddrInUse.into())
    }

    /// The last session. One that can't be read is set aside, because it may hold unsaved code.
    pub fn load(&self) -> Session {
        let Ok(text) = fs::read_to_string(&self.path) else {
            return Session::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = fs::rename(&self.path, self.path.with_extension("broken.json"));
            Session::default()
        })
    }

    pub fn save(&self, session: &Session) -> io::Result<()> {
        crate::files::write_atomic(&self.path, &serde_json::to_vec(session)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_windows_keep_apart() {
        let folder = tempfile::tempdir().unwrap();
        let first = Store::open(folder.path()).unwrap();
        let second = Store::open(folder.path()).unwrap();
        let tab = Tab { unsaved: Some("tiếng Việt\n".into()), cursor: 3, ..Tab::default() };
        let session = Session { tabs: vec![tab], ..Session::default() };
        first.save(&session).unwrap();
        assert_eq!(second.load(), Session::default());
        drop(first);
        // A program that another test starts can hold the lock for a moment.
        let again = (0..100).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            let store = Store::open(folder.path()).unwrap();
            store.path.ends_with("1.json").then_some(store)
        });
        assert_eq!(again.unwrap().load(), session);
    }

    #[test]
    fn a_broken_file_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).unwrap();
        fs::write(folder.path().join("sessions/1.json"), "{\"tabs\":[{\"unsaved\":\"int").unwrap();
        assert_eq!(store.load(), Session::default());
        assert!(folder.path().join("sessions/1.broken.json").exists());
    }
}
