//! Over the bottom of the drawing: the colours of the brush, or what is selected.

use std::cell::Cell;
use std::rc::Rc;

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::graph::{COLOURS, Edge, Graph, Node};

use super::icons;
use super::widgets::{field, hint, icon, keys_first, small_button};
use crate::app::App;
use crate::editor::CODE_FONT;
use crate::graph::{Selected, Tool};
use crate::texts::{self, Text, fill};

const FIELD: f64 = 64.0;
const SWATCH: f64 = 24.0;

/// What the bar is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum About {
    Nothing,
    Brush,
    Node,
    Edge,
}

fn node(graph: &Graph, selected: Option<Selected>) -> Option<&Node> {
    match selected? {
        Selected::Node(at) => graph.nodes.get(at),
        Selected::Edge(_) => None,
    }
}

fn edge(graph: &Graph, selected: Option<Selected>) -> Option<&Edge> {
    match selected? {
        Selected::Edge(at) => graph.edges.get(at),
        Selected::Node(_) => None,
    }
}

/// A list that is typed can have fewer edges than before, so the place that is selected may be gone.
fn about(app: App) -> About {
    let graph = app.graph;
    if graph.tool.get() == Tool::Colour {
        return About::Brush;
    }
    let selected = graph.selected.get();
    graph.graph.with(|graph| {
        if node(graph, selected).is_some() {
            About::Node
        } else if edge(graph, selected).is_some() {
            About::Edge
        } else {
            About::Nothing
        }
    })
}

/// What is selected, if it is still there.
fn selected(app: App) -> Option<Selected> {
    let what = app.graph.selected.get_untracked();
    let there = app
        .graph
        .graph
        .with_untracked(|graph| node(graph, what).is_some() || edge(graph, what).is_some());
    what.filter(|_| there)
}

pub fn graph_inspector(app: App) -> impl IntoView {
    let about = Memo::new(move |_| about(app));
    // One of the fields has the keyboard, which must not get lost with the field.
    let typing = RwSignal::new(false);
    let error = RwSignal::new(None::<Text>);
    let content = Stack::horizontal()
        .children(move || {
            // Not the graph itself: a field that is being typed into has to stay.
            app.graph.picked.track();
            let about = about.get();
            error.set(None);
            if typing.get_untracked() {
                typing.set(false);
                app.focus_editor();
            }
            match about {
                About::Nothing => Vec::new(),
                About::Brush => brush(app),
                About::Node => of_node(app, typing, error),
                About::Edge => of_edge(app, typing, error),
            }
        })
        .style(|s| {
            s.items_center()
                .flex_wrap(floem::taffy::FlexWrap::Wrap)
                .column_gap(8.0)
                .row_gap(4.0)
                .max_width_full()
        });
    let wrong = Label::new(move || error.get().map_or("", |text| app.t(text))).style(move |s| {
        s.font_size(12.0)
            .max_width_full()
            .text_wrap()
            .color(app.colours().danger)
            .apply_if(error.get().is_none(), |s| s.hide())
    });
    Stack::vertical().children((content, wrong)).style(move |s| {
        let c = app.colours();
        s.absolute()
            .inset_left(12.0)
            .inset_bottom(12.0)
            .max_width(95.pct())
            .gap(4.0)
            .padding(6.0)
            .padding_left(if about.get() == About::Brush { 6.0 } else { 12.0 })
            .background(c.bar)
            .border(1.0)
            .border_color(c.border)
            .border_radius(8.0)
            .apply_if(about.get() == About::Nothing, |s| s.hide())
    })
}

fn brush(app: App) -> Vec<Box<dyn View>> {
    let graph = app.graph;
    let coloured =
        Memo::new(move |_| graph.graph.with(|g| g.nodes.iter().any(|node| node.colour.is_some())));
    let clear = Label::new(move || app.t(texts::G_CLEAR_COLOURS))
        .style(move |s| {
            let c = app.colours();
            s.height(SWATCH)
                .items_center()
                .padding_horiz(8.0)
                .border_radius(6.0)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.background(c.hover))
                .apply_if(!coloured.get(), |s| s.hide())
        })
        .on_click(move |_| {
            graph.clear_colours();
            app.focus_editor();
        });
    let now = move || graph.brush.get();
    vec![swatches(app, now, move |colour| graph.brush.set(colour)).into_any(), clear.into_any()]
}

