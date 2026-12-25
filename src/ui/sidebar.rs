//! The Management pane: the files of the open folder, or the open files.

use floem::prelude::*;
use floem::style::{CursorStyle, Style};

use super::icons;
use super::widgets::{
    Edge, divider, icon, pane_head, pane_tab, pane_tabs, small_button, text_button,
};
use crate::app::{App, Row};
use crate::commands::Command;
use crate::texts::{self, Text};
use rustblock_core::Language;
use rustblock_core::remember::Window;

const ROW: f64 = 24.0;

pub fn sidebar(app: App) -> impl IntoView {
    // Or the open files.
    let files = RwSignal::new(true);
    let tab = move |text: Text, which: bool| {
        pane_tab(
            app,
            move || app.t(text).into(),
            move || files.get() == which,
            move || files.set(which),
        )
    };
    let tabs =
        Stack::horizontal().children((tab(texts::FILES, true), tab(texts::OPEN_FILES, false)));
    let head = pane_head(app, texts::M_MANAGEMENT, move || app.run(Command::Sidebar));
    let content = Stack::vertical()
        .children((
            head,
            pane_tabs(app, tabs),
            folder(app).style(move |s| fill(s).apply_if(!files.get(), |s| s.hide())),
            open_files(app).style(move |s| fill(s).apply_if(files.get(), |s| s.hide())),
        ))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let edge = divider(app, Edge::Right, app.sidebar_width, Window::MANAGEMENT_WIDTH);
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

fn fill(s: Style) -> Style {
    s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0)
}

/// The files of the open folder.
fn folder(app: App) -> Stack {
    let name = Label::new(move || {
        let folder = app.folder.get();
        let name = folder.as_ref().map(|f| f.file_name().unwrap_or(f.as_os_str()));
        name.map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    })
    .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis());
    let root = Stack::horizontal()
        .children((
            icon(icons::FOLDER_OPEN, 15.0).style(move |s| s.color(app.colours().tool_yellow)),
            name,
            small_button(app, icons::FOLDER_OPEN, texts::OPEN_FOLDER, move || {
                app.run(Command::OpenFolder);
            }),
        ))
        .style(move |s| {
            s.width_full()
                .height(28.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(6.0)
                .padding_left(8.0)
                .padding_right(2.0)
                .apply_if(app.folder.get().is_none(), |s| s.hide())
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

    Stack::vertical().children((root, list, nothing))
}

fn open_files(app: App) -> Scroll {
    let rows = Stack::vertical()
        .keyed_children(
            move || app.tabs.get(),
            |tab| tab.id,
            move |tab| {
                let (id, dirty) = (tab.id, tab.dirty);
                let name = Label::new(move || app.name(&tab))
                    .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis());
                let mark = Label::new("*").style(move |s| s.apply_if(!dirty.get(), |s| s.hide()));
                Stack::horizontal()
                    .children((
                        icon(icons::FILE_CODE, 15.0)
                            .style(move |s| s.color(app.colours().tool_blue)),
                        name,
                        mark,
                    ))
                    .style(move |s| {
                        row_look(s, app, app.active.get() == Some(id)).padding_left(8.0)
                    })
                    .on_click(move |_| app.activate(id))
            },
        )
        .style(|s| s.width_full());
    Scroll::new(rows)
}

fn row_look(s: Style, app: App, now: bool) -> Style {
    let c = app.colours();
    s.width_full()
        .height(ROW)
        .flex_shrink(0.0)
        .items_center()
        .gap(6.0)
        .padding_right(8.0)
        .cursor(CursorStyle::Pointer)
        .hover(|s| s.background(c.hover))
        .apply_if(now, |s| s.background(c.chosen))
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
        _ => (None, if code { icons::FILE_CODE } else { icons::FILE_TEXT }),
    };
    let folder = row.entry.folder;
    let muted = move |s: floem::style::Style| s.color(app.colours().muted);
    let arrow = match arrow {
        Some(svg) => icon(svg, 14.0).style(muted).into_any(),
        None => Empty::new().style(|s| s.width(14.0).flex_shrink(0.0)).into_any(),
    };
    let depth = row.depth as f64;
    Stack::horizontal()
        .children((
            arrow,
            icon(svg, 15.0).style(move |s| {
                let c = app.colours();
                s.color(match (folder, code) {
                    (true, _) => c.tool_yellow,
                    (_, true) => c.tool_blue,
                    _ => c.muted,
                })
            }),
            Label::new(row.entry.name)
                .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis()),
        ))
        .style(move |s| row_look(s, app, is_now()).padding_left(8.0 + 14.0 * depth))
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
