//! The code editor: Floem's text editor with our colours, marks and keys.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use floem::ViewId;
use floem::event::{EventCallbackConfig, EventPropagation, Phases};
use floem::kurbo::{BezPath, Circle, Point, Rect};
use floem::prelude::*;
use floem::style::TextOverflow;
use floem::text::{Affinity, Attrs, AttrsList, FamilyOwned, OverflowWrap, TextLayout, WordBreak};
use floem::ui_events::pointer::PointerButton;
use floem::views::editor::command::{Command as EditorCommand, CommandExecuted};
use floem::views::editor::core::buffer::rope_text::RopeText;
use floem::views::editor::core::command::{EditCommand, MoveCommand};
use floem::views::editor::core::cursor::{Cursor, CursorAffinity, CursorMode};
use floem::views::editor::core::editor::EditType;
use floem::views::editor::core::indent::IndentStyle;
use floem::views::editor::core::mode::Mode;
use floem::views::editor::core::selection::{SelRegion, Selection};
use floem::views::editor::core::xi_rope::Rope;
use floem::views::editor::id::EditorId;
use floem::views::editor::keypress::{KeypressKey, KeypressMap};
use floem::views::editor::layout::{LineExtraStyle, TextLayoutLine};
use floem::views::editor::phantom_text::PhantomTextLine;
use floem::views::editor::text::{
    Document, DocumentPhantom, PreeditData, RenderWhitespace, SimpleStylingBuilder, Styling,
    WrapMethod,
};
use floem::views::editor::text_document::TextDocument;
use floem::views::editor::{Editor, EditorStyle};
use rustblock_core::Language;
use rustblock_core::diagnostics::Severity;
use rustblock_core::editing::{Indent, Spaces};
use rustblock_core::highlight::States;
use rustblock_core::search;
use rustblock_core::settings::Settings;

use crate::app::App;
use crate::caret::{self, calm_cursor};
use crate::commands;
use crate::debug::Hover;
use crate::tab::{Tab, TabData, TabId, caret, same_start, selected};
use crate::theme::Palette;
use crate::typist::{Suggester, Typist};
use crate::ui::drop_down::{Item, Owner};

pub const CODE_FONT: &str = "IBM Plex Mono";

/// Colours the code and draws the marks of a tab.
struct CodeStyle {
    id: u64,
    font_size: usize,
    fonts: Vec<FamilyOwned>,
    tab_size: usize,
    palette: &'static Palette,
    tab: Tab,
    colours: RefCell<Colouring>,
    /// What is further to the right is marked.
    beyond: Option<f64>,
}

#[derive(Default)]
pub struct Colouring {
    text: Rope,
    pub states: States,
}

