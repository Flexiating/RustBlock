//! Find and replace in the open file, and find in all files of the folder.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use floem::prelude::*;
use rustblock_core::quick_open;
use rustblock_core::search::{self, Hit, How};

use crate::app::{App, Message, Overlay, Panel};
use crate::tab::{Tab, TabData};

#[derive(Clone, Copy)]
pub struct Find {
    pub open: RwSignal<bool>,
    pub replacing: RwSignal<bool>,
    pub wanted: RwSignal<String>,
    pub with: RwSignal<String>,
    pub match_case: RwSignal<bool>,
    pub whole_word: RwSignal<bool>,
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
            whole_word: RwSignal::new(false),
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
                    let how = How {
                        match_case: self.match_case.get(),
                        whole_word: self.whole_word.get(),
                    };
                    search::find_all(&tab.text().to_string(), &self.wanted.get(), how)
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
        if let Some(text) = selected_word(&tab) {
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
            if self.wanted.with_untracked(String::is_empty) {
                self.show(app, false);
                return;
            }
            // Goes on with the last search, which finds its matches again as it opens.
            self.replacing.set(false);
            self.open.set(true);
            Timer::next_frame(move || self.step(app, forward));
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

/// What is selected, if it is in one line.
fn selected_word(tab: &Tab) -> Option<String> {
    let text = tab.text().slice_to_cow(tab.selection()).into_owned();
    (!text.is_empty() && !text.contains('\n')).then_some(text)
}

/// Find in files.
#[derive(Clone, Copy)]
pub struct Search {
    pub wanted: RwSignal<String>,
    pub match_case: RwSignal<bool>,
    pub whole_word: RwSignal<bool>,
    /// What was looked for last.
    pub done: RwSignal<Option<String>>,
    /// `None` while looking.
    pub hits: RwSignal<Option<Vec<Hit>>>,
    /// The number of the last search. An older one stops when it sees another number.
    last: RwSignal<Arc<AtomicU64>>,
}

impl Search {
    pub fn new() -> Self {
        Self {
            wanted: RwSignal::new(String::new()),
            match_case: RwSignal::new(false),
            whole_word: RwSignal::new(false),
            done: RwSignal::new(None),
            hits: RwSignal::new(None),
            last: RwSignal::new(Arc::default()),
        }
    }

    pub fn show(self, app: App) {
        if let Some(text) = app.active_tab().as_ref().and_then(selected_word) {
            self.wanted.set(text);
        }
        app.overlay.set(Some(Overlay::FindInFiles));
    }

    /// Looks in the folder and in the open files, whose text may not be on the disk yet.
    pub fn start(self, app: App) {
        let wanted = self.wanted.get_untracked();
        if wanted.is_empty() {
            return;
        }
        let last = self.last.get_untracked();
        let number = last.fetch_add(1, Ordering::Relaxed) + 1;
        self.done.set(Some(wanted.clone()));
        self.hits.set(None);
        app.show_panel(Panel::Search);
        let mut open: Vec<PathBuf> = Vec::new();
        let mut texts = HashMap::new();
        for tab in app.tabs.get_untracked() {
            let Some(path) = tab.path.get_untracked() else { continue };
            if tab.dirty.get_untracked() {
                texts.insert(path.clone(), tab.text().to_string());
            }
            open.push(path);
        }
        let folder = app.folder.get_untracked();
        let how = How {
            match_case: self.match_case.get_untracked(),
            whole_word: self.whole_word.get_untracked(),
        };
        let sender = app.sender();
        std::thread::spawn(move || {
            let mut files = folder.map(|folder| quick_open::walk(&folder)).unwrap_or_default();
            open.retain(|path| !files.contains(path));
            files.splice(0..0, open);
            let goes_on = || last.load(Ordering::Relaxed) == number;
            let hits = search::in_files(&files, &texts, &wanted, how, goes_on);
            let _ = sender.send(Message::Found(number, hits));
        });
    }

    pub fn found(self, number: u64, hits: Vec<Hit>) {
        if self.last.get_untracked().load(Ordering::Relaxed) == number {
            self.hits.set(Some(hits));
        }
    }

    pub fn open(self, app: App, hit: &Hit) {
        let Some(tab) = app.open(&hit.path) else { return };
        // The line may have changed since.
        let text = tab.text();
        let line = text.slice_to_cow(TabData::line_range(&text, hit.line)).into_owned();
        app.go_to(&tab, hit.line, line.floor_char_boundary(hit.column));
    }
}
