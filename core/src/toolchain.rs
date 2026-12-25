//! Finds the C++ compiler and Python on this computer. Everything here starts programs, so it must
//! not run on the window's thread.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::process::command;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Gcc,
    Clang,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compiler {
    pub path: PathBuf,
    pub family: Family,
    pub major: u32,
    /// The first line of `--version`.
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Python {
    pub path: PathBuf,
    /// What comes before the file name, such as `-3` for the Windows launcher.
    pub arguments: Vec<OsString>,
}

/// The compiler to use, or `None` if there is none that runs.
pub fn compiler(chosen: Option<&Path>) -> Option<Compiler> {
    match chosen {
        Some(path) => probe(path),
        None => compilers().next(),
    }
}

/// Every compiler found, the best first.
pub fn compilers() -> impl Iterator<Item = Compiler> {
    let mut places = Vec::new();
    if cfg!(windows) {
        if let Some(folder) = std::env::current_exe().ok().as_deref().and_then(Path::parent) {
            places.push(folder.join("compiler/ucrt64/bin/g++.exe"));
        }
        places.extend(on_path("g++.exe"));
        places.extend(on_path("clang++.exe"));
        places.extend(
            [
                "C:/Program Files/CodeBlocks/MinGW/bin/g++.exe",
                "C:/Program Files (x86)/CodeBlocks/MinGW/bin/g++.exe",
                "C:/msys64/ucrt64/bin/g++.exe",
                "C:/msys64/mingw64/bin/g++.exe",
                "C:/mingw64/bin/g++.exe",
                "C:/MinGW/bin/g++.exe",
                "C:/TDM-GCC-64/bin/g++.exe",
                "C:/Program Files (x86)/Dev-Cpp/MinGW64/bin/g++.exe",
            ]
            .map(PathBuf::from),
        );
    } else if cfg!(target_os = "macos") {
        // Without Apple's tools, this file exists but only opens a window that offers them.
        if apple_tools() {
            places.push("/usr/bin/clang++".into());
        }
    } else {
        places.extend(on_path("g++"));
        places.extend(on_path("clang++"));
    }
    let mut seen = std::collections::HashSet::new();
    places
        .into_iter()
        .filter(move |p| {
            // `/bin` is often another name of `/usr/bin`. The file itself may be a link on purpose.
            let folder =
                p.parent().and_then(|folder| folder.canonicalize().ok()).unwrap_or_default();
            p.is_file() && seen.insert(folder.join(p.file_name().unwrap_or_default()))
        })
        .filter_map(|p| probe(&p))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugTool {
    Gdb(PathBuf),
    /// LLDB's program for editors, `lldb-dap`.
    Lldb(PathBuf),
}

impl DebugTool {
    /// The debugger in the file `path`, by its name.
    fn at(path: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        if name.contains("lldb") { Self::Lldb(path.into()) } else { Self::Gdb(path.into()) }
    }
}

/// The debugger that was `chosen`, if it is there, else the one that fits `compiler`.
pub fn debugger(compiler: &Compiler, chosen: Option<&Path>) -> Option<DebugTool> {
    if let Some(path) = chosen {
        return path.is_file().then(|| DebugTool::at(path));
    }
    if cfg!(target_os = "macos") {
        let found = command("xcrun").args(["--find", "lldb-dap"]).output().ok()?;
        let path = PathBuf::from(String::from_utf8_lossy(&found.stdout).trim());
        return path.is_file().then_some(DebugTool::Lldb(path));
    }
    let name = if cfg!(windows) { "gdb.exe" } else { "gdb" };
    let beside = compiler.path.parent().map(|folder| folder.join(name));
    beside.into_iter().chain(on_path(name)).find(|path| path.is_file()).map(DebugTool::Gdb)
}

/// Whether Apple's command line tools are installed.
pub fn apple_tools() -> bool {
    command("xcode-select").arg("-p").output().is_ok_and(|out| out.status.success())
}

/// Opens Apple's own window that downloads the command line tools.
pub fn install_apple_tools() -> std::io::Result<()> {
    command("xcode-select").arg("--install").output().map(|_| ())
}

fn probe(path: &Path) -> Option<Compiler> {
    let mut command = command(path);
    if let Some(folder) = path.parent() {
        command.env("PATH", crate::process::path_with(folder));
    }
    let output = command.arg("--version").output().ok().filter(|out| out.status.success())?;
    let (family, major, version) = identify(&String::from_utf8_lossy(&output.stdout))?;
    Some(Compiler { path: path.into(), family, major, version })
}

fn identify(output: &str) -> Option<(Family, u32, String)> {
    let first = output.lines().next()?.trim();
    let family = if first.contains("clang") {
        Family::Clang
    } else if first.contains("GCC")
        || first.contains("g++")
        || output.contains("Free Software Foundation")
    {
        Family::Gcc
    } else {
        return None;
    };
    // The last word that starts like `13.2.0`; for Clang, the word after "version".
    let number = |word: &str| word.split_once('.')?.0.parse().ok();
    let major = match family {
        Family::Clang => first.split_once("version ").and_then(|(_, v)| number(v)),
        Family::Gcc => first.split_whitespace().rev().find_map(number),
    };
    Some((family, major.unwrap_or(0), first.to_string()))
}

/// A Python 3 that really runs. On Windows, `python` may only open the Microsoft Store.
pub fn python() -> Option<Python> {
    let mut places: Vec<(PathBuf, Vec<OsString>)> = Vec::new();
    if cfg!(windows) {
        places.extend(on_path("py.exe").map(|p| (p, vec!["-3".into()])));
        places.extend(on_path("python.exe").map(|p| (p, vec![])));
    } else {
        places.extend(on_path("python3").map(|p| (p, vec![])));
        // An app that was not started from a terminal has a short `PATH` on Mac.
        for folder in [
            "/opt/homebrew/bin",
            "/usr/local/bin",
            "/Library/Frameworks/Python.framework/Versions/Current/bin",
        ] {
            places.push((Path::new(folder).join("python3"), vec![]));
        }
        if cfg!(target_os = "macos") && !apple_tools() {
            places.retain(|(path, _)| !path.starts_with("/usr/bin"));
        }
    }
    places.into_iter().find_map(|(path, arguments)| {
        let output = path
            .is_file()
            .then(|| command(&path).args(&arguments).arg("--version").output())?
            .ok()?;
        (output.status.success() && output.stdout.starts_with(b"Python 3"))
            .then_some(Python { path, arguments })
    })
}

fn on_path(name: &str) -> impl Iterator<Item = PathBuf> + use<> {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    let all: Vec<_> = std::env::split_paths(&folders)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(name))
        .filter(|path| path.is_file())
        .collect();
    all.into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_compilers_by_what_they_say() {
        let of = |text| identify(text).map(|(family, major, _)| (family, major));
        assert_eq!(
            of("g++.exe (x86_64-posix-seh-rev0, Built by MinGW-W64 project) 8.1.0\n"),
            Some((Family::Gcc, 8))
        );
        assert_eq!(of("g++ (Ubuntu 13.3.0-6ubuntu2~24.04.2) 13.3.0\n"), Some((Family::Gcc, 13)));
        assert_eq!(
            of("Apple clang version 17.0.0 (clang-1700.0.13.5)\n"),
            Some((Family::Clang, 17))
        );
        assert_eq!(of("hello\n"), None);
    }
}