impl Colouring {
    /// Forgets the lines from the first one that is different in `text`.
    pub fn follow(&mut self, text: &Rope) {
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

    fn tab_width(&self, _: EditorId, _: usize) -> usize {
        self.tab_size
    }

    /// `caret` draws it.
    fn paint_caret(&self, _: EditorId, _: usize) -> bool {
        false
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
        let height = f64::from(self.line_height(edid, line));
        let width = layout.text.size().width;
        if let Some(beyond) = self.beyond.filter(|beyond| *beyond < width) {
            layout.extra_style.push(LineExtraStyle {
                x: beyond,
                y: 0.0,
                width: Some(width - beyond),
                height,
                bg_color: Some(self.palette.danger.multiply_alpha(0.18)),
                under_line: None,
                wave_line: None,
            });
        }
        let marks = self.tab.marks.borrow();
        if *marks == Default::default() {
            return;
        }
        let text = self.tab.text();
        let at = TabData::line_range(&text, line);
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
        let first = marks.same.partition_point(|m| m.end < at.start);
        for found in marks.same.iter().skip(first).take_while(|m| m.start <= at.end) {
            add(found.start, found.end, Some(self.palette.found), None);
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
    suggester: Suggester,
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
        if !self.typist.typed(ed, typed) {
            self.doc.receive_char(ed, typed);
        }
        self.suggester.typed(ed, typed);
    }

    fn edit(&self, edits: &mut dyn Iterator<Item = (Selection, &str)>, kind: EditType) {
        self.doc.edit(edits, kind);
    }

    fn text_document(&self) -> Option<&TextDocument> {
        Some(&self.doc)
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
    if !cfg!(target_os = "macos") {
        add(Key::Named(NamedKey::Home), main, EditorCommand::Move(MoveCommand::DocumentStart));
        add(Key::Named(NamedKey::End), main, EditorCommand::Move(MoveCommand::DocumentEnd));
        // To where the next word starts, as in Code::Blocks.
        add(Key::Named(NamedKey::ArrowRight), main, EditorCommand::Move(MoveCommand::WordForward));
        let cut = EditorCommand::Edit(EditCommand::ClipboardCut);
        add(Key::Named(NamedKey::Delete), Modifiers::SHIFT, cut);
        let copy = EditorCommand::Edit(EditCommand::ClipboardCopy);
        add(Key::Named(NamedKey::Insert), main, copy);
    }
    map
}

fn main_key(held: Modifiers) -> bool {
    let main = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };
    held == main
}

pub fn is_paste(key: &Key, held: Modifiers) -> bool {
    matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("v")) && main_key(held)
        || *key == Key::Named(NamedKey::Insert) && held == Modifiers::SHIFT
}

/// Ctrl with an arrow, through the parts of a name.
fn camel_move(ed: &Editor, key: &Key, held: Modifiers) -> bool {
    let words = if cfg!(target_os = "macos") { Modifiers::ALT } else { Modifiers::CONTROL };
    let forward = match key {
        Key::Named(NamedKey::ArrowRight) => true,
        Key::Named(NamedKey::ArrowLeft) => false,
        _ => return false,
    };
    if held - Modifiers::SHIFT != words {
        return false;
    }
    let from = ed.cursor.with_untracked(|cursor| cursor.regions_iter().next());
    let Some((start, end, _)) = from else { return false };
    let to = search::camel_step(&ed.text().to_string(), end, forward);
    let start = if held.contains(Modifiers::SHIFT) { start } else { to };
    ed.cursor.set(selected(start..to));
    true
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

/// From a bracket at the cursor to its partner, and with the same key back.
pub fn go_to_brace(tab: &Tab) {
    if let Some(other) = brackets(tab, tab.offset()).get(1) {
        tab.select(*other..*other);
    }
}

/// The font that was chosen, then the ones that are always there.
pub fn code_fonts(chosen: &str) -> Vec<FamilyOwned> {
    let chosen = Some(chosen.trim()).filter(|name| !name.is_empty());
    let chosen = chosen.map(|name| FamilyOwned::Name(name.to_string()));
    chosen
        .into_iter()
        .chain([FamilyOwned::Name(CODE_FONT.into()), FamilyOwned::Monospace])
        .collect()
}

/// The same for a view that is no editor.
pub fn font_names(chosen: &str) -> String {
    let chosen = chosen.trim();
    if chosen.is_empty() { CODE_FONT.into() } else { format!("{chosen}, {CODE_FONT}") }
}

/// How wide a letter of the code is.
fn letter_width(settings: &Settings) -> f64 {
    let family = code_fonts(&settings.editing.font);
    let look = Attrs::new().family(&family).font_size(settings.font_size as f32);
    let mut layout = TextLayout::new();
    layout.set_text("0000000000", AttrsList::new(look), None);
    layout.size().width / 10.0
}

/// The line that shows how wide the code should be.
fn right_margin(app: App, ed: &Editor) -> impl IntoView + use<> {
    let viewport = ed.viewport;
    let left = Memo::new(move |_| {
        app.settings.with(|s| {
            s.editing.right_margin.then(|| s.editing.right_margin_column as f64 * letter_width(s))
        })
    });
    Empty::new().style(move |s| {
        let left = left.get().map(|left| left - viewport.get().x0).filter(|left| *left >= 0.0);
        s.absolute()
            .inset_left(left.unwrap_or(0.0))
            .inset_top(0.0)
            .width(1.0)
            .height_full()
            .background(app.colours().border)
            .pointer_events_none()
            .apply_if(left.is_none(), |s| s.hide())
    })
}

/// How every editor looks, also the one with the output.
pub fn look(editor: TextEditor, app: App, wraps: impl Fn() -> bool + Copy + 'static) -> TextEditor {
    /// The bar for scrolling lies over the end of the rows, where a letter would be under it.
    const BAR: f64 = 10.0;
    let viewport = editor.editor().viewport;
    let width = Memo::new(move |_| {
        // The space after the last word counts too, and would bring the other bar.
        let space = 0.6 * app.settings.with(|s| s.font_size) as f64;
        (viewport.with(|seen| seen.width()) - BAR - space).max(100.0) as f32
    });
    editor.editor_style(move |s| {
        let c = app.colours();
        let width = width.get();
        s.wrap_method(if wraps() { WrapMethod::WrapWidth { width } } else { WrapMethod::None })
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
    let typist = Typist::new(app, tab.clone());
    let suggester = Suggester::new(typist.clone());
    let (keys_typist, keys_suggester) = (typist.clone(), suggester.clone());
    let editor = TextEditor::with_key_handler("", move |ed, press| {
        if let Some(command) = commands::find(&press.key, press.modifiers) {
            app.run(command);
            return CommandExecuted::Yes;
        }
        let ed_now = ed.get_untracked();
        if press.modifiers.is_empty() && keys_suggester.key(&ed_now, &press.key) {
            return CommandExecuted::Yes;
        }
        match &press.key {
            Key::Named(NamedKey::Escape) if app.find.open.get_untracked() => {
                app.find.close(app);
                return CommandExecuted::Yes;
            }
            Key::Named(NamedKey::Enter)
                if (press.modifiers - Modifiers::SHIFT).is_empty()
                    && keys_typist.new_line(&ed_now) =>
            {
                return CommandExecuted::Yes;
            }
            Key::Named(NamedKey::Backspace)
                if press.modifiers.is_empty() && keys_typist.backspace(&ed_now) =>
            {
                return CommandExecuted::Yes;
            }
            Key::Named(NamedKey::Tab) if (press.modifiers - Modifiers::SHIFT).is_empty() => {
                let lines = ed_now.text();
                let step = app.settings.with_untracked(|s| s.editing.indent(lines.lines(..)));
                indent(&ed_now, step, press.modifiers);
                return CommandExecuted::Yes;
            }
            Key::Named(NamedKey::Home)
                if (press.modifiers - Modifiers::SHIFT).is_empty()
                    && app.settings.with_untracked(|s| s.editing.simple_home) =>
            {
                let start = EditorCommand::Move(MoveCommand::LineStart);
                return ed_now.doc().run_command(&ed_now, &start, None, press.modifiers);
            }
            key if app.settings.with_untracked(|s| s.editing.camel_case)
                && camel_move(&ed_now, key, press.modifiers) =>
            {
                return CommandExecuted::Yes;
            }
            key if is_paste(key, press.modifiers) => {
                paste(&ed_now);
                return CommandExecuted::Yes;
            }
            _ => {}
        }
        let listed = keys_suggester.is_open();
        let done = keys.handle_keypress(ed, press);
        if press.key == Key::Named(NamedKey::Backspace) && listed {
            keys_suggester.look(&ed_now, false);
        }
        done
    })
    .use_doc(Rc::new(CodeDocument { doc: tab.doc.clone(), typist, suggester: suggester.clone() }))
    .with_editor_mut(|ed| {
        ed.cursor_info.blink_interval =
            Rc::new(move || app.settings.with_untracked(|s| s.editing.caret_period));
    });
    // `margin` has the line numbers.
    let look_tab = tab.clone();
    let editor = look(editor, app, move || app.settings.with(|s| s.editing.word_wrap))
        .editor_style(move |s| {
            let c = app.colours();
            look_tab.path.track();
            let editing = app.settings.with(|s| s.editing.clone());
            let text = look_tab.text();
            let indent = editing.indent(text.lines(..));
            s.hide_gutter(true)
                .current_line_color(if editing.caret_line { c.line } else { Color::TRANSPARENT })
                .cursor_surrounding_lines(editing.caret_buffer)
                .scroll_beyond_last_line(editing.scroll_past_end)
                .indent_guide(editing.guides)
                .indent_guide_color(c.muted.multiply_alpha(0.35))
                .visible_whitespace(c.muted.multiply_alpha(0.6))
                .render_white_space(match editing.spaces {
                    Spaces::Hidden => RenderWhitespace::None,
                    Spaces::Ends => RenderWhitespace::Boundary,
                    Spaces::Always => RenderWhitespace::All,
                })
                .indent_style(if indent.tabs {
                    IndentStyle::Tabs
                } else {
                    IndentStyle::Spaces(indent.size as u8)
                })
        });

    let ed = editor.editor().clone();
    ed.cursor.set(caret(tab.start.get()));
    let (ed_strip, list_ed) = (ed.clone(), ed.clone());
    calm_cursor(&ed, move || app.settings.with(|s| s.editing.caret_blinks));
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
            fonts: app.settings.with(|s| code_fonts(&s.editing.font)),
            tab_size: app.settings.with(|s| s.editing.tab_size),
            palette: app.colours(),
            tab: style_tab.clone(),
            colours: RefCell::default(),
            beyond: app.settings.with(|s| {
                let column = s.editing.right_margin_column as f64;
                s.editing.beyond_margin.then(|| column * letter_width(s))
            }),
        }));
        id
    });
    let mark_tab = tab.clone();
    Effect::new(move |_| {
        mark_tab.edits.track();
        let offset = ed.cursor.with(Cursor::offset);
        let (wanted, how, braces) = app
            .settings
            .with(|s| (s.editing.highlight_word, s.editing.same_words, s.editing.highlight_braces));
        let found = if braces { brackets(&mark_tab, offset) } else { Vec::new() };
        let chosen = ed.cursor.with(|cursor| cursor.regions_iter().next());
        let same = match chosen.filter(|(start, end, _)| wanted && start != end) {
            Some((start, end, _)) => {
                let chosen = start.min(end)..start.max(end);
                search::same_words(&mark_tab.text().to_string(), chosen, how)
            }
            None => Vec::new(),
        };
        mark_tab.mark(|marks| {
            marks.brackets = found;
            marks.same = same;
        });
    });

    let id = tab.id;
    let strip = margin(app, tab.clone(), ed_strip);
    let click_ed = tab.editor.get_untracked();
    // Else the smallest move of the hand after a double click cuts the chosen word.
    let clicked = editor.view_id();
    let editor = editor.on_event_cont(listener::PointerDown, move |_, press| {
        if press.button == Some(PointerButton::Secondary) {
            context_menu(app, clicked, press.state.logical_point());
        }
        if press.state.count > 1
            && let Some(ed) = &click_ed
        {
            ed.active.set(false);
        }
    });
    let editor = hover(app, &tab, &list_ed, editor);
    // Before the editor scrolls.
    let first = EventCallbackConfig { phases: Phases::CAPTURE };
    let turned = Cell::new(0.0);
    let editor = editor.on_event_with_config(listener::PointerWheel, first, move |_, wheel| {
        if !main_key(wheel.state.modifiers) {
            return EventPropagation::Continue;
        }
        // Half a notch of a wheel, for which a touchpad sends many small steps.
        turned.set(turned.get() + wheel.scroll_delta(None, None).y);
        if turned.get().abs() >= 50.0 {
            app.zoom(if turned.get() < 0.0 { 1 } else { -1 });
            turned.set(0.0);
        }
        EventPropagation::Stop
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
    let list = suggester.view(&list_ed);
    let right = right_margin(app, &list_ed);
    let caret = caret::caret(app, &list_ed);
    let value = hover_view(app, id, &list_ed);
    let asked = tab.asked;
    Effect::new(move |_| {
        if asked.get() > 0 {
            Effect::untrack(|| suggester.look(&list_ed, true));
        }
    });
    let editor = Stack::horizontal()
        .children((editor, right, caret, list, value))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    Stack::horizontal()
        .children((strip, editor))
        .style(move |s| s.size_full().apply_if(app.active.get() != Some(id), |s| s.hide()))
}

/// Shows the value of what the pointer rests on, while a debugged program waits.
fn hover(app: App, tab: &Tab, ed: &Editor, editor: TextEditor) -> TextEditor {
    const REST: Duration = Duration::from_millis(350);
    let (ed, tab) = (ed.clone(), tab.clone());
    let waiting: Rc<Cell<Option<Timer>>> = Rc::default();
    let shown = app.debug.hover;
    let stop = {
        let waiting = waiting.clone();
        move || {
            if let Some(timer) = waiting.take() {
                timer.cancel();
            }
        }
    };
    let leave = {
        let stop = stop.clone();
        move || {
            stop();
            if shown.with_untracked(Option::is_some) {
                shown.set(None);
            }
        }
    };
    let (press, turn) = (leave.clone(), leave.clone());
    editor
        .on_event_cont(listener::PointerMove, move |_, moved| {
            if app.debug.pause.with_untracked(Option::is_none)
                || !app.settings.with_untracked(|s| s.debugging.evaluate)
            {
                return;
            }
            stop();
            let at = moved.current.logical_point() + ed.viewport.get_untracked().origin().to_vec2();
            let (offset, inside, _) = ed.offset_of_point(Mode::Normal, at);
            let on =
                |hover: &Option<Hover>| hover.as_ref().is_some_and(|h| h.range.contains(&offset));
            if inside && shown.with_untracked(on) {
                return;
            }
            if shown.with_untracked(Option::is_some) {
                shown.set(None);
            }
            // No button is held, as it is while text is chosen.
            if inside && moved.current.buttons.is_empty() {
                let tab = tab.clone();
                let look = move || Effect::untrack(|| app.look_under(&tab, offset));
                waiting.set(Some(Timer::after(REST, look)));
            }
        })
        .on_event_cont(listener::PointerLeave, move |_, _| leave())
        .on_event_cont(listener::PointerDown, move |_, _| press())
        .on_event_cont(listener::PointerWheel, move |_, _| turn())
}

fn hover_view(app: App, id: TabId, ed: &Editor) -> impl IntoView + use<> {
    const WIDTH: f64 = 460.0;
    let ed = ed.clone();
    let hover = Memo::new(move |_| {
        app.debug.hover.get().filter(|hover| hover.tab == id && hover.value.is_some())
    });
    let text = move || {
        let value = hover.get().and_then(|hover| hover.value);
        value.map(|v| format!("{} = {}", v.name, v.value)).unwrap_or_default()
    };
    let kind = move || {
        let value = hover.get().and_then(|hover| hover.value);
        value.map(|value| value.kind).unwrap_or_default()
    };
    Stack::vertical()
        .children((
            Label::new(text).style(|s| {
                s.max_width_full().text_overflow(TextOverflow::Wrap {
                    overflow_wrap: OverflowWrap::Anywhere,
                    word_break: WordBreak::Normal,
                })
            }),
            Label::new(kind).style(move |s| {
                s.max_width_full()
                    .text_ellipsis()
                    .color(app.colours().muted)
                    .apply_if(kind().is_empty(), |s| s.hide())
            }),
        ))
        .style(move |s| {
            let c = app.colours();
            let s = s.absolute().max_width(WIDTH).pointer_events_none();
            let Some(hover) = hover.get() else { return s.hide() };
            let seen = ed.viewport.get();
            let start = hover.range.start.min(ed.text().len());
            let (above, below) = ed.points_of_offset(start, CursorAffinity::Forward);
            let left = (below.x - seen.x0).min(seen.width() - WIDTH).max(0.0);
            let s = s.inset_left(left);
            // Over the code when there is no room under it.
            let s = if below.y - seen.y0 + 90.0 < seen.height() {
                s.inset_top(below.y - seen.y0 + 2.0)
            } else {
                s.inset_bottom(seen.y1 - above.y + 2.0)
            };
            s.gap(2.0)
                .padding_horiz(8.0)
                .padding_vert(5.0)
                .font_family(CODE_FONT.to_string())
                .font_size(13.0)
                .color(c.foreground)
                .background(c.surface_2)
                .border(1.0)
                .border_radius(4.0)
                .border_color(c.border)
                .z_index(4)
        })
}

/// What a right click offers, with the words of Code::Blocks.
fn context_menu(app: App, view: ViewId, at: Point) {
    const WIDTH: f64 = 280.0;
    use commands::Command::*;
    let parts: [&[commands::Command]; 4] = [
        &[Cut, Copy, Paste, SelectAll],
        &[Breakpoint, RunToCursor, Bookmark],
        &[CommentLines, Uncomment],
        &[Brace, FindInFiles],
    ];
    let mut items = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            items.push(Item::Line);
        }
        items.extend(Effect::untrack(|| {
            part.iter().map(|command| Item::command(app, *command)).collect::<Vec<_>>()
        }));
    }
    let place = view.visual_rect().origin() + at.to_vec2();
    let right = app.window_width.get_untracked() - WIDTH;
    let corner = Point::new(place.x.min(right).max(0.0), place.y);
    app.menus.show_at(Owner::Code, items, view, corner, place.y, WIDTH);
}

