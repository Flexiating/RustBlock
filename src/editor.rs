//! The code editor: Floem's text editor with our colours, marks and keys.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use floem::kurbo::{BezPath, Circle, Point, Rect};
use floem::prelude::*;
use floem::text::{Affinity, Attrs, AttrsList, FamilyOwned, TextLayout};
use floem::views::editor::command::{Command as EditorCommand, CommandExecuted};
use floem::views::editor::core::buffer::rope_text::RopeText;
use floem::views::editor::core::command::{EditCommand, MoveCommand};
use floem::views::editor::core::cursor::Cursor;
use floem::views::editor::core::editor::EditType;
use floem::views::editor::core::selection::Selection;
use floem::views::editor::core::xi_rope::Rope;
use floem::views::editor::id::EditorId;
use floem::views::editor::keypress::{KeypressKey, KeypressMap};
use floem::views::editor::layout::{LineExtraStyle, TextLayoutLine};
use floem::views::editor::phantom_text::PhantomTextLine;
use floem::views::editor::text::{
    Document, DocumentPhantom, PreeditData, SimpleStylingBuilder, Styling, WrapMethod,
};
use floem::views::editor::text_document::TextDocument;
use floem::views::editor::{Editor, EditorStyle};
use rustblock_core::Language;
use rustblock_core::diagnostics::Severity;
use rustblock_core::highlight::States;
use rustblock_core::typing::{self, Change, Place, Typing};

use crate::app::App;
use crate::commands;
use crate::tab::{Tab, TabData, caret, same_start, selected};
use crate::theme::Palette;

pub const CODE_FONT: &str = "IBM Plex Mono";

/// The cursor stops blinking this long after it last moved. Without a graphics card, every blink
/// draws the whole window again.
const BLINK: Duration = Duration::from_secs(5);

/// Colours the code and draws the marks of a tab.
struct CodeStyle {
    id: u64,
    font_size: usize,
    fonts: Vec<FamilyOwned>,
    palette: &'static Palette,
    tab: Tab,
    colours: RefCell<Colouring>,
}

#[derive(Default)]
struct Colouring {
    text: Rope,
    states: States,
}

impl Colouring {
    /// Forgets the lines from the first one that is different in `text`.
    fn follow(&mut self, text: &Rope) {
        if self.text.ptr_eq(text) {
            return;
        }
        let same = same_start(&self.text, text);
        let at = text.at_or_prev_codepoint_boundary(same).unwrap_or(0);
        self.states.edited(text.line_of_offset(at));
        self.text = text.clone();
    }
}

impl Styling for CodeStyle {
    fn id(&self) -> u64 {
        self.id
    }

    fn font_size(&self, _: EditorId, _: usize) -> usize {
        self.font_size
    }

