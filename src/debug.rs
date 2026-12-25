//! Debugging the open file: breakpoints, and what the window shows while the program waits.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Duration;

use floem::prelude::*;
use rustblock_core::Language;
use rustblock_core::debug::{self, Go, Pause};

use crate::app::{App, Panel};
use crate::jobs::{Job, Status, What};
use crate::tab::Tab;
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
    /// The program was started with typed input.
    pub typed: RwSignal<bool>,
    /// It goes on from `pause`, and nobody knows yet if only for a moment.
    moves: RwSignal<bool>,
    steps: RwSignal<u64>,
}

impl Debug {
    pub fn new() -> Self {
        Self {
            pause: RwSignal::new(None),
            before: RwSignal::new(None),
            open: RwSignal::new(HashSet::new()),
            typed: RwSignal::new(true),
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
        self.launch(What::Debug { at_start: go != Go::Continue });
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
                self.panel.set(Some(Panel::Output));
                self.job_ended(ending, took);
            }
            debug::Event::Failed(error) => {
                self.clear_debug();
                self.jobs.job.set(Job::None);
                self.jobs.status.set(Status::None);
                self.say(self.t(texts::DEBUG_FAILED).into(), error);
            }
            debug::Event::Paused(pause) => self.paused(pause),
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
        self.panel.set(Some(Panel::Debug));
        if self.debug.typed.get_untracked() {
            self.new_output();
        }
        let Some(tab) = self.source_tab() else { return };
        let at = line.checked_sub(1).map(|line| crate::tab::TabData::line_range(&tab.text(), line));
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
                self.panel.set(Some(Panel::Output));
                self.focus_output();
            }
        });
    }

    /// Nothing is debugged any more.
    pub fn clear_debug(self) {
        self.debug.steps.update(|n| *n += 1);
        self.debug.moves.set(false);
        self.debug.pause.set(None);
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