/// Left of the code: the line numbers, and beside them the breakpoints and where a debugged program
/// waits. A click sets or removes a breakpoint.
fn margin(app: App, tab: Tab, ed: Editor) -> impl IntoView {
    const MARKS: f64 = 20.0;
    /// Between the line at its right and the code.
    const SPACE: f64 = 8.0;
    const RADIUS: f64 = 5.5;
    let over = RwSignal::new(None::<usize>);
    let height = {
        let ed = ed.clone();
        move || f64::from(ed.line_height(0))
    };
    let line_at = {
        let (height, viewport) = (height.clone(), ed.viewport);
        let ed = ed.clone();
        move |y: f64| {
            let y = y + viewport.get_untracked().y0;
            if app.settings.with_untracked(|s| s.editing.word_wrap) {
                let (offset, ..) = ed.offset_of_point(Mode::Insert, Point::new(0.0, y));
                ed.line_of_offset(offset)
            } else {
                (y / height()).max(0.0) as usize
            }
        }
    };
    // With room for four numbers, so that it seldom moves the code.
    let count_tab = tab.clone();
    let numbers = Memo::new(move |_| {
        if !app.settings.with(|s| s.editing.line_numbers) {
            return 0.0;
        }
        count_tab.edits.track();
        let digits = (count_tab.text().last_line() + 1).to_string().len().max(4);
        let letter = 0.6 * app.settings.with(|s| s.font_size) as f64;
        (digits as f64 * letter + 10.0).round()
    });
    let (paint_tab, style_tab) = (tab.clone(), tab.clone());
    let (viewport, cursor, screen) = (ed.viewport, ed.cursor, ed.screen_lines);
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
        // A line that is half scrolled away must not be drawn over the tabs.
        cx.clip(&Rect::new(0.0, 0.0, size.width, size.height));
        let (wrapped, caret_line, numbered) = app
            .settings
            .with(|s| (s.editing.word_wrap, s.editing.caret_line, s.editing.line_numbers));
        // A line that is wrapped takes several rows. Floem knows where the lines in view are; for
        // any other it would count the rows of half the file, each time this is drawn.
        let in_view: Vec<(usize, f64)> =
            if wrapped { screen.with(|seen| seen.iter_lines_y().collect()) } else { Vec::new() };
        let below = screen.with(|seen| {
            seen.lines.last().and_then(|last| seen.info(*last)).map_or(top, |i| i.vline_y + height)
        });
        let start = |line: usize| {
            if !wrapped {
                return line as f64 * height;
            }
            match in_view.binary_search_by_key(&line, |(line, _)| *line) {
                Ok(at) => in_view[at].1,
                Err(0) => top - 100.0 * height,
                Err(_) => below + 100.0 * height,
            }
        };
        let band =
            |line: usize| Rect::from_origin_size((0.0, start(line) - top), (size.width, height));
        let line_of = |offset: usize| text.line_of_offset(offset.min(text.len()));
        // Where the last row of a line ends.
        let bottom = |line: usize| {
            let last = in_view.last().is_some_and(|(last, _)| *last == line);
            if wrapped && last {
                below - top
            } else if wrapped && in_view.iter().any(|(seen, _)| *seen == line) {
                band(line + 1).y0
            } else {
                band(line).y1
            }
        };

        // What is behind a line of the code goes on up to the margin.
        let caret = cursor.with(|cursor| {
            let mut regions = cursor.regions_iter();
            let first = regions.next().filter(|(start, end, _)| start == end);
            first.map(|(_, end, _)| line_of(end))
        });
        let paused = paint_tab.marks.borrow().now.map(line_of);
        if let Some(line) = caret.filter(|_| caret_line) {
            cx.fill(&band(line), c.line, 0.0);
        }
        if let Some(line) = paused {
            cx.fill(&band(line), c.paused, 0.0);
        }
        cx.fill(&Rect::new(0.0, 0.0, edge, size.height), c.bar, 0.0);
        cx.fill(&Rect::new(edge - 1.0, 0.0, edge, size.height), c.border, 0.0);

        let mut drawn = drawn.borrow_mut();
        drawn.follow(app.settings.with(|s| s.font_size), c.muted);
        let end = text.last_line() + 1;
        let seen = if !numbered {
            0..0
        } else if wrapped {
            let lines = in_view.first().zip(in_view.last());
            lines.map_or(0..0, |(first, last)| first.0..(last.0 + 1).min(end))
        } else {
            let last = ((top + size.height) / height).ceil().max(0.0) as usize;
            (top / height).max(0.0) as usize..last.min(end)
        };
        for line in seen {
            let number = drawn.number(line + 1);
            let place = number.size();
            let y = band(line).y0 + (height - place.height) / 2.0;
            number.draw(cx, Point::new(numbers - 8.0 - place.width, y));
        }

        if app.settings.with(|s| s.editing.change_bar) {
            paint_tab.changes.with(|changes| {
                for (first, last, saved) in changes.lines(&text) {
                    let bar = Rect::new(edge + 1.0, band(first).y0, edge + 4.0, bottom(last));
                    if bar.y1 > 0.0 && bar.y0 < size.height {
                        let colour = if saved { c.tool_green } else { c.tool_yellow };
                        cx.fill(&bar, colour, 0.0);
                    }
                }
            });
        }
        for line in paint_tab.bookmark_lines(&text) {
            let (left, middle) = (numbers + 5.0, band(line).center().y);
            if middle < -height || middle > size.height + height {
                continue;
            }
            // A ribbon, beside which a breakpoint can still be seen.
            let mut ribbon = BezPath::new();
            ribbon.move_to((left, middle - 7.0));
            ribbon.line_to((left + 9.0, middle - 7.0));
            ribbon.line_to((left + 9.0, middle + 7.0));
            ribbon.line_to((left + 4.5, middle + 3.0));
            ribbon.line_to((left, middle + 7.0));
            ribbon.close_path();
            cx.fill(&ribbon, c.blue, 0.0);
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
        cx.clear_clip();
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
        if app.settings.with_untracked(|s| s.editing.click_breakpoints) {
            app.toggle_breakpoint(&tab, line_at(press.state.logical_point().y));
        }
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

/// Tab and Shift+Tab in code, which Floem does without looking at the settings: it puts a tab in
/// place of what is selected.
pub fn indent(ed: &Editor, step: Indent, held: Modifiers) {
    if ed.read_only.get_untracked() {
        return;
    }
    let chosen = ed.cursor.with_untracked(|cursor| cursor.edit_selection(&ed.rope_text()));
    let ranges: Vec<_> = chosen.regions().iter().map(|one| one.min()..one.max()).collect();
    let edits = step.tab(&ed.text().to_string(), &ranges, held.contains(Modifiers::SHIFT));
    if edits.is_empty() {
        return;
    }
    let moved = |at: usize| {
        let before = edits.iter().filter(|(range, _)| range.start <= at);
        before.fold(at, |now, (range, new)| now + new.len() - (at.min(range.end) - range.start))
    };
    let mut after = Selection::new();
    for one in chosen.regions() {
        let (start, end) = (moved(one.start), moved(one.end));
        after.add_region(SelRegion::new(start, end, CursorAffinity::Backward, None));
    }
    let mut places = edits.iter().map(|(range, new)| {
        let place = Selection::region(range.start, range.end, CursorAffinity::Backward);
        (place, new.as_str())
    });
    ed.doc().edit(&mut places, EditType::Other);
    ed.cursor.set(Cursor::new(CursorMode::Insert(after), None, None));
}

/// A field for several lines of text. `changed` gets the new text after each edit.
pub fn small_editor(
    app: App,
    text: &str,
    on_tab: impl Fn(&Editor, Modifiers) + 'static,
    changed: impl Fn(String) + 'static,
) -> TextEditor {
    let keys = Rc::new(keymap());
    let editor = TextEditor::with_key_handler(text, move |ed, press| {
        if let Some(command) = commands::find(&press.key, press.modifiers) {
            app.run(command);
            return CommandExecuted::Yes;
        }
        if press.key == Key::Named(NamedKey::Tab) {
            on_tab(&ed.get_untracked(), press.modifiers);
            return CommandExecuted::Yes;
        }
        if is_paste(&press.key, press.modifiers) {
            paste(&ed.get_untracked());
            return CommandExecuted::Yes;
        }
        keys.handle_keypress(ed, press)
    });
    let editor = look(editor, app, || true).editor_style(|s| {
        s.hide_gutter(true).current_line_color(Color::TRANSPARENT).scroll_beyond_last_line(false)
    });
    let ed = editor.editor().clone();
    calm_cursor(&ed, move || app.settings.with(|s| s.editing.caret_blinks));
    let style_ed = ed.clone();
    Effect::new(move |_| {
        style_ed.update_styling(plain_style(app.settings.with(|s| s.font_size.saturating_sub(1))));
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

/// Text without colours.
pub fn plain_style(font_size: usize) -> Rc<dyn Styling> {
    Rc::new(
        SimpleStylingBuilder::default()
            .font_size(font_size)
            .font_family(vec![FamilyOwned::Name(CODE_FONT.into()), FamilyOwned::Monospace])
            .build(),
    )
}
