//! Compiling and running the open file, one job at a time.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use floem::prelude::*;
use floem::views::editor::Editor;
use floem::views::editor::core::xi_rope::Rope;
use rustblock_core::build_log::{self, Line};
use rustblock_core::compile::{self, Built, Stopper};
use rustblock_core::console;
use rustblock_core::debug::{self, Debugger};
use rustblock_core::diagnostics::{self, Diagnostic, Severity, column_to_byte};
use rustblock_core::run::{self, Crash, Ending, Event, Running, Task};
use rustblock_core::samples::{self, FileNames, Outcome, Sample, TemporaryFolder, Verdict};
use rustblock_core::settings::{Debugging, Settings};
use rustblock_core::stress::Finding;
use rustblock_core::toolchain::{self, Compiler, DebugTool, Family};
use rustblock_core::{Language, process};

use crate::app::{App, Dialog, Message, Overlay, Panel, Section};
use crate::output::OutputText;
use crate::samples::{State, Test};
use crate::tab::{Tab, TabData};
use crate::texts;

/// A build that is done sooner does not bring its log to the front, which would only flicker.
const BUILD_SHOWS: Duration = Duration::from_millis(150);

#[derive(Clone)]
pub enum Job {
    None,
    /// Also while tests run.
    Building(Stopper),
    Running(Running),
    Debugging(Running, Debugger),
}

/// What to do with the open file.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Run,
    /// Runs what was built last, without saving or building.
    RunLast,
    Build,
    /// Builds also what has not changed.
    Rebuild,
    /// Runs one sample test, or all of them.
    Test(Option<u64>),
    /// `at_start` stops at the first line, also if there are breakpoints.
    Debug {
        at_start: bool,
        /// A line to run to, from 1.
        to: Option<usize>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    None,
    Building,
    Running,
    BuildFailed,
    Testing,
    /// How many passed, of those with an answer.
    Tested(usize, usize),
    /// The test of a stress test that runs, and how many there will be.
    Stressing(u32, u32),
    /// Whether all outputs were the same.
    Stressed(bool),
    /// A debugged program waits, perhaps because it crashed.
    Paused(Option<Crash>),
    Ended(Ending, Duration),
}

#[derive(Clone, Debug)]
pub struct Problem {
    pub path: PathBuf,
    pub diagnostic: Diagnostic,
}

#[derive(Clone)]
pub enum JobMessage {
    NoCompiler,
    NoPython,
    NotBuilt,
    /// It runs in a window of its own.
    Opened,
    Built {
        built: Built,
        compiler: Family,
        will_run: bool,
    },
    Stopped,
    Failed(String),
    Started(Running),
    Event(Event),
    TestStarted(u64),
    TestDone(u64, Outcome),
    Tested(usize, usize),
    /// The next build is of this file.
    Source(PathBuf),
    Stressing(u32, u32),
    Stressed(Finding),
    NoDebugger,
    Debugging(Running, Debugger),
    Debug(debug::Event),
}

#[derive(Clone, Copy)]
pub struct Jobs {
    pub job: RwSignal<Job>,
    pub status: RwSignal<Status>,
    pub problems: RwSignal<Vec<Problem>>,
    /// Whether GCC found them, which counts columns in its own way.
    gcc: RwSignal<bool>,
    /// The one that was gone to last.
    pub problem: RwSignal<Option<usize>>,
    pub build_log: RwSignal<Vec<Line>>,
    /// What the program printed.
    pub output: RwSignal<OutputText>,
    pub output_editor: RwSignal<Option<Editor>>,
    pub output_cut: RwSignal<bool>,
    /// The view stays at the end, until the person scrolls up to read. Then nothing new is shown, or
    /// the text would move under their eyes once old lines are dropped.
    pub follow: RwSignal<bool>,
    last_key: RwSignal<Option<Instant>>,
    /// How often [`Jobs::chase_end`] still looks. 0 when it is not needed.
    chasing: RwSignal<u32>,
    /// How often [`App::output_moved`] still looks. 0 when it is not needed.
    settling: RwSignal<u32>,
    source: RwSignal<Option<PathBuf>>,
    /// Messages of earlier jobs are ignored.
    id: RwSignal<u64>,
}

