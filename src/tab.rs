//! An open file: its text, whether that is saved, and what is marked in it.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;

use floem::prelude::*;
use floem::views::editor::Editor;
use floem::views::editor::core::buffer::rope_text::RopeText;
use floem::views::editor::core::cursor::{Cursor, CursorAffinity, CursorMode};
use floem::views::editor::core::selection::Selection;
use floem::views::editor::core::xi_rope::{Rope, Transformer};
use floem::views::editor::text::Document;
use floem::views::editor::text_document::TextDocument;
use rustblock_core::Language;
use rustblock_core::diagnostics::Severity;
use rustblock_core::files::{Format, Loaded, Stamp};
use rustblock_core::snippets::FileKind;

use crate::changes::Changes;
use crate::samples::Tests;

pub type TabId = u64;

/// Places in the text that are drawn in a special way, in bytes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub brackets: Vec<usize>,
    pub found: Vec<Range<usize>>,
    pub found_now: Option<usize>,
    /// Other places of the chosen word.
    pub same: Vec<Range<usize>>,
    /// With the number of the problem in the Problems list.
    pub problems: Vec<(usize, Range<usize>, Severity)>,
    /// In the line where a debugged program waits.
    pub now: Option<usize>,
}

pub struct TabData {
    pub id: TabId,
    pub path: RwSignal<Option<PathBuf>>,
    /// The number in its name while it has no path.
    pub number: usize,
    /// What it is for, while it has no path.
    pub kind: FileKind,
    pub doc: Rc<TextDocument>,
    pub dirty: RwSignal<bool>,
    /// Goes up with every edit.
    pub edits: RwSignal<u64>,
    pub format: RwSignal<Format>,
    pub stamp: Cell<Option<Stamp>>,
    /// The text as it is on the disk.
    saved: RefCell<Rope>,
    pub marks: RefCell<Marks>,
    /// Where the lines with a breakpoint start.
    pub breakpoints: RwSignal<Vec<usize>>,
    /// The same for the lines that the student marked.
    pub bookmarks: RwSignal<Vec<usize>>,
    /// What was changed since it was opened.
    pub changes: RwSignal<Changes>,
    pub tests: Tests,
    /// Goes up when the student wants to see the names that fit.
    pub asked: RwSignal<u64>,
    /// Set once its view is made.
    pub editor: RwSignal<Option<Editor>>,
    /// Where the cursor starts, or was in the last session.
    pub start: Cell<usize>,
    scope: Scope,
}

pub type Tab = Rc<TabData>;

/// What a tab opens with.
pub enum Content {
    File(Loaded),
    /// Of a new file, for what it is and what it starts with.
    New(FileKind, String),
}

pub fn caret(offset: usize) -> Cursor {
    selected(offset..offset)
}

pub fn selected(range: Range<usize>) -> Cursor {
    let selection = Selection::region(range.start, range.end, CursorAffinity::Backward);
    Cursor::new(CursorMode::Insert(selection), None, None)
}

impl TabData {
    /// `changed` is called after each edit.
    pub fn new(
        id: TabId,
        number: usize,
        path: Option<PathBuf>,
        content: Content,
        changed: impl Fn() + 'static,
    ) -> Tab {
        let scope = Scope::new();
        let (text, format, stamp, kind) = match content {
            Content::File(file) => (file.text, file.format, Some(file.stamp), FileKind::default()),
            // New files end their lines as the computer does.
            Content::New(kind, text) => {
                (text, Format { crlf: cfg!(windows), bom: false }, None, kind)
            }
        };
        let text = Rope::from(text);
        let tests = Tests::new(scope, path.as_deref());
        let tab = scope.enter(|| {
            Rc::new(Self {
                id,
                tests,
                breakpoints: RwSignal::new(Vec::new()),
                bookmarks: RwSignal::new(Vec::new()),
                changes: RwSignal::new(Changes::default()),
                asked: RwSignal::new(0),
                path: RwSignal::new(path),
                number,
                kind,
                doc: Rc::new(TextDocument::new(scope, text.clone())),
                dirty: RwSignal::new(false),
                edits: RwSignal::new(0),
                format: RwSignal::new(format),
                stamp: Cell::new(stamp),
                saved: RefCell::new(text),
                marks: RefCell::default(),
                editor: RwSignal::new(None),
                start: Cell::new(0),
                scope,
            })
        });
        let weak = Rc::downgrade(&tab);
        tab.doc.add_on_update(move |update| {
            let Some(tab) = weak.upgrade() else { return };
            let text = tab.text();
            for delta in update.deltas() {
                tab.changes.update(|all| all.edited(delta, &text));
                let mut moved = Transformer::new(delta);
                let mut marks = tab.marks.borrow_mut();
                for (_, range, _) in &mut marks.problems {
                    range.start = moved.transform(range.start, true);
                    range.end = moved.transform(range.end, false).max(range.start);
                }
                if let Some(now) = &mut marks.now {
                    *now = moved.transform(*now, true);
                }
                drop(marks);
                for places in [tab.breakpoints, tab.bookmarks] {
                    if places.with_untracked(|all| !all.is_empty()) {
                        let mut all = places.get_untracked();
                        let old = all.clone();
                        all.iter_mut().for_each(|at| *at = moved.transform(*at, true));
                        if all != old {
                            places.set(all);
                        }
                    }
                }
            }
            tab.update_dirty();
            tab.edits.update(|n| *n += 1);
            changed();
        });
        tab
    }

