//! The open files, above the code.

use floem::prelude::*;
use floem::ui_events::pointer::PointerButton;

use super::icons;
use super::widgets::{icon, tab_look};
use crate::app::App;
use crate::tab::Tab;
use crate::texts;

pub fn tab_bar(app: App) -> impl IntoView {
    let tabs = Stack::horizontal()
        .keyed_children(move || app.tabs.get(), |tab| tab.id, move |tab| tab_view(app, tab))
        .style(|s| s.height_full());
    let tabs = Stack::horizontal().children((tabs, graph_tab(app))).style(|s| s.height_full());
    let tabs = Scroll::new(tabs)
        .scroll_style(|s| s.hide_bars(true).vertical_scroll_as_horizontal(true))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let start = Label::new(move || app.t(texts::START_HERE)).style(move |s| {
        tab_look(s, app.colours(), true)
            .padding_horiz(12.0)
            .apply_if(app.active.get().is_some() || app.graph.open.get(), |s| s.hide())
    });
    Stack::horizontal().children((start, tabs)).style(move |s| {
        let c = app.colours();
        s.width_full()
            .height(30.0)
            .flex_shrink(0.0)
            .background(c.bar)
            .border_bottom(1.0)
            .border_color(c.border)
    })
}

/// The graph editor, after the files.
fn graph_tab(app: App) -> impl IntoView {
    let close = icon(icons::CLOSE, 14.0).style(move |s| s.color(app.colours().muted));
    let close = Stack::new()
        .children(close)
        .style(move |s| {
            s.size(20.0, 20.0)
                .items_center()
                .justify_center()
                .border_radius(4.0)
                .hover(|s| s.background(app.colours().hover))
        })
        .on_event_stop(listener::PointerDown, |_, _| {})
        .on_click(move |_| app.close_graph());
    Stack::horizontal()
        .children((Label::new(move || app.t(texts::GRAPH_EDITOR)), close))
        .style(move |s| {
            tab_look(s, app.colours(), app.graph_in_front())
                .gap(6.0)
                .padding_left(12.0)
                .padding_right(6.0)
                .apply_if(!app.graph.open.get(), |s| s.hide())
        })
        .on_event_cont(listener::PointerDown, move |_, press| match press.button {
            Some(PointerButton::Primary) => app.show_graph(),
            Some(PointerButton::Auxiliary) => app.close_graph(),
            _ => {}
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
            tab_look(s, c, now).gap(6.0).padding_left(12.0).padding_right(6.0)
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