impl Jobs {
    pub fn new() -> Self {
        Self {
            job: RwSignal::new(Job::None),
            status: RwSignal::new(Status::None),
            problems: RwSignal::new(Vec::new()),
            gcc: RwSignal::new(true),
            problem: RwSignal::new(None),
            build_log: RwSignal::new(Vec::new()),
            output: RwSignal::new(OutputText::new()),
            output_editor: RwSignal::new(None),
            output_cut: RwSignal::new(false),
            follow: RwSignal::new(true),
            last_key: RwSignal::new(None),
            chasing: RwSignal::new(0),
            settling: RwSignal::new(0),
            source: RwSignal::new(None),
            id: RwSignal::new(0),
        }
    }

    pub fn is_busy(self) -> bool {
        self.job.with(|job| !matches!(job, Job::None))
    }

    pub fn running(self) -> Option<Running> {
        self.job.with_untracked(|job| match job {
            Job::Running(running) | Job::Debugging(running, _) => Some(running.clone()),
            _ => None,
        })
    }

    /// Whether the last job was about the file of `tab`.
    pub fn is_source(self, tab: &Tab) -> bool {
        self.source.with_untracked(|source| {
            source.is_some() && tab.path.with_untracked(|path| path == source)
        })
    }

    pub fn show_output(self, text: &str) {
        let doc = self.output.get_untracked();
        let old = doc.text();
        // Only what is new, because the old lines are already laid out.
        let old_text = old.to_string();
        let mut same = old_text.bytes().zip(text.bytes()).take_while(|(a, b)| a == b).count();
        while !text.is_char_boundary(same) || !old_text.is_char_boundary(same) {
            same -= 1;
        }
        if same == old_text.len() && same == text.len() {
            return;
        }
        doc.replace_end(same, &text[same..], self.output_editor.get_untracked().as_ref());
        if let Some(editor) = self.output_editor.get_untracked() {
            let place = editor.viewport.get_untracked().origin().to_vec2();
            // Floem's editor measures itself again only when the lines in view change, so without
            // this it misses new lines below them.
            editor.doc_signal().update(|_| ());
            // That also takes the view to the cursor.
            editor.scroll_to.set(Some(place));
        }
        self.show_end();
        // About two seconds from the last output.
        let runs = self.chasing.get_untracked() > 0;
        self.chasing.set(60);
        if !runs {
            self.chase_end();
        }
    }

    /// New lines get their places with the next drawing, however late that is, and only then can the
    /// view go there.
    fn chase_end(self) {
        Timer::after(Duration::from_millis(30), move || {
            if self.follow.get_untracked() && !self.is_at_end() {
                self.show_end();
                self.chasing.update(|left| *left -= 1);
            } else {
                self.chasing.set(0);
            }
            if self.chasing.get_untracked() > 0 {
                self.chase_end();
            }
        });
    }

    fn show_end(self) {
        if let Some(editor) = self.output_editor.get_untracked()
            && self.follow.get_untracked()
        {
            let x = editor.viewport.get_untracked().x0;
            editor.scroll_to.set(Some(floem::kurbo::Vec2::new(x, 1e9)));
        }
    }

    fn is_at_end(self) -> bool {
        self.output_editor.get_untracked().is_none_or(|editor| {
            let line = f64::from(editor.line_height(0));
            let end = (editor.last_vline().get() + 1) as f64 * line;
            editor.viewport.get_untracked().y1 + 1.0 >= end
        })
    }
}

impl App {
    /// Ends the job. The status follows when its thread says so.
    pub fn stop(self) {
        match self.jobs.job.get_untracked() {
            Job::None => {}
            Job::Building(stopper) => {
                // Ending a process can take a moment on Windows.
                std::thread::spawn(move || stopper.stop());
            }
            Job::Running(running) | Job::Debugging(running, _) => {
                std::thread::spawn(move || running.stop());
            }
        }
    }

    /// Saves and compiles the open file, and goes on with `what`.
    pub fn launch(self, what: What) {
        let Some(tab) = self.active_tab() else { return };
        if let What::Test(_) = what {
            self.tests.set(true);
            let none = tab.tests.list.with_untracked(Vec::is_empty);
            if none || tab.tests.files().is_some_and(|names| !names.are_valid()) {
                // The list says what is missing.
                return;
            }
        }
        let again = tab.clone();
        let named = tab.path.with_untracked(Option::is_some);
        if what == What::RunLast && named && tab.language() == Language::Cpp {
            self.start_job(&tab, &what);
        } else if tab.dirty.get_untracked() || !named {
            self.save(&tab, move || self.start_job(&again, &what));
        } else {
            self.start_job(&tab, &what);
        }
    }

