//! The sample tests of an open file, and what came out when they ran.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use floem::prelude::*;
use rustblock_core::samples::{FileNames, Outcome, Partners, Sample, Samples, Verdict};

use crate::app::{App, Dialog};
use crate::tab::{Tab, TabId};
use crate::texts::{self, fill};

/// Tests are written this long after a change.
const SAVE_DELAY: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    New,
    Waiting,
    Running,
    Done(Rc<Outcome>),
}

#[derive(Clone, Copy)]
pub struct Test {
    pub id: u64,
    pub input: RwSignal<String>,
    pub answer: RwSignal<String>,
    pub state: RwSignal<State>,
}

impl Test {
    pub fn sample(self) -> Sample {
        Sample { input: self.input.get_untracked(), answer: self.answer.get_untracked() }
    }
}

/// Belongs to a tab, and its signals to the tab's scope.
pub struct Tests {
    scope: Scope,
    pub list: RwSignal<Vec<Test>>,
    /// The one whose texts are shown, which is also the one to debug with.
    pub open: RwSignal<Option<u64>>,
    pub use_files: RwSignal<bool>,
    pub input_name: RwSignal<String>,
    pub output_name: RwSignal<String>,
    /// The programs of the last stress test.
    pub partners: RefCell<Option<Partners>>,
    next: Cell<u64>,
    /// What is on the disk.
    saved: RefCell<Samples>,
    waits: Cell<bool>,
}

impl Tests {
    pub fn new(scope: Scope, path: Option<&Path>) -> Self {
        let tests = scope.enter(|| Self {
            scope,
            list: RwSignal::new(Vec::new()),
            open: RwSignal::new(None),
            use_files: RwSignal::new(false),
            input_name: RwSignal::new(String::new()),
            output_name: RwSignal::new(String::new()),
            partners: RefCell::default(),
            next: Cell::new(1),
            saved: RefCell::default(),
            waits: Cell::new(false),
        });
        let samples = path.map(Samples::load).unwrap_or_default();
        tests.fill(&samples, path);
        *tests.saved.borrow_mut() = samples;
        tests
    }

    /// Shows `samples` in place of what is there.
    pub fn fill(&self, samples: &Samples, path: Option<&Path>) {
        let names = samples.names.clone();
        let names = names.unwrap_or_else(|| FileNames::of(path.unwrap_or(Path::new("bai1.cpp"))));
        self.input_name.set(names.input);
        self.output_name.set(names.output);
        self.use_files.set(samples.use_files);
        self.partners.borrow_mut().clone_from(&samples.stress);
        self.list.set(samples.tests.iter().map(|sample| self.test(sample)).collect());
    }

    fn test(&self, sample: &Sample) -> Test {
        let id = self.next.replace(self.next.get() + 1);
        self.scope.enter(|| Test {
            id,
            input: RwSignal::new(sample.input.clone()),
            answer: RwSignal::new(sample.answer.clone()),
            state: RwSignal::new(State::New),
        })
    }

    pub fn names(&self) -> FileNames {
        FileNames {
            input: self.input_name.get_untracked().trim().into(),
            output: self.output_name.get_untracked().trim().into(),
        }
    }

    /// The names of the files, when the program uses them.
    pub fn files(&self) -> Option<FileNames> {
        self.use_files.get_untracked().then(|| self.names())
    }

    /// What came out before says nothing any more.
    pub fn forget_results(&self) {
        for test in self.list.get_untracked() {
            if test.state.get_untracked() != State::New {
                test.state.set(State::New);
            }
        }
    }

    pub fn find(&self, id: u64) -> Option<Test> {
        self.list.with_untracked(|all| all.iter().find(|test| test.id == id).copied())
    }

    pub fn opened(&self) -> Option<Test> {
        self.open.get_untracked().and_then(|id| self.find(id))
    }

    /// What there is to keep. Names that nobody changed follow the name of the code.
    pub fn snapshot(&self, path: Option<&Path>) -> Samples {
        let names = Some(self.names());
        let usual = path.map(FileNames::of);
        Samples {
            tests: self.list.get_untracked().into_iter().map(Test::sample).collect(),
            use_files: self.use_files.get_untracked(),
            names: names.filter(|names| usual.as_ref() != Some(names)),
            stress: self.partners.borrow().clone(),
        }
    }

    /// The code has another name now, and names that nobody changed follow it.
    pub fn renamed(&self, old: Option<&Path>, new: &Path) {
        if self.names() == FileNames::of(old.unwrap_or(Path::new("bai1.cpp"))) {
            let names = FileNames::of(new);
            self.input_name.set(names.input);
            self.output_name.set(names.output);
        }
        // The file of the new name has nothing of this yet.
        *self.saved.borrow_mut() = Samples::load(new);
    }
}

impl App {
    /// Writes the tests of `tab` if they changed. Without a name of its own, the code can't have
    /// tests beside it; the recovery file keeps them.
    pub fn save_tests(self, tab: &Tab) {
        let Some(path) = tab.path.get_untracked() else { return };
        let now = tab.tests.snapshot(Some(&path));
        if now == *tab.tests.saved.borrow() {
            return;
        }
        match now.save(&path) {
            Ok(()) => *tab.tests.saved.borrow_mut() = now,
            Err(_) => self.notice.set(Some(texts::TESTS_NOT_SAVED)),
        }
    }

    /// Something in the tests of `tab` was changed.
    pub fn tests_changed(self, tab: &Tab) {
        self.keep_unsaved();
        if !tab.tests.waits.replace(true) {
            let id = tab.id;
            Timer::after(SAVE_DELAY, move || {
                // Closing the tab has already written them.
                if let Some(tab) = self.tab(id) {
                    tab.tests.waits.set(false);
                    self.save_tests(&tab);
                }
            });
        }
    }

    pub fn add_test(self, tab: &Tab) {
        self.add_sample(tab, &Sample::default());
    }

    pub fn add_sample(self, tab: &Tab, sample: &Sample) {
        let test = tab.tests.test(sample);
        tab.tests.list.update(|all| all.push(test));
        tab.tests.open.set(Some(test.id));
        self.tests.set(true);
        self.tests_changed(tab);
    }

    pub fn delete_test(self, tab: TabId, id: u64) {
        let Some(tab) = self.tab(tab) else { return };
        let Some(test) = tab.tests.find(id) else { return };
        let delete = {
            let tab = tab.clone();
            move || {
                tab.tests.list.update(|all| all.retain(|test| test.id != id));
                self.tests_changed(&tab);
            }
        };
        if test.sample() == Sample::default() {
            delete();
            return;
        }
        let number = tab.tests.list.with_untracked(|all| all.iter().position(|t| t.id == id));
        let number = (number.unwrap_or(0) + 1).to_string();
        self.ask(Dialog {
            title: fill(self.t(texts::DELETE_TEST_TITLE), &[&number]),
            body: self.t(texts::DELETE_TEST_BODY).into(),
            choices: vec![(texts::DELETE, Rc::new(delete)), (texts::CANCEL, Rc::new(|| {}))],
        });
    }
}

/// Whether a verdict means that something is wrong with the program.
pub fn is_bad(verdict: &Verdict) -> bool {
    !matches!(verdict, Verdict::Passed | Verdict::Ran | Verdict::Stopped)
}
