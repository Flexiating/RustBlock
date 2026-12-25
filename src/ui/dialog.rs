//! A question or a message in the middle of the window.

use floem::prelude::*;

use super::widgets::{box_look, over_window, text_button};
use crate::app::{App, Dialog};

pub fn dialog(app: App, content: Dialog) -> impl IntoView {
    let choose = move |action: &dyn Fn()| {
        // First, because the action may ask the next question.
        app.close_overlay();
        action();
    };
    let first = content.choices.first().map(|(_, action)| action.clone());
    let buttons =
        content.choices.into_iter().enumerate().map(move |(i, (text, action))| {
            text_button(app, text, i == 0, move || choose(&*action))
        });
    let buttons: Vec<_> = buttons.collect();
    let content = Stack::vertical()
        .children((
            Label::new(content.title).style(|s| s.font_size(16.0).max_width_full().text_wrap()),
            Label::new(content.body).style(move |s| {
                s.color(app.colours().muted).max_width_full().text_wrap().margin_top(8.0)
            }),
            Stack::horizontal().children(buttons).style(|s| s.gap(8.0).margin_top(24.0)),
        ))
        .style(move |s| box_look(s, app.colours()).width(448.0).padding(24.0).keyboard_navigable())
        .on_event_stop(listener::KeyDown, move |cx, press| {
            // A button that has the keyboard takes Enter itself.
            if cx.phase.is_target()
                && press.key == Key::Named(NamedKey::Enter)
                && let Some(action) = &first
            {
                choose(&**action);
            }
        });
    let id = content.id();
    Timer::next_frame(move || id.request_focus());
    over_window(app, content, false)
}
