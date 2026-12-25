//! Starting programs without a console window, and ending them with everything they started.

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// A command that opens no window and leads its own group, for [`kill_tree`].
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
    }
    command
}

/// Ends the program and everything it started. It must not have been waited for yet: its number
/// could belong to another program by then.
pub fn kill_tree(pid: u32) {
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(pid)
        && pid > 1
    {
        // SAFETY: killpg only sends a signal.
        unsafe { libc::killpg(pid, libc::SIGKILL) };
    }
    #[cfg(windows)]
    {
        let _ = command("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).output();
    }
}

/// Programs that crash end at once, without the error window or the report of Windows, which can take
/// many seconds. Everything started from here on follows this.
pub fn quiet_crashes() {
    #[cfg(windows)]
    {
        const FAIL_CRITICAL_ERRORS: u32 = 0x0001;
        const NO_FAULT_ERROR_BOX: u32 = 0x0002;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetErrorMode(mode: u32) -> u32;
        }
        // SAFETY: it only sets a flag of this process.
        unsafe { SetErrorMode(FAIL_CRITICAL_ERRORS | NO_FAULT_ERROR_BOX) };
    }
}

/// `PATH` with `folder` in front, so that a program finds the libraries beside its compiler.
pub fn path_with(folder: &Path) -> OsString {
    let old = std::env::var_os("PATH").unwrap_or_default();
    let all = std::iter::once(folder.to_path_buf()).chain(std::env::split_paths(&old));
    std::env::join_paths(all).unwrap_or(old)
}

/// Opens a web page in the browser.
pub fn open_page(address: &str) -> std::io::Result<()> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    command(program).arg(address).spawn().map(|_| ())
}
