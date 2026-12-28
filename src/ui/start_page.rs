//! What there is to do when no file is open.

use std::path::PathBuf;

use floem::prelude::*;
use floem::style::{CursorStyle, FlexWrap};
use floem::taffy::Overflow;
use floem::unit::LengthAuto;

use super::widgets::icon;
use super::{LOGO, icons};
use crate::app::App;
use crate::commands::Command;
use crate::texts::{self, Text};

const COLUMN: f64 = 340.0;

pub fn start_page(app: App) -> impl IntoView {
    let left = Stack::vertical().children((
        // Without hiding what is outside, Floem scrolls as far as the picture's own size.
        Svg::new(LOGO).style(move |s| {
            s.size(190.0, 138.0)
                .margin_left(12.0)
                .overflow_x(Overflow::Hidden)
                .overflow_y(Overflow::Hidden)
                .color(app.colours().logo)
        }),
        Label::new("RustBlock").style(|s| s.font_size(30.0).margin_left(12.0).margin_top(12.0)),
        Label::new(move || app.t(texts::TAGLINE)).style(move |s| {
            s.font_size(14.0).color(app.colours().muted).margin_left(12.0).margin_bottom(20.0)
        }),
        action(app, icons::FILE_PLUS, texts::START_NEW, Command::NewFile),
        action(app, icons::FILE_CODE, texts::START_TEMPLATE, Command::NewTemplate),
        action(app, icons::FOLDER_OPEN, texts::START_OPEN, Command::OpenFile),
        action(app, icons::GRAPH, texts::GRAPH_EDITOR, Command::GraphEditor),
    ));
    let recent = Stack::vertical()
        .keyed_children(move || app.recent.get(), PathBuf::clone, move |path| file(app, path))
        .style(|s| s.width_full());
    let right = Stack::vertical()
        .children((
            Label::new(move || app.t(texts::M_RECENT))
                .style(|s| s.font_size(16.0).margin_left(12.0).margin_bottom(8.0)),
            recent,
        ))
        .style(move |s| s.width(COLUMN).apply_if(app.recent.with(Vec::is_empty), |s| s.hide()));
    let both = Stack::horizontal().children((left, right)).style(|s| {
        s.width_full()
            .flex_wrap(FlexWrap::Wrap)
            .items_center()
            .justify_center()
            .column_gap(56.0)
            .row_gap(24.0)
    });
    let middle = Stack::vertical()
        .children((both,))
        .style(|s| s.width_full().min_height_full().justify_center());
    Scroll::new(middle).style(move |s| {
        s.size_full().apply_if(app.active.get().is_some() || app.graph.open.get(), |s| s.hide())
    })
}

fn action(app: App, svg: &'static str, text: Text, command: Command) -> impl IntoView {
    Stack::horizontal()
        .children((
            icon(svg, 19.0).style(move |s| s.color(app.colours().primary)),
            Label::new(move || app.t(text)).style(|s| s.font_size(15.0).flex_grow(1.0)),
            Label::new(move || app.settings.with(|s| command.keys_in(&s.shortcuts)))
                .style(move |s| s.color(app.colours().muted)),
        ))
        .style(move |s| row(s, app).height(38.0).gap(12.0))
        .on_click(move |_| app.run(command))
}

fn file(app: App, path: PathBuf) -> impl IntoView {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let folder = path.parent().unwrap_or(&path).display().to_string();
    let muted = move |s: floem::style::Style| s.color(app.colours().muted);
    Stack::horizontal()
        .children((
            icon(icons::FILE_CODE, 15.0).style(muted),
            Label::new(name).style(|s| s.font_size(14.0).max_width(200.0).text_ellipsis()),
            Label::new(folder)
                .style(muted)
                .style(|s| s.margin_left(LengthAuto::Auto).min_width(0.0).text_ellipsis()),
        ))
        .style(move |s| row(s, app).height(30.0).gap(10.0))
        .on_click(move |_| app.open_recent(&path))
}

fn row(s: floem::style::Style, app: App) -> floem::style::Style {
    s.width(COLUMN)
        .items_center()
        .padding_horiz(12.0)
        .border_radius(6.0)
        .cursor(CursorStyle::Pointer)
        .hover(|s| s.background(app.colours().hover))
}
