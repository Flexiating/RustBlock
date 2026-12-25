//! The files of the open folder.

use floem::prelude::*;
use floem::style::CursorStyle;

use super::icons;
use super::widgets::{divider, icon, small_button, text_button};
use crate::app::{App, Row};
use crate::commands::Command;
use crate::texts;
use rustblock_core::Language;

const ROW: f64 = 28.0;

pub fn sidebar(app: App) -> impl IntoView {
    let title = Label::new(move || {
        let folder = app.folder.get();
        let name =
            folder.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
        name.unwrap_or_else(|| app.t(texts::FILES).into())
    })
    .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis());
    let header = Stack::horizontal()
        .children((
            title,
            small_button(app, icons::FILE_PLUS, texts::NEW_FILE, move || app.run(Command::NewFile)),
            small_button(app, icons::FOLDER_OPEN, texts::OPEN_FOLDER, move || {
                app.run(Command::OpenFolder)
            }),
        ))
        .style(|s| {
            s.width_full()
                .height(40.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(4.0)
                .padding_left(16.0)
                .padding_right(8.0)
        });

    let rows = VirtualStack::full(
        move || app.rows.get().into_iter().collect::<floem::imbl::Vector<Row>>(),
        Row::clone,
        move |row| row_view(app, row),
    )
    .item_size_fixed(|| ROW)
    .style(|s| s.flex_col().width_full());
    let list = Scroll::new(rows).style(move |s| {
        s.flex_grow(1.0)
            .flex_basis(0.0)
            .min_height(0.0)
            .width_full()
            .apply_if(app.folder.get().is_none(), |s| s.hide())
    });
    let nothing = Stack::vertical()
        .children((
            Label::new(move || app.t(texts::NO_FOLDER))
                .style(move |s| s.color(app.colours().muted).max_width_full().text_wrap()),
            text_button(app, texts::OPEN_FOLDER, false, move || app.run(Command::OpenFolder)),
        ))
        .style(move |s| {
            s.width_full()
                .padding(16.0)
                .gap(12.0)
                .items_start()
                .apply_if(app.folder.get().is_some(), |s| s.hide())
        });

    let content = Stack::vertical()
        .children((header, list, nothing))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let edge = divider(app, true, move |by| {
        app.sidebar_width.update(|width| *width = (*width + by).clamp(144.0, 480.0));
    });
    Stack::horizontal().children((content, edge)).style(move |s| {
        let c = app.colours();
        s.width(app.sidebar_width.get())
            .flex_shrink(0.0)
            .height_full()
            .background(c.sidebar)
            .border_right(1.0)
            .border_color(c.border)
            .apply_if(!app.sidebar.get(), |s| s.hide())
    })
}

fn row_view(app: App, row: Row) -> impl IntoView {
    let path = row.entry.path.clone();
    let is_now = {
        let path = path.clone();
        move || {
            app.follow_active_tab().is_some_and(|tab| tab.path.with(|p| p.as_ref() == Some(&path)))
        }
    };
    let code = Language::of(&path) != Language::Other;
    let (arrow, svg) = match (row.entry.folder, row.open) {
        (true, true) => (Some(icons::CHEVRON_DOWN), icons::FOLDER_OPEN),
        (true, false) => (Some(icons::CHEVRON_RIGHT), icons::FOLDER),
        _ => (None, if code { icons::FILE_CODE } else { icons::FILE }),
    };
    let muted = move |s: floem::style::Style| s.color(app.colours().muted);
    let arrow = match arrow {
        Some(svg) => icon(svg, 14.0).style(muted).into_any(),
        None => Empty::new().style(|s| s.width(14.0).flex_shrink(0.0)).into_any(),
    };
    let folder = row.entry.folder;
    let depth = row.depth as f64;
    Stack::horizontal()
        .children((
            arrow,
            icon(svg, 16.0).style(muted),
            Label::new(row.entry.name)
                .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis()),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(ROW)
                .items_center()
                .gap(6.0)
                .padding_left(8.0 + 12.0 * depth)
                .padding_right(8.0)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.background(c.hover))
                .apply_if(is_now(), |s| s.background(c.surface_2))
        })
        .on_click(move |_| {
            if folder {
                app.open_folders.update(|open| {
                    if !open.remove(&path) {
                        open.insert(path.clone());
                    }
                });
            } else {
                app.open(&path);
            }
        })
}
