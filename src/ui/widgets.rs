//! Small pieces that several parts of the window use.

use std::ops::RangeInclusive;
use std::rc::Rc;

use floem::event::{EventCallbackConfig, EventPropagation, Phases};
use floem::kurbo::Point;
use floem::prelude::*;
use floem::style::{CursorStyle, SelectionColor, Style};
use floem::unit::LengthAuto;

use super::{icons, menu_bar};
use crate::app::App;
use crate::texts::{self, Text};
use crate::theme::Palette;

pub fn icon(svg: &'static str, size: f64) -> Svg {
    Svg::new(svg).style(move |s| s.size(size, size).flex_shrink(0.0))
}

/// The box that explains an icon.
pub fn hint<T: std::fmt::Display + 'static>(
    app: App,
    child: impl IntoView + 'static,
    text: impl Fn() -> T + Clone + 'static,
) -> impl IntoView {
    Tooltip::new(child, move || {
        Label::new(text.clone()).style(move |s| {
            let c = app.colours();
            s.font_size(12.0)
                .color(c.foreground)
                .background(c.surface_2)
                .border(1.0)
                .border_color(c.border)
                .border_radius(6.0)
                .padding_horiz(8.0)
                .padding_vert(4.0)
        })
    })
}

/// The line with the name of a pane, and the cross that hides it.
pub fn pane_head(app: App, text: Text, close: impl Fn() + 'static) -> impl IntoView {
    Stack::horizontal()
        .children((
            Label::new(move || app.t(text)).style(|s| s.flex_grow(1.0)),
            small_button(app, icons::CLOSE, texts::CLOSE, close),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(26.0)
                .flex_shrink(0.0)
                .items_center()
                .padding_left(8.0)
                .padding_right(2.0)
                .background(c.bar)
                .border_bottom(1.0)
                .border_color(c.border)
        })
}

/// The bar with the tabs of a pane.
pub fn pane_tabs(app: App, tabs: Stack) -> impl IntoView {
    tabs.style(move |s| {
        let c = app.colours();
        s.width_full()
            .height(28.0)
            .flex_shrink(0.0)
            .items_center()
            .background(c.bar)
            .border_bottom(1.0)
            .border_color(c.border)
    })
}

pub fn pane_tab(
    app: App,
    text: impl Fn() -> String + 'static,
    now: impl Fn() -> bool + 'static,
    choose: impl Fn() + 'static,
) -> impl IntoView {
    Label::new(text)
        .style(move |s| {
            let now = now();
            // In a small window the others give way to the one in front.
            tab_look(s, app.colours(), now)
                .padding_horiz(12.0)
                .flex_shrink(if now { 0.0 } else { 1.0 })
                .min_width(0.0)
                .text_ellipsis()
        })
        .on_click(move |_| choose())
}

/// The look of every tab. Orange marks the one that is in front.
pub fn tab_look(s: Style, c: &'static Palette, now: bool) -> Style {
    s.height_full()
        .flex_shrink(0.0)
        .items_center()
        .border_right(1.0)
        .border_top(2.0)
        .border_color(c.border)
        .border_top_color(if now { c.primary } else { c.bar })
        .cursor(CursorStyle::Pointer)
        .color(if now { c.foreground } else { c.muted })
        .background(if now { c.background } else { c.bar })
}

fn square(s: Style, c: &'static Palette, size: f64) -> Style {
    s.size(size, size)
        .flex_shrink(0.0)
        .items_center()
        .justify_center()
        .border_radius(8.0)
        .cursor(CursorStyle::Pointer)
        .hover(|s| s.background(c.hover))
}

/// A smaller icon button that is not a command.
pub fn small_button(
    app: App,
    svg: &'static str,
    text: Text,
    action: impl Fn() + 'static,
) -> impl IntoView {
    let button = Stack::new()
        .children(icon(svg, 16.0).style(move |s| s.color(app.colours().muted)))
        .style(move |s| square(s, app.colours(), 24.0).border_radius(6.0))
        .on_click(move |_| action());
    hint(app, button, move || app.t(text))
}

