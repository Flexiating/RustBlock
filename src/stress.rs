//! The stress test: random tests on which the open program has to say the same as a slow one that is
//! surely right. `rustblock_core::stress` runs them.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use floem::prelude::*;
use rustblock_core::compile;
use rustblock_core::process;
use rustblock_core::run::{self, Task};
use rustblock_core::samples::{FileNames, Partners, Sample};
use rustblock_core::settings::Settings;
use rustblock_core::snippets;
use rustblock_core::stress::{self, Finding, Programs, TESTS, USUAL_TESTS};
use rustblock_core::toolchain;
use rustblock_core::{Language, console};

use crate::app::{App, Message, Overlay};
use crate::jobs::{JobMessage, Status, cpp_task, stop_old};
use crate::texts::{self, Text};

/// The window hears of a test this often at most.
const TELL: Duration = Duration::from_millis(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Partner {
    Generator,
    Brute,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    None,
    /// Something is missing before it can start.
    Missing(Text),
    Building,
    /// The test that runs, and how many there will be.
    Testing(u32, u32),
    Done(Rc<Finding>),
}

#[derive(Clone, Copy)]
pub struct Stress {
    /// The program that is checked.
    pub checked: RwSignal<Option<PathBuf>>,
    pub generator: RwSignal<Option<PathBuf>>,
    pub brute: RwSignal<Option<PathBuf>>,
    /// How many tests, as it is typed.
    pub tests: RwSignal<String>,
    pub state: RwSignal<State>,
}

impl Stress {
    pub fn new() -> Self {
        Self {
            checked: RwSignal::new(None),
            generator: RwSignal::new(None),
            brute: RwSignal::new(None),
            tests: RwSignal::new(USUAL_TESTS.to_string()),
            state: RwSignal::new(State::None),
        }
    }

    pub fn of(self, partner: Partner) -> RwSignal<Option<PathBuf>> {
        match partner {
            Partner::Generator => self.generator,
            Partner::Brute => self.brute,
        }
    }

    pub fn is_running(self) -> bool {
        self.state.with(|state| matches!(state, State::Building | State::Testing(..)))
    }

    /// Another job took over, or it was stopped.
    pub fn stopped(self) {
        if Effect::untrack(|| self.is_running()) {
            self.state.set(State::None);
        }
    }

    /// How many tests were asked for, if that many can be.
    pub fn count(text: &str) -> Option<u32> {
        text.trim().parse().ok().filter(|count| TESTS.contains(count))
    }

    fn partners(self) -> Partners {
        Partners {
            generator: self.generator.get_untracked(),
            brute: self.brute.get_untracked(),
            tests: Self::count(&self.tests.get_untracked()).unwrap_or(USUAL_TESTS),
        }
    }
}

impl Partner {
    /// The file that RustBlock makes for `source`.
    pub fn new_name(self, source: &Path) -> PathBuf {
        let (generator, brute) = stress::new_names(source);
        match self {
            Self::Generator => generator,
            Self::Brute => brute,
        }
    }
}

impl App {
    /// Opens the dialog for the file in front.
    pub fn show_stress(self) {
        let stress = self.stress;
        let Some(tab) = self.active_tab() else { return };
        if tab.language() == Language::Other {
            self.say(self.t(texts::CANT_RUN_TITLE).into(), self.t(texts::CANT_RUN_BODY).into());
            return;
        }
        let Some(path) = tab.path.get_untracked() else {
            // The others have to lie beside it.
            self.save_as(&tab, move || self.show_stress());
            return;
        };
        // From the generator or the slow program, it goes on with the program they belong to.
        let known = [stress.generator, stress.brute, stress.checked];
        let known = stress.checked.with_untracked(Option::is_some)
            && known.iter().any(|one| one.with_untracked(|one| one.as_ref() == Some(&path)));
        if !known && !Effect::untrack(|| stress.is_running()) {
            let guess = stress::guess(&path);
            let kept = tab.tests.partners.borrow().clone().unwrap_or_default();
            let there = |path: &PathBuf| path.is_file();
            stress.generator.set(kept.generator.filter(there).or(guess.generator));
            stress.brute.set(kept.brute.filter(there).or(guess.brute));
            let count = if kept.tests == 0 { USUAL_TESTS } else { kept.tests };
            stress.tests.set(count.to_string());
            stress.checked.set(Some(path));
            stress.state.set(State::None);
        }
        self.overlay.set(Some(Overlay::Stress));
    }

    /// Makes the file of a partner beside the program and opens it, to be written.
    pub fn new_partner(self, partner: Partner) {
        let stress = self.stress;
        let Some(source) = stress.checked.get_untracked() else { return };
        let path = partner.new_name(&source);
        let text = match partner {
            Partner::Generator => stress::generator([
                self.t(texts::GEN_RANDOM),
                self.t(texts::GEN_SEED),
                self.t(texts::GEN_SMALL),
                self.t(texts::GEN_TREE),
            ]),
            Partner::Brute => self
                .settings
                .with_untracked(|s| {
                    Some(s.default_code.cpp.clone()).filter(|t| !t.trim().is_empty())
                })
                .unwrap_or_else(|| snippets::MAIN.into()),
        };
        self.close_overlay();
        let crlf = self.settings.with_untracked(|s| s.editing.line_ends.is_crlf());
        let text = if crlf { text.replace('\n', "\r\n") } else { text };
        // One that is there already is only opened.
        let made = std::fs::File::create_new(&path)
            .and_then(|mut file| std::io::Write::write_all(&mut file, text.as_bytes()));
        if let Err(error) = made
            && error.kind() != std::io::ErrorKind::AlreadyExists
        {
            self.say(self.t(texts::START_FAILED).into(), error.to_string());
            return;
        }
        stress.of(partner).set(Some(path.clone()));
        self.keep_partners();
        self.open(&path);
        self.refresh_rows();
    }

    /// Remembers the partners with the tests of the program.
    pub fn keep_partners(self) {
        let checked = self.stress.checked.get_untracked();
        let tab = self.tabs.with_untracked(|tabs| {
            tabs.iter().find(|t| t.path.get_untracked() == checked).cloned()
        });
        if let Some(tab) = tab {
            *tab.tests.partners.borrow_mut() = Some(self.stress.partners());
            self.tests_changed(&tab);
        }
    }

    pub fn start_stress(self) {
        let stress = self.stress;
        let missing = |text| stress.state.set(State::Missing(text));
        let Some(checked) = stress.checked.get_untracked() else { return };
        let (Some(generator), Some(brute)) =
            (stress.generator.get_untracked(), stress.brute.get_untracked())
        else {
            return missing(texts::STRESS_MISSING);
        };
        let Some(count) = Stress::count(&stress.tests.get_untracked()) else { return };
        if checked == brute || checked == generator || brute == generator {
            return missing(texts::STRESS_SAME_FILE);
        }
        self.keep_partners();
        let sources = [generator, brute, checked];
        // What is typed counts, not what is on the disk. Each file may ask something.
        let unsaved = self.tabs.with_untracked(|tabs| {
            let is_one =
                |path: &Option<PathBuf>| path.as_ref().is_some_and(|p| sources.contains(p));
            tabs.iter()
                .find(|tab| tab.dirty.get_untracked() && tab.path.with_untracked(is_one))
                .cloned()
        });
        match unsaved {
            Some(tab) => self.save(&tab, move || self.start_stress()),
            None => self.run_stress(sources, count),
        }
    }

    fn run_stress(self, sources: [PathBuf; 3], count: u32) {
        let stress = self.stress;
        let names = self.stress_names(&sources[2]);
        let (id, old, stopper) = self.begin_job(&sources[2], true);
        stress.state.set(State::Building);
        let (settings, limit) =
            self.settings.with_untracked(|s| (s.compiler.clone(), Settings::time_limit(s)));
        let tools = self.tools.get_untracked().unwrap_or_default();
        let cache = self.folders().cache;
        let sender = self.sender();
        std::thread::spawn(move || {
            let send = |message| {
                let _ = sender.send(Message::Job(id, message));
            };
            stop_old(old);
            console::close(&cache);
            let compiler =
                tools.compiler.or_else(|| toolchain::compiler(settings.compiler.as_deref()));
            let mut tasks: Vec<Task> = Vec::new();
            for source in &sources {
                if stopper.is_stopped() {
                    return send(JobMessage::Stopped);
                }
                if Language::of(source) == Language::Python {
                    match tools.python.clone().or_else(toolchain::python) {
                        Some(python) => tasks.push(run::python_task(&python, source)),
                        None => return send(JobMessage::NoPython),
                    }
                    continue;
                }
                let Some(compiler) = &compiler else { return send(JobMessage::NoCompiler) };
                send(JobMessage::Source(source.clone()));
                let built = match compile::build(&settings, compiler, source, &cache, &stopper) {
                    Ok(built) => built,
                    Err(_) if stopper.is_stopped() => return send(JobMessage::Stopped),
                    Err(error) => return send(JobMessage::Failed(error.to_string())),
                };
                let program = built.program.clone();
                let will_run = program.is_some();
                send(JobMessage::Built { built, compiler: compiler.family, will_run });
                let Some(program) = program else { return };
                tasks.push(cpp_task(program, Some(compiler), source));
            }
            let Ok([generator, brute, checked]) = <[Task; 3]>::try_from(tasks) else { return };
            let programs = Programs { generator, brute, checked };
            let mut told: Option<Instant> = None;
            let found =
                stress::check(&programs, names.as_ref(), count, limit, &cache, &stopper, |test| {
                    if told.is_none_or(|at| at.elapsed() >= TELL) {
                        told = Some(Instant::now());
                        send(JobMessage::Stressing(test, count));
                    }
                });
            send(match found {
                Finding::Stopped => JobMessage::Stopped,
                found => JobMessage::Stressed(found),
            });
        });
    }

    /// The files that the program reads and writes, if it does.
    fn stress_names(self, checked: &Path) -> Option<FileNames> {
        let tab = self.tabs.with_untracked(|tabs| {
            let is_it = |path: &Option<PathBuf>| path.as_deref() == Some(checked);
            tabs.iter().find(|tab| tab.path.with_untracked(is_it)).cloned()
        });
        match tab {
            Some(tab) => tab.tests.files(),
            None => {
                let samples = rustblock_core::samples::Samples::load(checked);
                samples.use_files.then(|| samples.names.unwrap_or_else(|| FileNames::of(checked)))
            }
        }
        .filter(FileNames::are_valid)
    }

    pub fn stress_found(self, found: Finding) {
        let good = matches!(found, Finding::AllSame(_));
        self.stress.state.set(State::Done(Rc::new(found)));
        self.jobs.status.set(Status::Stressed(good));
    }

    /// Keeps the test on which the two were different, to run it again after a change.
    pub fn keep_found(self, sample: &Sample) {
        let Some(checked) = self.stress.checked.get_untracked() else { return };
        self.close_overlay();
        if let Some(tab) = self.open(&checked) {
            self.add_sample(&tab, sample);
        }
    }

    pub fn open_article(self) {
        let _ = process::open_page("https://wiki.vnoi.info/algo/skill/sinh-test-new");
    }
}
