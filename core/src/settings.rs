//! What the student chose, kept in one JSON file.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::compile::System;
use crate::complete::Completion;
use crate::editing::Editing;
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
    Os,
}

impl Optimisation {
    pub const ALL: [Self; 6] = [Self::O0, Self::O1, Self::O2, Self::O3, Self::Ofast, Self::Os];

    pub fn flag(self) -> &'static str {
        match self {
            Self::O0 => "-O0",
            Self::O1 => "-O1",
            Self::O2 => "-O2",
            Self::O3 => "-O3",
            Self::Ofast => "-Ofast",
            Self::Os => "-Os",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagKind {
    Warning,
    Optimisation,
    Generation,
}

/// The other flags of Code::Blocks for GCC that a program of one file can use.
pub const FLAGS: &[(&str, FlagKind)] = &[
    ("-Wfatal-errors", FlagKind::Warning),
    ("-w", FlagKind::Warning),
    ("-pedantic", FlagKind::Warning),
    ("-pedantic-errors", FlagKind::Warning),
    ("-Wmain", FlagKind::Warning),
    ("-Wzero-as-null-pointer-constant", FlagKind::Warning),
    ("-Weffc++", FlagKind::Warning),
    ("-Wswitch-default", FlagKind::Warning),
    ("-Wswitch-enum", FlagKind::Warning),
    ("-Wmissing-declarations", FlagKind::Warning),
    ("-Wunreachable-code", FlagKind::Warning),
    ("-Winline", FlagKind::Warning),
    ("-Wfloat-equal", FlagKind::Warning),
    ("-Wundef", FlagKind::Warning),
    ("-Wcast-align", FlagKind::Warning),
    ("-Wredundant-decls", FlagKind::Warning),
    ("-Winit-self", FlagKind::Warning),
    ("-Wnon-virtual-dtor", FlagKind::Warning),
    ("-flto", FlagKind::Optimisation),
    ("-fexpensive-optimizations", FlagKind::Optimisation),
    ("-fomit-frame-pointer", FlagKind::Optimisation),
    ("-g", FlagKind::Generation),
    ("-s", FlagKind::Generation),
    ("-static", FlagKind::Generation),
    ("-static-libgcc", FlagKind::Generation),
    ("-static-libstdc++", FlagKind::Generation),
];

/// Apple's linker cannot do what these ask for.
pub fn has_flag(system: System, flag: &str) -> bool {
    system != System::Mac || !(flag == "-s" || flag.starts_with("-static"))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompilerSettings {
    pub standard: Standard,
    pub optimisation: Optimisation,
    pub wall: bool,
    pub wextra: bool,
    pub wshadow: bool,
    /// Those of [`FLAGS`] that are on.
    pub flags: Vec<String>,
    pub stack_mb: u32,
    pub extra: String,
    /// Names, or `NAME=value`, with spaces between them.
    pub defines: String,
    /// Goes after the code, where libraries belong.
    pub linker: String,
    /// Folders with spaces between them, where `#include` looks.
    pub include_folders: String,
    /// The same for libraries.
    pub library_folders: String,
    /// The compiler stops after this many. 0 when it goes on to the end.
    pub max_errors: u32,
    pub logging: Logging,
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
            flags: Vec::new(),
            stack_mb: 128,
            extra: String::new(),
            defines: String::new(),
            linker: String::new(),
            include_folders: String::new(),
            library_folders: String::new(),
            max_errors: 0,
            logging: Logging::default(),
            compiler: None,
        }
    }
}

impl CompilerSettings {
    pub const STACK_MB: std::ops::RangeInclusive<u32> = 1..=1024;
    pub const MAX_ERRORS: std::ops::RangeInclusive<u32> = 0..=1000;

    pub fn stack_bytes(&self) -> u64 {
        let mb = self.stack_mb.clamp(*Self::STACK_MB.start(), *Self::STACK_MB.end());
        u64::from(mb) << 20
    }

    pub fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|other| other == flag)
    }

    pub fn set(&mut self, flag: &str, on: bool) {
        self.flags.retain(|other| other != flag);
        if on {
            self.flags.push(flag.into());
        }
    }

    pub fn extra_arguments(&self) -> Vec<OsString> {
        split_arguments(&self.extra).into_iter().map(OsString::from).collect()
    }

    pub fn define_arguments(&self) -> Vec<OsString> {
        let names = split_arguments(&self.defines);
        let names = names.iter().map(|name| name.strip_prefix("-D").unwrap_or(name));
        names.filter(|name| !name.is_empty()).map(|name| format!("-D{name}").into()).collect()
    }

    /// The folders to search, then the student's own options.
    pub fn linker_arguments(&self) -> Vec<OsString> {
        let own = split_arguments(&self.linker).into_iter().map(OsString::from);
        folders("-L", &self.library_folders).chain(own).collect()
    }

    pub fn include_arguments(&self) -> Vec<OsString> {
        folders("-I", &self.include_folders).collect()
    }
}

