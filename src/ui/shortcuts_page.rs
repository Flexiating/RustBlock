//! The keys of the commands, in the settings.

use floem::prelude::*;
use floem::style::CursorStyle;

use super::icons;
use super::widgets::{small_button, text_button};
use crate::app::App;
use crate::commands::{Command, groups};
use crate::texts;

const ROW: f64 = 30.0;

pub fn shortcuts_page(app: App) -> impl IntoView {
    // By their menus, then what is on none of them.
    let mut known: Vec<Command> = Vec::new();
    let mut rows: Vec<Box<dyn View>> = Vec::new();
    let can = |command: &Command| Command::with_shortcuts().any(|other| other == *command);
    for group in groups() {
        let commands: Vec<_> = group.parts.iter().copied().flatten().copied().filter(can).collect();
        let new: Vec<_> = commands.into_iter().filter(|c| !known.contains(c)).collect();
        if new.is_empty() {
            continue;
        }
        let title = group.title;
        let head = Label::new(move || app.t(title)).style(move |s| {
            s.width_full()
                .height(26.0)
                .flex_shrink(0.0)
                .items_center()
                .padding_horiz(8.0)
                .background(app.colours().bar)
        });
        rows.push(head.into_any());
        rows.extend(new.iter().map(|command| row(app, *command).into_any()));
        known.extend(new);
    }
    let list =
        Scroll::new(Stack::vertical().children(rows).style(|s| s.width_full())).style(move |s| {
            s.width_full()
                .flex_grow(1.0)
                .flex_basis(0.0)
                .min_height(0.0)
                .border_top(1.0)
                .border_color(app.colours().border)
        });
    let note = Label::new(move || {
        let note = app.shortcut_note.get();
        if note.is_empty() { app.t(texts::SHORTCUTS_HINT).to_string() } else { note }
    })
    .style(move |s| {
        let c = app.colours();
        let quiet = app.shortcut_note.with(String::is_empty);
        s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_wrap().color(if quiet {
            c.muted
        } else {
            c.warning
        })
    });
    let reset = text_button(app, texts::KEYS_RESET_ALL, false, move || {
        app.shortcut_for.set(None);
        app.shortcut_note.set(String::new());
        app.draft.update(|s| s.shortcuts.clear());
    });
    let head = Stack::horizontal()
        .children((note, reset))
        .style(|s| s.width_full().min_height(52.0).items_center().gap(12.0).padding_horiz(16.0));
    Stack::vertical()
        .children((head, list))
        .style(|s| s.size_full())
        .on_cleanup(move || app.shortcut_for.set(None))
}

fn row(app: App, command: Command) -> impl IntoView {
    let waits = move || app.shortcut_for.get() == Some(command);
    let keys = move || app.draft.with(|s| command.keys_in(&s.shortcuts));
    let changed = move || app.draft.with(|s| s.shortcuts.contains_key(&command.id()));
    let name = Label::new(move || app.t(command.name()).trim_end_matches('.').to_string())
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis());
    let shown = Label::new(move || match keys() {
        _ if waits() => app.t(texts::KEYS_WAIT).to_string(),
        keys if keys.is_empty() => app.t(texts::KEYS_NONE).into(),
        keys => keys,
    })
    .style(move |s| {
        let c = app.colours();
        let colour = if waits() || changed() {
            c.primary
        } else if keys().is_empty() {
            c.muted
        } else {
            c.foreground
        };
        s.width(170.0)
            .height(24.0)
            .items_center()
            .padding_horiz(8.0)
            .border(1.0)
            .border_radius(6.0)
            .border_color(if waits() { c.primary } else { c.border })
            .background(c.background)
            .color(colour)
            .cursor(CursorStyle::Pointer)
            .hover(|s| s.border_color(c.muted))
    });
    let id = shown.view_id();
    let shown = shown.style(|s| s.keyboard_navigable()).on_click(move |_| {
        app.shortcut_note.set(String::new());
        app.shortcut_for.set(Some(command));
        id.request_focus();
    });
    let remove = small_button(app, icons::CLOSE, texts::KEYS_REMOVE, move || {
        app.shortcut_for.set(None);
        app.shortcut_note.set(String::new());
        app.draft.update(|s| {
            s.shortcuts.insert(command.id(), String::new());
        });
    });
    let reset = small_button(app, icons::UNDO, texts::KEYS_RESET, move || {
        app.give_back_shortcut(command);
    });
    let reset = Stack::new().children(reset.style(move |s| s.apply_if(!changed(), |s| s.hide())));
    let reset = reset.style(|s| s.width(24.0).flex_shrink(0.0));
    Stack::horizontal().children((name, shown, remove, reset)).style(|s| {
        s.width_full()
            .height(ROW)
            .flex_shrink(0.0)
            .items_center()
            .gap(6.0)
            .padding_left(24.0)
            .padding_right(16.0)
    })
}
