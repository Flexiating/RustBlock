//! The sample tests of the open file, to the right of the code.

use std::rc::Rc;

use floem::ViewId;
use floem::prelude::*;
use floem::style::{CursorStyle, Style};
use rustblock_core::Language;
use rustblock_core::remember::Window;
use rustblock_core::samples::{Difference, Outcome, Verdict};

use super::icons;
use super::widgets::{
    Edge, Name, button_look, choices, divider, field, icon, pane_head, small_button,
};
use crate::app::App;
use crate::commands::Command;
use crate::editor::{CODE_FONT, small_editor};
use crate::jobs::What;
use crate::samples::{State, Test};
use crate::tab::Tab;
use crate::texts::{self, Text, fill};
use crate::theme::Palette;

/// More of the output than this helps nobody, and is slow to draw.
const MAX_SHOWN: usize = 4000;
/// Of one word in a message.
const MAX_WORD: usize = 40;

pub fn tests_pane(app: App) -> impl IntoView {
    let content = Stack::new()
        .children(move || {
            let tab = app.active.get().and_then(|id| app.tab(id));
            tab.map(|tab| tests_of(app, tab).into_any()).into_iter().collect::<Vec<_>>()
        })
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let edge = divider(app, Edge::Left, app.tests_width, Window::TESTS_WIDTH);
    Stack::horizontal().children((edge, content)).style(move |s| {
        let c = app.colours();
        let runs = app.follow_active_tab().is_some_and(|tab| language(&tab) != Language::Other);
        s.width(app.tests_width.get())
            .flex_shrink(0.0)
            .height_full()
            .background(c.sidebar)
            .border_left(1.0)
            .border_color(c.border)
            // The watches are here while debugging.
            .apply_if(!app.tests.get() || !runs || app.shows_watches(), |s| s.hide())
    })
}

/// In a view, it follows the name of the file.
fn language(tab: &Tab) -> Language {
    tab.path.track();
    tab.language()
}

fn tests_of(app: App, tab: Tab) -> impl IntoView {
    let all = tab.tests.list;
    let add = tab.clone();
    // Orange is on what comes next: adding the first test, then running them.
    let head_button = move |text: Text, main: bool, action: Rc<dyn Fn()>| {
        let orange = move || all.with(Vec::is_empty) != main;
        let mark = icon(icons::TESTS, 15.0).style(move |s| {
            let c = app.colours();
            s.color(if orange() { c.on_primary } else { c.foreground })
                .apply_if(!main, |s| s.hide())
        });
        let words = Label::new(move || app.t(text));
        Button::new()
            .children(
                Stack::horizontal().children((mark, words)).style(|s| s.items_center().gap(6.0)),
            )
            .on_click(move |_| action())
            .style(move |s| button_look(s, app.colours(), orange()).padding_horiz(10.0))
    };
    let header = pane_head(app, texts::TESTS, move || {
        app.tests.set(false);
        app.focus_editor();
    });
    let buttons = Stack::horizontal()
        .children((
            head_button(texts::TEST_ALL_SHORT, true, Rc::new(move || app.run(Command::Test))),
            head_button(texts::ADD_TEST, false, Rc::new(move || app.add_test(&add))),
        ))
        .style(|s| s.width_full().flex_shrink(0.0).gap(8.0).padding_horiz(10.0).padding_vert(8.0));
    let nothing = Label::new(move || app.t(texts::NO_TESTS)).style(move |s| {
        s.width_full()
            .padding(12.0)
            .color(app.colours().muted)
            .text_wrap()
            .apply_if(!all.with(Vec::is_empty), |s| s.hide())
    });
    let row_tab = tab.clone();
    let rows = Stack::vertical()
        .keyed_children(
            move || all.get(),
            |test| test.id,
            move |test| test_view(app, row_tab.clone(), test),
        )
        .style(|s| s.width_full());
    let list = Scroll::new(
        Stack::vertical().children((nothing, rows)).style(|s| s.width_full().padding_bottom(16.0)),
    )
    .style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    Stack::vertical().children((header, buttons, way(app, tab), list)).style(|s| s.size_full())
}

