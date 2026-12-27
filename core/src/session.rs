//! What was open, with the text that was not saved yet, so that a crash loses nothing.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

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

/// The files that another RustBlock was started with, for the first window to open.
const HANDED: &str = "opened.json";
/// How often the first window looks for them, and how long the other one waits for that.
const LOOK: Duration = Duration::from_millis(400);
const PATIENCE: Duration = Duration::from_secs(3);

/// Gives the files to the RustBlock that is already open, as Code::Blocks does. False when there
/// is none, or when it doesn't answer: then this one has to open them.
pub fn hand_over(data: &Path, files: &[PathBuf]) -> bool {
    let folder = data.join("sessions");
    let Ok(first) = File::options().write(true).open(folder.join("1.lock")) else {
        return false;
    };
    if first.try_lock().is_ok() {
        return false;
    }
    let files: Vec<_> =
        files.iter().map(|f| std::path::absolute(f).unwrap_or_else(|_| f.clone())).collect();
    let (Ok(text), handed) = (serde_json::to_vec(&files), folder.join(HANDED)) else {
        return false;
    };
    let until = Instant::now() + PATIENCE;
    // Two files opened at once start two programs: the later one waits for its turn.
    while handed.exists() {
        if Instant::now() > until {
            // Left by a window that ended before it could look.
            let _ = fs::remove_file(&handed);
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    allow_in_front();
    // The whole text under another name first, so that no half of it is read.
    let draft = folder.join(format!("opened-{}.part", std::process::id()));
    if fs::write(&draft, text).is_err() || fs::hard_link(&draft, &handed).is_err() {
        let _ = fs::remove_file(&draft);
        return false;
    }
    let _ = fs::remove_file(&draft);
    let until = Instant::now() + PATIENCE;
    while Instant::now() < until {
        if !handed.exists() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    // Whoever removes it opens the files.
    fs::remove_file(&handed).is_err()
}

/// Windows lets only the program that was just started bring a window to the front.
fn allow_in_front() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn AllowSetForegroundWindow(process: u32) -> i32;
        }
        const ANY: u32 = u32::MAX;
        // SAFETY: it takes a number and touches no memory.
        unsafe { AllowSetForegroundWindow(ANY) };
    }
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

    /// Calls `open` with the files that another RustBlock hands over, on a thread of its own, until
    /// it says false. Only the first window gets any.
    pub fn watch_handed(&self, open: impl Fn(Vec<PathBuf>) -> bool + Send + 'static) {
        if !self.path.ends_with("1.json") {
            return;
        }
        let handed = self.path.with_file_name(HANDED);
        thread::spawn(move || {
            loop {
                if let Ok(text) = fs::read(&handed)
                    && fs::remove_file(&handed).is_ok()
                    && let Ok(files) = serde_json::from_slice(&text)
                    && !open(files)
                {
                    return;
                }
                thread::sleep(LOOK);
            }
        });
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
    fn files_go_to_the_window_that_is_open() {
        let folder = tempfile::tempdir().unwrap();
        let files = [folder.path().join("bài 1.cpp"), folder.path().join("b.cpp")];
        assert!(!hand_over(folder.path(), &files), "no RustBlock was ever open here");
        let store = Store::open(folder.path()).unwrap();
        assert!(!hand_over(folder.path(), &files), "nobody looks");
        assert!(!folder.path().join("sessions").join(HANDED).exists());
        let (sender, opened) = std::sync::mpsc::channel();
        store.watch_handed(move |files| sender.send(files).is_ok());
        assert!(hand_over(folder.path(), &files));
        assert!(hand_over(folder.path(), &files[..1]));
        assert_eq!(opened.recv().unwrap(), files);
        assert_eq!(opened.recv().unwrap(), files[..1]);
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