    fn font_family(&self, _: EditorId, _: usize) -> Cow<'_, [FamilyOwned]> {
        Cow::Borrowed(&self.fonts)
    }

    fn apply_attr_styles(
        &self,
        _: EditorId,
        _: &EditorStyle,
        line: usize,
        default: Attrs,
        attrs: &mut AttrsList,
    ) {
        let text = self.tab.text();
        let mut colouring = self.colours.borrow_mut();
        colouring.follow(&text);
        let content = |line| text.slice_to_cow(TabData::line_range(&text, line));
        let spans = colouring.states.spans(self.tab.language(), line, content);
        attrs.clear_spans();
        for (range, kind) in spans {
            attrs.add_span(range, default.clone().color(self.palette.code(kind)));
        }
    }

    fn apply_layout_styles(
        &self,
        edid: EditorId,
        _: &EditorStyle,
        line: usize,
        layout: &mut TextLayoutLine,
    ) {
        let marks = self.tab.marks.borrow();
        if *marks == Default::default() {
            return;
        }
        let text = self.tab.text();
        let at = TabData::line_range(&text, line);
        let height = f64::from(self.line_height(edid, line));
        let x = |offset: usize| {
            let column = layout.phantom_text.col_at(offset.clamp(at.start, at.end) - at.start);
            layout.text.cursor_point(column, Affinity::Upstream).x
        };
        let mut styles = Vec::new();
        let mut add = |from: usize, to: usize, background: Option<Color>, wave: Option<Color>| {
            let (x0, x1) = (x(from), x(to));
            styles.push(LineExtraStyle {
                x: x0,
                y: if wave.is_some() { -3.0 } else { 0.0 },
                // Something to see also at the end of a line.
                width: Some((x1 - x0).max(if wave.is_some() { 8.0 } else { 0.0 })),
                height,
                bg_color: background,
                under_line: None,
                wave_line: wave,
            });
        };
        // The matches are in order, and there can be thousands.
        let first = marks.found.partition_point(|m| m.end < at.start);
        for (i, found) in
            marks.found.iter().enumerate().skip(first).take_while(|(_, m)| m.start <= at.end)
        {
            let now = marks.found_now == Some(i);
            let colour = if now { self.palette.found_now } else { self.palette.found };
            add(found.start, found.end, Some(colour), None);
        }
        for bracket in marks.brackets.iter().filter(|b| (at.start..at.end).contains(b)) {
            add(*bracket, *bracket + 1, Some(self.palette.selection), None);
        }
        for (_, range, severity) in &marks.problems {
            if range.start <= at.end && range.end >= at.start {
                let colour = match severity {
                    Severity::Error => self.palette.danger,
                    Severity::Warning => self.palette.warning,
                };
                add(range.start, range.end, None, Some(colour));
            }
        }
        if marks.now.is_some_and(|now| text.line_of_offset(now.min(text.len())) == line) {
            layout.extra_style.push(LineExtraStyle {
                x: 0.0,
                y: 0.0,
                width: None,
                height,
                bg_color: Some(self.palette.paused),
                under_line: None,
                wave_line: None,
            });
        }
        layout.extra_style.extend(styles);
    }
}

/// The tab’s text, with what typing a letter does besides.
struct CodeDocument {
    doc: Rc<TextDocument>,
    typist: Typist,
}

impl DocumentPhantom for CodeDocument {
    fn phantom_text(&self, id: EditorId, style: &EditorStyle, line: usize) -> PhantomTextLine {
        self.doc.phantom_text(id, style, line)
    }

    fn has_multiline_phantom(&self, id: EditorId, style: &EditorStyle) -> bool {
        self.doc.has_multiline_phantom(id, style)
    }
}

impl Document for CodeDocument {
    fn text(&self) -> Rope {
        self.doc.text()
    }

    fn cache_rev(&self) -> RwSignal<u64> {
        self.doc.cache_rev()
    }

    fn preedit(&self) -> PreeditData {
        self.doc.preedit()
    }

    fn run_command(
        &self,
        ed: &Editor,
        command: &EditorCommand,
        count: Option<usize>,
        held: Modifiers,
    ) -> CommandExecuted {
        self.doc.run_command(ed, command, count, held)
    }

    fn receive_char(&self, ed: &Editor, typed: &str) {
        if self.typist.typed(ed, typed) {
            return;
        }
        self.doc.receive_char(ed, typed);
    }

    fn edit(&self, edits: &mut dyn Iterator<Item = (Selection, &str)>, kind: EditType) {
        self.doc.edit(edits, kind);
    }

    fn text_document(&self) -> Option<&TextDocument> {
        Some(&self.doc)
    }
}

/// What the editor adds by itself while typing, see [`typing`].
#[derive(Clone)]
struct Typist {
    app: App,
    tab: Tab,
    /// What each line starts in, to know whether the cursor is in a string or a comment.
    colours: Rc<RefCell<Colouring>>,
}

impl Typist {
    /// Does what `decide` says for the one cursor or selection. `false` when there are more, or
    /// nothing is to be done.
    fn change(
        &self,
        ed: &Editor,
        decide: impl FnOnce(Place, std::ops::Range<usize>, &Typing) -> Option<Change>,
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
        let line = rope.line_of_offset(at);
        let inside = {
            let mut colours = self.colours.borrow_mut();
            colours.follow(&rope);
            colours.states.kind_at(language, line, at - rope.offset_of_line(line), |line| {
                let start = rope.offset_of_line(line);
                rope.slice_to_cow(start..rope.line_end_offset(line, true))
            })
        };
        let text = rope.slice_to_cow(0..rope.len());
        let place = Place { text: &text, at, language, inside };
        let typing = self.app.settings.with_untracked(|s| s.typing);
        let Some(change) = decide(place, chosen, &typing) else { return false };
        if !change.range.is_empty() || !change.text.is_empty() {
            use floem::views::editor::core::cursor::CursorAffinity::Backward;
            let range = Selection::region(change.range.start, change.range.end, Backward);
            ed.doc().edit_single(range, &change.text, EditType::Other);
        }
        ed.cursor.set(selected(change.selection));
        true
    }

