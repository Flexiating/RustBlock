//! What happens by itself while code is typed: brackets that close, and the list of names.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use floem::prelude::*;
use floem::style::CursorStyle;
use floem::views::editor::Editor;
use floem::views::editor::core::buffer::rope_text::RopeText;
use floem::views::editor::core::cursor::{Cursor, CursorAffinity};
use floem::views::editor::core::editor::EditType;
use floem::views::editor::core::selection::Selection;
use floem::views::editor::core::xi_rope::Rope;
use rustblock_core::complete::{self, Item, Sort};
use rustblock_core::editing::Indent;
use rustblock_core::headers;
use rustblock_core::highlight::Kind;
use rustblock_core::snippets;
use rustblock_core::typing::{self, Change, Place, Typing};

use crate::app::{App, Overlay};
use crate::editor::{CODE_FONT, Colouring};
use crate::tab::{Tab, caret, selected};

fn replace(ed: &Editor, range: Range<usize>, new: &str) {
    let range = Selection::region(range.start, range.end, CursorAffinity::Backward);
    ed.doc().edit_single(range, new, EditType::Other);
}

/// What the editor adds by itself while typing, see [`typing`].
#[derive(Clone)]
pub struct Typist {
    pub app: App,
    pub tab: Tab,
    /// What each line starts in, to know whether the cursor is in a string or a comment.
    colours: Rc<RefCell<Colouring>>,
}

impl Typist {
    pub fn new(app: App, tab: Tab) -> Self {
        Self { app, tab, colours: Rc::default() }
    }

    /// What a letter typed at `at` would be part of.
    pub fn inside(&self, rope: &Rope, at: usize) -> Option<Kind> {
        let line = rope.line_of_offset(at);
        let mut colours = self.colours.borrow_mut();
        colours.follow(rope);
        let column = at - rope.offset_of_line(line);
        colours.states.kind_at(self.tab.language(), line, column, |line| {
            let start = rope.offset_of_line(line);
            rope.slice_to_cow(start..rope.line_end_offset(line, true))
        })
    }

    /// Does what `decide` says for the one cursor or selection. `false` when there are more, or
    /// nothing is to be done.
    fn change(
        &self,
        ed: &Editor,
        decide: impl FnOnce(Place, Range<usize>, &Typing) -> Option<Change>,
    ) -> bool {
        let chosen = ed.cursor.with_untracked(|cursor| {
            let mut regions = cursor.regions_iter();
            let (start, end, _) = regions.next()?;
            regions.next().is_none().then_some(start.min(end)..start.max(end))
        });
        let Some(chosen) = chosen else { return false };
        let rope = ed.text();
        let language = self.tab.language();
        let at = chosen.start;
        let inside = self.inside(&rope, at);
        let text = rope.slice_to_cow(0..rope.len());
        let (typing, indent) =
            self.app.settings.with_untracked(|s| (s.typing, s.editing.indent(text.lines())));
        let place = Place { text: &text, at, language, inside, indent };
        let Some(change) = decide(place, chosen, &typing) else { return false };
        if !change.range.is_empty() || !change.text.is_empty() {
            replace(ed, change.range, &change.text);
        }
        ed.cursor.set(selected(change.selection));
        true
    }

    pub fn typed(&self, ed: &Editor, letters: &str) -> bool {
        let mut all = letters.chars();
        let (Some(letter), None) = (all.next(), all.next()) else { return false };
        typing::matters(letter)
            && self.change(ed, |place, chosen, typing| {
                if chosen.is_empty() {
                    typing::typed(place, letter, typing)
                } else {
                    typing::around(place, chosen, letter, typing)
                }
            })
    }

    pub fn new_line(&self, ed: &Editor) -> bool {
        self.change(ed, |place, chosen, typing| {
            chosen.is_empty().then(|| typing::new_line(place, typing))
        })
    }

    pub fn backspace(&self, ed: &Editor) -> bool {
        self.change(ed, |place, chosen, typing| {
            chosen.is_empty().then(|| typing::backspace(place, typing)).flatten()
        })
    }
}

