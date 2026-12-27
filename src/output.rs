//! The Program log: what the program prints, with a keyboard that goes to the program.

use std::rc::Rc;

use floem::event::{EventCallbackConfig, EventPropagation, Phases};
use floem::prelude::*;
use floem::views::editor::command::{Command as EditorCommand, CommandExecuted};
use floem::views::editor::core::cursor::Cursor;
use floem::views::editor::core::editor::EditType;
use floem::views::editor::core::selection::Selection;
use floem::views::editor::core::xi_rope::{Interval, Rope, RopeDelta};
use floem::views::editor::id::EditorId;
use floem::views::editor::keypress::KeypressMap;
use floem::views::editor::phantom_text::PhantomTextLine;
use floem::views::editor::text::{Document, DocumentPhantom, PreeditData, WrapMethod};
use floem::views::editor::text_document::TextDocument;
use floem::views::editor::{Editor, EditorStyle};

use crate::app::{App, Panel};
use crate::caret::calm_cursor;
use crate::commands;
use crate::editor::{clipboard_text, is_paste, look, plain_style};

const FIRST: EventCallbackConfig = EventCallbackConfig { phases: Phases::CAPTURE };

/// What a program has printed. Floem's own document keeps every edit for undo, which would never
/// stop growing under a program that prints without end.
#[derive(Clone)]
pub struct OutputText {
    text: RwSignal<Rope>,
    rev: RwSignal<u64>,
    preedit: PreeditData,
}

impl OutputText {
    pub fn new() -> Self {
        Self {
            text: RwSignal::new(Rope::default()),
            rev: RwSignal::new(0),
            preedit: PreeditData::new(Scope::current()),
        }
    }

    pub fn text(&self) -> Rope {
        self.text.get_untracked()
    }

    /// Puts `new` in the place of everything from the offset `from`.
    pub fn replace_end(&self, from: usize, new: &str, editor: Option<&Editor>) {
        let old = self.text();
        let delta = RopeDelta::simple_edit(Interval::new(from, old.len()), new.into(), old.len());
        Effect::batch(|| {
            self.text.set(delta.apply(&old));
            self.rev.update(|rev| *rev += 1);
            if let Some(editor) = editor {
                let mut cursor = editor.cursor.get_untracked();
                cursor.apply_delta(&delta);
                editor.cursor.set(cursor);
            }
        });
    }
}

/// Sends what is typed to the program instead of putting it into the text.
struct OutputDocument {
    text: OutputText,
    app: App,
}

impl DocumentPhantom for OutputDocument {
    fn phantom_text(&self, _: EditorId, style: &EditorStyle, line: usize) -> PhantomTextLine {
        let typing = self.preedit_phantom(Some(style.preedit_underline_color()), line);
        PhantomTextLine { text: typing.into_iter().collect() }
    }

    fn has_multiline_phantom(&self, _: EditorId, _: &EditorStyle) -> bool {
        false
    }
}

impl Document for OutputDocument {
    fn text(&self) -> Rope {
        self.text.text()
    }

    fn cache_rev(&self) -> RwSignal<u64> {
        self.text.rev
    }

    fn preedit(&self) -> PreeditData {
        self.text.preedit.clone()
    }

    fn run_command(
        &self,
        ed: &Editor,
        command: &EditorCommand,
        count: Option<usize>,
        held: Modifiers,
    ) -> CommandExecuted {
        // Moving, selecting and copying, as in a document of Floem.
        let scope = Scope::new();
        let done = TextDocument::new(scope, self.text.text()).run_command(ed, command, count, held);
        scope.dispose();
        done
    }

    fn receive_char(&self, _: &Editor, typed: &str) {
        self.app.typed_to_program();
        if let Some(running) = self.app.jobs.running() {
            running.type_text(typed);
            self.app.follow_output();
        }
    }

    /// Only [`OutputText::replace_end`] changes it.
    fn edit(&self, _: &mut dyn Iterator<Item = (Selection, &str)>, _: EditType) {}
}

