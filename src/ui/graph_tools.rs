//! The row over the drawing: what the pointer does, undo and redo, the layout and the size.

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::graph::keep::Layout;

use super::drop_down::{Item, Owner, choice_box};
use super::widgets::{hint, icon};
use super::{graph_canvas, icons};
use crate::app::App;
use crate::commands::Command;
use crate::graph::Tool;
use crate::texts::{self, Text};
use crate::theme::Palette;

const BUTTON: f64 = 28.0;
const GAP: f64 = 2.0;
const PADDING: f64 = 8.0;
const LINE: f64 = 13.0;
const LAYOUT: f64 = 150.0;
/// Without the word in front of the choice.
const SMALL_LAYOUT: f64 = 104.0;
/// One step out. In is its inverse, so that both together change nothing.
const OUT: f64 = 1.25;

const TOOLS: [(Tool, &str, Text, &str); 5] = [
    (Tool::Move, icons::MOVE, texts::G_MOVE, "V"),
    (Tool::Node, icons::ADD_NODE, texts::G_NODE, "N"),
    (Tool::Edge, icons::CONNECT, texts::G_EDGE, "E"),
    (Tool::Colour, icons::PALETTE, texts::G_COLOUR, "C"),
    (Tool::Erase, icons::ERASE, texts::G_ERASE, "X"),
];

/// What is on the row. The wheel changes the size too, so its two buttons go first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    layout: Option<f64>,
    zoom: bool,
}

/// What fits into a row that is `width` wide.
fn shown(width: f64) -> Shown {
    let button = BUTTON + GAP;
    let least = 2.0 * PADDING + 8.0 * button + LINE + GAP;
    let choice = |width: f64| LINE + GAP + width + GAP;
    let zoom = 2.0 * button;
    let fits = |more: f64| least + more <= width;
    if fits(choice(LAYOUT) + zoom) {
        Shown { layout: Some(LAYOUT), zoom: true }
    } else if fits(choice(SMALL_LAYOUT) + zoom) {
        Shown { layout: Some(SMALL_LAYOUT), zoom: true }
    } else if fits(choice(SMALL_LAYOUT)) {
        Shown { layout: Some(SMALL_LAYOUT), zoom: false }
    } else {
        Shown { layout: None, zoom: false }
    }
}

