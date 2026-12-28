//! Runs a program in a terminal that the Output panel shows and types into.

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, ExitStatus, PtySize, native_pty_system};

use crate::process;
use crate::terminal::{COLUMNS, ROWS, Terminal};

/// The window is told about new output at most this often.
const REFRESH: Duration = Duration::from_millis(40);

#[derive(Clone, Debug)]
pub struct Task {
    pub program: PathBuf,
    pub arguments: Vec<OsString>,
    /// The folder of the student's file, where `.INP` files are read and `.OUT` files written.
    pub folder: PathBuf,
    /// Where the program's libraries are.
    pub libraries: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crash {
    /// Reading or writing memory it does not own. On Mac also a full stack.
    Memory,
    StackOverflow,
    DivisionByZero,
    /// An exception that nobody caught, a failed `assert`, or damaged memory.
    Aborted,
    /// Stopped by a check of Clang: a division by zero, or a function that ends without `return`.
    Trap,
    MissingLibrary,
    /// The processor does not know a command, as after `#pragma GCC target("avx2")` on an old one.
    Instruction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// With its exit code.
    Finished(u32),
    Crashed(Crash, u32),
    Stopped,
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Output,
    Ended(Ending, Duration),
}

#[derive(Default)]
pub(crate) struct Life {
    pub pid: Option<u32>,
    /// A debugged program, which is not part of its debugger's group.
    pub debugged: Option<u32>,
    pub stopped: bool,
}

/// A program that was started. Dropping it does not stop the program; [`Running::stop`] does.
#[derive(Clone)]
pub struct Running {
    pub terminal: Arc<Mutex<Terminal>>,
    pub(crate) input: Sender<Vec<u8>>,
    pub(crate) life: Arc<Mutex<Life>>,
}

impl Running {
    /// Types `text` into the program.
    pub fn type_text(&self, text: &str) {
        // The Enter key of a terminal.
        let text = text.replace("\r\n", "\n").replace('\n', "\r");
        let _ = self.input.send(text.into_bytes());
    }

    pub fn backspace(&self) {
        let _ = self.input.send(vec![0x7f]);
    }

    /// Tells the program that there is no more input.
    pub fn end_input(&self) {
        let _ = self.input.send(if cfg!(windows) { b"\x1a\r".to_vec() } else { vec![4] });
    }

    /// Ends the program and everything it started.
    pub fn stop(&self) {
        let mut life = self.life.lock().unwrap();
        if let Some(pid) = life.pid {
            life.stopped = true;
            process::kill_tree(pid);
            if let Some(pid) = life.debugged.take() {
                process::kill_debugged(pid);
            }
        }
    }