pub fn output(app: App) -> impl IntoView {
    let keys = Rc::new(KeypressMap::default());
    let editor = TextEditor::with_key_handler("", move |ed, press| {
        // The end of the input for a program, and nothing else while one runs.
        let ends_input = press.modifiers == Modifiers::CONTROL
            && matches!(&press.key, Key::Character(c) if c.eq_ignore_ascii_case("d"))
            && app.jobs.running().is_some();
        if !ends_input && let Some(command) = commands::find(&press.key, press.modifiers) {
            app.run(command);
            return CommandExecuted::Yes;
        }
        app.typed_to_program();
        if let Some(running) = app.jobs.running() {
            let control = press.modifiers == Modifiers::CONTROL;
            let nothing_selected = ed
                .get_untracked()
                .cursor
                .with_untracked(|c| c.get_selection().is_none_or(|(a, b)| a == b));
            match &press.key {
                Key::Named(NamedKey::Enter) => running.type_text("\n"),
                Key::Named(NamedKey::Backspace) => running.backspace(),
                Key::Named(NamedKey::Tab) => running.type_text("\t"),
                // The end of the input: Ctrl+D on Mac, Ctrl+Z on Windows.
                Key::Character(c) if control && matches!(c.as_str(), "d" | "D" | "z" | "Z") => {
                    running.end_input()
                }
                Key::Character(c) if control && nothing_selected && c.eq_ignore_ascii_case("c") => {
                    running.stop()
                }
                key if is_paste(key, press.modifiers) => {
                    if let Some(text) = clipboard_text() {
                        running.type_text(&text);
                    }
                }
                _ => return keys.handle_keypress(ed, press),
            }
            app.follow_output();
            return CommandExecuted::Yes;
        }
        keys.handle_keypress(ed, press)
    })
    .use_doc(Rc::new(OutputDocument { text: app.jobs.output.get_untracked(), app }))
    .read_only();
    let editor = look(editor, app, WrapMethod::EditorWidth).editor_style(|s| {
        s.hide_gutter(true)
            .current_line_color(floem::peniko::Color::TRANSPARENT)
            .scroll_beyond_last_line(false)
    });
    let ed = editor.editor().clone();
    calm_cursor(&ed, || true);
    app.jobs.output_editor.set(Some(ed.clone()));
    let style_ed = ed.clone();
    Effect::new(move |_| {
        style_ed.update_styling(plain_style(app.settings.with(|s| s.environment.log_font_size)));
    });
    editor
        // Before the parts inside, which keep these to themselves when they scroll.
        .on_event_with_config(listener::PointerWheel, FIRST, move |_, wheel| {
            // At once, or new output takes the view back to the end.
            if wheel.scroll_delta(None, None).y < 0.0 {
                app.hold_output();
            } else {
                app.output_moved();
            }
            EventPropagation::Continue
        })
        .on_event_with_config(listener::PointerDown, FIRST, move |_, _| {
            app.hold_output();
            EventPropagation::Continue
        })
        .on_event_with_config(listener::PointerUp, FIRST, move |_, _| {
            app.output_moved();
            EventPropagation::Continue
        })
        .on_cleanup(move || app.jobs.output_editor.set(None))
        .style(move |s| {
            let c = app.colours();
            s.size_full().color(c.foreground).background(c.background)
        })
}

/// The selected output, or all of the log that is in front.
pub fn copy(app: App) {
    if app.panel.get_untracked() == Panel::BuildLog {
        let lines = app.jobs.build_log.get_untracked();
        let text: Vec<String> = lines.into_iter().map(|line| line.text).collect();
        let _ = floem::Clipboard::set_contents(text.join("\n"));
        return;
    }
    let text = app.jobs.output.get_untracked().text();
    let selection = app
        .jobs
        .output_editor
        .get_untracked()
        .and_then(|ed| ed.cursor.with_untracked(Cursor::get_selection))
        .filter(|(a, b)| a != b);
    let chosen = match selection {
        Some((a, b)) => text.slice_to_cow(a.min(b)..a.max(b)).into_owned(),
        None => text.to_string(),
    };
    let _ = floem::Clipboard::set_contents(chosen);
}
