//! Runs a program in a window of its own, as Code::Blocks does with `cb_console_runner`: it keeps
//! the window open with the exit code and the time until a key is pressed.
//!
//! RustBlock is its own runner: the new window starts RustBlock again with [`FLAG`].

use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::process;
use crate::run::Task;

/// The first argument that makes RustBlock a runner.
pub const FLAG: &str = "--run-in-console";

/// The runner holds a lock on this while it lives, so that a number left over from a window that
/// was closed is never taken for a program that still runs.
const LOCK: &str = "console.lock";
const NUMBER: &str = "console.pid";

/// Opens a window that runs `task`. A window from before must be closed first, see [`close`].
pub fn open(task: &Task, cache: &Path) -> io::Result<()> {
    fs::create_dir_all(cache)?;
    let mut arguments: Vec<OsString> = vec![FLAG.into(), cache.into(), (&task.program).into()];
    arguments.extend(task.arguments.iter().cloned());
    window::open(&std::env::current_exe()?, &arguments, task, cache)
}

/// Ends the program in the window that was opened before, and the window with it.
pub fn close(cache: &Path) {
    let Ok(lock) = File::open(cache.join(LOCK)) else { return };
    if lock.try_lock().is_ok() {
        return;
    }
    let number = fs::read_to_string(cache.join(NUMBER)).ok();
    if let Some(pid) = number.and_then(|text| text.trim().parse().ok()) {
        process::kill_tree(pid);
        // Its file must be free before the program is built again.
        for _ in 0..200 {
            if lock.try_lock().is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// What the runner does, with the arguments after [`FLAG`]. It returns the program's exit code.
pub fn run(arguments: Vec<OsString>) -> i32 {
    let mut arguments = arguments.into_iter();
    let (Some(cache), Some(program)) = (arguments.next(), arguments.next()) else { return 2 };
    let cache = PathBuf::from(cache);
    window::prepare(&program);
    // Kept until the window closes.
    let lock = File::create(cache.join(LOCK)).ok().filter(|lock| lock.try_lock().is_ok());
    if lock.is_some() {
        let _ = fs::write(cache.join(NUMBER), window::number().to_string());
    }
    let started = Instant::now();
    let mut command = Command::new(&program);
    command.args(arguments);
    let status = command.spawn().and_then(|mut child| {
        // Ctrl+C is for the program. The window stays to show how it ended.
        window::ignore_interrupt();
        child.wait()
    });
    let code = match status {
        Ok(status) => {
            let code = window::code(status);
            println!("{}", report(code, started.elapsed()));
            code
        }
        Err(error) => {
            println!("{}: {error}", Path::new(&program).display());
            1
        }
    };
    println!("Press {} to continue.", if cfg!(windows) { "any key" } else { "ENTER" });
    window::wait_key();
    drop(lock);
    code
}

/// The words of Code::Blocks.
fn report(code: i32, took: Duration) -> String {
    format!("\nProcess returned {code} (0x{code:X})   execution time : {:.3} s", took.as_secs_f64())
}

#[cfg(windows)]
mod window {
    use std::ffi::{OsStr, OsString, c_void};
    use std::fs::OpenOptions;
    use std::io;
    use std::os::windows::io::IntoRawHandle;
    use std::path::Path;
    use std::process::{Command, ExitStatus};

    use crate::process;
    use crate::run::Task;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AllocConsole() -> i32;
        fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
        fn SetConsoleCP(page: u32) -> i32;
        fn SetConsoleOutputCP(page: u32) -> i32;
        fn SetConsoleTitleW(title: *const u16) -> i32;
        fn SetConsoleCtrlHandler(handler: *const c_void, add: i32) -> i32;
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn FlushConsoleInputBuffer(input: *mut c_void) -> i32;
    }
    #[link(name = "msvcrt")]
    unsafe extern "C" {
        fn _getch() -> i32;
    }

    const INPUT: u32 = -10_i32 as u32;
    const OUTPUT: u32 = -11_i32 as u32;
    const ERROR: u32 = -12_i32 as u32;

    pub fn open(
        runner: &Path,
        arguments: &[OsString],
        task: &Task,
        _cache: &Path,
    ) -> io::Result<()> {
        let mut command = Command::new(runner);
        command.args(arguments).current_dir(&task.folder);
        if let Some(folder) = &task.libraries {
            command.env("PATH", process::path_with(folder));
        }
        command.spawn().map(|_| ())
    }

    /// Makes the window. RustBlock is a program without one.
    pub fn prepare(program: &OsStr) {
        // SAFETY: it takes nothing and makes a console for this process.
        unsafe { AllocConsole() };
        for (which, name) in [(INPUT, "CONIN$"), (OUTPUT, "CONOUT$"), (ERROR, "CONOUT$")] {
            if let Ok(console) = OpenOptions::new().read(true).write(true).open(name) {
                // SAFETY: the handle is open, and is never closed from here on.
                unsafe { SetStdHandle(which, console.into_raw_handle().cast()) };
            }
        }
        let title: Vec<u16> =
            program.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: the title ends with a zero and lives through the call.
        unsafe {
            SetConsoleTitleW(title.as_ptr());
            SetConsoleCP(65001);
            SetConsoleOutputCP(65001);
        }
    }

    pub fn number() -> u32 {
        std::process::id()
    }

    pub fn ignore_interrupt() {
        // SAFETY: no handler is given, only the flag that says to ignore Ctrl+C.
        unsafe { SetConsoleCtrlHandler(std::ptr::null(), 1) };
    }

    /// Crash codes show as negative numbers, as in Code::Blocks.
    pub fn code(status: ExitStatus) -> i32 {
        status.code().unwrap_or(-1)
    }

    pub fn wait_key() {
        // SAFETY: the handle is of this process's console, and `_getch` reads one key from it.
        unsafe {
            // What the program did not read would close the window at once.
            FlushConsoleInputBuffer(GetStdHandle(INPUT));
            _getch()
        };
    }
}

#[cfg(unix)]
mod window {
    use std::ffi::{OsStr, OsString};
    use std::fs;
    use std::io::{self, BufRead};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::ExitStatusExt;
    use std::path::Path;
    use std::process::{Command, ExitStatus, Stdio};

    use crate::process;
    use crate::run::Task;

    /// A script that the terminal program runs.
    pub fn open(
        runner: &Path,
        arguments: &[OsString],
        task: &Task,
        cache: &Path,
    ) -> io::Result<()> {
        let script = cache.join(if cfg!(target_os = "macos") { "run.command" } else { "run.sh" });
        fs::write(&script, lines(runner, arguments, task))?;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755))?;
        terminal(&script)
    }

    pub fn lines(runner: &Path, arguments: &[OsString], task: &Task) -> Vec<u8> {
        let mut all = b"#!/bin/sh\ncd ".to_vec();
        quote(&mut all, task.folder.as_os_str());
        all.extend_from_slice(b" || exit 1\n");
        if let Some(folder) = &task.libraries {
            all.extend_from_slice(b"PATH=");
            quote(&mut all, &process::path_with(folder));
            all.extend_from_slice(b"\nexport PATH\n");
        }
        all.extend_from_slice(b"clear\nexec ");
        quote(&mut all, runner.as_os_str());
        for argument in arguments {
            all.push(b' ');
            quote(&mut all, argument);
        }
        all.push(b'\n');
        all
    }

    fn quote(to: &mut Vec<u8>, text: &OsStr) {
        to.push(b'\'');
        for &byte in text.as_bytes() {
            if byte == b'\'' {
                to.extend_from_slice(b"'\\''");
            } else {
                to.push(byte);
            }
        }
        to.push(b'\'');
    }

    fn terminal(script: &Path) -> io::Result<()> {
        if cfg!(target_os = "macos") {
            return Command::new("open").args(["-a", "Terminal"]).arg(script).spawn().map(|_| ());
        }
        let known = [
            ("x-terminal-emulator", "-e"),
            ("gnome-terminal", "--"),
            ("konsole", "-e"),
            ("xfce4-terminal", "-x"),
            ("xterm", "-e"),
        ];
        for (program, before) in known {
            let mut command = Command::new(program);
            command.arg(before).arg(script).stdin(Stdio::null());
            match command.spawn() {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                started => return started.map(|_| ()),
            }
        }
        Err(io::Error::new(io::ErrorKind::NotFound, "xterm"))
    }

    pub fn prepare(_program: &OsStr) {}

    /// The group of processes in the window: the runner, the program and what it starts.
    pub fn number() -> u32 {
        // SAFETY: it only reads a number.
        unsafe { libc::getpgrp() }.cast_unsigned()
    }

    pub fn ignore_interrupt() {
        // SAFETY: ignoring a signal needs no handler.
        unsafe { libc::signal(libc::SIGINT, libc::SIG_IGN) };
    }

    pub fn code(status: ExitStatus) -> i32 {
        status.code().unwrap_or_else(|| -status.signal().unwrap_or(1))
    }

    pub fn wait_key() {
        let _ = io::stdin().lock().read_line(&mut String::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_the_program_ended_as_code_blocks_does() {
        let text = report(0, Duration::from_millis(1234));
        assert_eq!(text, "\nProcess returned 0 (0x0)   execution time : 1.234 s");
        assert!(report(-1_073_741_819, Duration::ZERO).contains("(0xC0000005)"));
    }

    #[cfg(unix)]
    #[test]
    fn the_script_keeps_spaces_and_quotes_of_names() {
        let task = Task {
            program: "/tmp/a b/it's".into(),
            arguments: Vec::new(),
            folder: "/tmp/a b".into(),
            libraries: None,
        };
        let arguments = [OsString::from(FLAG), (&task.program).into()];
        let script = window::lines(Path::new("/opt/RustBlock"), &arguments, &task);
        let script = String::from_utf8(script).unwrap();
        assert!(script.contains("cd '/tmp/a b' || exit 1\n"), "{script}");
        assert!(
            script.ends_with("exec '/opt/RustBlock' '--run-in-console' '/tmp/a b/it'\\''s'\n"),
            "{script}"
        );
    }
}