    pub fn text(&self) -> Rope {
        self.doc.text()
    }

    pub fn language(&self) -> Language {
        self.path.get_untracked().map_or(self.kind.language(), |path| Language::of(&path))
    }

    fn update_dirty(&self) {
        let dirty = {
            let (text, saved) = (self.doc.text(), self.saved.borrow());
            // Comparing the text is only needed when the size fits, which is rare while typing.
            text.len() != saved.len() || same_start(&text, &saved) != text.len()
        };
        if self.dirty.get_untracked() != dirty {
            self.dirty.set(dirty);
            if !dirty {
                self.changes.update(Changes::taken_back);
            }
        }
    }

    /// The text is now on the disk.
    pub fn was_saved(&self, text: Rope, stamp: Option<Stamp>) {
        *self.saved.borrow_mut() = text;
        self.stamp.set(stamp);
        self.changes.update(Changes::saved);
        self.update_dirty();
    }

    /// Puts another text in place of all, which can be undone.
    pub fn replace_all_text(&self, text: &str) {
        let end = self.text().len();
        self.replace([(0..end, text.to_string())]);
    }

    pub fn replace(&self, edits: impl IntoIterator<Item = (Range<usize>, String)>) {
        use floem::views::editor::core::editor::EditType;
        let edits: Vec<(Selection, String)> = edits
            .into_iter()
            .map(|(range, text)| {
                (Selection::region(range.start, range.end, CursorAffinity::Backward), text)
            })
            .collect();
        if !edits.is_empty() {
            self.doc.edit(
                &mut edits.iter().map(|(at, text)| (at.clone(), text.as_str())),
                EditType::Other,
            );
        }
    }

    /// Changes what is marked, and draws the text again if that is something else.
    pub fn mark(&self, change: impl FnOnce(&mut Marks)) {
        let mut marks = self.marks.borrow().clone();
        change(&mut marks);
        if *self.marks.borrow() != marks {
            *self.marks.borrow_mut() = marks;
            self.doc.cache_rev().update(|rev| *rev += 1);
        }
    }

    /// The lines with a breakpoint, from 0, in order.
    pub fn breakpoint_lines(&self, text: &Rope) -> Vec<usize> {
        lines(self.breakpoints, text)
    }

    pub fn bookmark_lines(&self, text: &Rope) -> Vec<usize> {
        lines(self.bookmarks, text)
    }

    pub fn toggle_breakpoint(&self, line: usize) {
        toggle(self.breakpoints, &self.text(), line);
    }

    pub fn toggle_bookmark(&self, line: usize) {
        toggle(self.bookmarks, &self.text(), line);
    }

    /// Goes to the next line with a bookmark, or the one before, and around the end.
    pub fn step_bookmark(&self, forward: bool) {
        let text = self.text();
        let lines = Effect::untrack(|| self.bookmark_lines(&text));
        let now = text.line_of_offset(self.offset());
        let next = if forward {
            lines.iter().find(|line| **line > now).or(lines.first())
        } else {
            lines.iter().rev().find(|line| **line < now).or(lines.last())
        };
        if let Some(line) = next {
            let at = text.offset_of_line(*line);
            self.select(at..at);
        }
    }

