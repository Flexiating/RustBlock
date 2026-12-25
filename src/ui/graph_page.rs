//! The tab of the graph editor: the tools, the drawing, the player and the column on the right.

use floem::prelude::*;

use super::{graph_canvas, graph_inspector, graph_player, graph_side, graph_tools};
use crate::app::App;
use crate::graph::Tool;
use crate::texts::{self, fill};

/// Made when the tab is opened for the first time, because many never open it.
pub fn graph_page(app: App) -> impl IntoView {
    let wanted = RwSignal::new(false);
    Effect::new(move |_| {
        if app.graph.open.get() && !wanted.get_untracked() {
            wanted.set(true);
        }
    });
    Stack::new()
        .children(move || {
            let page = wanted.get().then(|| page(app).into_any());
            page.into_iter().collect::<Vec<_>>()
        })
        .style(move |s| s.size_full().apply_if(!app.graph_in_front(), |s| s.hide()))
}

fn page(app: App) -> impl IntoView {
    let drawing = Stack::new()
        .children((graph_canvas::graph_canvas(app), graph_inspector::graph_inspector(app)))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_height(0.0).width_full());
    let left = Stack::vertical()
        .children((graph_tools::graph_tools(app), drawing, graph_player::graph_player(app)))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    Stack::horizontal().children((left, graph_side::graph_side(app))).style(|s| s.size_full())
}

/// What the tool in the hand does, for the status bar.
pub fn hint(app: App) -> String {
    let from = app.graph.from.get();
    let from = app.graph.graph.with(|graph| Some(graph.nodes.get(from?)?.name.clone()));
    let text = match app.graph.tool.get() {
        Tool::Move => texts::G_MOVE_HINT,
        Tool::Node => texts::G_NODE_HINT,
        Tool::Edge => match from {
            Some(name) => return fill(app.t(texts::G_EDGE_FROM), &[&name]),
            None => texts::G_EDGE_HINT,
        },
        Tool::Colour => texts::G_COLOUR_HINT,
        Tool::Erase => texts::G_ERASE_HINT,
    };
    app.t(text).into()
}