/// A button with a text. Only one on a screen is `main`, in orange.
pub fn text_button(app: App, text: Text, main: bool, action: impl Fn() + 'static) -> impl IntoView {
    Button::new()
        .children(Label::new(move || app.t(text)))
        .on_click(move |_| action())
        .style(move |s| button_look(s, app.colours(), main))
}

pub fn button_look(s: Style, c: &'static Palette, main: bool) -> Style {
    let (back, front, over) = if main {
        (c.primary, c.on_primary, c.primary.multiply_alpha(0.85))
    } else {
        (c.bar, c.foreground, c.chosen)
    };
    s.height(28.0)
        .padding_horiz(12.0)
        .padding_vert(0.0)
        .items_center()
        .justify_center()
        .gap(8.0)
        .flex_shrink(0.0)
        .border(1.0)
        .border_color(if main { back } else { c.border })
        .border_radius(6.0)
        .background(back)
        .color(front)
        .cursor(CursorStyle::Pointer)
        .hover(move |s| s.background(over).color(front))
        .active(move |s| s.background(over).color(front))
        .focus_visible(move |s| s.outline(2.0).outline_color(c.primary))
}

/// The look of a field to type in.
pub fn field(app: App, input: TextInput) -> TextInput {
    input.style(move |s| {
        let c = app.colours();
        s.height(28.0)
            .padding_horiz(8.0)
            .padding_vert(0.0)
            .items_center()
            .font_size(13.0)
            .color(c.foreground)
            .cursor_color(c.primary)
            .set(SelectionColor, c.selection)
            .background(c.background)
            .border(1.0)
            .border_radius(6.0)
            .border_color(c.border)
            .hover(|s| s.background(c.background).border_color(c.muted))
            .focus(|s| s.background(c.background).border_color(c.primary))
            .class(PlaceholderTextClass, |s| s.color(c.muted))
    })
}

/// What an option is called, in the language of the moment.
pub type Name = Rc<dyn Fn() -> &'static str>;

/// One choice out of a few, side by side.
pub fn choices<T: PartialEq + Copy + 'static>(
    app: App,
    all: Vec<(T, Name)>,
    chosen: impl Fn() -> T + Copy + 'static,
    choose: impl Fn(T) + Copy + 'static,
) -> impl IntoView {
    let options = all.into_iter().map(move |(value, name)| {
        Label::new(move || name())
            .style(move |s| {
                let c = app.colours();
                let s = s
                    .height(24.0)
                    .padding_horiz(12.0)
                    .items_center()
                    .border_radius(4.0)
                    .cursor(CursorStyle::Pointer);
                if chosen() == value {
                    s.background(c.chosen).color(c.primary)
                } else {
                    s.color(c.muted).hover(|s| s.color(c.foreground))
                }
            })
            .on_click(move |_| choose(value))
    });
    Stack::horizontal().children(options.collect::<Vec<_>>()).style(move |s| {
        let c = app.colours();
        s.padding(2.0)
            .gap(2.0)
            .border(1.0)
            .border_radius(6.0)
            .border_color(c.border)
            .background(c.background)
    })
}

pub fn tick_box<T: std::fmt::Display + 'static>(
    app: App,
    text: impl Fn() -> T + 'static,
    on: impl Fn() -> bool + Copy + 'static,
    change: impl Fn(bool) + 'static,
) -> Stack {
    tick_row(app, Label::new(text), on, change)
}

/// A box to tick, with anything beside it.
pub fn tick_row(
    app: App,
    content: impl IntoView + 'static,
    on: impl Fn() -> bool + Copy + 'static,
    change: impl Fn(bool) + 'static,
) -> Stack {
    let mark = Stack::new()
        .children(
            icon(icons::CHECK, 12.0)
                .style(move |s| s.color(app.colours().on_primary).apply_if(!on(), |s| s.hide())),
        )
        .style(move |s| {
            let c = app.colours();
            let s =
                s.size(16.0, 16.0).items_center().justify_center().border(1.0).border_radius(4.0);
            if on() {
                s.background(c.primary).border_color(c.primary)
            } else {
                s.border_color(c.muted)
            }
        });
    Stack::horizontal()
        .children((mark, content))
        .style(|s| s.items_center().gap(8.0).height(28.0).cursor(CursorStyle::Pointer))
        .on_click(move |_| change(!on()))
}