pub fn graph_tools(app: App) -> impl IntoView {
    let graph = app.graph;
    let now = RwSignal::new(Shown { layout: Some(LAYOUT), zoom: true });
    let tools = TOOLS.map(|(tool, svg, name, key)| {
        let choose = move || {
            graph.tool.set(tool);
            graph.from.set(None);
        };
        let on = move || graph.tool.get() == tool;
        let about = move || format!("{}  {key}", app.t(name));
        button(app, move || svg, |c| c.foreground, || true, on, about, choose).into_any()
    });
    let undo = history(app, icons::UNDO, Command::Undo, move || graph.can_undo());
    let redo = history(app, icons::REDO, Command::Redo, move || graph.can_redo());
    let zoom = Stack::horizontal()
        .children((
            size(app, icons::MINUS, texts::G_ZOOM_OUT, move || graph_canvas::zoom(app, OUT)),
            size(app, icons::PLUS, texts::G_ZOOM_IN, move || graph_canvas::zoom(app, 1.0 / OUT)),
        ))
        .style(move |s| s.gap(GAP).apply_if(!now.get().zoom, |s| s.hide()));
    Stack::horizontal()
        .children((
            Stack::horizontal()
                .children(tools.into_iter().collect::<Vec<_>>())
                .style(|s| s.gap(GAP)),
            line(app, move || false),
            undo,
            redo,
            line(app, move || now.get().layout.is_none()),
            layout(app, move || now.get().layout),
            Empty::new().style(|s| s.flex_grow(1.0)),
            zoom,
            size(app, icons::FIT, texts::G_FIT, move || graph_canvas::fit(app)),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .min_width(0.0)
                .height(40.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(GAP)
                .padding_horiz(PADDING)
                .background(c.bar)
                .border_bottom(1.0)
                .border_color(c.border)
        })
        .on_event_cont(listener::LayoutChanged, move |_, layout| {
            let fits = shown(layout.new_box.width());
            if fits != now.get_untracked() {
                now.set(fits);
            }
        })
}

fn layout(app: App, width: impl Fn() -> Option<f64> + Copy + 'static) -> impl IntoView {
    let graph = app.graph;
    let all = [
        (Layout::Springs, texts::G_L_SPRINGS),
        (Layout::Tree, texts::G_L_TREE),
        (Layout::Fixed, texts::G_L_FIXED),
    ];
    let text = move || {
        let now = graph.layout.get();
        let name =
            all.iter().find(|(layout, _)| *layout == now).map_or("", |(_, name)| app.t(*name));
        if width() == Some(LAYOUT) {
            format!("{}: {name}", app.t(texts::G_LAYOUT))
        } else {
            name.into()
        }
    };
    let items = move || {
        let now = graph.layout.get();
        let item = |(layout, name)| {
            Item::choice(app.t(name), layout == now, move || graph.set_layout(layout))
        };
        all.map(item).into()
    };
    let choice = choice_box(app, Owner::GraphLayout, LAYOUT, text, items)
        .style(move |s| s.width(width().unwrap_or(LAYOUT)));
    Stack::new()
        .children(hint(app, choice, move || app.t(texts::G_LAYOUT)))
        .style(move |s| s.flex_shrink(0.0).apply_if(width().is_none(), |s| s.hide()))
}

/// A line between two groups.
fn line(app: App, hidden: impl Fn() -> bool + 'static) -> impl IntoView {
    Empty::new().style(move |s| {
        s.width(1.0)
            .height(20.0)
            .flex_shrink(0.0)
            .margin_horiz((LINE - 1.0) / 2.0)
            .background(app.colours().border)
            .apply_if(hidden(), |s| s.hide())
    })
}

fn history(
    app: App,
    svg: &'static str,
    command: Command,
    can: impl Fn() -> bool + Copy + 'static,
) -> impl IntoView {
    let about = move || format!("{}  {}", app.t(command.name()), command.keys());
    button(app, move || svg, |c| c.foreground, can, || false, about, move || app.run(command))
}

fn size(app: App, svg: &'static str, name: Text, action: impl Fn() + 'static) -> impl IntoView {
    button(app, move || svg, |c| c.foreground, || true, || false, move || app.t(name), action)
}

/// A button like those of the toolbar. The keyboard goes back to the drawing after a click.
pub fn button<T: std::fmt::Display + 'static>(
    app: App,
    svg: impl Fn() -> &'static str + 'static,
    colour: impl Fn(&Palette) -> Color + Copy + 'static,
    can: impl Fn() -> bool + Copy + 'static,
    on: impl Fn() -> bool + 'static,
    about: impl Fn() -> T + Clone + 'static,
    action: impl Fn() + 'static,
) -> impl IntoView {
    let picture = move || {
        let picture = icon(svg(), 16.0).style(move |s| {
            let c = app.colours();
            s.color(if can() { colour(c) } else { c.muted.multiply_alpha(0.5) })
        });
        vec![picture.into_any()]
    };
    let button = Stack::new()
        .children(picture)
        .style(move |s| {
            let c = app.colours();
            s.size(BUTTON, BUTTON)
                .flex_shrink(0.0)
                .items_center()
                .justify_center()
                .border(1.0)
                .border_color(Color::TRANSPARENT)
                .border_radius(6.0)
                .apply_if(can(), |s| {
                    s.cursor(CursorStyle::Pointer).hover(|s| s.background(c.hover))
                })
                .apply_if(on(), |s| s.background(c.chosen).border_color(c.border))
        })
        .on_click(move |_| {
            if Effect::untrack(can) {
                action();
            }
            app.focus_editor();
        });
    hint(app, button, about)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_row_keeps_the_tools() {
        assert_eq!(shown(800.0), Shown { layout: Some(LAYOUT), zoom: true });
        assert_eq!(shown(460.0), Shown { layout: Some(SMALL_LAYOUT), zoom: true });
        assert_eq!(shown(439.0), Shown { layout: Some(SMALL_LAYOUT), zoom: false });
        assert_eq!(shown(300.0), Shown { layout: None, zoom: false });
    }
}