/// The names that fit, under the cursor.
#[derive(Clone)]
struct List {
    range: Range<usize>,
    items: Rc<[Item]>,
    now: usize,
}

const ROW: f64 = 22.0;
const ROWS: usize = 8;
const WIDTH: f64 = 340.0;

#[derive(Clone)]
pub struct Suggester {
    typist: Typist,
    open: RwSignal<Option<List>>,
    /// Where a word starts for which the list was asked, so that it stays for any length.
    asked: Rc<Cell<Option<usize>>>,
    /// Where a word starts for which the list was sent away.
    refused: Rc<Cell<Option<usize>>>,
}

impl Suggester {
    pub fn new(typist: Typist) -> Self {
        Self { typist, open: RwSignal::new(None), asked: Rc::default(), refused: Rc::default() }
    }

    pub fn is_open(&self) -> bool {
        self.open.with_untracked(Option::is_some)
    }

    pub fn close(&self) {
        if self.is_open() {
            self.open.set(None);
        }
    }

    /// Shows the names for the word at the cursor, when `asked` or when it is long enough.
    pub fn look(&self, ed: &Editor, asked: bool) {
        let list = self.find(ed, asked);
        let single = asked && self.typist.app.settings.with_untracked(|s| s.completion.single);
        if let Some(only) = list.as_ref().filter(|list| single && list.items.len() == 1) {
            self.take(ed, only, 0);
            return;
        }
        if list.is_some() || self.is_open() {
            self.open.set(list);
        }
    }

