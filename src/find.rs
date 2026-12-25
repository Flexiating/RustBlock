//! Find and replace in the open file.

use std::ops::Range;

use floem::prelude::*;
use rustblock_core::search;

use crate::app::App;

#[derive(Clone, Copy)]
pub struct Find {
    pub open: RwSignal<bool>,
    pub replacing: RwSignal<bool>,
    pub wanted: RwSignal<String>,
    pub with: RwSignal<String>,
    pub match_case: RwSignal<bool>,
    pub matches: RwSignal<Vec<Range<usize>>>,
    pub now: RwSignal<Option<usize>>,
    /// Goes up when the text field should take the keyboard.
    pub focus: RwSignal<u32>,
}

impl Find {
    pub fn new() -> Self {
        Self {
            open: RwSignal::new(false),
            replacing: RwSignal::new(false),
            wanted: RwSignal::new(String::new()),
            with: RwSignal::new(String::new()),
            match_case: RwSignal::new(false),
            matches: RwSignal::new(Vec::new()),
            now: RwSignal::new(None),
            focus: RwSignal::new(0),
        }
    }

    /// Keeps the matches right while the text, the file or the search changes.
    pub fn start(self, app: App) {
        Effect::new(move |_| {
            let tab = app.follow_active_tab();
            let matches = match &tab {
                Some(tab) if self.open.get() => {
                    tab.edits.track();
                    let (wanted, match_case) = (self.wanted.get(), self.match_case.get());
                    search::find_all(&tab.text().to_string(), &wanted, match_case)
                }
                _ => Vec::new(),
            };
            if let Some(tab) = tab {
                // The match that is selected, if one is.
                let selection = tab.selection();
                let now = matches.iter().position(|m| *m == selection);
                tab.mark(|marks| {
                    marks.found.clone_from(&matches);
                    marks.found_now = now;
                });
                self.now.set(now);
            }
            self.matches.set(matches);
        });
    }

    pub fn show(self, app: App, replacing: bool) {
        let Some(tab) = app.active_tab() else { return };
        let selection = tab.selection();
        let text = tab.text().slice_to_cow(selection).into_owned();
        if !text.is_empty() && !text.contains('\n') {
            self.wanted.set(text);
        }
        self.replacing.set(replacing);
        self.open.set(true);
        self.focus.update(|n| *n += 1);
    }

    pub fn close(self, app: App) {
        self.open.set(false);
        app.focus_editor();
    }

    /// Goes to the next match, or the one before.
    pub fn step(self, app: App, forward: bool) {
        let Some(tab) = app.active_tab() else { return };
        if !self.open.get_untracked() {
            self.show(app, false);
            return;
        }
        let matches = self.matches.get_untracked();
        let selection = tab.selection();
        let next = if forward {
            // From a selected match, the one after it.
            let from = if matches.contains(&selection) { selection.end } else { selection.start };
            search::next(&matches, from)
        } else {
            search::previous(&matches, selection.start)
        };
        if let Some(next) = next {
            tab.select(matches[next].clone());
            self.now.set(Some(next));
            tab.mark(|marks| marks.found_now = Some(next));
        }
    }

    /// Goes to the first match from the cursor on, while the search is typed.
    pub fn preview(self, app: App) {
        let Some(tab) = app.active_tab() else { return };
        let matches = self.matches.get_untracked();
        if let Some(next) = search::next(&matches, tab.selection().start) {
            tab.select(matches[next].clone());
            self.now.set(Some(next));
            tab.mark(|marks| marks.found_now = Some(next));
        }
    }

    pub fn replace(self, app: App) {
        let Some(tab) = app.active_tab() else { return };
        let selection = tab.selection();
        if self.matches.with_untracked(|all| all.contains(&selection)) {
            let new = self.with.get_untracked();
            let end = selection.start + new.len();
            tab.replace([(selection, new)]);
            tab.select(end..end);
        }
        self.step(app, true);
    }

    pub fn replace_all(self, app: App) {
        let Some(tab) = app.active_tab() else { return };
        let new = self.with.get_untracked();
        // One edit, so that one undo takes it back.
        tab.replace(self.matches.get_untracked().into_iter().map(|range| (range, new.clone())));
    }
}