fn of_node(app: App, typing: RwSignal<bool>, error: RwSignal<Option<Text>>) -> Vec<Box<dyn View>> {
    let graph = app.graph;
    let of = move |get: fn(&Node) -> String| {
        let selected = graph.selected.get();
        graph.graph.with(|graph| node(graph, selected).map(get))
    };
    let name = Memo::new(move |_| of(|node| node.name.clone()));
    let weight = Memo::new(move |_| of(|node| node.weight.clone().unwrap_or_default()));
    let colour = Memo::new(move |_| {
        let selected = graph.selected.get();
        graph.graph.with(|graph| node(graph, selected).and_then(|node| node.colour)).unwrap_or(0)
    });
    let rename = move |name: &str| graph.rename(name);
    let paint = move |to| {
        if let Some(Selected::Node(at)) = selected(app)
            && to != colour.get_untracked()
        {
            graph.paint(at, to, false);
        }
    };
    let bar = Bar { app, typing, error };
    vec![
        bar.typed(texts::G_NAME, texts::G_NAME_ERROR, name, rename),
        bar.typed(texts::G_WEIGHT, texts::G_WEIGHTS_NAME, weight, move |text| graph.weigh(text)),
        swatches(app, move || colour.get(), paint).into_any(),
        remove(app),
    ]
}

fn of_edge(app: App, typing: RwSignal<bool>, error: RwSignal<Option<Text>>) -> Vec<Box<dyn View>> {
    let graph = app.graph;
    let ends = move || {
        let selected = graph.selected.get();
        graph.graph.with(|graph| {
            let edge = edge(graph, selected)?;
            let name = |at: usize| Some(graph.nodes.get(at)?.name.as_str());
            Some(fill(app.t(texts::G_SELECTED_EDGE), &[name(edge.u)?, name(edge.v)?]))
        })
    };
    let weight = Memo::new(move |_| {
        let selected = graph.selected.get();
        graph
            .graph
            .with(|graph| edge(graph, selected).map(|edge| edge.weight.clone().unwrap_or_default()))
    });
    let directed = Memo::new(move |_| graph.graph.with(|graph| graph.directed));
    let reverse = small_button(app, icons::REFRESH, texts::G_REVERSE, move || {
        if let Some(Selected::Edge(at)) = selected(app) {
            graph.reverse(at);
        }
        app.focus_editor();
    });
    let bar = Bar { app, typing, error };
    vec![
        Label::new(move || ends().unwrap_or_default()).style(|s| s.flex_shrink(0.0)).into_any(),
        bar.typed(texts::G_WEIGHT, texts::G_WEIGHTS_NAME, weight, move |text| graph.weigh(text)),
        Stack::new()
            .children(reverse)
            .style(move |s| s.apply_if(!directed.get(), |s| s.hide()))
            .into_any(),
        remove(app),
    ]
}

fn remove(app: App) -> Box<dyn View> {
    small_button(app, icons::TRASH, texts::G_REMOVE, move || {
        if let Some(what) = selected(app) {
            app.graph.remove(what);
        }
        app.focus_editor();
    })
    .into_any()
}

#[derive(Clone, Copy)]
struct Bar {
    app: App,
    typing: RwSignal<bool>,
    error: RwSignal<Option<Text>>,
}

