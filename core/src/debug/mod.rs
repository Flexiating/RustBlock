//! The C++ debugger: GDB or LLDB on a thread of its own, behind one interface.

mod gdb;
mod lldb;
mod pipes;
pub mod values;

use std::collections::{BTreeSet, VecDeque};
use std::io::{self, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::compile::DEBUG_NAME;
use crate::process;
use crate::run::{Crash, Ending, Life, Running};
use crate::samples::TemporaryFolder;
use crate::settings::Debugging;
use crate::terminal::Terminal;
use crate::toolchain::DebugTool;
use pipes::{Direction, Pipe};
use values::Variable;

/// A debugger that says nothing for this long has a problem of its own. Its start is slow on a slow
/// computer.
const PATIENCE: Duration = Duration::from_secs(60);
const REFRESH: Duration = Duration::from_millis(40);
/// Deep recursion has a million of them.
const MAX_FRAMES: usize = 50;
/// Of an array or a container.
const MAX_PARTS: usize = 100;

/// What to debug.
pub struct Task {
    pub tool: DebugTool,
    /// Built with [`crate::compile::build_for_debugger`].
    pub program: PathBuf,
    /// Where the program runs.
    pub folder: PathBuf,
    /// The folder of the compiler, with the libraries of the program.
    pub libraries: Option<PathBuf>,
    /// `None` when the person types it.
    pub input: Option<String>,
    /// A file whose text is shown at the end, because the person would not see it otherwise.
    pub output_file: Option<PathBuf>,
    /// The folder of a test, removed at the end.
    pub temporary: Option<TemporaryFolder>,
    /// Lines count from 1.
    pub breakpoints: BTreeSet<usize>,
    /// Stop at the first line of `main` too.
    pub stop_at_main: bool,
    /// Stop at this line, once.
    pub run_to: Option<usize>,
    /// What to work out at each pause.
    pub watches: Vec<String>,
    /// The code, to leave out variables that are declared further down.
    pub code: String,
    pub options: Debugging,
    pub cache: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    Continue,
    /// To the next line, over calls.
    Next,
    /// Into the function that is called.
    Into,
    /// Out of this function.
    Out,
    /// Until this line, or something else that stops.
    To(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Go(Go),
    Breakpoints(BTreeSet<usize>),
    /// Show the variables of another function in the list of calls.
    Frame(usize),
    Watches(Vec<String>),
    /// Work this out once, for the pointer on it.
    Evaluate(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub function: String,
    /// 0 when it is not in the student's file.
    pub line: usize,
}

/// Where the program waits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pause {
    pub crash: Option<Crash>,
    pub frames: Vec<Frame>,
    /// The one whose variables are shown.
    pub frame: usize,
    /// What the function was given.
    pub arguments: Vec<Variable>,
    pub locals: Vec<Variable>,
    pub globals: Vec<Variable>,
    /// In the order of the list, with what was asked for as the name.
    pub watches: Vec<Variable>,
}

#[derive(Clone, Debug)]
pub enum Event {
    Output,
    Resumed,
    Paused(Arc<Pause>),
    /// The answers to other watches, at the same pause.
    Watched(Vec<Variable>),
    Evaluated(Variable),
    Ended(Ending, Duration),
    /// The debugger itself did not work.
    Failed(String),
}

/// Gives orders to a debugger. The program's input, output and end belong to its [`Running`].
#[derive(Clone)]
pub struct Debugger(Sender<Input>);

impl Debugger {
    pub fn send(&self, command: Command) {
        let _ = self.0.send(Input::Command(command));
    }
}

enum Input {
    Command(Command),
    Tool(Value),
    ToolGone,
    /// The program ended with this code, and GDB has had time to say so.
    #[cfg(windows)]
    ProgramGone(u32),
}

/// What a debugger says without being asked.
enum Happened {
    Paused(Option<Crash>),
    /// With its exit code.
    Exited(u32),
    Killed(Crash),
}

/// A place in the program, before it is known whose file it is in.
struct Place {
    function: String,
    file: String,
    line: usize,
}

type Answer<T> = Result<T, String>;

/// What GDB and LLDB do in their own ways. Each call waits for the debugger's answer.
trait Backend {
    /// Loads the program and starts it. `lines` have breakpoints.
    fn start(&mut self, link: &mut Link, task: &Task, lines: &BTreeSet<usize>) -> Answer<()>;
    fn go(&mut self, link: &mut Link, go: Go) -> Answer<()>;
    fn set_breakpoints(&mut self, link: &mut Link, lines: &BTreeSet<usize>) -> Answer<()>;
    /// Whether breakpoints can change while the program runs.
    fn listens_while_running(&self) -> bool;
    fn places(&mut self, link: &mut Link) -> Answer<Vec<Place>>;
    /// The arguments of a function, and its other variables.
    fn locals(&mut self, link: &mut Link, frame: usize) -> Answer<(Vec<Variable>, Vec<Variable>)>;
    fn globals(&mut self, link: &mut Link, frame: usize) -> Answer<Vec<Variable>>;
    /// Works out what a person typed. Something wrong with it is its value.
    fn watch(&mut self, link: &mut Link, frame: usize, what: &str) -> Answer<Variable>;
    /// Understands a message that nobody waited for.
    fn happened(&mut self, link: &mut Link, message: &Value) -> Option<Happened>;
}

/// The connection to the debugger's process.
struct Link {
    input: ChildStdin,
    /// LLDB puts the length before each message.
    with_length: bool,
    inputs: Receiver<Input>,
    /// What came while something else was waited for.
    later: VecDeque<Input>,
    life: Arc<Mutex<Life>>,
    /// To put messages in `inputs`.
    #[cfg(windows)]
    orders: Sender<Input>,
}

impl Link {
    fn send(&mut self, text: &str) -> Answer<()> {
        let sent = if self.with_length {
            write!(self.input, "Content-Length: {}\r\n\r\n{text}", text.len())
        } else {
            writeln!(self.input, "{text}")
        };
        sent.and_then(|()| self.input.flush()).map_err(|error| error.to_string())
    }

    /// The first message that `take` accepts. The others wait.
    fn wait<T>(&mut self, mut take: impl FnMut(&Value) -> Option<T>) -> Answer<T> {
        // Only the first who waits gets this message, and there will be no other.
        if self.later.iter().any(|input| matches!(input, Input::ToolGone)) {
            return Err("the debugger ended".into());
        }
        let end = Instant::now() + PATIENCE;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.inputs.recv_timeout(left) {
                Ok(Input::Tool(message)) => match take(&message) {
                    Some(answer) => return Ok(answer),
                    None => self.later.push_back(Input::Tool(message)),
                },
                Ok(Input::ToolGone) => {
                    self.later.push_back(Input::ToolGone);
                    return Err("the debugger ended".into());
                }
                Ok(other) => self.later.push_back(other),
                Err(RecvTimeoutError::Timeout) => return Err("the debugger does not answer".into()),
                Err(RecvTimeoutError::Disconnected) => return Err("the debugger ended".into()),
            }
        }
    }

    fn next(&mut self) -> Option<Input> {
        self.later.pop_front().or_else(|| self.inputs.recv().ok())
    }

    /// The number of the program that is debugged, so that Stop can end it.
    fn program_is(&self, pid: u32) {
        // GDB for Windows sometimes misses the end of the program, and would wait for it forever.
        #[cfg(windows)]
        {
            let orders = self.orders.clone();
            process::when_ended(pid, move |code| {
                std::thread::sleep(Duration::from_secs(1));
                let _ = orders.send(Input::ProgramGone(code));
            });
        }
        let mut life = self.life.lock().unwrap();
        life.debugged = Some(pid);
        if life.stopped {
            process::kill_debugged(pid);
        }
    }
}

/// Starts to debug. `notify` is called from other threads.
pub fn start(
    task: Task,
    notify: impl Fn(Event) + Send + Sync + 'static,
) -> io::Result<(Running, Debugger)> {
    let session = TemporaryFolder::new(&task.cache)?;
    let to_program = Arc::new(Pipe::new(session.path(), Direction::ToProgram)?);
    let from_program = Arc::new(Pipe::new(session.path(), Direction::FromProgram)?);

    let mut command = match &task.tool {
        DebugTool::Gdb(path) => {
            let mut command = process::command(path);
            // Without the student's own `.gdbinit`. The one that comes with GDB can be needed.
            command.args(["--interpreter=mi2", "-q", "-nh"]);
            command
        }
        DebugTool::Lldb(path) => process::command(path),
    };
    command
        // GDB would load a `.gdbinit` from the folder it is started in.
        .current_dir(session.path())
        .env("RUSTBLOCK_IN", &to_program.name)
        .env("RUSTBLOCK_OUT", &from_program.name)
        .env_remove("DEBUGINFOD_URLS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(folder) = &task.libraries {
        command.env("PATH", process::path_with(folder));
    }
    let mut child = command.spawn()?;
    let started = Instant::now();
    let (tool_input, tool_output) =
        (child.stdin.take().expect("piped"), child.stdout.take().expect("piped"));

    let life = Arc::new(Mutex::new(Life { pid: Some(child.id()), ..Life::default() }));
    let terminal = Arc::new(Mutex::new(Terminal::default()));
    let notify = Arc::new(notify);

    // Tells the window at once about the first output, then at most every `REFRESH`.
    let (fresh, news) = sync_channel::<()>(1);
    {
        let notify = notify.clone();
        std::thread::spawn(move || {
            for () in news {
                notify(Event::Output);
                std::thread::sleep(REFRESH);
            }
        });
    }
    let reading = {
        let (pipe, terminal, fresh) = (from_program.clone(), terminal.clone(), fresh.clone());
        std::thread::spawn(move || {
            let Ok(mut file) = pipe.connect(Direction::FromProgram) else { return };
            let mut bytes = vec![0; 16 << 10];
            while let Ok(n @ 1..) = file.read(&mut bytes) {
                show(&terminal, &bytes[..n]);
                let _ = fresh.try_send(());
            }
        })
    };
    let (input, typed) = channel::<Vec<u8>>();
    let writing = {
        let (pipe, terminal) = (to_program.clone(), terminal.clone());
        let given = task.input.clone();
        std::thread::spawn(move || {
            let Ok(mut file) = pipe.connect(Direction::ToProgram) else { return };
            match given {
                Some(text) => {
                    let _ = file.write_all(text.as_bytes());
                }
                None => pass_on(&typed, &mut file, &terminal, &fresh),
            }
            // On Windows, closing the pipe takes back what was not read yet.
            let _ = file.sync_all();
        })
    };

    let (orders, inputs) = channel();
    let is_gdb = matches!(task.tool, DebugTool::Gdb(_));
    {
        let orders = orders.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(tool_output);
            loop {
                let message = if is_gdb { gdb::read(&mut reader) } else { lldb::read(&mut reader) };
                let gone = message.is_none();
                if orders.send(message.map_or(Input::ToolGone, Input::Tool)).is_err() || gone {
                    return;
                }
            }
        });
    }

    let running = Running { terminal: terminal.clone(), input, life: life.clone() };
    let debugger = Debugger(orders.clone());
    std::thread::spawn(move || {
        let link = Link {
            input: tool_input,
            with_length: !is_gdb,
            inputs,
            later: VecDeque::new(),
            life: life.clone(),
            #[cfg(windows)]
            orders,
        };
        let backend: Box<dyn Backend> =
            if is_gdb { Box::new(gdb::Gdb::default()) } else { Box::new(lldb::Lldb::default()) };
        let mut debugging = Session {
            backend,
            link,
            task: &task,
            crash: None,
            lines: task.breakpoints.clone(),
            target: task.run_to,
            watches: task.watches.clone(),
            frame: 0,
        };
        let result = debugging.work(&*notify);
        drop(debugging);

        // The debugger goes, and the program with it if it still runs.
        let stopped = {
            let mut life = life.lock().unwrap();
            let pid = life.pid.take();
            pid.into_iter().for_each(process::kill_tree);
            life.debugged.take().into_iter().for_each(process::kill_debugged);
            life.stopped
        };
        let _ = child.wait();
        // A program that never came leaves both waiting. Two seconds are for what it printed last.
        for _ in 0..200 {
            if !writing.is_finished() {
                to_program.release(Direction::ToProgram);
            }
            if reading.is_finished() {
                break;
            }
            from_program.release(Direction::FromProgram);
            std::thread::sleep(Duration::from_millis(10));
        }
        if let Some(text) = task.output_file.as_ref().and_then(|path| std::fs::read(path).ok()) {
            show(&terminal, &text);
        }
        drop(task);
        drop(session);
        notify(match result {
            _ if stopped => Event::Ended(Ending::Stopped, started.elapsed()),
            Ok(ending) => Event::Ended(ending, started.elapsed()),
            Err(error) => Event::Failed(error),
        });
    });
    Ok((running, debugger))
}