    fn typed(&self, ed: &Editor, letters: &str) -> bool {
        let mut all = letters.chars();
        let (Some(letter), None) = (all.next(), all.next()) else { return false };
        typing::matters(letter)
            && self.change(ed, |place, chosen, typing| {
                if chosen.is_empty() {
                    typing::typed(place, letter, typing)
                } else {
                    typing::around(place.text, chosen, letter, place.language, typing)
                }
            })
    }

    fn new_line(&self, ed: &Editor) -> bool {
        self.change(ed, |place, chosen, typing| {
            chosen.is_empty().then(|| typing::new_line(place, typing))
        })
    }

    fn backspace(&self, ed: &Editor) -> bool {
        self.change(ed, |place, chosen, typing| {
            chosen.is_empty().then(|| typing::backspace(place, typing)).flatten()
        })
    }
}

/// What to put in from the clipboard, with the line breaks that the editor uses.
pub fn clipboard_text() -> Option<String> {
    let text = floem::Clipboard::get_contents().ok()?;
    Some(text.replace("\r\n", "\n")).filter(|text| !text.is_empty())
}

fn paste(ed: &Editor) {
    if let Some(text) = clipboard_text() {
        let selection = ed.cursor.with_untracked(|cursor| cursor.edit_selection(&ed.rope_text()));
        ed.doc().edit_single(selection, &text, EditType::Paste);
        // Setting it again brings it into view.
        let cursor = ed.cursor.with_untracked(|cursor| cursor.offset());
        ed.cursor.set(caret(cursor));
    }
}

/// What the menu and the toolbar do with the code. The keys for these go to whatever has the
/// keyboard instead.
pub fn edit_command(tab: &Tab, command: &EditorCommand) {
    let Some(ed) = tab.editor.get_untracked() else { return };
    if *command == EditorCommand::Edit(EditCommand::ClipboardPaste) {
        paste(&ed);
    } else {
        ed.doc().run_command(&ed, command, None, Modifiers::empty());
    }
    tab.focus();
}

/// Floem's keys, with what is missing for writing code.
fn keymap() -> KeypressMap {
    let mut map = KeypressMap::default();
    let main = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };
    let mut add = |key: Key, modifiers, command| {
        map.keymaps.insert(KeypressKey { key, modifiers }, command);
    };
    add(Key::Named(NamedKey::Tab), Modifiers::SHIFT, EditorCommand::Edit(EditCommand::OutdentLine));
    if !cfg!(target_os = "macos") {
        add(Key::Named(NamedKey::Home), main, EditorCommand::Move(MoveCommand::DocumentStart));
        add(Key::Named(NamedKey::End), main, EditorCommand::Move(MoveCommand::DocumentEnd));
    }
    map
}

fn main_key(held: Modifiers) -> bool {
    let main = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };
    held == main
}

pub fn is_paste(key: &Key, held: Modifiers) -> bool {
    matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("v")) && main_key(held)
}

/// The brackets to mark for a cursor at `offset`: the one before it or after it, and its partner.
fn brackets(tab: &Tab, offset: usize) -> Vec<usize> {
    let text = tab.text();
    [Some(offset), offset.checked_sub(1)]
        .into_iter()
        .flatten()
        .filter(|&at| at < text.len() && b"()[]{}".contains(&text.byte_at(at)))
        .find_map(|at| {
            let other = tab.doc.find_matching_pair(at);
            (other != at).then(|| vec![at, other])
        })
        .unwrap_or_default()
}

