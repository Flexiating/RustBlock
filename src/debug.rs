//! Debugging the open file: breakpoints, and what the window shows while the program waits.

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use floem::prelude::*;
use rustblock_core::Language;
use rustblock_core::debug::values::Variable;
use rustblock_core::debug::{self, Go, Pause};
use rustblock_core::hover;

use crate::app::{App, Panel};
use crate::jobs::{Job, Status, What};
use crate::tab::{Tab, TabData, TabId};
use crate::texts;

/// A step mostly takes less than this. Until then nothing changes, or everything would flicker.
const STEP: Duration = Duration::from_millis(500);

#[derive(Clone, Copy)]
pub struct Debug {
    /// Where the program waits.
    pub pause: RwSignal<Option<Arc<Pause>>>,
    /// The one before, to show which values changed.
    pub before: RwSignal<Option<Arc<Pause>>>,
    /// The variables whose parts are shown, by their path.
    pub open: RwSignal<HashSet<String>>,
    /// What the student wants to see at each pause.
    pub watches: RwSignal<Vec<String>>,
    /// The values are shown at the right while debugging.
    pub watching: RwSignal<bool>,
    /// The note about Code::Blocks is shown.
    pub note: RwSignal<bool>,
    /// The program was started with typed input.
    pub typed: RwSignal<bool>,
    /// What the pointer rests on.
    pub hover: RwSignal<Option<Hover>>,
    /// It goes on from `pause`, and nobody knows yet if only for a moment.
    moves: RwSignal<bool>,
    steps: RwSignal<u64>,
}

/// Something in the code whose value is shown beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Hover {
    pub tab: TabId,
    pub range: Range<usize>,
    /// `None` until the debugger has answered.
    pub value: Option<Variable>,
}

impl Debug {
    pub fn new() -> Self {
        Self {
            pause: RwSignal::new(None),
            before: RwSignal::new(None),
            open: RwSignal::new(HashSet::new()),
            watches: RwSignal::new(Vec::new()),
            watching: RwSignal::new(true),
            note: RwSignal::new(false),
            typed: RwSignal::new(true),
            hover: RwSignal::new(None),
            moves: RwSignal::new(false),
            steps: RwSignal::new(0),
        }
    }
}

impl App {
    pub fn is_debugging(self) -> bool {
        self.jobs.job.with(|job| matches!(job, Job::Debugging(..)))
    }

    /// Starts to debug, or goes on.
    pub fn debug(self, go: Go) {
        if let Job::Debugging(_, debugger) = self.jobs.job.get_untracked() {
            if self.debug.pause.with_untracked(Option::is_some) && !self.debug.moves.get_untracked()
            {
                debugger.send(debug::Command::Go(go));
            }
            return;
        }
        // F7 is easily pressed twice, and must not start again what is being built.
        if self.jobs.job.with_untracked(|job| matches!(job, Job::Building(_))) || go == Go::Out {
            return;
        }
        let Some(tab) = self.active_tab() else { return };
        if tab.language() == Language::Python {
            self.say(self.t(texts::DEBUG_CPP_TITLE).into(), self.t(texts::DEBUG_CPP_BODY).into());
            return;
        }
        let to = if let Go::To(line) = go { Some(line) } else { None };
        self.debug.watching.set(true);
        self.tell_about_projects();
        self.launch(What::Debug { at_start: !matches!(go, Go::Continue | Go::To(_)), to });
    }

    /// Runs until the line with the cursor. While debugging, only in the file that is debugged.
    pub fn run_to_cursor(self, tab: &Tab) {
        if !self.is_debugging() || self.jobs.is_source(tab) {
            self.debug(Go::To(tab.text().line_of_offset(tab.offset()) + 1));
        }
    }

    /// Whether the values are shown, in the place of the sample tests.
    pub fn shows_watches(self) -> bool {
        self.debug.watching.get() && self.is_debugging()
    }

    pub fn add_watch(self, what: &str) {
        let what = what.trim();
        if !what.is_empty()
            && !self.debug.watches.with_untracked(|all| all.iter().any(|w| w == what))
        {
            self.debug.watches.update(|all| all.push(what.into()));
            self.send_watches();
        }
    }

    pub fn remove_watch(self, what: &str) {
        self.debug.watches.update(|all| all.retain(|watch| watch != what));
        self.send_watches();
    }

    fn send_watches(self) {
        if let Job::Debugging(_, debugger) = self.jobs.job.get_untracked() {
            debugger.send(debug::Command::Watches(self.debug.watches.get_untracked()));
        }
    }

    /// Sets or removes the breakpoint of a line, which counts from 0.
    pub fn toggle_breakpoint(self, tab: &Tab, line: usize) {
        if tab.language() != Language::Cpp {
            return;
        }
        tab.toggle_breakpoint(line);
        if let Job::Debugging(_, debugger) = self.jobs.job.get_untracked()
            && self.jobs.is_source(tab)
        {
            debugger.send(debug::Command::Breakpoints(lines(tab)));
        }
    }

