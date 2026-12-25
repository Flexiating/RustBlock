//! A stand-in until the drawing is merged.

use floem::prelude::*;

use crate::app::App;

pub fn graph_canvas(app: App) -> impl IntoView {
    let view = Empty::new();
    app.graph.canvas.set(Some(view.view_id()));
    view.style(|s| s.size_full().keyboard_navigable())
}

pub fn zoom(_app: App, _factor: f64) {}

pub fn fit(app: App) {
    app.graph.view.set(None);
}
