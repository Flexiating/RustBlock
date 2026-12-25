//! The two pipes between a debugged program and the Output panel. They have names, because the
//! program is started by the debugger and can't be given open ones.

pub struct Pipe {
    /// What the program opens.
    pub name: String,
    #[cfg(windows)]
    server: std::sync::Mutex<Option<std::fs::File>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    ToProgram,
    FromProgram,
}

#[cfg(unix)]
mod system {
    use std::ffi::CString;
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::unix::fs::OpenOptionsExt;

    use super::{Direction, Pipe};

    impl Pipe {
        pub fn new(folder: &std::path::Path, direction: Direction) -> io::Result<Self> {
            let name = if direction == Direction::ToProgram { "in" } else { "out" };
            let name = folder.join(name).to_string_lossy().into_owned();
            let path = CString::new(name.as_str())?;
            // SAFETY: `path` ends in a zero.
            if unsafe { libc::mkfifo(path.as_ptr(), 0o600) } != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self { name })
        }

        /// Waits until the program has opened its end, or [`Self::release`] is called.
        pub fn connect(&self, direction: Direction) -> io::Result<File> {
            match direction {
                Direction::ToProgram => OpenOptions::new().write(true).open(&self.name),
                Direction::FromProgram => File::open(&self.name),
            }
        }

        /// Ends the waiting for a program that will not come.
        pub fn release(&self, direction: Direction) {
            let to_program = direction == Direction::ToProgram;
            let _ = OpenOptions::new()
                .read(to_program)
                .write(!to_program)
                .custom_flags(libc::O_NONBLOCK)
                .open(&self.name);
        }
    }
}

#[cfg(windows)]
mod system {
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{Direction, Pipe};

    type Handle = *mut core::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(
            name: *const u16,
            open_mode: u32,
            pipe_mode: u32,
            instances: u32,
            out_size: u32,
            in_size: u32,
            timeout: u32,
            security: *const core::ffi::c_void,
        ) -> Handle;
        fn ConnectNamedPipe(pipe: Handle, overlapped: *mut core::ffi::c_void) -> i32;
    }

    const PIPE_ACCESS_INBOUND: u32 = 1;
    const PIPE_ACCESS_OUTBOUND: u32 = 2;
    const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
    const PIPE_REJECT_REMOTE_CLIENTS: u32 = 8;
    const ERROR_PIPE_CONNECTED: i32 = 535;
    const SIZE: u32 = 64 << 10;

    impl Pipe {
        pub fn new(_: &std::path::Path, direction: Direction) -> io::Result<Self> {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!(r"\\.\pipe\rustblock-{}-{number}", std::process::id());
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let access = match direction {
                Direction::ToProgram => PIPE_ACCESS_OUTBOUND,
                Direction::FromProgram => PIPE_ACCESS_INBOUND,
            };
            // SAFETY: `wide` ends in a zero, and the security may be null.
            let handle = unsafe {
                CreateNamedPipeW(
                    wide.as_ptr(),
                    access | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_REJECT_REMOTE_CLIENTS,
                    1,
                    SIZE,
                    SIZE,
                    0,
                    std::ptr::null(),
                )
            };
            if handle.addr() == usize::MAX {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: the handle is new and belongs to nobody else.
            let server = unsafe { File::from_raw_handle(handle.cast()) };
            Ok(Self { name, server: Mutex::new(Some(server)) })
        }

        /// Waits until the program has opened its end, or [`Self::release`] is called.
        pub fn connect(&self, _: Direction) -> io::Result<File> {
            let server = self.server.lock().unwrap().take().ok_or(io::ErrorKind::NotFound)?;
            // SAFETY: the handle lives as long as `server`.
            let done =
                unsafe { ConnectNamedPipe(server.as_raw_handle().cast(), std::ptr::null_mut()) };
            if done == 0 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(ERROR_PIPE_CONNECTED) {
                    return Err(error);
                }
            }
            Ok(server)
        }

        /// Ends the waiting for a program that will not come.
        pub fn release(&self, direction: Direction) {
            let to_program = direction == Direction::ToProgram;
            let _ = OpenOptions::new().read(to_program).write(!to_program).open(&self.name);
        }
    }
}