    /// Changes only what is different, so that the cursor and the marks stay where they are.
    pub fn take_over(&self, new: &str) {
        let old = self.text();
        let same = same_start(&old, &Rope::from(new));
        let old = old.to_string();
        let start = old.floor_char_boundary(same).min(new.floor_char_boundary(same));
        let most = (old.len() - start).min(new.len() - start);
        let ends = old.bytes().rev().zip(new.bytes().rev()).take(most);
        let mut end = ends.take_while(|(a, b)| a == b).count();
        while !old.is_char_boundary(old.len() - end) || !new.is_char_boundary(new.len() - end) {
            end -= 1;
        }
        if start == old.len() - end && start == new.len() - end {
            return;
        }
        let at = self.offset();
        self.replace([(start..old.len() - end, new[start..new.len() - end].to_string())]);
        // In what was replaced, it stays in its line and column.
        if (start..old.len() - end).contains(&at) {
            let line = old[..at].matches('\n').count();
            let column = at - old[..at].rfind('\n').map_or(0, |at| at + 1);
            let place = Self::line_range(&self.text(), line);
            let at = (place.start + column).min(place.end);
            self.select(at..at);
        }
    }

    pub fn offset(&self) -> usize {
        match self.editor.get_untracked() {
            Some(editor) => editor.cursor.with_untracked(Cursor::offset),
            None => self.start.get(),
        }
    }

    /// Moves the cursor, and the view with it.
    pub fn select(&self, range: Range<usize>) {
        let text = self.text();
        let inside =
            |at: usize| text.at_or_prev_codepoint_boundary(at.min(text.len())).unwrap_or(0);
        let range = inside(range.start)..inside(range.end);
        match self.editor.get_untracked() {
            Some(editor) => editor.cursor.set(selected(range)),
            None => self.start.set(range.end),
        }
    }

    /// The selected bytes, when there is one selection.
    pub fn selection(&self) -> Range<usize> {
        self.editor
            .get_untracked()
            .and_then(|editor| editor.cursor.with_untracked(Cursor::get_selection))
            .map_or_else(|| self.offset()..self.offset(), |(a, b)| a.min(b)..a.max(b))
    }

    pub fn focus(&self) {
        if let Some(id) =
            self.editor.get_untracked().and_then(|editor| editor.editor_view_id.get_untracked())
        {
            id.request_focus();
        }
    }

    /// The bytes of a line without its line break. `line` counts from 0.
    pub fn line_range(text: &Rope, line: usize) -> Range<usize> {
        let line = line.min(text.last_line());
        text.offset_of_line(line)..text.line_end_offset(line, true)
    }

    /// Frees its signals, once its view is gone.
    pub fn end(self: Rc<Self>) {
        Timer::after(std::time::Duration::from_millis(200), move || self.scope.dispose());
    }
}

/// The lines of these places, in order. A signal, so that a view follows it.
fn lines(places: RwSignal<Vec<usize>>, text: &Rope) -> Vec<usize> {
    let mut lines: Vec<usize> = places
        .with(|all| all.iter().map(|at| text.line_of_offset((*at).min(text.len()))).collect());
    lines.sort_unstable();
    lines.dedup();
    lines
}

fn toggle(places: RwSignal<Vec<usize>>, text: &Rope, line: usize) {
    if line > text.last_line() {
        return;
    }
    let mut lines = Effect::untrack(|| lines(places, text));
    match lines.iter().position(|other| *other == line) {
        Some(at) => {
            lines.remove(at);
        }
        None => lines.push(line),
    }
    places.set(lines.into_iter().map(|line| text.offset_of_line(line)).collect());
}

/// How many bytes `a` and `b` have in common from the start.
pub fn same_start(a: &Rope, b: &Rope) -> usize {
    if a.ptr_eq(b) {
        return a.len();
    }
    let (mut a_chunks, mut b_chunks) = (a.iter_chunks(..), b.iter_chunks(..));
    let (mut a, mut b) = (&b""[..], &b""[..]);
    let mut same = 0;
    loop {
        if a.is_empty() {
            a = a_chunks.next().unwrap_or("").as_bytes();
        }
        if b.is_empty() {
            b = b_chunks.next().unwrap_or("").as_bytes();
        }
        let both = a.len().min(b.len());
        if both == 0 {
            return same;
        }
        if a[..both] != b[..both] {
            return same + a.iter().zip(b).take_while(|(x, y)| x == y).count();
        }
        same += both;
        (a, b) = (&a[both..], &b[both..]);
    }
}
