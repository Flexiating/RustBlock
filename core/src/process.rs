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

/// Calls `then` with the exit code when the program with this number ends, from another thread.
#[cfg(windows)]
pub fn when_ended(pid: u32, then: impl FnOnce(u32) + Send + 'static) {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    type Handle = *mut core::ffi::c_void;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const INFINITE: u32 = u32::MAX;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
        fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    }
    // SAFETY: it takes only numbers.
    let handle = unsafe { OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return;
    }
    // SAFETY: the handle is new and belongs to nobody else.
    let program = unsafe { OwnedHandle::from_raw_handle(handle.cast()) };
    std::thread::spawn(move || {
        let handle: Handle = program.as_raw_handle().cast();
        let mut code = 0;
        // SAFETY: the handle lives as long as `program`, and `code` as long as the call.
        let known = unsafe {
            WaitForSingleObject(handle, INFINITE) == 0
                && GetExitCodeProcess(handle, &raw mut code) != 0
        };
        if known {
            then(code);
        }
    });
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
