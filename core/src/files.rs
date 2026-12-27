//! Opening and saving the student's files without ever losing them.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Larger files are data, not code, and would freeze a slow computer.
pub const MAX_SIZE: u64 = 5 << 20;

const BOM: &str = "\u{feff}";

/// How a file was written, so that saving changes only the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Format {
    pub crlf: bool,
    pub bom: bool,
}

/// What a file looked like when RustBlock last read or wrote it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Stamp {
    modified: Option<SystemTime>,
    size: u64,
}

impl Stamp {
    pub fn of(path: &Path) -> io::Result<Self> {
        let data = fs::metadata(path)?;
        Ok(Self { modified: data.modified().ok(), size: data.len() })
    }
}

#[derive(Clone, Debug)]
pub struct Loaded {
    /// With `\n` line breaks only.
    pub text: String,
    pub format: Format,
    pub stamp: Stamp,
}

#[derive(Debug)]
pub enum OpenError {
    TooLarge,
    /// Not UTF-8, so saving it would damage it.
    NotText,
    Io(io::Error),
}

impl From<io::Error> for OpenError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn open(path: &Path) -> Result<Loaded, OpenError> {
    let stamp = Stamp::of(path)?;
    if stamp.size > MAX_SIZE {
        return Err(OpenError::TooLarge);
    }
    let text = String::from_utf8(fs::read(path)?).map_err(|_| OpenError::NotText)?;
    if text.contains('\0') {
        return Err(OpenError::NotText);
    }
    let (text, bom) = match text.strip_prefix(BOM) {
        Some(rest) => (rest.to_string(), true),
        None => (text, false),
    };
    let crlf = text.contains("\r\n");
    let text = if crlf { text.replace("\r\n", "\n") } else { text };
    Ok(Loaded { text, format: Format { crlf, bom }, stamp })
}

#[derive(Debug)]
pub enum SaveError {
    /// Another program changed the file since `known`.
    ChangedOnDisk,
    Io(io::Error),
}

/// Saves `text`. With `known`, refuses if the file is no longer as it was then.
pub fn save(
    path: &Path,
    text: &str,
    format: Format,
    known: Option<Stamp>,
) -> Result<Stamp, SaveError> {
    if let Some(known) = known {
        // A file that was deleted is written again.
        if Stamp::of(path).is_ok_and(|now| now != known) {
            return Err(SaveError::ChangedOnDisk);
        }
    }
    let mut out = String::with_capacity(text.len() + 3);
    if format.bom {
        out.push_str(BOM);
    }
    if format.crlf {
        out.push_str(&text.replace('\n', "\r\n"));
    } else {
        out.push_str(text);
    }
    write_atomic(path, out.as_bytes()).map_err(SaveError::Io)?;
    Stamp::of(path).map_err(SaveError::Io)
}

/// Writes beside `path` and renames, so that a crash leaves the old file or the new one, whole.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    // Through a link, the file it points to is the one to replace.
    let path = &fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = folder.join(name);
    let result = (|| {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(data)?;
        if let Ok(old) = fs::metadata(path) {
            // Renaming would go around this mark, which someone set on purpose.
            if old.permissions().readonly() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            file.set_permissions(old.permissions())?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Where RustBlock keeps its own files.
#[derive(Clone, Debug)]
pub struct Folders {
    /// Settings and unsaved work.
    pub data: PathBuf,
    /// Compiled programs, which can be made again.
    pub cache: PathBuf,
}

impl Folders {
    pub fn system() -> Self {
        if let Some(root) = std::env::var_os("RUSTBLOCK_HOME").map(PathBuf::from) {
            return Self { data: root.join("data"), cache: root.join("cache") };
        }
        let var = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
        let home = var("HOME").or_else(|| var("USERPROFILE")).unwrap_or_else(std::env::temp_dir);
        if cfg!(windows) {
            let local = var("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData/Local"));
            let data = var("APPDATA").unwrap_or_else(|| home.join("AppData/Roaming"));
            Self { data: data.join("RustBlock"), cache: local.join("RustBlock") }
        } else if cfg!(target_os = "macos") {
            let library = home.join("Library");
            Self {
                data: library.join("Application Support/RustBlock"),
                cache: library.join("Caches/RustBlock"),
            }
        } else {
            Self { data: home.join(".config/rustblock"), cache: home.join(".cache/rustblock") }
        }
    }
}

/// One row of the file list.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub folder: bool,
}

/// Names that only fill the lists: hidden files and what compilers leave behind.
pub fn is_clutter(name: &str) -> bool {
    let lower = name.to_lowercase();
    name.starts_with('.')
        || lower == "node_modules"
        || lower == "__pycache__"
        || [".exe", ".o", ".obj", ".class", ".pyc", ".dll", ".dsym"]
            .iter()
            .any(|e| lower.ends_with(e))
}

/// What is in `folder`: folders first, then files, each in the order of their names.
pub fn list(folder: &Path) -> io::Result<Vec<Entry>> {
    let mut all: Vec<Entry> = fs::read_dir(folder)?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            (!is_clutter(&name)).then(|| Entry { folder: path.is_dir(), path, name })
        })
        .collect();
    all.sort_by_cached_key(|e| (!e.folder, natural_key(&e.name)));
    Ok(all)
}