    /// Finds out the value of the code at `at`, or of what is chosen there.
    pub fn look_under(self, tab: &Tab, at: usize) {
        if !self.jobs.is_source(tab) {
            return;
        }
        let text = tab.text();
        let line = TabData::line_range(&text, text.line_of_offset(at.min(text.len())));
        let code = text.slice_to_cow(line.clone());
        let chosen = tab.selection();
        let range = if !chosen.is_empty()
            && chosen.contains(&at)
            && line.start <= chosen.start
            && chosen.end <= line.end
        {
            chosen
        } else {
            let Some(range) = hover::expression_at(&code, at - line.start) else { return };
            line.start + range.start..line.start + range.end
        };
        let what = code[range.start - line.start..range.end - line.start].trim().to_string();
        let found = self.debug.pause.with_untracked(|pause| {
            let pause = pause.as_deref()?;
            let named = |name: &str| {
                let all = [&pause.locals, &pause.arguments, &pause.globals, &pause.watches];
                // The last of the same name is the innermost.
                all.into_iter().find_map(|all| all.iter().rev().find(|v| v.name == name)).cloned()
            };
            if let Some(value) = named(&what) {
                return Some(Some(value));
            }
            // Only of a variable. A place of a map would be made by looking at it.
            let owner = named(hover::first_name(&what)).or_else(|| named("this"))?;
            let makes = owner.kind.contains("map<") && what.contains('[');
            (hover::is_quiet(&what) && !makes).then_some(None)
        });
        let Some(value) = found else { return };
        let asks = value.is_none();
        self.debug.hover.set(Some(Hover { tab: tab.id, range, value }));
        if asks && let Job::Debugging(_, debugger) = self.jobs.job.get_untracked() {
            debugger.send(debug::Command::Evaluate(what));
        }
    }

    pub fn show_frame(self, frame: usize) {
        if let Job::Debugging(_, debugger) = self.jobs.job.get_untracked() {
            debugger.send(debug::Command::Frame(frame));
        }
    }

    pub fn debug_event(self, event: debug::Event) {
        match event {
            debug::Event::Output => self.new_output(),
            debug::Event::Ended(ending, took) => {
                self.clear_debug();
                self.show_panel(Panel::Program);
                self.job_ended(ending, took);
            }
            debug::Event::Failed(error) => {
                self.clear_debug();
                self.jobs.job.set(Job::None);
                self.jobs.status.set(Status::None);
                self.say(self.t(texts::DEBUG_FAILED).into(), error);
            }
            debug::Event::Paused(pause) => self.paused(pause),
            debug::Event::Watched(values) => self.debug.pause.update(|pause| {
                if let Some(pause) = pause {
                    Arc::make_mut(pause).watches = values;
                }
            }),
            debug::Event::Evaluated(value) => self.debug.hover.update(|hover| {
                if let Some(hover) = hover {
                    hover.value.get_or_insert(value);
                }
            }),
            debug::Event::Resumed => self.resumed(),
        }
    }

    fn paused(self, pause: Arc<Pause>) {
        let debug = self.debug;
        debug.steps.update(|n| *n += 1);
        debug.moves.set(false);
        // Another function of the same pause has other variables, but none that changed.
        let old = debug.pause.get_untracked().or_else(|| debug.before.get_untracked());
        let same_place = |old: &Arc<Pause>| {
            old.frames.len() == pause.frames.len()
                && old.frame == pause.frame
                && old.frames.first().map(|f| &f.function)
                    == pause.frames.first().map(|f| &f.function)
        };
        debug.before.set(old.filter(same_place));
        let line = pause.frames.get(pause.frame).map_or(0, |frame| frame.line);
        self.jobs.status.set(Status::Paused(pause.crash));
        debug.pause.set(Some(pause));
        self.show_panel(Panel::Debugger);
        if self.debug.typed.get_untracked() {
            self.new_output();
        }
        let Some(tab) = self.source_tab() else { return };
        let at = line.checked_sub(1).map(|line| TabData::line_range(&tab.text(), line));
        tab.mark(|marks| marks.now = at.as_ref().map(|at| at.start));
        if line > 0 {
            self.go_to(&tab, line - 1, 0);
        }
    }

    /// The program runs again. If it does not stop soon, it may wait for something to be typed.
    fn resumed(self) {
        let debug = self.debug;
        let step = debug.steps.get_untracked() + 1;
        debug.steps.set(step);
        debug.hover.set(None);
        debug.moves.set(true);
        Timer::after(STEP, move || {
            if debug.steps.get_untracked() != step || !self.is_debugging() {
                return;
            }
            debug.before.set(debug.pause.get_untracked());
            debug.pause.set(None);
            self.jobs.status.set(Status::Running);
            if let Some(tab) = self.source_tab() {
                tab.mark(|marks| marks.now = None);
            }
            if debug.typed.get_untracked() {
                self.show_panel(Panel::Program);
                self.focus_output();
            }
        });
    }

    /// Nothing is debugged any more.
    pub fn clear_debug(self) {
        self.debug.steps.update(|n| *n += 1);
        self.debug.moves.set(false);
        self.debug.pause.set(None);
        self.debug.hover.set(None);
        self.debug.before.set(None);
        for tab in self.tabs.get_untracked() {
            tab.mark(|marks| marks.now = None);
        }
    }

    fn source_tab(self) -> Option<Tab> {
        self.tabs.with_untracked(|tabs| tabs.iter().find(|tab| self.jobs.is_source(tab)).cloned())
    }
}

/// The lines with a breakpoint, from 1.
pub fn lines(tab: &Tab) -> BTreeSet<usize> {
    let text = tab.text();
    tab.breakpoint_lines(&text).into_iter().map(|line| line + 1).collect()
}
