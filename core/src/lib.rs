//! The parts of RustBlock that need no window: files, colouring, compiling, running and settings.

pub mod build_log;
pub mod compile;
pub mod complete;
pub mod console;
pub mod debug;
pub mod diagnostics;
pub mod edit;
pub mod editing;
pub mod files;
pub mod graph;
pub mod headers;
pub mod highlight;
pub mod hover;
mod names;
pub mod process;
pub mod quick_open;
pub mod remember;
pub mod run;
pub mod samples;
pub mod search;
pub mod session;
pub mod settings;
pub mod snippets;
pub mod terminal;
pub mod toolchain;
pub mod typing;

/// The languages RustBlock can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Cpp,
    Python,
    Other,
}

impl Language {
    pub fn of(path: &std::path::Path) -> Self {
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        match extension.to_ascii_lowercase().as_str() {
            "cpp" | "cc" | "cxx" | "c++" | "c" | "h" | "hpp" | "hh" => Self::Cpp,
            "py" => Self::Python,
            _ => Self::Other,
        }
    }
}
