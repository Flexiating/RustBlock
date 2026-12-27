//! Find and replace, above the code.

use std::time::Duration;

use floem::event::{Event, KeyEvent, RouteKind};
use floem::prelude::*;
use floem::style::CursorStyle;
use floem::ui_events::keyboard::KeyboardEvent;

use super::icons;
use super::widgets::{field, hint, keys_first, small_button, text_button};
use crate::app::App;
use crate::commands::Command;
use crate::texts::{self, fill};

/// Cmd on Mac, Ctrl elsewhere.
const MAIN: Modifiers =
    if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };

pub fn find_bar(app: App) -> impl IntoView {
    let find = app.find;
    let wanted = field(app, TextInput::new(find.wanted)).style(|s| s.width(240.0));
    let wanted_id = wanted.id();
    Effect::new(move |_| {
        if find.focus.get() > 0 {
            Timer::next_frame(move || {
                wanted_id.request_focus();
                // What is there is replaced by typing, as when Tab leads into a field.
                let all = KeyboardEvent {
                    key: Key::Character("a".into()),
                    code: Code::KeyA,
                    modifiers: MAIN,
                    ..KeyboardEvent::default()
                };
                // Once the text is laid out, and only if nobody typed yet.
                let before = find.wanted.get_untracked();
                Timer::after(Duration::from_millis(40), move || {
                    if find.wanted.get_untracked() == before {
                        let press = Event::Key(KeyEvent { event: all, ..KeyEvent::default() });
                        wanted_id.route_event(press, RouteKind::target(wanted_id.element_id()));
                    }
                });
            });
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
    let with = field(app, TextInput::new(find.with)).style(|s| s.width(240.0));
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
    let match_case = switch(app, "Aa", find.match_case);
    // In quotes, as a word on its own.
    let whole_word = switch(app, "“ab”", find.whole_word);
    let label = move |text| {
        Label::new(move || app.t(text)).style(move |s| s.color(app.colours().muted).width(72.0))
    };
    let first = Stack::horizontal().children((
        label(texts::FIND),
        on_enter(wanted, move |shift| find.step(app, !shift)),
        hint(app, match_case, move || app.t(texts::MATCH_CASE)),
        hint(app, whole_word, move || app.t(texts::WHOLE_WORD)),
        small_button(app, icons::UP, texts::FIND_PREVIOUS, move || app.run(Command::FindPrevious)),
        small_button(app, icons::DOWN, texts::FIND_NEXT, move || app.run(Command::FindNext)),
        count,
        Empty::new().style(|s| s.flex_grow(1.0)),
        small_button(app, icons::CLOSE, texts::CLOSE, move || find.close(app)),
    ));
    let second = Stack::horizontal().children((
        label(texts::REPLACE_WITH),
        on_enter(with, move |_| find.replace(app)),
        text_button(app, texts::REPLACE_ONE, false, move || find.replace(app)),
        text_button(app, texts::REPLACE_ALL, false, move || find.replace_all(app)),
    ));
    let row = |s: floem::style::Style| s.width_full().items_center().gap(8.0);
    let bar = Stack::vertical()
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
        });
    keys_first(bar, move |key, _| {
        let escape = *key == Key::Named(NamedKey::Escape);
        if escape {
            find.close(app);
        }
        escape
    })
}

/// A part of the question that is on or off.
fn switch(app: App, mark: &'static str, on: RwSignal<bool>) -> impl IntoView {
    Label::new(mark)
        .style(move |s| {
            let c = app.colours();
            let on = on.get();
            s.min_width(28.0)
                .height(24.0)
                .padding_horiz(4.0)
                .items_center()
                .justify_center()
                .border_radius(6.0)
                .cursor(CursorStyle::Pointer)
                .color(if on { c.primary } else { c.muted })
                .apply_if(on, |s| s.background(c.chosen))
                .hover(|s| s.background(c.hover))
        })
        .on_click(move |_| on.update(|on| *on = !*on))
}

/// On the field alone, so that Enter still presses a button that has the keyboard.
fn on_enter(input: TextInput, action: impl Fn(bool) + 'static) -> Stack {
    keys_first(Stack::new().children(input), move |key, modifiers| {
        let enter = *key == Key::Named(NamedKey::Enter);
        if enter {
            action(modifiers.shift());
        }
        enter
    })
}