fn folders(flag: &'static str, text: &str) -> impl Iterator<Item = OsString> {
    let all = split_arguments(text).into_iter().filter(|folder| !folder.is_empty());
    all.map(move |folder| format!("{flag}{}", folder.strip_prefix(flag).unwrap_or(&folder)).into())
}

/// What the build log says about the compiler, with the names of Code::Blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Logging {
    #[default]
    FullCommand,
    TaskDescription,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiLanguage {
    #[default]
    Vietnamese,
    English,
}

/// What the program does by itself around the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Environment {
    /// The files of the last time. Work that was not saved always comes back.
    pub reopen: bool,
    pub watch_files: bool,
    pub show_logs: bool,
    pub focus_error: bool,
    /// Build and run opens a terminal window, as Code::Blocks does. Else the panel below runs it.
    pub console_window: bool,
    /// 0 when it is off.
    pub autosave_minutes: u32,
    /// Of the build log and the output.
    pub log_font_size: usize,
    /// Of the toolbar, in pixels.
    pub icon_size: usize,
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            reopen: true,
            watch_files: true,
            show_logs: true,
            focus_error: true,
            console_window: true,
            autosave_minutes: 0,
            log_font_size: 13,
            icon_size: 16,
        }
    }
}

impl Environment {
    pub const AUTOSAVE: std::ops::RangeInclusive<u32> = 0..=60;
    pub const LOG_FONT_SIZE: std::ops::RangeInclusive<usize> = 8..=24;
    pub const ICON_SIZES: [usize; 3] = [16, 22, 28];
}

/// The switches of Code::Blocks for its debugger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Debugging {
    pub watch_arguments: bool,
    pub watch_locals: bool,
    /// Stops where an exception is thrown.
    pub catch_exceptions: bool,
    /// Commands for GDB, one in each line, before the program starts.
    pub commands: String,
    /// Shows the value of what the pointer is on.
    pub evaluate: bool,
}

impl Default for Debugging {
    fn default() -> Self {
        Self {
            watch_arguments: true,
            watch_locals: true,
            catch_exceptions: false,
            commands: String::new(),
            evaluate: true,
        }
    }
}

/// Goes up when saved settings need to be changed once, see [`Settings::load`].
const VERSION: u32 = 1;

/// Of a file from before there was a number.
fn no_version() -> u32 {
    0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(default = "no_version")]
    version: u32,
    pub compiler: CompilerSettings,
    /// `None` is the one that belongs to the compiler.
    pub debugger: Option<PathBuf>,
    pub debugging: Debugging,
    pub time_limit_ms: u32,
    pub language: UiLanguage,
    pub light: bool,
    /// The light theme writes the code in the colours of Code::Blocks.
    pub classic: bool,
    pub font_size: usize,
    pub environment: Environment,
    pub editing: Editing,
    pub typing: Typing,
    pub completion: Completion,
    pub default_code: DefaultCode,
    pub templates: Vec<Snippet>,
    pub abbreviations: Vec<Snippet>,
    /// The keys that were changed, by the name of the command. Empty for no key.
    pub shortcuts: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            compiler: CompilerSettings::default(),
            debugger: None,
            debugging: Debugging::default(),
            time_limit_ms: 1000,
            language: UiLanguage::default(),
            light: false,
            classic: false,
            font_size: 14,
            environment: Environment::default(),
            editing: Editing::default(),
            typing: Typing::default(),
            completion: Completion::default(),
            default_code: DefaultCode::default(),
            templates: snippets::templates(),
            abbreviations: snippets::abbreviations(),
            shortcuts: BTreeMap::new(),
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
        settings.editing.tidy();
        let sizes = Environment::LOG_FONT_SIZE;
        let log = &mut settings.environment.log_font_size;
        *log = (*log).clamp(*sizes.start(), *sizes.end());
        if !Environment::ICON_SIZES.contains(&settings.environment.icon_size) {
            settings.environment.icon_size = Environment::ICON_SIZES[0];
        }
        let most = *CompilerSettings::MAX_ERRORS.end();
        settings.compiler.max_errors = settings.compiler.max_errors.min(most);
        // It was off before 1.0.0, and that is in the file also when nobody chose it.
        if settings.version < 1 {
            settings.editing.word_wrap = true;
        }
        settings.version = VERSION;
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
    fn folders_to_search() {
        let settings = CompilerSettings {
            include_folders: "\"C:\\my code\" -I../lib".into(),
            library_folders: "../lib".into(),
            linker: "-lm".into(),
            ..CompilerSettings::default()
        };
        assert_eq!(settings.include_arguments(), ["-IC:\\my code", "-I../lib"]);
        assert_eq!(settings.linker_arguments(), ["-L../lib", "-lm"]);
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
        // From before 1.0.0, which switches word wrap on once, but not again after that.
        std::fs::write(&path, r#"{"editing":{"word_wrap":false}}"#).unwrap();
        let mut settings = Settings::load(&path);
        assert_eq!(settings, Settings::default());
        settings.editing.word_wrap = false;
        settings.save(&path).unwrap();
        assert!(!Settings::load(&path).editing.word_wrap);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert!(path.with_extension("broken.json").exists());
    }
}