    /// Gives a new job its number, and the one that it takes the place of, which its thread has to
    /// end with [`stop_old`].
    pub fn begin_job(self, source: &Path, builds: bool) -> (u64, Job, Stopper) {
        let jobs = self.jobs;
        let old = jobs.job.get_untracked();
        let id = jobs.id.get_untracked() + 1;
        jobs.id.set(id);
        jobs.source.set(Some(source.into()));
        if builds {
            self.set_problems(Vec::new(), true);
            jobs.build_log.set(Vec::new());
        }
        jobs.follow.set(true);
        jobs.show_output("");
        jobs.output_cut.set(false);
        self.clear_debug();
        self.stress.stopped();
        let stopper = Stopper::default();
        jobs.job.set(Job::Building(stopper.clone()));
        jobs.status.set(Status::Building);
        (id, old, stopper)
    }

    fn start_job(self, tab: &Tab, what: &What) {
        let Some(source) = tab.path.get_untracked() else { return };
        let language = tab.language();
        if language == Language::Other {
            self.say(self.t(texts::CANT_RUN_TITLE).into(), self.t(texts::CANT_RUN_BODY).into());
            return;
        }
        let jobs = self.jobs;
        let (id, old, stopper) = self.begin_job(&source, *what != What::RunLast);
        let work = self.work(tab, what);
        match what {
            What::Build | What::Rebuild => self.show_build(Panel::BuildLog),
            What::Run | What::Debug { .. } if language == Language::Cpp => {
                Timer::after(BUILD_SHOWS, move || {
                    let builds = matches!(jobs.status.get_untracked(), Status::Building);
                    if builds && jobs.id.get_untracked() == id {
                        self.show_build(Panel::BuildLog);
                    }
                });
            }
            _ => {}
        }
        let again = *what == What::Rebuild;

        let (settings, debugger) =
            self.settings.with_untracked(|s| (s.compiler.clone(), s.debugger.clone()));
        let tools = self.tools.get_untracked();
        let cache = self.folders().cache;
        let window = self.settings.with_untracked(|s| s.environment.console_window);
        let sender = self.sender();
        std::thread::spawn(move || {
            let send = |message| {
                let _ = sender.send(Message::Job(id, message));
            };
            stop_old(old);
            console::close(&cache);
            let debugs = matches!(work, Work::Debug(_));
            let runs = matches!(work, Work::Run | Work::RunLast);
            let mut first = true;
            let task = if language == Language::Python {
                let python = tools.and_then(|tools| tools.python).or_else(toolchain::python);
                match python {
                    Some(_) if matches!(work, Work::Build) => return send(JobMessage::Stopped),
                    Some(python) => run::python_task(&python, &source),
                    None => return send(JobMessage::NoPython),
                }
            } else if matches!(work, Work::RunLast) {
                let Some(program) = compile::last_program(&source, &cache) else {
                    return send(JobMessage::NotBuilt);
                };
                let compiler = tools.and_then(|tools| tools.compiler);
                cpp_task(program, compiler.as_ref(), &source)
            } else {
                // Not from the settings again: the person may have just installed one.
                let compiler = tools
                    .and_then(|tools| tools.compiler)
                    .or_else(|| toolchain::compiler(settings.compiler.as_deref()));
                let Some(compiler) = compiler else {
                    return send(JobMessage::NoCompiler);
                };
                if again {
                    compile::forget(&source, &cache);
                }
                let build = if debugs { compile::build_for_debugger } else { compile::build };
                let built = match build(&settings, &compiler, &source, &cache, &stopper) {
                    Ok(built) => built,
                    Err(_) if stopper.is_stopped() => return send(JobMessage::Stopped),
                    Err(error) => return send(JobMessage::Failed(error.to_string())),
                };
                first = !built.reused;
                let program = built.program.clone().filter(|_| !matches!(work, Work::Build));
                let family = compiler.family;
                send(JobMessage::Built { built, compiler: family, will_run: program.is_some() });
                let Some(program) = program else { return };
                if let Work::Debug(plan) = work {
                    let Some(tool) = toolchain::debugger(&compiler, debugger.as_deref()) else {
                        return send(JobMessage::NoDebugger);
                    };
                    return match plan.task(tool, program, &compiler, &source, &cache) {
                        Ok(task) => start_debugger(task, id, &stopper, &sender),
                        Err(error) => send(JobMessage::Failed(error.to_string())),
                    };
                }
                cpp_task(program, Some(&compiler), &source)
            };
            // Stopped between compiling and starting.
            if stopper.is_stopped() {
                return send(JobMessage::Stopped);
            }
            if let Work::Test { tests, names, limit } = work {
                let (mut passed, mut judged) = (0, 0);
                for (test, sample) in tests {
                    send(JobMessage::TestStarted(test));
                    let names = names.as_ref();
                    let outcome =
                        samples::run(&task, &sample, names, limit, first, &cache, &stopper);
                    first = false;
                    passed += usize::from(outcome.verdict == Verdict::Passed);
                    judged += usize::from(outcome.verdict != Verdict::Ran);
                    send(JobMessage::TestDone(test, outcome));
                    if stopper.is_stopped() {
                        return send(JobMessage::Stopped);
                    }
                }
                return send(JobMessage::Tested(passed, judged));
            }
            // Where no terminal program is found, the panel runs it.
            if window && runs && console::open(&task, &cache).is_ok() {
                return send(JobMessage::Opened);
            }
            let events = sender.clone();
            match run::start(&task, move |event| {
                let _ = events.send(Message::Job(id, JobMessage::Event(event)));
            }) {
                Ok(running) => {
                    if stopper.is_stopped() {
                        running.stop();
                    }
                    send(JobMessage::Started(running));
                }
                Err(error) => send(JobMessage::Failed(error.to_string())),
            }
        });
    }