/// Lets `take` see each key before the views inside `view` do: a text field keeps Enter and Escape
/// for itself. The key goes no further when `take` says that it used it.
pub fn keys_first(view: Stack, take: impl Fn(&Key, Modifiers) -> bool + 'static) -> Stack {
    let config = EventCallbackConfig { phases: Phases::CAPTURE };
    view.on_event_with_config(listener::KeyDown, config, move |_, press| {
        if take(&press.key, press.modifiers) {
            EventPropagation::Stop
        } else {
            EventPropagation::Continue
        }
    })
}

/// The dark layer over the window, with `content` on it. A click beside it closes it.
pub fn over_window(app: App, content: impl IntoView + 'static, from_top: bool) -> impl IntoView {
    let shade = Empty::new()
        .style(move |s| s.absolute().inset(0.0).background(app.colours().shade))
        .on_click(move |_| app.close_overlay());
    let layer = Stack::vertical()
        .children((shade, content))
        .style(move |s| {
            let s = s.fixed().inset(0.0).size_full().items_center();
            if from_top { s.padding_top(64.0) } else { s.justify_center() }
        })
        // Nothing reaches the window behind.
        .on_event_stop(listener::KeyDown, |_, _| {});
    keys_first(layer, move |key, held| {
        if app.take_shortcut(key, held) {
            return true;
        }
        // A list that is open on it comes first.
        if menu_bar::key(app, key, held) {
            return true;
        }
        let escape = *key == Key::Named(NamedKey::Escape);
        if escape {
            app.close_overlay();
        }
        escape
    })
}

/// The look of a box that lies over the window.
pub fn box_look(s: Style, c: &'static Palette) -> Style {
    s.background(c.surface).border(1.0).border_color(c.border).border_radius(12.0)
}

/// Where a part has the line that changes its size.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
}

/// A line between two parts that can be dragged to change the `size` of the one it belongs to.
pub fn divider(
    app: App,
    edge: Edge,
    size: RwSignal<f64>,
    limits: RangeInclusive<f64>,
) -> impl IntoView {
    // Where the pointer and the size were when the drag began.
    let held = RwSignal::new(None::<(f64, f64)>);
    let line = Empty::new();
    let id = line.view_id();
    // In the window, because the line itself moves.
    let place = move |local: Point| {
        let at = id.visual_transform() * local;
        match edge {
            Edge::Left => -at.x,
            Edge::Right => at.x,
            Edge::Top => -at.y,
        }
    };
    line.style(move |s| {
        let c = app.colours();
        // Over the edge of the part, whose content goes on under it.
        let s = s.absolute().inset(0.0).z_index(1);
        let s = match edge {
            Edge::Left => s.width(4.0).inset_right(LengthAuto::Auto),
            Edge::Right => s.width(4.0).inset_left(LengthAuto::Auto),
            Edge::Top => s.height(4.0).inset_bottom(LengthAuto::Auto),
        };
        let across =
            if edge == Edge::Top { CursorStyle::RowResize } else { CursorStyle::ColResize };
        s.cursor(across)
            .hover(|s| s.background(c.border))
            .apply_if(held.get().is_some(), |s| s.background(c.border))
    })
    .on_event_stop(listener::PointerDown, move |cx, press| {
        if let Some(id) = press.pointer.pointer_id {
            cx.request_pointer_capture(id);
        }
        held.set(Some((place(press.state.logical_point()), size.get_untracked())));
    })
    .on_event_stop(listener::PointerMove, move |_, moved| {
        if let Some((from, was)) = held.get_untracked() {
            let by = place(moved.current.logical_point()) - from;
            size.set((was + by).clamp(*limits.start(), *limits.end()));
        }
    })
    .on_event_stop(listener::PointerUp, move |_, _| held.set(None))
}