/// Puts what a program wrote into a pipe on the terminal, which starts lines like a real one.
fn show(terminal: &Mutex<Terminal>, bytes: &[u8]) {
    let mut text = Vec::with_capacity(bytes.len());
    for &byte in bytes {
        if byte == b'\n' {
            text.push(b'\r');
        }
        text.push(byte);
    }
    terminal.lock().unwrap().write(&text);
}

/// Does what a terminal does with typed keys: shows them, and hands them on line by line.
fn pass_on(
    typed: &Receiver<Vec<u8>>,
    to: &mut impl Write,
    terminal: &Mutex<Terminal>,
    fresh: &std::sync::mpsc::SyncSender<()>,
) {
    let mut line = String::new();
    for bytes in typed {
        let end = matches!(bytes.as_slice(), [4] | [0x1a, ..]);
        let mut shown = String::new();
        if !end {
            for c in String::from_utf8_lossy(&bytes).chars() {
                match c {
                    '\r' => {
                        shown.push_str("\r\n");
                        line.push('\n');
                    }
                    '\x7f' => {
                        if !line.is_empty() && !line.ends_with('\n') {
                            line.pop();
                            shown.push_str("\x08\x1b[K");
                        }
                    }
                    c => {
                        shown.push(c);
                        line.push(c);
                    }
                }
            }
        }
        terminal.lock().unwrap().write(shown.as_bytes());
        let _ = fresh.try_send(());
        let ready = if end { line.len() } else { line.rfind('\n').map_or(0, |at| at + 1) };
        let ready: String = line.drain(..ready).collect();
        if to.write_all(ready.as_bytes()).and_then(|()| to.flush()).is_err() || end {
            return;
        }
    }
}