/// Whether the program reads the keyboard or files, and how those are called.
fn way(app: App, tab: Tab) -> impl IntoView {
    let use_files = tab.tests.use_files;
    let (input, output) = (tab.tests.input_name, tab.tests.output_name);
    let changed = {
        let tab = tab.clone();
        move || {
            tab.tests.forget_results();
            app.tests_changed(&tab);
        }
    };
    let on_names = changed.clone();
    Effect::new(move |before: Option<()>| {
        input.track();
        output.track();
        if before.is_some() {
            on_names();
        }
    });
    let changed = Rc::new(changed);
    let choose = RwSignal::new(changed);
    let choice = choices(
        app,
        vec![
            (false, Rc::new(move || app.t(texts::KEYBOARD)) as Name),
            (true, Rc::new(move || app.t(texts::USE_FILES))),
        ],
        move || use_files.get(),
        move |files| {
            if use_files.get_untracked() != files {
                use_files.set(files);
                choose.get_untracked()();
            }
        },
    );
    let name = move |text: RwSignal<String>| {
        field(app, TextInput::new(text)).style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0))
    };
    let names = Stack::horizontal()
        .children((name(input), name(output)))
        .style(move |s| s.width_full().gap(8.0).apply_if(!use_files.get(), |s| s.hide()));
    let are_valid = move || {
        let names = rustblock_core::samples::FileNames {
            input: input.get().trim().into(),
            output: output.get().trim().into(),
        };
        !use_files.get() || names.are_valid()
    };
    let bad = Label::new(move || app.t(texts::BAD_NAMES)).style(move |s| {
        s.width_full().text_wrap().color(app.colours().danger).apply_if(are_valid(), |s| s.hide())
    });
    // One line says it, and opens what changes it.
    let changes = RwSignal::new(false);
    let says = Label::new(move || {
        if use_files.get() {
            fill(app.t(texts::READS_FILES), &[input.get().trim(), output.get().trim()])
        } else {
            app.t(texts::READS_KEYBOARD).into()
        }
    });
    let arrow = move |svg, when_open: bool| {
        icon(svg, 14.0).style(move |s| {
            s.color(app.colours().muted).apply_if(changes.get() != when_open, |s| s.hide())
        })
    };
    let line = Stack::horizontal()
        .children((
            says.style(|s| s.flex_shrink(1.0).min_width(0.0).text_ellipsis()),
            arrow(icons::CHEVRON_RIGHT, false),
            arrow(icons::CHEVRON_DOWN, true),
        ))
        .style(move |s| {
            let c = app.colours();
            s.max_width_full()
                .items_center()
                .gap(4.0)
                .color(c.muted)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.color(c.foreground))
        })
        .on_click(move |_| changes.update(|open| *open = !*open));
    let change = Stack::vertical().children((choice, names, bad)).style(move |s| {
        s.width_full().items_start().gap(8.0).apply_if(!changes.get() && are_valid(), |s| s.hide())
    });
    Stack::vertical().children((line, change)).style(|s| {
        s.width_full()
            .flex_shrink(0.0)
            .items_start()
            .gap(8.0)
            .padding_horiz(10.0)
            .padding_bottom(8.0)
    })
}

fn test_view(app: App, tab: Tab, test: Test) -> impl IntoView {
    let id = test.id;
    let (all, open) = (tab.tests.list, tab.tests.open);
    let is_open = Memo::new(move |_| open.get() == Some(id));
    let arrow = move |svg, when_open: bool| {
        icon(svg, 14.0).style(move |s| {
            s.color(app.colours().muted).apply_if(is_open.get() != when_open, |s| s.hide())
        })
    };
    let name = Label::new(move || {
        let number = all.with(|all| all.iter().position(|other| other.id == id));
        fill(app.t(texts::TEST_NAME), &[&(number.unwrap_or(0) + 1).to_string()])
    })
    .style(|s| s.flex_shrink(0.0));
    let verdict =
        Label::new(move || test.state.with(|state| verdict_text(app, state))).style(move |s| {
            s.flex_grow(1.0)
                .flex_basis(0.0)
                .min_width(0.0)
                .text_ellipsis()
                .color(test.state.with(|state| verdict_colour(app.colours(), state)))
        });
    let time = Label::new(move || {
        test.state.with(|state| match state {
            State::Done(outcome) if outcome.verdict == Verdict::TooSlow => {
                // It was stopped a little later than the limit.
                format!("> {:.2} s", outcome.took.as_secs_f64())
            }
            State::Done(outcome) if !matches!(outcome.verdict, Verdict::Failed(_)) => {
                format!("{:.2} s", outcome.took.as_secs_f64())
            }
            _ => String::new(),
        })
    })
    .style(move |s| s.flex_shrink(0.0).color(app.colours().muted));
    let debug_tab = tab.clone();
    let can_debug = tab.clone();
    let tab_id = tab.id;
    let actions = Stack::horizontal()
        .children((
            small_button(app, icons::PLAY, texts::RUN_TEST, move || {
                app.launch(What::Test(Some(id)));
            }),
            Stack::new()
                .children(small_button(app, icons::BUG, texts::DEBUG_TEST, move || {
                    debug_tab.tests.open.set(Some(id));
                    app.run(Command::Debug);
                }))
                .style(move |s| {
                    let cpp = language(&can_debug) == Language::Cpp;
                    s.apply_if(!cpp, |s| s.hide())
                }),
            small_button(app, icons::TRASH, texts::DELETE, move || app.delete_test(tab_id, id)),
        ))
        .style(move |s| s.flex_shrink(0.0).apply_if(!is_open.get(), |s| s.hide()));
    let head = Stack::horizontal()
        .children((
            arrow(icons::CHEVRON_RIGHT, false),
            arrow(icons::CHEVRON_DOWN, true),
            name,
            verdict,
            time,
            actions,
        ))
        .style(move |s| {
            s.width_full()
                .height(32.0)
                .items_center()
                .gap(8.0)
                .padding_left(10.0)
                .padding_right(8.0)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.background(app.colours().hover))
        })
        .on_click(move |_| {
            open.set((!is_open.get_untracked()).then_some(id));
        });
    let body = Stack::vertical()
        .children(move || {
            let shown = is_open.get().then(|| test_body(app, tab.clone(), test).into_any());
            shown.into_iter().collect::<Vec<_>>()
        })
        .style(|s| s.width_full());
    Stack::vertical()
        .children((head, body))
        .style(move |s| s.width_full().border_top(1.0).border_color(app.colours().border))
}