    /// Everything that the thread of a job needs to know from the window.
    fn work(self, tab: &Tab, what: &What) -> Work {
        let names = tab.tests.files().filter(FileNames::are_valid);
        match what {
            What::Run => Work::Run,
            What::RunLast => Work::RunLast,
            What::Build | What::Rebuild => Work::Build,
            What::Test(only) => {
                let all = tab.tests.list.get_untracked();
                let chosen = all.into_iter().filter(|test| only.is_none_or(|id| id == test.id));
                let tests = chosen
                    .map(|test| {
                        test.state.set(State::Waiting);
                        (test.id, test.sample())
                    })
                    .collect();
                let limit = self.settings.with_untracked(Settings::time_limit);
                Work::Test { tests, names, limit }
            }
            What::Debug { at_start, to } => {
                let breakpoints = crate::debug::lines(tab);
                let test = tab.tests.opened().filter(|_| self.tests.get_untracked());
                self.debug.typed.set(test.is_none());
                Work::Debug(Plan {
                    sample: test.map(Test::sample),
                    names,
                    stop_at_main: *at_start || (breakpoints.is_empty() && to.is_none()),
                    breakpoints,
                    run_to: *to,
                    watches: self.debug.watches.get_untracked(),
                    code: tab.text().to_string(),
                    options: self.settings.with_untracked(|s| s.debugging.clone()),
                })
            }
        }
    }