impl Bar {
    /// A field whose text counts at once. `change` says whether it may be, else the graph keeps what
    /// it had, and the field shows that again when it is left.
    fn typed(
        self,
        name: Text,
        wrong: Text,
        now: Memo<Option<String>>,
        change: impl Fn(&str) -> bool + 'static,
    ) -> Box<dyn View> {
        let Self { app, typing, error } = self;
        let kept = move || now.get_untracked().unwrap_or_default();
        let text = RwSignal::new(kept());
        let bad = RwSignal::new(false);
        // While a name changes, the place that is selected belongs to another node for a moment.
        let changing = Rc::new(Cell::new(false));
        let busy = changing.clone();
        Effect::new(move |before: Option<()>| {
            let typed = text.get();
            if before.is_none() || typed == kept() || selected(app).is_none() {
                bad.set(false);
                return;
            }
            busy.set(true);
            let good = Effect::untrack(|| change(&typed));
            busy.set(false);
            bad.set(!good);
        });
        Effect::new(move |_| {
            let now = now.get();
            if let Some(now) = now.filter(|now| !changing.get() && *now != text.get_untracked()) {
                text.set(now);
            }
        });
        Effect::new(move |before: Option<bool>| {
            let bad = bad.get();
            if bad {
                error.set(Some(wrong));
            } else if before == Some(true) {
                error.set(None);
            }
            bad
        });
        let input = field(app, TextInput::new(text))
            .style(move |s| {
                let c = app.colours();
                s.width(FIELD).height(26.0).font_family(CODE_FONT.to_string()).apply_if(
                    bad.get(),
                    |s| {
                        s.border_color(c.danger)
                            .hover(|s| s.border_color(c.danger))
                            .focus(|s| s.border_color(c.danger))
                    },
                )
            })
            .on_event_cont(listener::FocusGained, move |_, _| typing.set(true))
            .on_event_cont(listener::FocusLost, move |_, _| {
                typing.set(false);
                if text.get_untracked() != kept() {
                    text.set(kept());
                }
            });
        let input = keys_first(Stack::new().children(input), move |key, _| {
            let leaves = matches!(key, Key::Named(NamedKey::Enter | NamedKey::Escape));
            if leaves {
                app.focus_editor();
            }
            leaves
        });
        let label = Label::new(move || app.t(name)).style(move |s| s.color(app.colours().muted));
        Stack::horizontal()
            .children((label, input))
            .style(|s| s.items_center().gap(6.0).flex_shrink(0.0))
            .into_any()
    }
}

/// No colour and those of the brush.
fn swatches(
    app: App,
    now: impl Fn() -> u8 + Copy + 'static,
    choose: impl Fn(u8) + Copy + 'static,
) -> impl IntoView {
    let one = move |colour: u8| {
        let picture = if colour == 0 {
            icon(icons::NONE, 16.0).style(move |s| s.color(app.colours().muted)).into_any()
        } else {
            let fill = move || app.colours().node_colour(colour);
            Empty::new()
                .style(move |s| s.size(16.0, 16.0).border_radius(8.0).background(fill()))
                .into_any()
        };
        let swatch = Stack::new()
            .children(picture)
            .style(move |s| {
                let c = app.colours();
                s.size(SWATCH, SWATCH)
                    .items_center()
                    .justify_center()
                    .border(1.0)
                    .border_radius(6.0)
                    .border_color(Color::TRANSPARENT)
                    .cursor(CursorStyle::Pointer)
                    .hover(|s| s.background(c.hover))
                    .apply_if(now() == colour, |s| s.background(c.chosen).border_color(c.muted))
            })
            .on_click(move |_| {
                choose(colour);
                app.focus_editor();
            });
        hint(app, swatch, move || app.t(colour_name(colour))).into_any()
    };
    Stack::horizontal()
        .children((0..=COLOURS).map(one).collect::<Vec<_>>())
        .style(|s| s.flex_shrink(0.0).gap(1.0))
}

fn colour_name(colour: u8) -> Text {
    match colour {
        1 => texts::G_RED,
        2 => texts::G_YELLOW,
        3 => texts::G_GREEN,
        4 => texts::G_BLUE,
        5 => texts::G_PURPLE,
        6 => texts::G_PINK,
        _ => texts::G_NO_COLOUR,
    }
}
