//! What a paused program holds: its variables, and the functions that called each other.

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::debug::Frame;
use rustblock_core::debug::values::Variable;

use super::icons;
use super::widgets::{command_button, icon};
use crate::app::App;
use crate::commands::Command;
use crate::editor::CODE_FONT;
use crate::texts::{self, Text};

const ROW: f64 = 24.0;

/// Goes on from where the program waits.
pub fn steps(app: App) -> impl IntoView {
    let can = move || app.debug.pause.with(Option::is_some);
    Stack::horizontal()
        .children((
            command_button(app, icons::CONTINUE, Command::Debug, can),
            command_button(app, icons::STEP_OVER, Command::StepOver, can),
            command_button(app, icons::STEP_INTO, Command::StepInto, can),
            command_button(app, icons::STEP_OUT, Command::StepOut, can),
        ))
        .style(move |s| s.flex_shrink(0.0).gap(4.0).apply_if(!app.is_debugging(), |s| s.hide()))
}

pub fn debug_panel(app: App) -> impl IntoView {
    let nothing = Label::new(move || {
        app.t(if app.is_debugging() { texts::DEBUG_RUNNING } else { texts::DEBUG_HINT })
    })
    .style(move |s| {
        s.padding(16.0)
            .color(app.colours().muted)
            .apply_if(app.debug.pause.with(Option::is_some), |s| s.hide())
    });
    let both = Stack::horizontal().children((variables(app), calls(app))).style(move |s| {
        s.size_full().apply_if(app.debug.pause.with(Option::is_none), |s| s.hide())
    });
    Stack::new().children((nothing, both)).style(|s| s.size_full())
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Row {
    Title(&'static str),
    Variable(Box<Line>),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Line {
    path: String,
    depth: usize,
    name: String,
    value: String,
    kind: String,
    /// Whether its parts are shown, if it has parts.
    open: Option<bool>,
    changed: bool,
}

/// The lines to show, in order. `before` holds the same variables at the pause before.
fn add_rows(
    rows: &mut Vec<Row>,
    all: &[Variable],
    before: Option<&[Variable]>,
    place: (&str, usize),
    open: &dyn Fn(&str) -> bool,
) {
    let (parent, depth) = place;
    for (i, variable) in all.iter().enumerate() {
        // Two variables of one function can have the same name, so the order counts too.
        let same = all[..i].iter().filter(|other| other.name == variable.name).count();
        let path = format!("{parent}/{}#{same}", variable.name);
        let old = before.and_then(|before| {
            // Mostly at the same place.
            let same_place = before.get(i).filter(|old| same == 0 && old.name == variable.name);
            let mut named = before.iter().filter(|old| old.name == variable.name);
            same_place.or_else(|| named.nth(same))
        });
        let is_open = !variable.parts.is_empty() && open(&path);
        rows.push(Row::Variable(Box::new(Line {
            path: path.clone(),
            depth,
            name: variable.name.clone(),
            value: variable.value.clone(),
            // A mark for the preview, not a type.
            kind: Some(&variable.kind)
                .filter(|kind| *kind != rustblock_core::debug::values::KEY)
                .cloned()
                .unwrap_or_default(),
            open: (!variable.parts.is_empty()).then_some(is_open),
            changed: before.is_some() && old.is_none_or(|old| old.value != variable.value),
        })));
        if is_open {
            let old = old.map(|old| old.parts.as_slice());
            add_rows(rows, &variable.parts, old, (&path, depth + 1), open);
        }
    }
}

fn rows(app: App) -> Vec<Row> {
    let Some(pause) = app.debug.pause.get() else { return Vec::new() };
    let before = app.debug.before.get();
    app.debug.open.with(|open| {
        let mut rows = Vec::new();
        let mut group = |title: Text, all: &[Variable], old: Option<&[Variable]>, name: &str| {
            if !all.is_empty() {
                rows.push(Row::Title(app.t(title)));
                add_rows(&mut rows, all, old, (name, 0), &|path| open.contains(path));
            }
        };
        let old = before.as_deref();
        group(texts::LOCALS, &pause.locals, old.map(|old| old.locals.as_slice()), "local");
        group(texts::GLOBALS, &pause.globals, old.map(|old| old.globals.as_slice()), "global");
        rows
    })
}

fn variables(app: App) -> impl IntoView {
    let all = Memo::new(move |_| rows(app));
    let list = VirtualStack::full(
        move || all.get().into_iter().enumerate().collect::<floem::imbl::Vector<_>>(),
        |row| row.clone(),
        move |(_, row)| match row {
            Row::Title(text) => title(app, move || text).into_any(),
            Row::Variable(line) => variable_view(app, *line).into_any(),
        },
    )
    .item_size_fixed(|| ROW)
    .style(|s| s.flex_col().width_full());
    let none = Label::new(move || app.t(texts::NO_VARIABLES)).style(move |s| {
        s.padding(16.0).color(app.colours().muted).apply_if(!all.with(Vec::is_empty), |s| s.hide())
    });
    Scroll::new(Stack::vertical().children((none, list)).style(|s| s.width_full()))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full())
}

fn title(app: App, text: impl Fn() -> &'static str + 'static) -> impl IntoView {
    Label::new(text).style(move |s| {
        s.height(ROW).items_center().padding_horiz(16.0).font_size(12.0).color(app.colours().muted)
    })
}

fn variable_view(app: App, line: Line) -> impl IntoView {
    let Line { path, depth, name, value, kind, open, changed } = line;
    let arrow = match open {
        Some(open) => icon(if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 14.0)
            .style(move |s| s.color(app.colours().muted))
            .into_any(),
        None => Empty::new().style(|s| s.width(14.0).flex_shrink(0.0)).into_any(),
    };
    let code = |s: floem::style::Style| s.font_family(CODE_FONT.to_string()).text_ellipsis();
    Stack::horizontal()
        .children((
            Stack::horizontal()
                .children((arrow, Label::new(name).style(code).style(|s| s.min_width(0.0))))
                .style(move |s| {
                    s.width(144.0)
                        .flex_shrink(0.0)
                        .items_center()
                        .gap(4.0)
                        .padding_left(12.0 * depth as f64)
                }),
            Label::new(value).style(code).style(move |s| {
                let c = app.colours();
                s.flex_grow(1.0).flex_shrink(1.0).min_width(0.0).color(if changed {
                    c.blue
                } else {
                    c.foreground
                })
            }),
            // Gives way to the value.
            Label::new(kind).style(code).style(move |s| {
                s.flex_shrink(1000.0).min_width(0.0).font_size(12.0).color(app.colours().muted)
            }),
        ))
        .style(move |s| {
            s.width_full()
                .height(ROW)
                .items_center()
                .gap(12.0)
                .padding_left(12.0)
                .padding_right(16.0)
                .hover(|s| s.background(app.colours().hover))
                .apply_if(open.is_some(), |s| s.cursor(CursorStyle::Pointer))
        })
        .on_click(move |_| {
            if open.is_some() {
                app.debug.open.update(|all| {
                    if !all.remove(&path) {
                        all.insert(path.clone());
                    }
                });
            }
        })
}

fn calls(app: App) -> impl IntoView {
    let frames = move || {
        app.debug.pause.with(|pause| pause.as_ref().map_or(Vec::new(), |p| p.frames.clone()))
    };
    let list = VirtualStack::full(
        move || frames().into_iter().enumerate().collect::<floem::imbl::Vector<_>>(),
        |(i, frame)| (*i, frame.function.clone(), frame.line),
        move |(i, frame)| call_view(app, i, frame),
    )
    .item_size_fixed(|| ROW)
    .style(|s| s.flex_col().width_full());
    let list =
        Scroll::new(list).style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    Stack::vertical().children((title(app, move || app.t(texts::CALLS)), list)).style(move |s| {
        s.width(200.0)
            .flex_shrink(0.0)
            .height_full()
            .border_left(1.0)
            .border_color(app.colours().border)
    })
}

fn call_view(app: App, index: usize, frame: Frame) -> impl IntoView {
    // Functions of the system have no line to show.
    let own = frame.line > 0;
    let line = if own { frame.line.to_string() } else { String::new() };
    Stack::horizontal()
        .children((
            Label::new(frame.function).style(|s| {
                s.flex_grow(1.0)
                    .flex_basis(0.0)
                    .min_width(0.0)
                    .font_family(CODE_FONT.to_string())
                    .text_ellipsis()
            }),
            Label::new(line).style(move |s| s.color(app.colours().muted)),
        ))
        .style(move |s| {
            let c = app.colours();
            let now = app.debug.pause.with(|p| p.as_ref().is_some_and(|p| p.frame == index));
            s.width_full()
                .height(ROW)
                .items_center()
                .gap(8.0)
                .padding_horiz(16.0)
                .color(if own { c.foreground } else { c.muted })
                .apply_if(own, |s| s.cursor(CursorStyle::Pointer).hover(|s| s.background(c.hover)))
                .apply_if(now, |s| s.background(c.chosen))
        })
        .on_click(move |_| {
            if own {
                app.show_frame(index);
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_what_changed_and_opens_by_path() {
        let list = |a: &str, b: &str| {
            Variable::whole("v", vec![Variable::leaf("[0]", a), Variable::leaf("[1]", b)])
        };
        let (old, new) = (
            [Variable::leaf("i", "1"), list("5", "6")],
            [Variable::leaf("i", "1"), list("5", "7")],
        );
        let mut rows = Vec::new();
        add_rows(&mut rows, &new, Some(&old), ("local", 0), &|path| path == "local/v#0");
        let seen: Vec<_> = rows
            .iter()
            .map(|row| match row {
                Row::Variable(line) => (line.name.as_str(), line.depth, line.changed),
                Row::Title(_) => unreachable!(),
            })
            .collect();
        assert_eq!(seen, [("i", 0, false), ("v", 0, true), ("[0]", 1, false), ("[1]", 1, true)]);
    }
}