    pub fn job_message(self, id: u64, message: JobMessage) {
        let jobs = self.jobs;
        if id != jobs.id.get_untracked() {
            // Its program must not live on where nobody can stop it.
            if let JobMessage::Started(running) | JobMessage::Debugging(running, _) = message {
                std::thread::spawn(move || running.stop());
            }
            return;
        }
        let ended = |status| {
            jobs.job.set(Job::None);
            jobs.status.set(status);
            self.stress.stopped();
        };
        match message {
            JobMessage::NoCompiler => {
                ended(Status::None);
                self.offer_compiler();
            }
            JobMessage::NoPython => {
                ended(Status::None);
                self.ask(Dialog {
                    title: self.t(texts::NO_PYTHON_TITLE).into(),
                    body: self.t(texts::NO_PYTHON_BODY).into(),
                    choices: vec![
                        (
                            texts::DOWNLOAD,
                            Rc::new(|| {
                                let _ = process::open_page("https://www.python.org/downloads/");
                            }),
                        ),
                        (texts::CANCEL, Rc::new(|| {})),
                    ],
                });
            }
            JobMessage::Opened => ended(Status::None),
            JobMessage::NotBuilt => {
                ended(Status::None);
                self.ask(Dialog {
                    title: self.t(texts::NOT_BUILT_TITLE).into(),
                    body: self.t(texts::NOT_BUILT_BODY).into(),
                    choices: vec![
                        (texts::M_BUILD_RUN, Rc::new(move || self.launch(What::Run))),
                        (texts::CANCEL, Rc::new(|| {})),
                    ],
                });
            }
            JobMessage::Built { built, compiler, will_run } => {
                let failed = built.program.is_none();
                // Its errors are behind the dialog.
                if failed && matches!(self.overlay.get_untracked(), Some(Overlay::Stress)) {
                    self.close_overlay();
                }
                let source = jobs.source.get_untracked().unwrap_or_default();
                let name = source.file_name().unwrap_or_default().to_string_lossy();
                let logging = self.settings.with_untracked(|s| s.compiler.logging);
                let name_now = compiler_name(compiler);
                jobs.build_log.set(build_log::lines(&built, &name, name_now, logging));
                // An error that could not be read is only in the log.
                if failed && built.diagnostics.iter().any(|d| d.severity == Severity::Error) {
                    self.show_build(Panel::Messages);
                } else if failed || !will_run {
                    self.show_build(Panel::BuildLog);
                }
                self.set_problems(built.diagnostics, compiler == Family::Gcc);
                if failed {
                    self.forget_waiting_tests();
                    self.go_to_first_error();
                }
                if !will_run {
                    ended(if failed { Status::BuildFailed } else { Status::None });
                }
            }
            JobMessage::Stopped => {
                self.forget_waiting_tests();
                ended(Status::None);
            }
            JobMessage::TestStarted(id) => {
                jobs.status.set(Status::Testing);
                // One that was changed since then stays as it is.
                if let Some(test) = self.find_test(id)
                    && test.state.get_untracked() == State::Waiting
                {
                    test.state.set(State::Running);
                }
            }
            JobMessage::TestDone(id, outcome) => {
                if let Some(test) = self.find_test(id)
                    && test.state.get_untracked() == State::Running
                {
                    test.state.set(State::Done(Rc::new(outcome)));
                }
            }
            JobMessage::Tested(passed, judged) => {
                ended(Status::Tested(passed, judged));
                self.open_bad_test();
            }
            JobMessage::Source(source) => jobs.source.set(Some(source)),
            JobMessage::Stressing(test, all) => {
                jobs.status.set(Status::Stressing(test, all));
                self.stress.state.set(crate::stress::State::Testing(test, all));
            }
            JobMessage::Stressed(found) => {
                ended(Status::None);
                self.stress_found(found);
            }
            JobMessage::NoDebugger => {
                ended(Status::None);
                let chosen = self.settings.with_untracked(|s| s.debugger.is_some());
                let body = if chosen {
                    texts::NO_DEBUGGER_CHOSEN
                } else if cfg!(target_os = "macos") {
                    texts::NO_DEBUGGER_APPLE
                } else {
                    texts::NO_DEBUGGER_BODY
                };
                let settings: Rc<dyn Fn()> = Rc::new(move || self.open_settings(Section::Debugger));
                self.ask(Dialog {
                    title: self.t(texts::NO_DEBUGGER_TITLE).into(),
                    body: self.t(body).into(),
                    choices: vec![(texts::SETTINGS, settings), (texts::CANCEL, Rc::new(|| {}))],
                });
            }
            JobMessage::Debugging(running, debugger) => {
                // A short program may have ended before this message.
                if matches!(jobs.job.get_untracked(), Job::Building(_)) {
                    jobs.job.set(Job::Debugging(running, debugger));
                    jobs.status.set(Status::Running);
                    self.show_panel(Panel::Program);
                    if self.debug.typed.get_untracked() {
                        self.focus_output();
                    }
                } else if let Status::Ended(ending, took) = jobs.status.get_untracked() {
                    self.show_ended(&running, ending, took);
                }
            }
            JobMessage::Debug(event) => self.debug_event(event),
            JobMessage::Failed(error) => {
                self.forget_waiting_tests();
                ended(Status::None);
                self.say(self.t(texts::START_FAILED).into(), error);
            }
            JobMessage::Started(running) => {
                self.show_panel(Panel::Program);
                // A short program may have ended before this message.
                if let Status::Ended(ending, took) = jobs.status.get_untracked() {
                    self.show_ended(&running, ending, took);
                } else {
                    jobs.job.set(Job::Running(running.clone()));
                    jobs.status.set(Status::Running);
                    self.focus_output();
                    self.show_terminal(&running);
                }
            }
            JobMessage::Event(Event::Output) => self.new_output(),
            JobMessage::Event(Event::Ended(ending, took)) => self.job_ended(ending, took),
        }
    }

    pub fn new_output(self) {
        if let Some(running) = self.jobs.running()
            && self.jobs.follow.get_untracked()
        {
            self.show_terminal(&running);
        }
    }

