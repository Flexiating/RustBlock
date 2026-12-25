//! The open files, and the Run button.

use floem::prelude::*;
use floem::style::CursorStyle;
use floem::ui_events::pointer::PointerButton;
use rustblock_core::Language;

use super::icons;
use super::widgets::{button_look, hint, icon, icon_button};
use crate::app::App;
use crate::commands::Command;
use crate::tab::Tab;
use crate::texts;

pub fn tab_bar(app: App) -> impl IntoView {
    let tabs = Stack::horizontal()
        .keyed_children(move || app.tabs.get(), |tab| tab.id, move |tab| tab_view(app, tab))
        .style(|s| s.height_full());
    let tabs = Scroll::new(tabs)
        .scroll_style(|s| s.hide_bars(true).vertical_scroll_as_horizontal(true))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let debug = Stack::new()
        .children(icon_button(app, icons::BUG, Command::Debug, move || app.is_debugging()))
        .style(move |s| {
            let cpp = app.follow_active_tab().is_some_and(|tab| {
                tab.path.track();
                tab.language() == Language::Cpp
            });
            s.apply_if(!cpp, |s| s.hide())
        });
    Stack::horizontal()
        .children((
            tabs,
            icon_button(app, icons::TESTS, Command::Tests, move || app.tests.get()),
            debug,
            run_button(app),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(40.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(4.0)
                .padding_right(8.0)
                .background(c.sidebar)
                .border_bottom(1.0)
                .border_color(c.border)
                .apply_if(app.active.get().is_none(), |s| s.hide())
        })
}

fn tab_view(app: App, tab: Tab) -> impl IntoView {
    let id = tab.id;
    let (name_tab, dirty) = (tab.clone(), tab.dirty);
    let over = RwSignal::new(false);
    // A dot says that there is something to save. It gives way to the cross.
    let mark = Stack::new()
        .children((
            Empty::new().style(move |s| {
                s.size(8.0, 8.0)
                    .border_radius(4.0)
                    .background(app.colours().muted)
                    .apply_if(!dirty.get() || over.get(), |s| s.hide())
            }),
            icon(icons::CLOSE, 14.0).style(move |s| {
                let shown = over.get() || (!dirty.get() && app.active.get() == Some(id));
                s.color(app.colours().muted).apply_if(!shown, |s| s.hide())
            }),
        ))
        .style(move |s| {
            s.size(20.0, 20.0)
                .items_center()
                .justify_center()
                .border_radius(4.0)
                .hover(|s| s.background(app.colours().hover))
        })
        .on_click(move |_| app.close(id));
    let view = Stack::horizontal()
        .children((Label::new(move || app.name(&name_tab)), mark))
        .style(move |s| {
            let c = app.colours();
            let now = app.active.get() == Some(id);
            s.height_full()
                .flex_shrink(0.0)
                .items_center()
                .gap(8.0)
                .padding_left(16.0)
                .padding_right(8.0)
                .border_right(1.0)
                .border_top(2.0)
                .border_color(c.border)
                .border_top_color(if now { c.primary } else { c.sidebar })
                .cursor(CursorStyle::Pointer)
                .color(if now { c.foreground } else { c.muted })
                .background(if now { c.background } else { c.sidebar })
        })
        .on_event_cont(listener::PointerEnter, move |_, _| over.set(true))
        .on_event_cont(listener::PointerLeave, move |_, _| over.set(false))
        .on_event_cont(listener::PointerDown, move |_, press| match press.button {
            Some(PointerButton::Primary) => app.activate(id),
            Some(PointerButton::Auxiliary) => app.close(id),
            _ => {}
        });
    // Brought into view when it becomes the open one, which can be before it has a place.
    let strip = view.id();
    Effect::new(move |_| {
        if app.active.get() == Some(id) {
            Timer::after(std::time::Duration::from_millis(50), move || strip.scroll_to(None));
        }
    });
    view
}

fn run_button(app: App) -> impl IntoView {
    let busy = move || app.jobs.is_busy();
    let command = move || if busy() { Command::Stop } else { Command::Run };
    let play = icon(icons::PLAY, 14.0)
        .style(move |s| s.color(app.colours().on_primary).apply_if(busy(), |s| s.hide()));
    let stop = icon(icons::SQUARE, 14.0)
        .style(move |s| s.color(app.colours().danger).apply_if(!busy(), |s| s.hide()));
    let button = Button::new()
        .children(
            Stack::horizontal()
                .children((
                    play,
                    stop,
                    Label::new(move || {
                        app.t(if busy() { texts::STOP } else { texts::M_BUILD_RUN })
                    }),
                    Label::new(Command::Run.keys()).style(move |s| {
                        s.font_size(11.0)
                            .color(app.colours().on_primary.multiply_alpha(0.75))
                            .apply_if(busy(), |s| s.hide())
                    }),
                ))
                .style(|s| s.items_center().gap(8.0)),
        )
        .on_click(move |_| app.run(if app.jobs.is_busy() { Command::Stop } else { Command::Run }))
        .style(move |s| button_look(s, app.colours(), !busy()).min_width(80.0));
    hint(app, button, move || {
        let command = command();
        format!("{}  {}", app.t(command.text()), command.keys())
    })
}
