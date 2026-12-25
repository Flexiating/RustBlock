//! The Watches: the values of variables while the program waits. In the place of the sample tests.

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::debug::values::Variable;
use rustblock_core::remember::Window;

use super::icons;
use super::panel::ROW;
use super::widgets::{Edge, divider, field, icon, keys_first, pane_head, small_button};
use crate::app::App;
use crate::editor::CODE_FONT;
use crate::texts::{self, Text};

/// Starts the paths of what the student typed.
const WATCH: &str = "watch";

pub fn watches(app: App) -> impl IntoView {
    let head = pane_head(app, texts::WATCHES, move || {
        app.debug.watching.set(false);
        app.focus_editor();
    });
    let typed = RwSignal::new(String::new());
    // A new field after each one, because Floem leaves the caret where the old text ended.
    let turn = RwSignal::new(0);
    let input = move || {
        let input = TextInput::new(typed).placeholder(app.t(texts::ADD_WATCH));
        let input = field(app, input).style(|s| s.width_full().font_family(CODE_FONT.to_string()));
        if turn.get() > 0 {
            let id = input.id();
            Timer::next_frame(move || id.request_focus());
        }
        vec![input]
    };
    let input = keys_first(
        Stack::new().children(input).style(|s| s.width_full().flex_shrink(0.0).padding(8.0)),
        move |key, _| {
            let enter = *key == Key::Named(NamedKey::Enter);
            if enter {
                app.add_watch(&typed.get_untracked());
                typed.set(String::new());
                turn.update(|turn| *turn += 1);
            }
            enter
        },
    );
    let content = Stack::vertical()
        .children((head, input, variables(app)))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let edge = divider(app, Edge::Left, app.tests_width, Window::TESTS_WIDTH);
    Stack::horizontal().children((edge, content)).style(move |s| {
        let c = app.colours();
        s.width(app.tests_width.get())
            .flex_shrink(0.0)
            .height_full()
            .background(c.sidebar)
            .border_left(1.0)
            .border_color(c.border)
            .apply_if(!app.shows_watches(), |s| s.hide())
    })
}

fn title(app: App, text: &'static str) -> impl IntoView {
    Label::new(text).style(move |s| {
        s.height(ROW).items_center().padding_horiz(12.0).font_size(12.0).color(app.colours().muted)
    })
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
    /// Its place among what the student typed.
    watch: Option<usize>,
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
            watch: (parent == WATCH).then_some(i),
        })));
        if is_open {
            let old = old.map(|old| old.parts.as_slice());
            add_rows(rows, &variable.parts, old, (&path, depth + 1), open);
        }
    }
}

fn rows(app: App) -> Vec<Row> {
    let pause = app.debug.pause.get();
    let before = app.debug.before.get();
    // Those without a value yet are listed too.
    let answers = pause.as_deref().map_or(&[][..], |pause| pause.watches.as_slice());
    let watches: Vec<Variable> = app.debug.watches.with(|all| {
        let answer = |what: &String| answers.iter().find(|answer| answer.name == *what).cloned();
        all.iter().map(|what| answer(what).unwrap_or_else(|| Variable::leaf(what, ""))).collect()
    });
    app.debug.open.with(|open| {
        let mut rows = Vec::new();
        let mut group = |title: Text, all: &[Variable], old: Option<&[Variable]>, name: &str| {
            if !all.is_empty() {
                rows.push(Row::Title(app.t(title)));
                add_rows(&mut rows, all, old, (name, 0), &|path| open.contains(path));
            }
        };
        let old = before.as_deref();
        group(texts::WATCHES, &watches, old.map(|old| old.watches.as_slice()), WATCH);
        if let Some(pause) = &pause {
            let arguments = old.map(|old| old.arguments.as_slice());
            group(texts::ARGUMENTS, &pause.arguments, arguments, "argument");
            group(texts::LOCALS, &pause.locals, old.map(|old| old.locals.as_slice()), "local");
            group(texts::GLOBALS, &pause.globals, old.map(|old| old.globals.as_slice()), "global");
        }
        rows
    })
}

fn variables(app: App) -> impl IntoView {
    let all = Memo::new(move |_| rows(app));
    let list = VirtualStack::full(
        move || all.get().into_iter().enumerate().collect::<floem::imbl::Vector<_>>(),
        |row| row.clone(),
        move |(_, row)| match row {
            Row::Title(text) => title(app, text).into_any(),
            Row::Variable(line) => variable_view(app, *line).into_any(),
        },
    )
    .item_size_fixed(|| ROW)
    .style(|s| s.flex_col().width_full());
    let none = Label::new(move || {
        let paused = app.debug.pause.with(Option::is_some);
        app.t(if paused { texts::NO_VARIABLES } else { texts::DEBUG_RUNNING })
    })
    .style(move |s| {
        s.padding(12.0).color(app.colours().muted).apply_if(!all.with(Vec::is_empty), |s| s.hide())
    });
    Scroll::new(Stack::vertical().children((none, list)).style(|s| s.width_full()))
        .style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0))
}

fn variable_view(app: App, line: Line) -> impl IntoView {
    let Line { path, depth, name, value, kind, open, changed, watch } = line;
    let what = name.clone();
    // What went wrong with an expression.
    let bad = watch.is_some() && value.starts_with('<');
    let arrow = match open {
        Some(open) => icon(if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 14.0)
            .style(move |s| s.color(app.colours().muted))
            .into_any(),
        None => Empty::new().style(|s| s.width(14.0).flex_shrink(0.0)).into_any(),
    };
    let code = |s: floem::style::Style| s.font_family(CODE_FONT.to_string()).text_ellipsis();
    let remove = match watch {
        Some(_) => {
            small_button(app, icons::CLOSE, texts::REMOVE_WATCH, move || app.remove_watch(&what))
                .into_any()
        }
        None => Empty::new().into_any(),
    };
    Stack::horizontal()
        .children((
            Stack::horizontal()
                .children((arrow, Label::new(name).style(code).style(|s| s.min_width(0.0))))
                .style(move |s| {
                    s.width(40.pct())
                        .flex_shrink(0.0)
                        .items_center()
                        .gap(4.0)
                        .padding_left(12.0 * depth as f64)
                }),
            Label::new(value).style(code).style(move |s| {
                let c = app.colours();
                let colour = if bad {
                    c.muted
                } else if changed {
                    c.blue
                } else {
                    c.foreground
                };
                s.flex_grow(1.0).flex_shrink(1.0).min_width(0.0).color(colour)
            }),
            // Gives way to the value.
            Label::new(kind).style(code).style(move |s| {
                s.flex_shrink(1000.0).min_width(0.0).font_size(12.0).color(app.colours().muted)
            }),
            remove,
        ))
        .style(move |s| {
            s.width_full()
                .height(ROW)
                .items_center()
                .gap(8.0)
                .padding_left(8.0)
                .padding_right(4.0)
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