    /// Like [`Self::stop`], and waits until the program is gone. Not for the window's thread.
    pub fn stop_and_wait(&self) {
        self.stop();
        for _ in 0..200 {
            if self.life.lock().unwrap().pid.is_none() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Starts `task`. `notify` is called from other threads.
pub fn start(task: &Task, notify: impl Fn(Event) + Send + Sync + 'static) -> io::Result<Running> {
    let size = PtySize { rows: ROWS, cols: COLUMNS, pixel_width: 0, pixel_height: 0 };
    let pty = native_pty_system().openpty(size).map_err(io::Error::other)?;
    let mut command = if cfg!(windows) {
        in_utf8_console(task)
    } else {
        let mut command = CommandBuilder::new(&task.program);
        command.args(&task.arguments);
        command
    };
    command.cwd(&task.folder);
    // Python and others then leave out colours, which are not shown.
    command.env("TERM", "dumb");
    command.env("NO_COLOR", "1");
    if let Some(folder) = &task.libraries {
        command.env("PATH", process::path_with(folder));
    }
    let mut reader = pty.master.try_clone_reader().map_err(io::Error::other)?;
    let mut writer = pty.master.take_writer().map_err(io::Error::other)?;
    let started = Instant::now();
    let mut child = pty.slave.spawn_command(command).map_err(io::Error::other)?;
    drop(pty.slave);

    let terminal = Arc::new(Mutex::new(Terminal::default()));
    let life = Arc::new(Mutex::new(Life { pid: child.process_id(), ..Life::default() }));
    let notify = Arc::new(notify);
    let (input, typed) = channel::<Vec<u8>>();

    std::thread::spawn(move || {
        for bytes in typed {
            if writer.write_all(&bytes).and_then(|()| writer.flush()).is_err() {
                break;
            }
        }
    });

    let reading = {
        let (terminal, notify, input) = (terminal.clone(), notify.clone(), input.clone());
        // Tells the window at once about the first output, then at most every `REFRESH`, without
        // holding up the program.
        let (fresh, news) = sync_channel::<()>(1);
        std::thread::spawn(move || {
            for () in news {
                notify(Event::Output);
                std::thread::sleep(REFRESH);
            }
        });
        std::thread::spawn(move || {
            let mut bytes = vec![0; 16 << 10];
            loop {
                let n = match reader.read(&mut bytes) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                };
                // The Windows console asks where the cursor is, and waits for the answer.
                if bytes[..n].windows(4).any(|w| w == b"\x1b[6n") {
                    let _ = input.send(b"\x1b[1;1R".to_vec());
                }
                terminal.lock().unwrap().write(&bytes[..n]);
                let _ = fresh.try_send(());
            }
        })
    };

    let waiting_life = life.clone();
    let master = pty.master;
    std::thread::spawn(move || {
        let status = child.wait();
        let took = started.elapsed();
        let stopped = {
            let mut life = waiting_life.lock().unwrap();
            // What it started and left behind would keep the terminal open.
            #[cfg(unix)]
            if let Some(pid) = life.pid {
                process::kill_tree(pid);
            }
            life.pid = None;
            life.stopped
        };
        // On Windows the output ends only when the terminal is closed.
        drop(master);
        let _ = reading.join();
        let ending = match status {
            _ if stopped => Ending::Stopped,
            Ok(status) => ending(&status),
            Err(_) => Ending::Finished(u32::MAX),
        };
        notify(Event::Ended(ending, took));
    });
    Ok(Running { terminal, input, life })
}

/// The Windows console starts with an old character set, in which Vietnamese text is garbled. `chcp`
/// changes that before the program starts. The program is in a variable, because the rules for
/// quotes of `cmd` and of programs do not fit together. `cmd` ends with the program's exit code.
fn in_utf8_console(task: &Task) -> CommandBuilder {
    let mut command = CommandBuilder::new("cmd.exe");
    command.args(["/d", "/s", "/c", "chcp 65001>nul&%RUSTBLOCK_RUN%"]);
    command.env("RUSTBLOCK_RUN", quoted(task));
    command
}

/// Paths and options, which have no quotes in them.
fn quoted(task: &Task) -> OsString {
    let mut all = OsString::new();
    for part in std::iter::once(task.program.as_os_str()).chain(task.arguments.iter().map(|a| &**a))
    {
        if !all.is_empty() {
            all.push(" ");
        }
        all.push("\"");
        all.push(part);
        all.push("\"");
    }
    all
}

fn ending(status: &ExitStatus) -> Ending {
    let code = status.exit_code();
    if let Some(signal) = status.signal() {
        let signal = signal.to_lowercase();
        // "Abort trap" on Mac, so this comes before the other traps.
        let crash = if signal.contains("abort") {
            Crash::Aborted
        } else if signal.contains("segmentation") || signal.contains("bus error") {
            Crash::Memory
        } else if signal.contains("floating") || signal.contains("arithmetic") {
            Crash::DivisionByZero
        } else if signal.contains("trap") || signal.contains("illegal") {
            Crash::Trap
        } else {
            Crash::Aborted
        };
        return Ending::Crashed(crash, code);
    }
    if cfg!(windows)
        && let Some(crash) = Crash::of_windows_code(code)
    {
        return Ending::Crashed(crash, code);
    }
    Ending::Finished(code)
}

impl Crash {
    /// For the codes that Windows gives a program it ends.
    pub fn of_windows_code(code: u32) -> Option<Self> {
        match code {
            0xc000_0005 => Some(Self::Memory),
            0xc000_00fd => Some(Self::StackOverflow),
            // The last one is the smallest number divided by -1.
            0xc000_0094 | 0xc000_008e | 0xc000_0095 => Some(Self::DivisionByZero),
            0xc000_001d => Some(Self::Instruction),
            0xc000_0409 | 0xc000_0374 => Some(Self::Aborted),
            0xc000_0135 | 0xc000_0139 => Some(Self::MissingLibrary),
            _ => None,
        }
    }

    /// For the number of a signal.
    #[cfg(unix)]
    pub fn of_signal(signal: i32) -> Self {
        match signal {
            libc::SIGSEGV | libc::SIGBUS => Self::Memory,
            libc::SIGFPE => Self::DivisionByZero,
            libc::SIGTRAP | libc::SIGILL => Self::Trap,
            _ => Self::Aborted,
        }
    }
}

/// How to run a Python file.
pub fn python_task(python: &crate::toolchain::Python, script: &Path) -> Task {
    let mut arguments = python.arguments.clone();
    arguments.push(script.into());
    Task {
        program: python.path.clone(),
        arguments,
        folder: script.parent().unwrap_or(Path::new(".")).into(),
        libraries: None,
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;

    fn shell(folder: &Path, script: &str) -> (Running, Receiver<Event>) {
        let task = Task {
            program: "/bin/sh".into(),
            arguments: vec!["-c".into(), script.into()],
            folder: folder.into(),
            libraries: None,
        };
        let (sender, receiver) = channel();
        let running = start(&task, move |event| {
            let _ = sender.send(event);
        });
        (running.unwrap(), receiver)
    }

    fn end(events: &Receiver<Event>) -> Ending {
        loop {
            match events.recv_timeout(Duration::from_secs(20)).expect("the program ends") {
                Event::Ended(ending, _) => return ending,
                Event::Output => {}
            }
        }
    }

    fn text(running: &Running) -> String {
        running.terminal.lock().unwrap().lines().collect::<Vec<_>>().join("\n")
    }

    fn wait_for(running: &Running, wanted: &str) {
        for _ in 0..500 {
            if text(running).contains(wanted) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no {wanted:?} in {:?}", text(running));
    }

    #[test]
    fn shows_a_prompt_and_takes_input_in_the_files_folder() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("A.INP"), "from file\n").unwrap();
        let (running, events) = shell(
            folder.path(),
            "printf 'n = '; read n; echo \"got $n\"; cat A.INP; cat > A.OUT; exit 3",
        );
        wait_for(&running, "n = ");
        running.type_text("5x");
        running.backspace();
        running.type_text("\n");
        wait_for(&running, "from file");
        running.type_text("số\n");
        running.end_input();
        assert_eq!(end(&events), Ending::Finished(3));
        assert!(text(&running).contains("got 5\n"), "{:?}", text(&running));
        assert_eq!(std::fs::read_to_string(folder.path().join("A.OUT")).unwrap(), "số\n");
    }

    #[test]
    fn stop_ends_the_program_and_what_it_started() {
        let folder = tempfile::tempdir().unwrap();
        let (running, events) = shell(
            folder.path(),
            "sleep 300 & echo \"child $!.\"; while :; do echo x; sleep 0.01; done",
        );
        wait_for(&running, "x");
        std::thread::sleep(Duration::from_millis(200));
        let shown = text(&running);
        let child = shown.lines().find_map(|l| l.strip_prefix("child ")?.strip_suffix('.'));
        let child: i32 = child.and_then(|c| c.parse().ok()).expect("the child's number");
        running.stop();
        assert_eq!(end(&events), Ending::Stopped);
        let is_gone = || {
            let state = std::process::Command::new("ps")
                .args(["-o", "stat=", "-p", &child.to_string()])
                .output()
                .unwrap();
            let state = String::from_utf8_lossy(&state.stdout).trim().to_string();
            state.is_empty() || state.starts_with('Z')
        };
        // A busy computer needs a moment to end it.
        let gone = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            is_gone()
        });
        assert!(gone);
        running.stop();
    }