/// Stops the blinking of `ed`'s cursor when nothing was typed for a while.
pub fn calm_cursor(ed: &Editor) {
    let info = ed.cursor_info.clone();
    let cursor = ed.cursor;
    let focused = ed.editor_view_focused;
    let waiting: RwSignal<Option<Timer>> = RwSignal::new(None);
    Effect::new(move |_| {
        cursor.track();
        focused.track();
        let info = info.clone();
        // Dropping the timer from before cancels it.
        waiting.set(Some(Timer::after(BLINK, move || {
            info.blink_timer.set(None);
            info.hidden.set(false);
        })));
    });
}

/// How every editor looks, also the one with the output.
pub fn look(editor: TextEditor, app: App, wrap: WrapMethod) -> TextEditor {
    editor.editor_style(move |s| {
        let c = app.colours();
        s.wrap_method(wrap)
            .cursor_color(c.primary)
            .selection_color(c.selection)
            .current_line_color(c.line)
            .preedit_underline_color(c.foreground)
            .cursor_surrounding_lines(1)
            .indent_guide(false)
    })
}

pub fn code_editor(app: App, tab: Tab) -> impl IntoView {
    let keys = Rc::new(keymap());
    let typist = Typist { app, tab: tab.clone(), colours: Rc::default() };
    let keys_typist = typist.clone();
    let editor = TextEditor::with_key_handler("", move |ed, press| {
        if let Some(command) = commands::find(&press.key, press.modifiers) {
            app.run(command);
            return CommandExecuted::Yes;
        }
        let ed_now = ed.get_untracked();
        match &press.key {
            Key::Named(NamedKey::Escape) if app.find.open.get_untracked() => {
                app.find.close(app);
                return CommandExecuted::Yes;
            }
            Key::Named(NamedKey::Enter)
                if press.modifiers.is_empty() && keys_typist.new_line(&ed_now) =>
            {
                return CommandExecuted::Yes;
            }
            Key::Named(NamedKey::Backspace)
                if press.modifiers.is_empty() && keys_typist.backspace(&ed_now) =>
            {
                return CommandExecuted::Yes;
            }
            key if is_paste(key, press.modifiers) => {
                paste(&ed_now);
                return CommandExecuted::Yes;
            }
            _ => {}
        }
        keys.handle_keypress(ed, press)
    })
    .use_doc(Rc::new(CodeDocument { doc: tab.doc.clone(), typist }));
    // `margin` has the line numbers.
    let editor = look(editor, app, WrapMethod::None).editor_style(|s| s.hide_gutter(true));

    let ed = editor.editor().clone();
    ed.cursor.set(caret(tab.start.get()));
    let ed_strip = ed.clone();
    calm_cursor(&ed);
    tab.editor.set(Some(ed.clone()));

    // The colours and sizes that Floem keeps for each line.
    let style_tab = tab.clone();
    let style_ed = ed.clone();
    Effect::new(move |version: Option<u64>| {
        let id = version.unwrap_or(0) + 1;
        style_tab.path.track();
        style_ed.update_styling(Rc::new(CodeStyle {
            id,
            font_size: app.settings.with(|s| s.font_size),
            fonts: vec![FamilyOwned::Name(CODE_FONT.into()), FamilyOwned::Monospace],
            palette: app.colours(),
            tab: style_tab.clone(),
            colours: RefCell::default(),
        }));
        id
    });
    let mark_tab = tab.clone();
    Effect::new(move |_| {
        mark_tab.edits.track();
        let offset = ed.cursor.with(Cursor::offset);
        let found = brackets(&mark_tab, offset);
        mark_tab.mark(|marks| marks.brackets = found);
    });

    let id = tab.id;
    let strip = margin(app, tab.clone(), ed_strip);
    let click_ed = tab.editor.get_untracked();
    // Else the smallest move of the hand after a double click cuts the chosen word.
    let editor = editor.on_event_cont(listener::PointerDown, move |_, press| {
        if press.state.count > 1
            && let Some(ed) = &click_ed
        {
            ed.active.set(false);
        }
    });
    let editor = editor.style(move |s| {
        let c = app.colours();
        s.flex_grow(1.0)
            .flex_basis(0.0)
            .min_width(0.0)
            .height_full()
            .color(c.foreground)
            .background(c.background)
    });
    Stack::horizontal()
        .children((strip, editor))
        .style(move |s| s.size_full().apply_if(app.active.get() != Some(id), |s| s.hide()))
}

