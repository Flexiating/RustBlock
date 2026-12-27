//! Opens a file by part of its name, or goes to a line.

use std::path::PathBuf;

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::quick_open as core;

use super::widgets::{box_look, field, keys_first, over_window};
use crate::app::App;
use crate::texts;

const SHOWN: usize = 12;

/// With `line`, only for the number of a line, as Ctrl+G.
pub fn quick_open(app: App, line: bool) -> impl IntoView {
    let typed = app.quick_open_text;
    let chosen = RwSignal::new(0usize);
    let found = Memo::new(move |_| {
        let text = typed.get();
        let Some(root) = app.folder.get().filter(|_| !line && !text.starts_with(':')) else {
            return Vec::new();
        };
        app.all_files.with(|all| {
            core::filter(all, &root, &text, SHOWN).into_iter().cloned().collect::<Vec<PathBuf>>()
        })
    });
    Effect::new(move |_| {
        typed.track();
        chosen.set(0);
    });
    let accept = move |index: usize| {
        let text = typed.get_untracked();
        let path = found.get_untracked().get(index).cloned();
        app.close_overlay();
        let number = text.strip_prefix(':').or(line.then_some(text.as_str()));
        if let Some(line) = number {
            if let (Some(tab), Ok(line)) = (app.active_tab(), line.trim().parse::<usize>()) {
                app.go_to(&tab, line.saturating_sub(1), 0);
            }
        } else if let Some(path) = path {
            app.open(&path);
        }
    };

    let hint = app.t(if line { texts::GO_TO_LINE } else { texts::QUICK_OPEN_HINT });
    let input =
        field(app, TextInput::new(typed).placeholder(hint)).style(|s| s.width_full().height(36.0));
    let id = input.view_id();
    Timer::next_frame(move || id.request_focus());

    let rows = Stack::vertical().children(move || {
        let root = app.folder.get().unwrap_or_default();
        let rows = found.get().into_iter().enumerate().map(move |(i, path)| {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let folder = path
                .parent()
                .and_then(|p| p.strip_prefix(&root).ok())
                .unwrap_or(std::path::Path::new(""));
            Stack::horizontal()
                .children((
                    Label::new(name),
                    Label::new(folder.display().to_string()).style(move |s| {
                        s.color(app.colours().muted)
                            .flex_grow(1.0)
                            .flex_basis(0.0)
                            .min_width(0.0)
                            .text_ellipsis()
                    }),
                ))
                .style(move |s| {
                    let c = app.colours();
                    s.width_full()
                        .height(32.0)
                        .items_center()
                        .gap(12.0)
                        .padding_horiz(8.0)
                        .border_radius(6.0)
                        .cursor(CursorStyle::Pointer)
                        .hover(|s| s.background(c.hover))
                        .apply_if(chosen.get() == i, |s| s.background(c.chosen))
                })
                .on_click(move |_| accept(i))
        });
        rows.collect::<Vec<_>>()
    });
    let none = Label::new(move || app.t(texts::NO_FILE_FOUND)).style(move |s| {
        let quiet = line
            || typed.with(|t| t.is_empty() || t.starts_with(':'))
            || !found.with(Vec::is_empty);
        s.color(app.colours().muted).padding(8.0).apply_if(quiet, |s| s.hide())
    });
    let content = Stack::vertical()
        .children((input, rows.style(|s| s.width_full()), none))
        .style(move |s| box_look(s, app.colours()).width(560.0).padding(8.0).gap(4.0));
    let content = keys_first(content, move |key, _| {
        let count = found.with_untracked(Vec::len);
        match key {
            Key::Named(NamedKey::Enter) => accept(chosen.get_untracked()),
            Key::Named(NamedKey::ArrowDown) if count > 0 => {
                chosen.update(|at| *at = (*at + 1) % count)
            }
            Key::Named(NamedKey::ArrowUp) if count > 0 => {
                chosen.update(|at| *at = (*at + count - 1) % count);
            }
            _ => return false,
        }
        true
    });
    over_window(app, content, true)
}