fn test_body(app: App, tab: Tab, test: Test) -> impl IntoView {
    let title = move |text: Text| {
        Label::new(move || app.t(text)).style(move |s| s.color(app.colours().muted).margin_top(4.0))
    };
    // Tab goes from one to the other.
    let (input_view, answer_view) = (RwSignal::new(None::<ViewId>), RwSignal::new(None::<ViewId>));
    let edit = move |text: RwSignal<String>, first: bool| {
        let (own, other) =
            if first { (input_view, answer_view) } else { (answer_view, input_view) };
        let to_other = move |_: &_| {
            if let Some(id) = other.get_untracked() {
                id.request_focus();
            }
        };
        let tab = tab.clone();
        let start = text.get_untracked();
        let editor = small_editor(app, &start, to_other, move |new| {
            text.set(new);
            test.state.set(State::New);
            app.tests_changed(&tab);
        });
        let view = editor.editor().editor_view_id;
        Timer::next_frame(move || own.set(view.get_untracked()));
        if first && test.sample() == Default::default() {
            Timer::next_frame(move || {
                if let Some(id) = view.get_untracked() {
                    id.request_focus();
                }
            });
        }
        Stack::new().children(editor).style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(96.0)
                .padding_horiz(4.0)
                .background(c.background)
                .border(1.0)
                .border_radius(6.0)
                .border_color(c.border)
                .focus_within(|s| s.border_color(c.primary))
        })
    };
    let result = Stack::vertical()
        .children(move || match test.state.get() {
            State::Done(outcome) => vec![result_view(app, &outcome).into_any()],
            _ => Vec::new(),
        })
        .style(|s| s.width_full());
    Stack::vertical()
        .children((
            title(texts::TEST_INPUT),
            edit(test.input, true),
            title(texts::TEST_ANSWER),
            edit(test.answer, false),
            result,
        ))
        .style(|s| s.width_full().gap(4.0).padding_horiz(10.0).padding_bottom(12.0))
}

/// Why it is wrong, then what the program said.
pub(super) fn result_view(app: App, outcome: &Outcome) -> impl IntoView {
    let mut parts = Vec::new();
    let bad = crate::samples::is_bad(&outcome.verdict);
    let wrong = matches!(outcome.verdict, Verdict::Wrong(_));
    if let Some(why) = reason(&outcome.verdict) {
        let why = Label::new(move || why(app)).style(move |s| {
            s.width_full().text_wrap().margin_vert(4.0).color(if bad {
                app.colours().danger
            } else {
                app.colours().muted
            })
        });
        parts.push(why.into_any());
    }
    for (name, text) in
        [(texts::TEST_OUTPUT, &outcome.output), (texts::TEST_ERRORS, &outcome.errors)]
    {
        if !text.trim().is_empty() {
            parts.push(text_box(app, name, text, wrong && name == texts::TEST_OUTPUT).into_any());
        }
    }
    Stack::vertical().children(parts).style(|s| s.width_full().gap(4.0))
}