    fn find(&self, ed: &Editor, asked: bool) -> Option<List> {
        let at = one_caret(ed)?;
        let rope = ed.text();
        let text = rope.slice_to_cow(0..rope.len());
        let inside = self.typist.inside(&rope, at);
        // The name of a library has the colour of a string.
        let library = (inside != Some(Kind::Comment)).then(|| headers::start(&text, at)).flatten();
        if library.is_none() && matches!(inside, Some(Kind::Text | Kind::Comment)) {
            return None;
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let start = library.unwrap_or_else(|| {
            let letters = text[..at].chars().rev().take_while(|c| word(*c));
            at - letters.map(char::len_utf8).sum::<usize>()
        });
        if asked {
            self.asked.set(Some(start));
            self.refused.set(None);
        } else if self.refused.get() == Some(start) {
            return None;
        }
        let asked = self.asked.get() == Some(start);
        let settings = self.typist.app.settings.with_untracked(|s| s.completion);
        let language = self.typist.tab.language();
        let found = complete::suggest(&text, at, language, asked, &settings)?;
        Some(List { range: found.range, items: found.items.into(), now: 0 })
    }

    /// After `letters` were typed.
    pub fn typed(&self, ed: &Editor, letters: &str) {
        let Some(last) = letters.chars().last() else { return };
        // Those that names of libraries have besides.
        let library = matches!(last, '<' | '/' | '+' | '-');
        if last.is_alphanumeric() || matches!(last, '_' | '.' | '>') || library {
            self.look(ed, false);
        } else {
            self.close();
        }
    }

    /// What a key does while the list is open. `false` leaves it to the editor.
    pub fn key(&self, ed: &Editor, key: &Key) -> bool {
        let Some(list) = self.open.get_untracked() else { return false };
        let last = list.items.len() - 1;
        let to = |now: usize| {
            self.open.update(|open| {
                if let Some(open) = open {
                    open.now = now;
                }
            });
            true
        };
        match key {
            Key::Named(NamedKey::ArrowDown) => to(if list.now == last { 0 } else { list.now + 1 }),
            Key::Named(NamedKey::ArrowUp) => to(list.now.checked_sub(1).unwrap_or(last)),
            Key::Named(NamedKey::PageDown) => to((list.now + ROWS).min(last)),
            Key::Named(NamedKey::PageUp) => to(list.now.saturating_sub(ROWS)),
            Key::Named(NamedKey::Escape) => {
                self.refused.set(Some(list.range.start));
                self.asked.set(None);
                self.close();
                true
            }
            Key::Named(NamedKey::Enter | NamedKey::Tab) => {
                let text = ed.text();
                // The whole name is there already, so the key does what it always does.
                let item = &list.items[list.now];
                let whole = text.slice_to_cow(list.range.clone()) == item.name.as_str();
                // After the name of a library there is still a bracket to come.
                if whole && item.sort != Sort::Header {
                    self.close();
                    return false;
                }
                self.take(ed, &list, list.now);
                true
            }
            _ => false,
        }
    }

    /// Puts a name in, for a function with its brackets.
    fn take(&self, ed: &Editor, list: &List, which: usize) {
        let item = &list.items[which];
        let text = ed.text();
        if item.sort == Sort::Header {
            // Past the bracket that closes it, which is there already or comes now.
            let end = list.range.end;
            let closed = end < text.len() && text.byte_at(end) == b'>';
            let range = list.range.start..end + usize::from(closed);
            let new = format!("{}>", item.name);
            let at = range.start + new.len();
            self.close();
            self.asked.set(None);
            replace(ed, range, &new);
            ed.cursor.set(caret(at));
            return;
        }
        let next = text.slice_to_cow(list.range.end..text.len().min(list.range.end + 1));
        let brackets = item.sort == Sort::Function
            && next != "("
            && self.typist.app.settings.with_untracked(|s| s.typing.brace_completion);
        let new = if brackets { format!("{}()", item.name) } else { item.name.clone() };
        let at = list.range.start + new.len() - usize::from(brackets && item.asks);
        self.close();
        self.asked.set(None);
        replace(ed, list.range.clone(), &new);
        ed.cursor.set(caret(at));
    }

    /// The list, over the editor.
    pub fn view(&self, ed: &Editor) -> impl IntoView + use<> {
        let app = self.typist.app;
        let open = self.open;
        // Moving the cursor away closes it, and so does typing elsewhere.
        let (cursor, left) = (ed.cursor, ed.editor_view_focus_lost);
        let mine = self.clone();
        let effect_ed = ed.clone();
        let lost = self.clone();
        Effect::new(move |_| {
            left.track();
            lost.close();
        });
        Effect::new(move |_| {
            cursor.track();
            let end = open.with_untracked(|open| open.as_ref().map(|open| open.range.end));
            if end.is_some() && one_caret(&effect_ed) != end {
                mine.close();
            }
        });
        let rows = {
            let (mine, ed) = (self.clone(), ed.clone());
            Stack::vertical()
                .children(move || {
                    let items = open.with(|open| open.as_ref().map(|open| open.items.clone()));
                    let items = items.unwrap_or_default();
                    (0..items.len())
                        .map(|at| row(&mine, &ed, items[at].clone(), at).into_any())
                        .collect::<Vec<_>>()
                })
                .style(|s| s.width_full())
        };
        let reached = move || {
            let now = open.with(|open| open.as_ref().map_or(0, |open| open.now)) as f64;
            floem::kurbo::Rect::new(0.0, now * ROW, 1.0, (now + 1.0) * ROW)
        };
        let ed = ed.clone();
        Scroll::new(rows).ensure_visible(reached).style(move |s| {
            let c = app.colours();
            let s = s.absolute().width(WIDTH);
            let Some((start, count)) =
                open.with(|open| open.as_ref().map(|open| (open.range.start, open.items.len())))
            else {
                return s.hide();
            };
            let seen = ed.viewport.get();
            let (above, below) = ed.points_of_offset(start, CursorAffinity::Backward);
            let height = count.min(ROWS) as f64 * ROW + 2.0;
            let down = below.y - seen.y0 + 2.0;
            let up = above.y - seen.y0 - height - 2.0;
            let top = if down + height > seen.height() && up >= 0.0 { up } else { down };
            let left = (below.x - seen.x0 - 28.0).min(seen.width() - WIDTH - 12.0).max(0.0);
            s.inset_left(left)
                .inset_top(top)
                .height(height)
                .background(c.surface)
                .border(1.0)
                .border_color(c.border)
                .z_index(5)
        })
    }
}

fn row(mine: &Suggester, ed: &Editor, item: Item, at: usize) -> impl IntoView {
    let app = mine.typist.app;
    let open = mine.open;
    let sort = item.sort;
    let mark = match sort {
        Sort::Variable => "x",
        Sort::Function => "f",
        Sort::Type => "T",
        Sort::Macro => "#",
        Sort::Keyword => "k",
        Sort::Header => "<>",
    };
    let mark = Label::new(mark).style(move |s| {
        let c = app.colours();
        s.width(16.0).flex_shrink(0.0).justify_center().color(match sort {
            Sort::Variable => c.blue,
            Sort::Function => c.warning,
            Sort::Type | Sort::Macro | Sort::Header => c.success,
            Sort::Keyword => c.muted,
        })
    });
    let name = Label::new(item.name.clone()).style(|s| s.flex_shrink(0.0).max_width(220.0));
    let detail = Label::new(item.detail.clone()).style(move |s| {
        s.flex_grow(1.0)
            .flex_basis(0.0)
            .min_width(0.0)
            .justify_end()
            .text_ellipsis()
            .color(app.colours().muted)
    });
    let (mine, ed) = (mine.clone(), ed.clone());
    Stack::horizontal()
        .children((mark, name, detail))
        .style(move |s| {
            let c = app.colours();
            let now = open.with(|open| open.as_ref().is_some_and(|open| open.now == at));
            s.width_full()
                .height(ROW)
                .flex_shrink(0.0)
                .items_center()
                .gap(8.0)
                .padding_horiz(6.0)
                .font_family(CODE_FONT.to_string())
                .font_size(13.0)
                .color(c.foreground)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.background(c.hover))
                .apply_if(now, |s| s.background(c.chosen))
        })
        // On the way down, so that the editor keeps the keyboard.
        .on_event_stop(listener::PointerDown, move |_, _| {
            if let Some(list) = open.get_untracked() {
                mine.take(&ed, &list, at);
            }
        })
}

