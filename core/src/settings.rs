//! What the student chose, kept in one JSON file.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::complete::Completion;
use crate::snippets::{self, DefaultCode, Snippet};
use crate::typing::Typing;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Standard {
    Cpp11,
    Cpp14,
    #[default]
    Cpp17,
    Cpp20,
    Cpp23,
}

impl Standard {
    pub const ALL: [Self; 5] = [Self::Cpp11, Self::Cpp14, Self::Cpp17, Self::Cpp20, Self::Cpp23];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cpp11 => "C++11",
            Self::Cpp14 => "C++14",
            Self::Cpp17 => "C++17",
            Self::Cpp20 => "C++20",
            Self::Cpp23 => "C++23",
        }
    }

    /// As a new compiler calls it.
    pub fn flag(self) -> &'static str {
        match self {
            Self::Cpp11 => "-std=c++11",
            Self::Cpp14 => "-std=c++14",
            Self::Cpp17 => "-std=c++17",
            Self::Cpp20 => "-std=c++20",
            Self::Cpp23 => "-std=c++23",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Optimisation {
    O0,
    O1,
    #[default]
    O2,
    O3,
    Ofast,
}

impl Optimisation {
    pub const ALL: [Self; 5] = [Self::O0, Self::O1, Self::O2, Self::O3, Self::Ofast];

    pub fn flag(self) -> &'static str {
        match self {
            Self::O0 => "-O0",
            Self::O1 => "-O1",
            Self::O2 => "-O2",
            Self::O3 => "-O3",
            Self::Ofast => "-Ofast",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompilerSettings {
    pub standard: Standard,
    pub optimisation: Optimisation,
    pub wall: bool,
    pub wextra: bool,
    pub wshadow: bool,
    pub stack_mb: u32,
    pub extra: String,
    /// Names, or `NAME=value`, with spaces between them.
    pub defines: String,
    /// Goes after the code, where libraries belong.
    pub linker: String,
    /// `None` is the included compiler on Windows and Apple's on Mac.
    pub compiler: Option<PathBuf>,
}

impl Default for CompilerSettings {
    /// The same as the site's C++17 judge.
    fn default() -> Self {
        Self {
            standard: Standard::default(),
            optimisation: Optimisation::default(),
            wall: true,
            wextra: false,
            wshadow: false,
            stack_mb: 128,
            extra: String::new(),
            defines: String::new(),
            linker: String::new(),
            compiler: None,
        }
    }
}

impl CompilerSettings {
    pub const STACK_MB: std::ops::RangeInclusive<u32> = 1..=1024;

    pub fn stack_bytes(&self) -> u64 {
        let mb = self.stack_mb.clamp(*Self::STACK_MB.start(), *Self::STACK_MB.end());
        u64::from(mb) << 20
    }

    pub fn extra_arguments(&self) -> Vec<OsString> {
        split_arguments(&self.extra).into_iter().map(OsString::from).collect()
    }

    pub fn define_arguments(&self) -> Vec<OsString> {
        let names = split_arguments(&self.defines);
        let names = names.iter().map(|name| name.strip_prefix("-D").unwrap_or(name));
        names.filter(|name| !name.is_empty()).map(|name| format!("-D{name}").into()).collect()
    }

    pub fn linker_arguments(&self) -> Vec<OsString> {
        split_arguments(&self.linker).into_iter().map(OsString::from).collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiLanguage {
    #[default]
    Vietnamese,
    English,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub compiler: CompilerSettings,
    /// `None` is the one that belongs to the compiler.
    pub debugger: Option<PathBuf>,
    pub time_limit_ms: u32,
    pub language: UiLanguage,
    pub light: bool,
    pub font_size: usize,
    pub typing: Typing,
    pub completion: Completion,
    pub default_code: DefaultCode,
    pub templates: Vec<Snippet>,
    pub abbreviations: Vec<Snippet>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            compiler: CompilerSettings::default(),
            debugger: None,
            time_limit_ms: 1000,
            language: UiLanguage::default(),
            light: false,
            font_size: 14,
            typing: Typing::default(),
            completion: Completion::default(),
            default_code: DefaultCode::default(),
            templates: snippets::templates(),
            abbreviations: snippets::abbreviations(),
        }
    }
}

impl Settings {
    pub const TIME_LIMIT_MS: std::ops::RangeInclusive<u32> = 100..=60_000;
    pub const FONT_SIZE: std::ops::RangeInclusive<usize> = 10..=32;

    pub fn time_limit(&self) -> std::time::Duration {
        let limit = self.time_limit_ms;
        let limit = limit.clamp(*Self::TIME_LIMIT_MS.start(), *Self::TIME_LIMIT_MS.end());
        std::time::Duration::from_millis(limit.into())
    }

    /// The saved settings. A file that can't be read is set aside, never overwritten.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let mut settings: Self = serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(path, path.with_extension("broken.json"));
            Self::default()
        });
        settings.font_size =
            settings.font_size.clamp(*Self::FONT_SIZE.start(), *Self::FONT_SIZE.end());
        settings
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        crate::files::write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }
}

/// Splits like a command line, with `"` and `'` around spaces. `\` stays, for Windows paths.
pub fn split_arguments(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut current: Option<String> = None;
    let mut quote = None;
    for c in text.chars() {
        match quote {
            Some(q) if q == c => quote = None,
            Some(_) => current.get_or_insert_default().push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                current.get_or_insert_default();
            }
            None if c.is_whitespace() => all.extend(current.take()),
            None => current.get_or_insert_default().push(c),
        }
    }
    all.extend(current);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments() {
        assert_eq!(split_arguments("  -DLOCAL  -I\"C:\\a b\" '' "), ["-DLOCAL", "-IC:\\a b", ""]);
        assert!(split_arguments("  ").is_empty());
    }

    #[test]
    fn defines() {
        let defines = "LOCAL  DEBUG=1 -DOLD \"NAME=a b\"".into();
        let settings = CompilerSettings { defines, ..CompilerSettings::default() };
        assert_eq!(settings.define_arguments(), ["-DLOCAL", "-DDEBUG=1", "-DOLD", "-DNAME=a b"]);
    }

    #[test]
    fn survives_missing_new_and_broken_files() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("sub/settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let mut settings = Settings { light: true, ..Settings::default() };
        settings.compiler.extra = "-DLOCAL".into();
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        // From another version: an unknown name, and the rest missing.
        std::fs::write(&path, r#"{"light":true,"later":1}"#).unwrap();
        assert_eq!(Settings::load(&path), Settings { light: true, ..Settings::default() });
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert!(path.with_extension("broken.json").exists());
    }
}