/// What went in or came out, under its name.
pub(super) fn text_box(app: App, name: Text, text: &str, bad: bool) -> impl IntoView {
    let end = text.char_indices().nth(MAX_SHOWN).map(|(at, _)| at);
    let shown = text[..end.unwrap_or(text.len())].trim_end().replace('\r', "");
    let title = Label::new(move || {
        let cut = if end.is_some() { app.t(texts::SHOWN_CUT) } else { "" };
        format!("{} {cut}", app.t(name)).trim_end().to_string()
    })
    .style(move |s| s.color(app.colours().muted).margin_top(4.0));
    let text = Label::new(shown).style(move |s| code_text(s, app).width_full().text_wrap());
    let text = Scroll::new(text).style(move |s| {
        let c = app.colours();
        s.width_full()
            .max_height(160.0)
            .padding_horiz(8.0)
            .padding_vert(6.0)
            .border(1.0)
            .border_radius(6.0)
            .border_color(c.border)
            .background(c.background)
            .apply_if(bad, |s| s.color(c.danger))
    });
    Stack::vertical().children((title, text)).style(|s| s.width_full().gap(4.0))
}

fn code_text(s: Style, app: App) -> Style {
    s.font_family(CODE_FONT.to_string())
        .font_size(app.settings.with(|s| s.font_size.saturating_sub(1)) as f64)
        .selectable(true)
}

fn verdict_text(app: App, state: &State) -> String {
    let outcome = match state {
        State::New => return String::new(),
        State::Waiting => return app.t(texts::WAITING).into(),
        State::Running => return app.t(texts::TEST_RUNS).into(),
        State::Done(outcome) => outcome,
    };
    verdict_name(app, &outcome.verdict)
}

pub(super) fn verdict_name(app: App, verdict: &Verdict) -> String {
    let text = match verdict {
        Verdict::Passed => texts::PASSED,
        Verdict::Wrong(_) => texts::WRONG,
        Verdict::Ran => texts::RAN,
        Verdict::NoFile(_) => texts::NO_FILE,
        Verdict::TooSlow => texts::TOO_SLOW,
        Verdict::Crashed(_) => texts::CRASHED,
        Verdict::BadExit(code) => {
            return fill(app.t(texts::BAD_EXIT), &[&super::panel::exit_code(*code)]);
        }
        Verdict::TooMuchOutput => texts::TOO_MUCH,
        Verdict::Stopped => texts::TEST_STOPPED,
        Verdict::Failed(_) => texts::TEST_FAILED,
    };
    app.t(text).into()
}

fn verdict_colour(c: &Palette, state: &State) -> Color {
    match state {
        State::Done(outcome) => match outcome.verdict {
            Verdict::Passed => c.success,
            Verdict::Ran | Verdict::Stopped => c.muted,
            Verdict::TooSlow => c.warning,
            _ => c.danger,
        },
        _ => c.muted,
    }
}

/// More than the short verdict, for those that have more to say.
fn reason(verdict: &Verdict) -> Option<Box<dyn Fn(App) -> String>> {
    match verdict {
        Verdict::Wrong(difference) => {
            let Difference { word, wanted, found } = difference.clone();
            let short = |word: Option<String>| word.map(|word| shorten(&word));
            let (word, wanted, found) = (word.to_string(), short(wanted), short(found));
            Some(Box::new(move |app| match (&wanted, &found) {
                (Some(wanted), Some(found)) => {
                    fill(app.t(texts::DIFFERENT), &[&word, wanted, found])
                }
                (Some(wanted), None) => fill(app.t(texts::MISSING_WORD), &[&word, wanted]),
                (None, found) => {
                    fill(app.t(texts::EXTRA_WORD), &[&word, found.as_deref().unwrap_or("")])
                }
            }))
        }
        Verdict::Crashed(crash) => {
            let crash = *crash;
            Some(Box::new(move |app| app.t(super::panel::crash_text(crash)).into()))
        }
        Verdict::NoFile(name) => {
            let name = name.clone();
            Some(Box::new(move |app| fill(app.t(texts::NO_FILE_NAMED), &[&name])))
        }
        Verdict::Failed(error) => {
            let error = error.clone();
            Some(Box::new(move |_| error.clone()))
        }
        _ => None,
    }
}

fn shorten(word: &str) -> String {
    match word.char_indices().nth(MAX_WORD) {
        Some((at, _)) => format!("{}…", &word[..at]),
        None => word.into(),
    }
}