/// An abbreviation that needs more than its name.
#[derive(Clone)]
pub struct Blanks {
    tab: Tab,
    range: Range<usize>,
    indent: String,
    step: Indent,
    text: String,
    pub word: String,
    /// What to ask for.
    pub names: Vec<String>,
}

/// Puts the code of the abbreviation at the cursor in its place, or asks for what it needs first.
pub fn abbreviate(app: App, tab: &Tab) {
    let Some(ed) = tab.editor.get_untracked() else { return };
    let Some(at) = one_caret(&ed) else { return };
    let rope = ed.text();
    let text = rope.slice_to_cow(0..rope.len());
    let asked = app.settings.with_untracked(|s| {
        let (range, found) = snippets::at(&s.abbreviations, &text, at, tab.language())?;
        let line = &text[rope.offset_of_line(rope.line_of_offset(at))..range.start];
        let indent = line[..line.len() - line.trim_start().len()].to_string();
        let step = s.editing.indent(text.lines());
        let (text, word) = (found.text.clone(), found.name.clone());
        Some(Blanks {
            tab: tab.clone(),
            range,
            indent,
            step,
            names: snippets::blanks(&text),
            text,
            word,
        })
    });
    match asked {
        Some(asked) if asked.names.is_empty() => insert(&asked, &[]),
        Some(asked) => app.overlay.set(Some(Overlay::Blanks(asked))),
        None => {}
    }
}

/// `values` are for the names that the abbreviation asked for.
pub fn insert(asked: &Blanks, values: &[(String, String)]) {
    let Some(ed) = asked.tab.editor.get_untracked() else { return };
    let (new, at) = snippets::expand(&asked.text, &asked.indent, asked.step, values);
    replace(&ed, asked.range.clone(), &new);
    ed.cursor.set(caret(asked.range.start + at));
}

/// Where the cursor is, when there is one and nothing is chosen.
pub fn one_caret(ed: &Editor) -> Option<usize> {
    ed.cursor.with_untracked(|cursor: &Cursor| {
        let mut regions = cursor.regions_iter();
        let (start, end, _) = regions.next()?;
        (start == end && regions.next().is_none()).then_some(end)
    })
}
