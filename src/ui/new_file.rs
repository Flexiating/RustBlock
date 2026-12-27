//! The dialogs for ready-made code: a new file from a template, and what an abbreviation asks for.

use floem::prelude::*;
use floem::style::{CursorStyle, Style};
use rustblock_core::snippets::{FileKind, Snippet};

use super::settings_page::code_box;
use super::widgets::{box_look, field, keys_first, over_window, text_button};
use crate::app::{App, Section};
use crate::commands::{new_name, template_name};
use crate::texts::{self, fill};
use crate::typist::{self, Blanks};

const ROW: f64 = 30.0;

pub fn new_file(app: App) -> impl IntoView {
    // The kinds with their default code, then the student's templates.
    let settings = app.settings.get_untracked();
    let kinds = FileKind::ALL.map(|kind| {
        let text = settings.default_code.of(kind).clone();
        (app.t(new_name(kind)).to_string(), Snippet { name: String::new(), kind, text })
    });
    let own = settings.templates.into_iter().map(|one| (template_name(app, &one), one));
    let (names, all): (Vec<String>, Vec<Snippet>) = kinds.into_iter().chain(own).unzip();
    let count = all.len();
    let all = RwSignal::new(all);
    // The first template, because the kinds are on the menu as well.
    let now = RwSignal::new(if count > FileKind::ALL.len() { FileKind::ALL.len() } else { 0 });
    let create = move || {
        app.close_overlay();
        all.with_untracked(|all| app.new_from(&all[now.get_untracked()]));
    };
    let rows = names.into_iter().enumerate().map(|(at, name)| {
        Label::new(name)
            .style(move |s| {
                let c = app.colours();
                s.width_full()
                    .height(ROW)
                    .flex_shrink(0.0)
                    .items_center()
                    .padding_horiz(8.0)
                    .border_radius(6.0)
                    .text_ellipsis()
                    .cursor(CursorStyle::Pointer)
                    .hover(|s| s.background(c.hover))
                    .apply_if(now.get() == at, |s| s.background(c.chosen))
            })
            .on_event_cont(listener::PointerDown, move |_, _| now.set(at))
            .on_event_stop(listener::DoubleClick, move |_, _| create())
    });
    let reached = move || {
        let top = now.get() as f64 * ROW;
        floem::kurbo::Rect::new(0.0, top, 1.0, top + ROW)
    };
    let list =
        Scroll::new(Stack::vertical().children(rows.collect::<Vec<_>>()).style(|s| s.width_full()))
            .ensure_visible(reached)
            .style(|s| s.width(208.0).height_full().flex_shrink(0.0));
    let code = Label::new(move || {
        let text = all.with_untracked(|all| all[now.get()].text.clone());
        if text.is_empty() { app.t(texts::NEW_BLANK).into() } else { text }
    })
    .style(move |s| {
        let none = all.with_untracked(|all| all[now.get()].text.is_empty());
        s.font_size(12.0).apply_if(none, |s| s.color(app.colours().muted))
    });
    let preview = Scroll::new(code).style(move |s| {
        code_box(s, app).flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full()
    });
    let middle = Stack::horizontal()
        .children((list, preview))
        .style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0).gap(12.0));
    let buttons = Stack::horizontal()
        .children((
            text_button(app, texts::NEW_CREATE, true, create),
            text_button(app, texts::CANCEL, false, move || app.close_overlay()),
            Empty::new().style(|s| s.flex_grow(1.0)),
            text_button(app, texts::NEW_EDIT, false, move || app.open_settings(Section::Templates)),
        ))
        .style(|s| s.width_full().gap(8.0));
    let content = Stack::vertical()
        .children((
            Label::new(move || app.t(texts::NEW_TITLE)).style(|s| s.font_size(16.0)),
            middle,
            buttons,
        ))
        .style(move |s| {
            box_look(s, app.colours())
                .width(680.0)
                .max_width(96.pct())
                .height(440.0)
                .max_height(96.pct())
                .padding(20.0)
                .gap(16.0)
                .keyboard_navigable()
        })
        .on_event_stop(listener::KeyDown, move |cx, press| match press.key {
            // A button that has the keyboard takes Enter itself.
            Key::Named(NamedKey::Enter) if cx.phase.is_target() => create(),
            Key::Named(NamedKey::ArrowDown) => now.update(|at| *at = (*at + 1) % count),
            Key::Named(NamedKey::ArrowUp) => now.update(|at| *at = (*at + count - 1) % count),
            _ => {}
        });
    let id = content.id();
    Timer::next_frame(move || id.request_focus());
    over_window(app, content, false)
}

/// Asks for each `$(name)` of an abbreviation, which is then put in.
pub fn blanks(app: App, asked: Blanks) -> impl IntoView {
    let values: Vec<_> =
        asked.names.iter().map(|name| (name.clone(), RwSignal::new(String::new()))).collect();
    let fields = values.iter().enumerate().map(|(at, (name, value))| {
        let input = field(app, TextInput::new(*value)).style(|s: Style| s.width_full());
        if at == 0 {
            let id = input.view_id();
            Timer::next_frame(move || id.request_focus());
        }
        Stack::vertical()
            .children((
                Label::new(name.clone()).style(move |s| s.color(app.colours().muted)),
                input,
            ))
            .style(|s| s.width_full().gap(4.0))
    });
    let fields =
        Stack::vertical().children(fields.collect::<Vec<_>>()).style(|s| s.width_full().gap(12.0));
    let title = asked.word.clone();
    let accept = std::rc::Rc::new(move || {
        let values: Vec<_> = values
            .iter()
            .map(|(name, value)| (name.clone(), value.get_untracked().trim().to_string()))
            .collect();
        // As in Code::Blocks, nothing is put in without them.
        if values.iter().all(|(_, value)| !value.is_empty()) {
            app.close_overlay();
            typist::insert(&asked, &values);
        }
    });
    let enter = accept.clone();
    let fields = keys_first(fields, move |key, _| {
        let is_it = *key == Key::Named(NamedKey::Enter);
        if is_it {
            enter();
        }
        is_it
    });
    let buttons = Stack::horizontal()
        .children((
            text_button(app, texts::INSERT, true, move || accept()),
            text_button(app, texts::CANCEL, false, move || app.close_overlay()),
        ))
        .style(|s| s.gap(8.0).margin_top(12.0));
    let content = Stack::vertical()
        .children((
            Label::new(move || fill(app.t(texts::BLANKS_TITLE), &[&title]))
                .style(|s| s.font_size(16.0)),
            fields,
            buttons,
        ))
        .style(move |s| box_look(s, app.colours()).width(400.0).padding(24.0).gap(12.0));
    over_window(app, content, false)
}
