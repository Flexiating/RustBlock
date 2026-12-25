//! Compiling and running the open file, one job at a time.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use floem::prelude::*;
use floem::views::editor::Editor;
use floem::views::editor::core::xi_rope::Rope;
use rustblock_core::compile::{self, Built, Stopper};
use rustblock_core::diagnostics::{self, Diagnostic, Severity, column_to_byte};
use rustblock_core::run::{self, Ending, Event, Running, Task};
use rustblock_core::toolchain::{self, Compiler, Family, Python};
use rustblock_core::{Language, process};

use crate::app::{App, Dialog, Message, Panel};
use crate::output::OutputText;
use crate::tab::{Tab, TabData};
use crate::texts;

#[derive(Clone)]
pub enum Job {
    None,
    Building(Stopper),
    Running(Running),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    None,
    Building,
    Running,
    Built,
    BuildFailed,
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
    Built { built: Built, gcc: bool, will_run: bool },
    Stopped,
    Failed(String),
    Started(Running),
    Event(Event),
}

#[derive(Clone, Copy)]
pub struct Jobs {
    pub job: RwSignal<Job>,
    pub status: RwSignal<Status>,
    pub problems: RwSignal<Vec<Problem>>,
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
            Job::Running(running) => Some(running.clone()),
            _ => None,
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
            Job::Running(running) => {
                std::thread::spawn(move || running.stop());
            }
        }
    }

    /// Saves and compiles the open file, and runs it if `then_run`.
    pub fn build(self, then_run: bool) {
        let Some(tab) = self.active_tab() else { return };
        let again = tab.clone();
        if tab.dirty.get_untracked() || tab.path.with_untracked(Option::is_none) {
            self.save(&tab, move || self.start_job(&again, then_run));
        } else {
            self.start_job(&tab, then_run);
        }
    }

    fn start_job(self, tab: &Tab, then_run: bool) {
        let Some(source) = tab.path.get_untracked() else { return };
        let language = tab.language();
        if language == Language::Other {
            self.say(self.t(texts::CANT_RUN_TITLE).into(), self.t(texts::CANT_RUN_BODY).into());
            return;
        }
        let jobs = self.jobs;
        let old = jobs.job.get_untracked();
        let id = jobs.id.get_untracked() + 1;
        jobs.id.set(id);
        jobs.source.set(Some(source.clone()));
        self.set_problems(Vec::new(), true);
        jobs.follow.set(true);
        jobs.show_output("");
        jobs.output_cut.set(false);
        let stopper = Stopper::default();
        jobs.job.set(Job::Building(stopper.clone()));
        jobs.status.set(Status::Building);
        if then_run {
            self.panel.set(Some(Panel::Output));
        }

        let settings = self.settings.with_untracked(|s| s.compiler.clone());
        let tools = self.tools.get_untracked();
        let cache = self.folders().cache;
        let sender = self.sender();
        std::thread::spawn(move || {
            let send = |message| {
                let _ = sender.send(Message::Job(id, message));
            };
            // The old program may hold the file that is about to be written.
            match old {
                Job::None => {}
                Job::Building(stopper) => stopper.stop(),
                Job::Running(running) => running.stop_and_wait(),
            }
            let task = if language == Language::Python {
                let python = tools.and_then(|tools| tools.python).or_else(toolchain::python);
                match python {
                    Some(python) if then_run => python_task(&python, &source),
                    Some(_) => return send(JobMessage::Stopped),
                    None => return send(JobMessage::NoPython),
                }
            } else {
                // Not from the settings again: the person may have just installed one.
                let compiler = tools
                    .and_then(|tools| tools.compiler)
                    .or_else(|| toolchain::compiler(settings.compiler.as_deref()));
                let Some(compiler) = compiler else {
                    return send(JobMessage::NoCompiler);
                };
                let built = match compile::build(&settings, &compiler, &source, &cache, &stopper) {
                    Ok(built) => built,
                    Err(_) if stopper.is_stopped() => return send(JobMessage::Stopped),
                    Err(error) => return send(JobMessage::Failed(error.to_string())),
                };
                let program = built.program.clone().filter(|_| then_run);
                let gcc = compiler.family == Family::Gcc;
                send(JobMessage::Built { built, gcc, will_run: program.is_some() });
                let Some(program) = program else { return };
                cpp_task(program, &compiler, &source)
            };
            // Stopped between compiling and starting.
            if stopper.is_stopped() {
                return send(JobMessage::Stopped);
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

    pub fn job_message(self, id: u64, message: JobMessage) {
        let jobs = self.jobs;
        if id != jobs.id.get_untracked() {
            // Its program must not live on where nobody can stop it.
            if let JobMessage::Started(running) = message {
                std::thread::spawn(move || running.stop());
            }
            return;
        }
        let ended = |status| {
            jobs.job.set(Job::None);
            jobs.status.set(status);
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
            JobMessage::Built { built, gcc, will_run } => {
                let failed = built.program.is_none();
                // Without an error that could be read, show everything the compiler said.
                if failed && !built.diagnostics.iter().any(|d| d.severity == Severity::Error) {
                    jobs.show_output(built.log.trim_end());
                    self.panel.set(Some(Panel::Output));
                } else if failed || !will_run {
                    self.panel.set(Some(Panel::Problems));
                }
                self.set_problems(built.diagnostics, gcc);
                if !will_run {
                    ended(if failed { Status::BuildFailed } else { Status::Built });
                }
            }
            JobMessage::Stopped => ended(Status::None),
            JobMessage::Failed(error) => {
                ended(Status::None);
                self.say(self.t(texts::START_FAILED).into(), error);
            }
            JobMessage::Started(running) => {
                // A short program may have ended before this message.
                if !matches!(jobs.status.get_untracked(), Status::Ended(..)) {
                    jobs.job.set(Job::Running(running.clone()));
                    jobs.status.set(Status::Running);
                    self.focus_output();
                }
                self.show_terminal(&running);
            }
            JobMessage::Event(Event::Output) => {
                if let Some(running) = jobs.running()
                    && jobs.follow.get_untracked()
                {
                    self.show_terminal(&running);
                }
            }
            JobMessage::Event(Event::Ended(ending, took)) => {
                if let Some(running) = jobs.running() {
                    self.show_terminal(&running);
                }
                ended(Status::Ended(ending, took));
                let source = jobs.source.get_untracked();
                if ending != Ending::Stopped
                    && let Some(source) =
                        source.filter(|path| Language::of(path) == Language::Python)
                {
                    let output = jobs.output.get_untracked().text().to_string();
                    let error = diagnostics::python(&output, &source);
                    self.set_problems(error.into_iter().collect(), true);
                }
                // It may have written files.
                self.refresh_rows();
                self.leave_output();
            }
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
            Rc::new(move || self.overlay.set(Some(crate::app::Overlay::Settings))) as Rc<dyn Fn()>,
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
        for tab in self.tabs.get_untracked() {
            let Some(path) = tab.path.get_untracked() else { continue };
            let text = tab.text();
            tab.mark(|marks| {
                marks.problems = problems
                    .iter()
                    .enumerate()
                    .filter(|(_, problem)| problem.path == path && problem.diagnostic.line > 0)
                    .map(|(i, problem)| {
                        (i, place(&text, &problem.diagnostic, gcc), problem.diagnostic.severity)
                    })
                    .collect();
            });
        }
        self.jobs.problems.set(problems);
    }

    /// Shows the place of a problem, also after the lines above it changed.
    pub fn go_to_problem(self, index: usize) {
        let Some(problem) = self.jobs.problems.with_untracked(|all| all.get(index).cloned()) else {
            return;
        };
        if problem.diagnostic.line == 0 {
            return;
        }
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

fn python_task(python: &Python, source: &Path) -> Task {
    run::python_task(python, source)
}

fn cpp_task(program: PathBuf, compiler: &Compiler, source: &Path) -> Task {
    Task {
        program,
        arguments: Vec::new(),
        folder: source.parent().unwrap_or(Path::new(".")).into(),
        libraries: compiler.path.parent().map(Path::to_path_buf),
    }
}