    #[test]
    fn paths_with_spaces_stay_whole_on_windows() {
        let task = Task {
            program: "C:/Lê An/python.exe".into(),
            arguments: vec!["-3".into(), "bài & 1.py".into()],
            folder: PathBuf::new(),
            libraries: None,
        };
        assert_eq!(quoted(&task), "\"C:/Lê An/python.exe\" \"-3\" \"bài & 1.py\"");
    }

    #[test]
    fn a_program_left_behind_does_not_keep_it_running() {
        let folder = tempfile::tempdir().unwrap();
        let (_running, events) = shell(folder.path(), "sleep 300 & exit 0");
        assert_eq!(end(&events), Ending::Finished(0));
    }

    #[test]
    fn crashes_are_named() {
        let folder = tempfile::tempdir().unwrap();
        for (signal, crash) in [
            ("SEGV", Crash::Memory),
            ("FPE", Crash::DivisionByZero),
            ("ABRT", Crash::Aborted),
            ("TRAP", Crash::Trap),
        ] {
            let (_running, events) = shell(folder.path(), &format!("kill -{signal} $$"));
            assert!(
                matches!(end(&events), Ending::Crashed(found, _) if found == crash),
                "{signal}"
            );
        }
        assert_eq!(Crash::of_windows_code(0xc000_00fd), Some(Crash::StackOverflow));
        assert_eq!(Crash::of_windows_code(0xc000_001d), Some(Crash::Instruction));
        assert_eq!(Crash::of_windows_code(0xc000_0095), Some(Crash::DivisionByZero));
    }
}