struct Session<'a> {
    backend: Box<dyn Backend>,
    link: Link,
    task: &'a Task,
    /// Why the program can't go on.
    crash: Option<Crash>,
    /// The breakpoints of the student.
    lines: BTreeSet<usize>,
    /// Where the program runs to, until it stops anywhere.
    target: Option<usize>,
    watches: Vec<String>,
    /// The one whose variables are shown.
    frame: usize,
}

impl Session<'_> {
    /// Where the program has to stop now.
    fn stops(&self) -> BTreeSet<usize> {
        self.lines.iter().copied().chain(self.target).collect()
    }

    fn set_stops(&mut self) {
        let stops = self.stops();
        // One that has no place in the program is no reason to end.
        let _ = self.backend.set_breakpoints(&mut self.link, &stops);
    }

    fn watched(&mut self) -> Answer<Vec<Variable>> {
        let watches = &self.watches;
        watches.iter().map(|w| self.backend.watch(&mut self.link, self.frame, w)).collect()
    }

    fn ended(&self, code: u32) -> Ending {
        match self.crash {
            Some(crash) => Ending::Crashed(crash, code),
            None => ending(code),
        }
    }

    /// Follows the program to its end.
    fn work(&mut self, notify: &dyn Fn(Event)) -> Answer<Ending> {
        let stops = self.stops();
        self.backend.start(&mut self.link, self.task, &stops)?;
        let mut paused = false;
        let mut last = Go::Continue;
        let mut waiting = false;
        // Steps through code that is not the student's, for one of theirs.
        let mut detours = 0;
        loop {
            match self.link.next() {
                None | Some(Input::ToolGone) => return Err("the debugger ended".into()),
                #[cfg(windows)]
                Some(Input::ProgramGone(code)) => return Ok(self.ended(code)),
                Some(Input::Command(Command::Go(go))) => {
                    if paused {
                        (paused, last, detours) = (false, go, 0);
                        let go = match go {
                            Go::To(line) => {
                                self.target = Some(line);
                                self.set_stops();
                                Go::Continue
                            }
                            go => go,
                        };
                        self.backend.go(&mut self.link, go)?;
                        notify(Event::Resumed);
                    }
                }
                Some(Input::Command(Command::Breakpoints(lines))) => {
                    self.lines = lines;
                    if paused || self.backend.listens_while_running() {
                        self.set_stops();
                    } else {
                        waiting = true;
                    }
                }
                Some(Input::Command(Command::Watches(watches))) => {
                    self.watches = watches;
                    if paused {
                        notify(Event::Watched(self.watched()?));
                    }
                }
                Some(Input::Command(Command::Evaluate(what))) => {
                    if paused {
                        let value = self.backend.watch(&mut self.link, self.frame, &what)?;
                        notify(Event::Evaluated(value));
                    }
                }
                Some(Input::Command(Command::Frame(frame))) => {
                    if paused {
                        let places = self.backend.places(&mut self.link)?;
                        notify(Event::Paused(Arc::new(self.look(&places, frame)?)));
                    }
                }
                Some(Input::Tool(message)) => {
                    match self.backend.happened(&mut self.link, &message) {
                        None => {}
                        Some(Happened::Exited(code)) => return Ok(self.ended(code)),
                        Some(Happened::Killed(crash)) => return Ok(Ending::Crashed(crash, 0)),
                        Some(Happened::Paused(crash)) => {
                            // On Mac, a crashed program that goes on only crashes again, at the same
                            // place and without end.
                            if let (Some(_), Some(crash)) = (self.crash, crash) {
                                return Ok(Ending::Crashed(crash, 0));
                            }
                            if std::mem::take(&mut waiting) {
                                self.set_stops();
                            }
                            let places = self.backend.places(&mut self.link)?;
                            let own = places.iter().position(is_own);
                            // The student wants to see where, although it is in the library.
                            let thrown = self.task.options.catch_exceptions
                                && places.first().is_some_and(|p| p.function == "__cxa_throw");
                            if crash.is_none() && own != Some(0) && !thrown && detours < 200 {
                                // In the library, or in what called `main`.
                                detours += 1;
                                let way = if own.is_some() { Go::Out } else { Go::Continue };
                                if self.backend.go(&mut self.link, way).is_err() {
                                    self.backend.go(&mut self.link, Go::Continue)?;
                                }
                                continue;
                            }
                            if crash.is_none()
                                && !thrown
                                && detours > 0
                                && last == Go::Into
                                && detours < 200
                            {
                                // Back from the library: on to a function of the student's, or the
                                // next line.
                                detours += 1;
                                self.backend.go(&mut self.link, Go::Into)?;
                                continue;
                            }
                            self.crash = crash;
                            paused = true;
                            if self.target.take().is_some() {
                                self.set_stops();
                            }
                            let pause = self.look(&places, own.unwrap_or(0))?;
                            notify(Event::Paused(Arc::new(pause)));
                        }
                    }
                }
            }
        }
    }

    fn look(&mut self, places: &[Place], frame: usize) -> Answer<Pause> {
        let line = places.get(frame).filter(|place| is_own(place)).map_or(0, |place| place.line);
        self.frame = frame;
        let (arguments, mut locals) = self.backend.locals(&mut self.link, frame)?;
        locals.retain(|variable| line == 0 || is_declared(&self.task.code, &variable.name, line));
        Ok(Pause {
            crash: self.crash,
            frames: places
                .iter()
                .map(|place| Frame {
                    function: place.function.clone(),
                    line: if is_own(place) { place.line } else { 0 },
                })
                .collect(),
            frame,
            arguments,
            locals,
            globals: self.backend.globals(&mut self.link, frame)?,
            watches: self.watched()?,
        })
    }
}

