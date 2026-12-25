//! Find and replace, above the code.

use floem::event::EventPropagation;
use floem::prelude::*;
use floem::style::CursorStyle;

use super::icons;
use super::widgets::{field, hint, small_button, text_button};
use crate::app::App;
use crate::commands::Command;
use crate::texts::{self, fill};

pub fn find_bar(app: App) -> impl IntoView {
    let find = app.find;
    let wanted = field(app, TextInput::new(find.wanted)).style(|s| s.width(240.0));
    let wanted_id = wanted.id();
    Effect::new(move |_| {
        if find.focus.get() > 0 {
            Timer::next_frame(move || wanted_id.request_focus());
        }
    });
    // Shows the first match while the text is typed.
    Effect::new(move |before: Option<String>| {
        let now = find.wanted.get();
        if before.is_some_and(|before| before != now) {
            Timer::next_frame(move || find.preview(app));
        }
        now
    });
    let wanted = wanted.on_event(listener::KeyDown, move |_, press| match press.key {
        Key::Named(NamedKey::Enter) => {
            find.step(app, !press.modifiers.shift());
            EventPropagation::Stop
        }
        _ => EventPropagation::Continue,
    });
    let with = field(app, TextInput::new(find.with)).style(|s| s.width(240.0)).on_event(
        listener::KeyDown,
        move |_, press| match press.key {
            Key::Named(NamedKey::Enter) => {
                find.replace(app);
                EventPropagation::Stop
            }
            _ => EventPropagation::Continue,
        },
    );
    let count = Label::new(move || {
        let all = find.matches.with(Vec::len);
        if find.wanted.with(String::is_empty) {
            String::new()
        } else if all == 0 {
            app.t(texts::NO_MATCH).into()
        } else {
            let now = find.now.get().map_or(0, |now| now + 1);
            fill(app.t(texts::MATCHES), &[&now.to_string(), &all.to_string()])
        }
    })
    .style(move |s| s.color(app.colours().muted).min_width(72.0));
    let match_case = Label::new("Aa")
        .style(move |s| {
            let c = app.colours();
            let on = find.match_case.get();
            s.size(28.0, 24.0)
                .items_center()
                .justify_center()
                .border_radius(6.0)
                .cursor(CursorStyle::Pointer)
                .color(if on { c.primary } else { c.muted })
                .apply_if(on, |s| s.background(c.surface_2))
                .hover(|s| s.background(c.hover))
        })
        .on_click(move |_| find.match_case.update(|on| *on = !*on));
    let label = move |text| {
        Label::new(move || app.t(text)).style(move |s| s.color(app.colours().muted).width(72.0))
    };
    let first = Stack::horizontal().children((
        label(texts::FIND),
        wanted,
        hint(app, match_case, move || app.t(texts::MATCH_CASE)),
        small_button(app, icons::UP, texts::FIND_PREVIOUS, move || app.run(Command::FindPrevious)),
        small_button(app, icons::DOWN, texts::FIND_NEXT, move || app.run(Command::FindNext)),
        count,
        Empty::new().style(|s| s.flex_grow(1.0)),
        small_button(app, icons::CLOSE, texts::CLOSE, move || find.close(app)),
    ));
    let second = Stack::horizontal().children((
        label(texts::REPLACE_WITH),
        with,
        text_button(app, texts::REPLACE_ONE, false, move || find.replace(app)),
        text_button(app, texts::REPLACE_ALL, false, move || find.replace_all(app)),
    ));
    let row = |s: floem::style::Style| s.width_full().items_center().gap(8.0);
    Stack::vertical()
        .children((
            first.style(row),
            second.style(move |s| row(s).apply_if(!find.replacing.get(), |s| s.hide())),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .flex_shrink(0.0)
                .gap(8.0)
                .padding_horiz(16.0)
                .padding_vert(8.0)
                .background(c.surface)
                .border_bottom(1.0)
                .border_color(c.border)
                .apply_if(!find.open.get() || app.active.get().is_none(), |s| s.hide())
        })
        .on_event(listener::KeyDown, move |_, press| match press.key {
            Key::Named(NamedKey::Escape) => {
                find.close(app);
                EventPropagation::Stop
            }
            _ => EventPropagation::Continue,
        })
}
