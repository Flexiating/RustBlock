//! The thin bar at the bottom.

use floem::prelude::*;
use floem::views::editor::core::cursor::Cursor;
use rustblock_core::Language;
use rustblock_core::settings::UiLanguage;

use super::{LOGO_SMALL, graph_page};
use crate::app::App;
use crate::texts::{self, fill};

pub fn status_bar(app: App) -> impl IntoView {
    let part = move |text: fn(App) -> String| {
        Label::new(move || text(app)).style(move |s| {
            s.height_full()
                .flex_shrink(0.0)
                .items_center()
                .padding_horiz(10.0)
                .border_left(1.0)
                .border_color(app.colours().border)
                .apply_if(app.active.get().is_none(), |s| s.hide())
        })
    };
    let graph = Label::new(move || graph_text(app)).style(move |s| {
        s.height_full()
            .flex_shrink(0.0)
            .items_center()
            .padding_horiz(10.0)
            .border_left(1.0)
            .border_color(app.colours().border)
            .apply_if(!app.graph_in_front(), |s| s.hide())
    });
    let path = Label::new(move || path_text(app)).style(|s| {
        s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).padding_horiz(10.0).text_ellipsis()
    });
    let brand = Stack::horizontal()
        .children((
            Svg::new(LOGO_SMALL)
                .style(move |s| s.size(15.0, 14.0).flex_shrink(0.0).color(app.colours().logo)),
            Label::new("Minhfxb CP"),
        ))
        .style(move |s| {
            let c = app.colours();
            s.height_full()
                .flex_shrink(0.0)
                .items_center()
                .gap(6.0)
                .padding_horiz(12.0)
                .border_left(1.0)
                .border_color(c.border)
                .color(c.foreground)
        });
    Stack::horizontal()
        .children((
            path,
            graph,
            part(language_text),
            part(ends_text),
            part(encoding_text),
            part(place_text),
            part(|_| "Insert".into()),
            part(|_| "Read/Write".into()),
            brand,
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(26.0)
                .flex_shrink(0.0)
                .items_center()
                .color(c.muted)
                .background(c.bar)
                .border_top(1.0)
                .border_color(c.border)
        })
}

/// Where the open file is, unless there is something to say.
fn path_text(app: App) -> String {
    if let Some(notice) = app.notice.get() {
        return app.t(notice).into();
    }
    match app.follow_active_tab() {
        Some(tab) => match tab.path.get() {
            Some(path) => path.display().to_string(),
            None => app.name(&tab),
        },
        None if app.graph.open.get() => graph_page::hint(app),
        None => app.t(texts::WELCOME).into(),
    }
}

/// How large the graph is.
fn graph_text(app: App) -> String {
    let (nodes, edges) = app.graph.graph.with(|graph| (graph.nodes.len(), graph.edges.len()));
    fill(app.t(texts::G_COUNTS), &[&nodes.to_string(), &edges.to_string()])
}

fn language_text(app: App) -> String {
    let language = app.follow_active_tab().map(|tab| {
        tab.path.track();
        tab.language()
    });
    match language {
        Some(Language::Cpp) => "C/C++",
        Some(Language::Python) => "Python",
        _ => "Text",
    }
    .into()
}

fn ends_text(app: App) -> String {
    let crlf = app.follow_active_tab().is_some_and(|tab| tab.format.get().crlf);
    if crlf { "Windows (CR+LF)" } else { "Unix (LF)" }.into()
}

fn encoding_text(app: App) -> String {
    let bom = app.follow_active_tab().is_some_and(|tab| tab.format.get().bom);
    if bom { "UTF-8 BOM" } else { "UTF-8" }.into()
}

pub fn language_name(language: UiLanguage) -> &'static str {
    match language {
        UiLanguage::Vietnamese => "Tiếng Việt",
        UiLanguage::English => "English",
    }
}

fn place_text(app: App) -> String {
    let Some(tab) = app.follow_active_tab() else { return String::new() };
    tab.edits.track();
    let Some(editor) = tab.editor.get() else { return String::new() };
    let text = tab.text();
    let offset = editor.cursor.with(Cursor::offset).min(text.len());
    let line = text.line_of_offset(offset);
    // In letters, not bytes.
    let column = text.slice_to_cow(text.offset_of_line(line)..offset).chars().count();
    fill(app.t(texts::POSITION), &[&(line + 1).to_string(), &(column + 1).to_string()])
}