fn is_own(place: &Place) -> bool {
    place.file == DEBUG_NAME && place.line > 0
}

fn ending(code: u32) -> Ending {
    match Crash::of_windows_code(code) {
        Some(crash) if cfg!(windows) => Ending::Crashed(crash, code),
        _ => Ending::Finished(code),
    }
}

/// Debuggers also list the variables further down, with whatever is in their memory. A variable that
/// is not named up to `line` is one of those.
fn is_declared(code: &str, name: &str, line: usize) -> bool {
    let is_letter = |c: char| c.is_alphanumeric() || c == '_';
    code.lines().take(line).any(|text| text.split(|c| !is_letter(c)).any(|word| word == name))
        // A name that is not in the code at all, such as `this`.
        || !code.split(|c| !is_letter(c)).any(|word| word == name)
}

/// The last part of a path from any system.
fn file_name(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or("").to_string()
}

/// `f` for `f(int, int)`.
fn function_name(name: &str) -> String {
    let end = name.find('(').filter(|at| *at > 0 && !name.starts_with("operator"));
    name[..end.unwrap_or(name.len())].to_string()
}

/// For the name of a signal, as both debuggers write it.
fn crash_of(signal: &str) -> Crash {
    if signal.contains("SEGV") || signal.contains("SIGBUS") || signal.contains("BAD_ACCESS") {
        Crash::Memory
    } else if signal.contains("FPE") || signal.contains("ARITHMETIC") {
        Crash::DivisionByZero
    } else if signal.contains("TRAP")
        || signal.contains("ILL")
        || signal.contains("BREAKPOINT")
        || signal.contains("BAD_INSTRUCTION")
    {
        Crash::Trap
    } else {
        Crash::Aborted
    }
}

#[cfg(test)]
mod tests;