/// Puts `bai2` before `bai10`.
fn natural_key(name: &str) -> Vec<(u64, String)> {
    let mut parts = Vec::new();
    let mut rest = name.to_lowercase();
    while !rest.is_empty() {
        let text = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
        let digits =
            rest[text..].find(|c: char| !c.is_ascii_digit()).map_or(rest.len(), |n| text + n);
        parts.push((0, rest[..text].to_string()));
        parts.push((rest[text..digits].parse().unwrap_or(0), String::new()));
        rest = rest[digits..].to_string();
    }
    parts
}

/// Whether both are the path of one file. Windows and Mac do not tell `A.cpp` and `a.cpp` apart.
pub fn is_same(a: &Path, b: &Path) -> bool {
    let name = |path: &Path| path.file_name().map(|name| name.to_string_lossy().to_lowercase());
    // Asking the disk is only needed for the few that may be.
    a == b
        || name(a) == name(b)
            && a.canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_line_endings_and_mark() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("bài một.cpp");
        fs::write(&path, "\u{feff}a\r\nb\r\n").unwrap();
        let file = open(&path).unwrap();
        assert_eq!(file.text, "a\nb\n");
        save(&path, "a\nc\n", file.format, Some(file.stamp)).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}a\r\nc\r\n");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1, "no temporary file is left");
    }

    #[test]
    fn refuses_what_it_would_damage() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.cpp");
        fs::write(&path, [0xff, 0xfe, 0x41]).unwrap();
        assert!(matches!(open(&path), Err(OpenError::NotText)));
        fs::write(&path, "one").unwrap();
        let file = open(&path).unwrap();
        fs::write(&path, "changed elsewhere").unwrap();
        let result = save(&path, "mine", file.format, Some(file.stamp));
        assert!(matches!(result, Err(SaveError::ChangedOnDisk)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "changed elsewhere");
        save(&path, "mine", file.format, None).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
        fs::remove_file(&path).unwrap();
        save(&path, "again", file.format, Some(file.stamp)).unwrap();
    }

    #[test]
    fn respects_read_only_files() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.cpp");
        fs::write(&path, "one").unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        assert!(write_atomic(&path, b"two").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "one");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link() {
        let folder = tempfile::tempdir().unwrap();
        let (real, link) = (folder.path().join("real.cpp"), folder.path().join("link.cpp"));
        fs::write(&real, "one").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_atomic(&link, b"two").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "two");
    }

    #[test]
    fn lists_in_order() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["bai10.cpp", "bai2.cpp", "Bai1.cpp", "a.exe", ".hidden"] {
            fs::write(folder.path().join(name), "").unwrap();
        }
        fs::create_dir(folder.path().join("z")).unwrap();
        let names: Vec<_> = list(folder.path()).unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["z", "Bai1.cpp", "bai2.cpp", "bai10.cpp"]);
    }
}