    /// The program is gone.
    pub fn job_ended(self, ending: Ending, took: Duration) {
        let jobs = self.jobs;
        let running = jobs.running();
        jobs.job.set(Job::None);
        jobs.status.set(Status::Ended(ending, took));
        // Else it ended so soon that the message with its output is still to come.
        if let Some(running) = running {
            self.show_ended(&running, ending, took);
        }
        // It may have written files.
        self.refresh_rows();
        self.leave_output();
    }

    /// Everything that a program printed, and how it ended.
    fn show_ended(self, running: &Running, ending: Ending, took: Duration) {
        self.show_terminal(running);
        let output = self.jobs.output.get_untracked().text().to_string();
        let source = self.jobs.source.get_untracked();
        if ending != Ending::Stopped
            && let Some(source) = source.filter(|path| Language::of(path) == Language::Python)
        {
            let error = diagnostics::python(&output, &source);
            self.set_problems(error.into_iter().collect(), true);
        }
        if let Some(last) = build_log::returned(ending, took) {
            let output = output.trim_end();
            let space = if output.is_empty() { "" } else { "\n\n" };
            self.jobs.show_output(&format!("{output}{space}{last}"));
        }
    }

    /// The numbers of tests are only unique in one file.
    fn tested_tab(self) -> Option<Tab> {
        self.tabs.with_untracked(|tabs| tabs.iter().find(|tab| self.jobs.is_source(tab)).cloned())
    }

    fn find_test(self, id: u64) -> Option<Test> {
        self.tested_tab()?.tests.find(id)
    }

    /// The tests that a stopped job did not come to.
    fn forget_waiting_tests(self) {
        let Some(tab) = self.tested_tab() else { return };
        for test in tab.tests.list.get_untracked() {
            if matches!(test.state.get_untracked(), State::Waiting | State::Running) {
                test.state.set(State::New);
            }
        }
    }

    /// Shows the first test that went wrong, unless the one that is open did.
    fn open_bad_test(self) {
        let Some(tab) = self.tested_tab() else { return };
        let is_bad = |test: &Test| {
            test.state.with_untracked(|state| {
                matches!(state, State::Done(outcome) if crate::samples::is_bad(&outcome.verdict))
            })
        };
        if tab.tests.opened().is_some_and(|test| is_bad(&test)) {
            return;
        }
        if let Some(test) = tab.tests.list.get_untracked().iter().find(|test| is_bad(test)) {
            tab.tests.open.set(Some(test.id));
        }
    }

    /// The person wants to look at what is in view now.
    pub fn hold_output(self) {
        self.jobs.settling.set(0);
        self.jobs.follow.set(false);
    }

    /// The person scrolled or clicked: having the end in view means following it. A wheel's scroll
    /// glides there, so this looks for half a second.
    pub fn output_moved(self) {
        let runs = self.jobs.settling.get_untracked() > 0;
        self.jobs.settling.set(16);
        if !runs {
            self.look_for_end();
        }
    }

    fn look_for_end(self) {
        Timer::after(Duration::from_millis(30), move || {
            let left = self.jobs.settling.get_untracked();
            if left == 0 {
                return;
            }
            if self.jobs.is_at_end() {
                self.jobs.settling.set(0);
                self.follow_output();
            } else {
                self.jobs.settling.set(left - 1);
                self.look_for_end();
            }
        });
    }

    pub fn follow_output(self) {
        if !self.jobs.follow.get_untracked() {
            self.jobs.follow.set(true);
            if let Some(running) = self.jobs.running() {
                self.show_terminal(&running);
            }
        }
    }

    fn show_terminal(self, running: &Running) {
        let (text, cut) = {
            let terminal = running.terminal.lock().unwrap();
            let lines: Vec<String> = terminal.lines().collect();
            (lines.join("\n"), terminal.is_cut())
        };
        self.jobs.show_output(&text);
        if self.jobs.output_cut.get_untracked() != cut {
            self.jobs.output_cut.set(cut);
        }
    }

    /// A key was pressed in the Output panel.
    pub fn typed_to_program(self) {
        self.jobs.last_key.set(Some(Instant::now()));
    }

    /// Gives the keyboard back to the code after a program, but not while the person still types to
    /// it: the rest of that would change the code.
    fn leave_output(self) {
        const PAUSE: Duration = Duration::from_secs(1);
        let since = self.jobs.last_key.get_untracked().map(|key| key.elapsed());
        match since.and_then(|since| PAUSE.checked_sub(since)) {
            Some(left) if !left.is_zero() => {
                Timer::after(left, move || {
                    if !self.jobs.is_busy() {
                        self.leave_output();
                    }
                });
            }
            _ => self.focus_editor(),
        }
    }

