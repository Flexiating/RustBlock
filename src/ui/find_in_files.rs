//! Finding a text in every file of the folder: the question, and the lines that were found.

use std::path::Path;

use floem::prelude::*;
use floem::style::{CursorStyle, Style};
use rustblock_core::search::{Hit, MAX_HITS};

use super::panel::ROW;
use super::widgets::{box_look, field, keys_first, over_window, text_button, tick_box};
use crate::app::App;
use crate::editor::CODE_FONT;
use crate::texts::{self, fill};

const FILE: f64 = 208.0;
const NUMBER: f64 = 48.0;

pub fn find_in_files(app: App) -> impl IntoView {
    let search = app.search;
    let accept = move || {
        if !search.wanted.with_untracked(String::is_empty) {
            app.close_overlay();
            search.start(app);
        }
    };
    let input = field(app, TextInput::new(search.wanted).placeholder(app.t(texts::WANTED)))
        .style(|s| s.width_full());
    let id = input.view_id();
    Timer::next_frame(move || id.request_focus());
    let input =
        keys_first(Stack::new().children(input).style(|s| s.width_full()), move |key, _| {
            let enter = *key == Key::Named(NamedKey::Enter);
            if enter {
                accept();
            }
            enter
        });
    let place = Label::new(move || match app.folder.get() {
        Some(folder) => {
            let name = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy();
            fill(app.t(texts::SEARCH_FOLDER), &[&name])
        }
        None => app.t(texts::SEARCH_OPEN).into(),
    });
    let buttons = Stack::horizontal().children((
        text_button(app, texts::FIND, true, accept),
        text_button(app, texts::CANCEL, false, move || app.close_overlay()),
    ));
    let content = Stack::vertical()
        .children((
            Label::new(move || app.t(texts::SEARCH_TITLE)).style(|s| s.font_size(16.0)),
            input,
            tick_box(
                app,
                move || app.t(texts::MATCH_CASE),
                move || search.match_case.get(),
                move |on| search.match_case.set(on),
            ),
            tick_box(
                app,
                move || app.t(texts::WHOLE_WORD),
                move || search.whole_word.get(),
                move |on| search.whole_word.set(on),
            ),
            place.style(move |s| s.color(app.colours().muted).max_width_full().text_wrap()),
            buttons.style(|s| s.gap(8.0).margin_top(12.0)),
        ))
        .style(move |s| box_look(s, app.colours()).width(448.0).padding(24.0).gap(12.0));
    over_window(app, content, false)
}

/// The path from the open folder on.
fn short(app: App, path: &Path) -> String {
    let folder = app.folder.get_untracked().unwrap_or_default();
    path.strip_prefix(&folder).unwrap_or(path).display().to_string()
}

pub fn results(app: App) -> impl IntoView {
    let search = app.search;
    let rows = VirtualStack::full(
        move || {
            let hits = search.hits.get().unwrap_or_default();
            hits.into_iter().enumerate().collect::<floem::imbl::Vector<_>>()
        },
        |row| row.clone(),
        move |(_, hit)| row(app, hit),
    )
    .item_size_fixed(|| ROW)
    .style(|s| s.flex_col().width_full());
    let summary = Label::new(move || {
        let Some(wanted) = search.done.get() else { return app.t(texts::SEARCH_HINT).into() };
        search.hits.with(|hits| match hits.as_ref().map(Vec::len) {
            None => app.t(texts::SEARCHING).into(),
            Some(0) => fill(app.t(texts::SEARCH_NOTHING), &[&wanted]),
            Some(MAX_HITS) => fill(app.t(texts::SEARCH_MANY), &[&MAX_HITS.to_string()]),
            Some(count) => {
                format!("“{wanted}”: {}", fill(app.t(texts::SEARCH_FOUND), &[&count.to_string()]))
            }
        })
    })
    .style(move |s| {
        s.height(ROW)
            .width_full()
            .flex_shrink(0.0)
            .items_center()
            .padding_horiz(12.0)
            .text_ellipsis()
            .color(app.colours().muted)
    });
    let list =
        Scroll::new(rows).style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    Stack::vertical().children((summary, list)).style(|s| s.size_full())
}

fn row(app: App, hit: Hit) -> impl IntoView {
    let code = |s: Style| s.font_family(CODE_FONT.to_string());
    Stack::horizontal()
        .children((
            Label::new(short(app, &hit.path))
                .style(|s| s.width(FILE).flex_shrink(0.0).text_ellipsis()),
            Label::new(hit.line + 1)
                .style(move |s| s.width(NUMBER).flex_shrink(0.0).color(app.colours().muted)),
            Label::new(hit.text.clone())
                .style(code)
                .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis()),
        ))
        .style(move |s| {
            s.width_full()
                .height(ROW)
                .items_center()
                .gap(8.0)
                .padding_horiz(12.0)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.background(app.colours().hover))
        })
        .on_click(move |_| app.search.open(app, &hit))
}