/// Left of the code: the line numbers, and beside them the breakpoints and where a debugged program
/// waits. A click sets or removes a breakpoint.
fn margin(app: App, tab: Tab, ed: Editor) -> impl IntoView {
    const MARKS: f64 = 20.0;
    /// Between the line at its right and the code.
    const SPACE: f64 = 8.0;
    const RADIUS: f64 = 5.5;
    let over = RwSignal::new(None::<usize>);
    // Code lines are never wrapped here, so all have the same height.
    let height = {
        let ed = ed.clone();
        move || f64::from(ed.line_height(0))
    };
    let line_at = {
        let (height, viewport) = (height.clone(), ed.viewport);
        move |y: f64| ((y + viewport.get_untracked().y0) / height()).max(0.0) as usize
    };
    // With room for four numbers, so that it seldom moves the code.
    let count_tab = tab.clone();
    let numbers = Memo::new(move |_| {
        count_tab.edits.track();
        let digits = (count_tab.text().last_line() + 1).to_string().len().max(4);
        let letter = 0.6 * app.settings.with(|s| s.font_size) as f64;
        (digits as f64 * letter + 10.0).round()
    });
    let (paint_tab, style_tab) = (tab.clone(), tab.clone());
    let (viewport, cursor) = (ed.viewport, ed.cursor);
    let revision = ed.doc().cache_rev();
    let drawn = RefCell::new(Numbers::default());
    let move_at = line_at.clone();
    Canvas::new(move |cx, size| {
        let c = app.colours();
        paint_tab.edits.track();
        revision.track();
        let text = paint_tab.text();
        let (top, height) = (viewport.get().y0, height());
        let numbers = numbers.get();
        let edge = numbers + MARKS;
        let band = |line: usize| {
            Rect::from_origin_size((0.0, line as f64 * height - top), (size.width, height))
        };
        let line_of = |offset: usize| text.line_of_offset(offset.min(text.len()));

        // What is behind a line of the code goes on up to the margin.
        let caret = cursor.with(|cursor| {
            let mut regions = cursor.regions_iter();
            let first = regions.next().filter(|(start, end, _)| start == end);
            first.map(|(_, end, _)| line_of(end))
        });
        let paused = paint_tab.marks.borrow().now.map(line_of);
        if let Some(line) = caret {
            cx.fill(&band(line), c.line, 0.0);
        }
        if let Some(line) = paused {
            cx.fill(&band(line), c.paused, 0.0);
        }
        cx.fill(&Rect::new(0.0, 0.0, edge, size.height), c.bar, 0.0);
        cx.fill(&Rect::new(edge - 1.0, 0.0, edge, size.height), c.border, 0.0);

        let mut drawn = drawn.borrow_mut();
        drawn.follow(app.settings.with(|s| s.font_size), c.muted);
        let last =
            (((top + size.height) / height).ceil().max(0.0) as usize).min(text.last_line() + 1);
        for line in (top / height).max(0.0) as usize..last {
            let number = drawn.number(line + 1);
            let place = number.size();
            let y = band(line).y0 + (height - place.height) / 2.0;
            number.draw(cx, Point::new(numbers - 8.0 - place.width, y));
        }

        let mut dot = |line: usize, colour: Color| {
            let middle = Point::new(numbers + MARKS / 2.0 - 1.0, band(line).center().y);
            if middle.y > -RADIUS && middle.y < size.height + RADIUS {
                cx.fill(&Circle::new(middle, RADIUS), colour, 0.0);
            }
        };
        let lines = paint_tab.breakpoint_lines(&text);
        if let Some(line) = over.get().filter(|l| *l <= text.last_line() && !lines.contains(l)) {
            dot(line, c.danger.multiply_alpha(0.35));
        }
        let on_dot = paused.is_some_and(|line| lines.contains(&line));
        lines.into_iter().for_each(|line| dot(line, c.danger));
        if let Some(line) = paused {
            // On a breakpoint it is smaller, so that both can be seen.
            let half = if on_dot { 3.5 } else { 6.0 };
            let middle = Point::new(numbers + MARKS / 2.0 - 1.0, band(line).center().y);
            let mut arrow = BezPath::new();
            arrow.move_to(middle - (half * 0.8, half));
            arrow.line_to(middle + (half, 0.0));
            arrow.line_to(middle + (-half * 0.8, half));
            arrow.close_path();
            cx.fill(&arrow, c.warning, 0.0);
        }
    })
    .style(move |s| {
        style_tab.path.track();
        let cpp = style_tab.language() == Language::Cpp;
        s.width(numbers.get() + MARKS + SPACE)
            .flex_shrink(0.0)
            .height_full()
            .background(app.colours().background)
            .apply_if(cpp, |s| s.cursor(floem::style::CursorStyle::Pointer))
    })
    .on_event_cont(listener::PointerMove, move |_, moved| {
        let line = move_at(moved.current.logical_point().y);
        if over.get_untracked() != Some(line) {
            over.set(Some(line));
        }
    })
    .on_event_cont(listener::PointerLeave, move |_, _| over.set(None))
    .on_event_stop(listener::PointerDown, move |_, press| {
        app.toggle_breakpoint(&tab, line_at(press.state.logical_point().y));
    })
}

