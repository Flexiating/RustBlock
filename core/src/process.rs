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

/// Ends a program that a debugger holds. On Mac its parent is LLDB's `debugserver`, which would keep
/// it for two seconds after LLDB is gone.
pub fn kill_debugged(pid: u32) {
    #[cfg(target_os = "macos")]
    if let Some(parent) = about(pid).map(|info| info.pbi_ppid)
        && about(parent).is_some_and(|info| {
            info.pbi_comm.iter().map(|c| c.cast_unsigned()).take(11).eq(*b"debugserver")
        })
    {
        // SAFETY: kill only sends a signal.
        unsafe { libc::kill(parent.cast_signed(), libc::SIGKILL) };
    }
    kill_tree(pid);
}

/// What the system knows about a process. `None` when it is gone.
#[cfg(target_os = "macos")]
fn about(pid: u32) -> Option<libc::proc_bsdinfo> {
    // SAFETY: a zeroed `proc_bsdinfo` is valid.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    let to = (&raw mut info).cast();
    // SAFETY: `to` leads to a variable of `size` bytes.
    let filled =
        unsafe { libc::proc_pidinfo(pid.cast_signed(), libc::PROC_PIDTBSDINFO, 0, to, size) };
    (filled == size).then_some(info)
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