    /// Gives the keyboard to the program.
    pub fn focus_output(self) {
        Timer::next_frame(move || {
            let editor = self.jobs.output_editor.get_untracked();
            if self.jobs.running().is_some()
                && let Some(id) = editor.and_then(|editor| editor.editor_view_id.get_untracked())
            {
                id.request_focus();
            }
        });
    }

    fn offer_compiler(self) {
        let install = cfg!(target_os = "macos")
            && self.settings.with_untracked(|s| s.compiler.compiler.is_none());
        let settings = (
            texts::SETTINGS,
            Rc::new(move || self.open_settings(Section::Toolchain)) as Rc<dyn Fn()>,
        );
        let tools: (_, Rc<dyn Fn()>) = (
            texts::INSTALL,
            Rc::new(|| {
                std::thread::spawn(toolchain::install_apple_tools);
            }),
        );
        self.ask(Dialog {
            title: self.t(texts::NO_COMPILER_TITLE).into(),
            body: self
                .t(if install { texts::NO_COMPILER_APPLE } else { texts::NO_COMPILER_BODY })
                .into(),
            choices: vec![if install { tools } else { settings }, (texts::CANCEL, Rc::new(|| {}))],
        });
    }

    /// Lists `diagnostics` and marks them in the file they are about.
    fn set_problems(self, diagnostics: Vec<Diagnostic>, gcc: bool) {
        self.jobs.problem.set(None);
        for tab in self.tabs.get_untracked() {
            tab.mark(|marks| marks.problems.clear());
        }
        let Some(source) = self.jobs.source.get_untracked() else { return };
        let folder = source.parent().unwrap_or(Path::new("."));
        let problems: Vec<Problem> = diagnostics
            .into_iter()
            .map(|diagnostic| {
                // The compiler was given the name alone, from the file's own folder.
                let path = if diagnostic.file.is_empty() || diagnostic.is_in(&source) {
                    source.clone()
                } else {
                    folder.join(&diagnostic.file)
                };
                Problem { path, diagnostic }
            })
            .collect();
        self.jobs.problems.set(problems);
        self.jobs.gcc.set(gcc);
        self.tabs.get_untracked().iter().for_each(|tab| self.mark_problems(tab));
    }

    /// Marks the places of the problems in `tab`, also when its file is opened later.
    pub fn mark_problems(self, tab: &Tab) {
        let Some(path) = tab.path.get_untracked() else { return };
        let (text, gcc) = (tab.text(), self.jobs.gcc.get_untracked());
        let marked = self.jobs.problems.with_untracked(|problems| {
            let here = problems.iter().enumerate();
            here.filter(|(_, problem)| problem.path == path && problem.diagnostic.line > 0)
                .map(|(i, problem)| {
                    (i, place(&text, &problem.diagnostic, gcc), problem.diagnostic.severity)
                })
                .collect()
        });
        tab.mark(|marks| marks.problems = marked);
    }

    /// The logs come up by themselves, unless the student wants to open them.
    fn show_build(self, panel: Panel) {
        if self.settings.with_untracked(|s| s.environment.show_logs) {
            self.show_panel(panel);
        } else {
            self.panel.set(panel);
        }
    }

    fn go_to_first_error(self) {
        if self.settings.with_untracked(|s| s.environment.focus_error) {
            let is_error = |problem: &Problem| {
                problem.diagnostic.severity == Severity::Error && problem.diagnostic.line > 0
            };
            let first = self.jobs.problems.with_untracked(|all| all.iter().position(is_error));
            if let Some(first) = first {
                self.go_to_problem(first);
            }
        }
    }

    /// Goes to the next problem that has a place, or the one before, and around the end.
    pub fn step_error(self, forward: bool) {
        let at: Vec<usize> = self.jobs.problems.with_untracked(|all| {
            let has_place = |(_, problem): &(usize, &Problem)| problem.diagnostic.line > 0;
            all.iter().enumerate().filter(has_place).map(|(i, _)| i).collect()
        });
        let now = self.jobs.problem.get_untracked();
        let next = match (now, forward) {
            (Some(now), true) => at.iter().find(|i| **i > now).or(at.first()),
            (Some(now), false) => at.iter().rev().find(|i| **i < now).or(at.last()),
            (None, true) => at.first(),
            (None, false) => at.last(),
        };
        if let Some(next) = next {
            self.show_panel(Panel::Messages);
            self.go_to_problem(*next);
        }
    }