/// The line numbers that were drawn before. Making the letters again takes long.
#[derive(Default)]
struct Numbers {
    look: Option<(usize, Color)>,
    all: HashMap<usize, TextLayout>,
}

impl Numbers {
    /// More than this is left over from scrolling.
    const KEPT: usize = 512;

    fn follow(&mut self, font_size: usize, colour: Color) {
        let look = Some((font_size, colour));
        if self.look != look || self.all.len() > Self::KEPT {
            self.look = look;
            self.all.clear();
        }
    }

    fn number(&mut self, number: usize) -> &TextLayout {
        let (font_size, colour) = self.look.unwrap_or((14, Color::BLACK));
        self.all.entry(number).or_insert_with(|| {
            let family = [FamilyOwned::Name(CODE_FONT.into()), FamilyOwned::Monospace];
            let look = Attrs::new().family(&family).color(colour).font_size(font_size as f32);
            let mut layout = TextLayout::new();
            layout.set_text(&number.to_string(), AttrsList::new(look), None);
            layout
        })
    }
}

/// A field for several lines of text. `changed` gets the new text after each edit.
pub fn small_editor(
    app: App,
    text: &str,
    on_tab: impl Fn() + 'static,
    changed: impl Fn(String) + 'static,
) -> TextEditor {
    let keys = Rc::new(keymap());
    let editor = TextEditor::with_key_handler(text, move |ed, press| {
        if let Some(command) = commands::find(&press.key, press.modifiers) {
            app.run(command);
            return CommandExecuted::Yes;
        }
        if press.key == Key::Named(NamedKey::Tab) {
            on_tab();
            return CommandExecuted::Yes;
        }
        if is_paste(&press.key, press.modifiers) {
            paste(&ed.get_untracked());
            return CommandExecuted::Yes;
        }
        keys.handle_keypress(ed, press)
    });
    let editor = look(editor, app, WrapMethod::EditorWidth).editor_style(|s| {
        s.hide_gutter(true).current_line_color(Color::TRANSPARENT).scroll_beyond_last_line(false)
    });
    let ed = editor.editor().clone();
    calm_cursor(&ed);
    let style_ed = ed.clone();
    Effect::new(move |_| {
        style_ed.update_styling(plain_style(app.settings.with(|s| s.font_size)));
    });
    if let Some(doc) = ed.doc().text_document() {
        // An update does not always say from which editor it is: pasting doesn't.
        let text = doc.clone();
        doc.add_on_update(move |_| changed(text.text().to_string()));
    }
    editor.style(move |s| {
        let c = app.colours();
        s.size_full().color(c.foreground).background(c.background)
    })
}

/// Text without colours, a little smaller than the code.
pub fn plain_style(font_size: usize) -> Rc<dyn Styling> {
    Rc::new(
        SimpleStylingBuilder::default()
            .font_size(font_size.saturating_sub(1))
            .font_family(vec![FamilyOwned::Name(CODE_FONT.into()), FamilyOwned::Monospace])
            .build(),
    )
}