    /// Shows the place of a problem, also after the lines above it changed.
    pub fn go_to_problem(self, index: usize) {
        let Some(problem) = self.jobs.problems.with_untracked(|all| all.get(index).cloned()) else {
            return;
        };
        if problem.diagnostic.line == 0 {
            return;
        }
        self.jobs.problem.set(Some(index));
        let Some(tab) = self.open(&problem.path) else { return };
        let marked = tab
            .marks
            .borrow()
            .problems
            .iter()
            .find(|(i, ..)| *i == index)
            .map(|(_, range, _)| range.start);
        match marked {
            Some(at) => {
                tab.select(at..at);
                self.activate(tab.id);
            }
            None => self.go_to(&tab, problem.diagnostic.line - 1, 0),
        }
    }
}

/// As Code::Blocks calls it.
pub fn compiler_name(family: Family) -> &'static str {
    match family {
        Family::Gcc => "GNU GCC Compiler",
        Family::Clang => "Clang",
    }
}

/// The word at a problem, or its line when there is no column.
fn place(text: &Rope, diagnostic: &Diagnostic, gcc: bool) -> std::ops::Range<usize> {
    let range = TabData::line_range(text, diagnostic.line - 1);
    let line = text.slice_to_cow(range.clone());
    if diagnostic.column == 0 {
        let start = line.len() - line.trim_start().len();
        return range.start + start..range.end;
    }
    let start = column_to_byte(&line, diagnostic.column, gcc);
    let rest = &line[start..];
    let word = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
    let length = if word > 0 { word } else { rest.chars().next().map_or(0, char::len_utf8) };
    range.start + start..range.start + start + length
}

/// A [`What`] with what it needs.
enum Work {
    Run,
    RunLast,
    Build,
    Test { tests: Vec<(u64, Sample)>, names: Option<FileNames>, limit: Duration },
    Debug(Plan),
}

struct Plan {
    /// `None` when the input is typed.
    sample: Option<Sample>,
    names: Option<FileNames>,
    breakpoints: BTreeSet<usize>,
    stop_at_main: bool,
    run_to: Option<usize>,
    watches: Vec<String>,
    code: String,
    options: Debugging,
}

impl Plan {
    fn task(
        self,
        tool: DebugTool,
        program: PathBuf,
        compiler: &Compiler,
        source: &Path,
        cache: &Path,
    ) -> io::Result<debug::Task> {
        let mut task = debug::Task {
            tool,
            program,
            folder: source.parent().unwrap_or(Path::new(".")).into(),
            libraries: compiler.path.parent().map(Path::to_path_buf),
            input: None,
            output_file: None,
            temporary: None,
            breakpoints: self.breakpoints,
            stop_at_main: self.stop_at_main,
            run_to: self.run_to,
            watches: self.watches,
            code: self.code,
            options: self.options,
            cache: cache.into(),
        };
        if let Some(sample) = self.sample {
            let folder = TemporaryFolder::new(cache)?;
            samples::lay_out(folder.path(), &sample, self.names.as_ref())?;
            task.folder = folder.path().into();
            task.temporary = Some(folder);
            task.output_file = self.names.as_ref().map(|names| task.folder.join(&names.output));
            let typed = if self.names.is_some() { "" } else { &sample.input };
            task.input = Some(samples::with_line_end(typed));
        }
        Ok(task)
    }
}

fn start_debugger(task: debug::Task, id: u64, stopper: &Stopper, sender: &Sender<Message>) {
    let send = |message| {
        let _ = sender.send(Message::Job(id, message));
    };
    let events = sender.clone();
    match debug::start(task, move |event| {
        let _ = events.send(Message::Job(id, JobMessage::Debug(event)));
    }) {
        Ok((running, debugger)) => {
            if stopper.is_stopped() {
                running.stop();
            }
            send(JobMessage::Debugging(running, debugger));
        }
        Err(error) => send(JobMessage::Failed(error.to_string())),
    }
}

/// The old program may hold the file that is about to be written.
pub fn stop_old(old: Job) {
    match old {
        Job::None => {}
        Job::Building(stopper) => stopper.stop(),
        Job::Running(running) | Job::Debugging(running, _) => running.stop_and_wait(),
    }
}

pub fn cpp_task(program: PathBuf, compiler: Option<&Compiler>, source: &Path) -> Task {
    Task {
        program,
        arguments: Vec::new(),
        folder: source.parent().unwrap_or(Path::new(".")).into(),
        libraries: compiler.and_then(|c| c.path.parent()).map(Path::to_path_buf),
    }
}
