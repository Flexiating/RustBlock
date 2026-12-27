//! Logs & others, under the code: what the compiler, the program and the debugger say.

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::build_log::Kind;
use rustblock_core::diagnostics::Severity;
use rustblock_core::remember::Window;
use rustblock_core::run::{Crash, Ending};

use super::widgets::{Edge, divider, icon, pane_head, pane_tab, pane_tabs, small_button};
use super::{debug_panel, find_in_files, icons};
use crate::app::{App, Panel};
use crate::editor::CODE_FONT;
use crate::jobs::{Problem, Status};
use crate::output;
use crate::texts::{self, Text, fill};

pub const ROW: f64 = 24.0;
pub const LINE: f64 = 20.0;
/// How wide the columns of the messages are.
const FILE: f64 = 144.0;
const NUMBER: f64 = 48.0;

pub fn panel(app: App) -> impl IntoView {
    let title = move |which: Panel, text: Text, count: fn(App) -> usize| {
        let name = move || match count(app) {
            0 => app.t(text).to_string(),
            n => format!("{} ({n})", app.t(text)),
        };
        pane_tab(app, name, move || app.panel.get() == which, move || app.panel.set(which))
    };
    let status = Label::new(move || status_text(app)).style(move |s| {
        let c = app.colours();
        let bad = matches!(
            app.jobs.status.get(),
            Status::BuildFailed
                | Status::Stressed(false)
                | Status::Ended(Ending::Crashed(..), _)
                | Status::Paused(Some(_))
        );
        s.color(if bad { c.danger } else { c.muted })
            .flex_shrink(1000.0)
            .min_width(0.0)
            .margin_horiz(12.0)
            .text_ellipsis()
    });
    let copy = Stack::new()
        .children(small_button(app, icons::COPY, texts::COPY, move || output::copy(app)))
        .style(move |s| {
            let text = matches!(app.panel.get(), Panel::BuildLog | Panel::Program);
            s.apply_if(!text, |s| s.hide())
        });
    let tabs = Stack::horizontal().children((
        title(Panel::BuildLog, texts::BUILD_LOG, |_| 0),
        title(Panel::Messages, texts::BUILD_MESSAGES, |app| app.jobs.problems.with(Vec::len)),
        title(Panel::Program, texts::PROGRAM, |_| 0),
        title(Panel::Search, texts::SEARCH_RESULTS, |_| 0),
        pane_tab(
            app,
            move || {
                let paused = app.debug.pause.with(Option::is_some);
                app.t(if paused { texts::CALL_STACK } else { texts::DEBUGGER }).into()
            },
            move || app.panel.get() == Panel::Debugger,
            move || app.panel.set(Panel::Debugger),
        ),
        Empty::new().style(|s| s.flex_grow(1.0)),
        status,
        copy,
    ));
    let header = Stack::vertical()
        .children((
            pane_head(app, texts::LOGS, move || {
                Effect::untrack(|| app.logs_now()).set(false);
                app.focus_editor();
            }),
            pane_tabs(app, tabs),
        ))
        .style(|s| s.width_full().flex_shrink(0.0));
    let shown = move |which: Panel| {
        move |s: floem::style::Style| {
            s.flex_grow(1.0)
                .flex_basis(0.0)
                .min_height(0.0)
                .width_full()
                .apply_if(app.panel.get() != which, |s| s.hide())
        }
    };
    let output = Stack::new()
        .children(output::output(app))
        .style(|s| s.padding_left(12.0))
        .style(shown(Panel::Program));
    let log = Stack::new().children(build_log(app)).style(shown(Panel::BuildLog));
    let problems = Stack::new().children(problems(app)).style(shown(Panel::Messages));
    let found = Stack::new().children(find_in_files::results(app)).style(shown(Panel::Search));
    let debug = Stack::new().children(debug_panel::debug_panel(app)).style(shown(Panel::Debugger));
    let edge = divider(app, Edge::Top, app.panel_height, Window::LOGS_HEIGHT);
    Stack::vertical().children((edge, header, log, problems, output, found, debug)).style(
        move |s| {
            let c = app.colours();
            s.width_full()
                .height(app.panel_height.get())
                .flex_shrink(0.0)
                .background(c.background)
                .border_top(1.0)
                .border_color(c.border)
                .apply_if(!app.logs_now().get(), |s| s.hide())
        },
    )
}

/// The height of a line of a log.
fn line_height(app: App) -> f64 {
    (app.settings.with(|s| s.environment.log_font_size) as f64 * 1.5).round()
}

/// What the compiler was asked and what it said.
fn build_log(app: App) -> impl IntoView {
    let rows = VirtualStack::full(
        move || {
            app.jobs.build_log.get().into_iter().enumerate().collect::<floem::imbl::Vector<_>>()
        },
        |row| row.clone(),
        move |(_, line)| {
            Label::new(line.text).style(move |s| {
                let c = app.colours();
                s.height(line_height(app))
                    .font_size(app.settings.with(|s| s.environment.log_font_size) as f32)
                    .items_center()
                    .flex_shrink(0.0)
                    .padding_horiz(12.0)
                    .font_family(CODE_FONT.to_string())
                    .selectable(true)
                    .color(match line.kind {
                        Kind::Plain => c.foreground,
                        Kind::Good => c.success,
                        Kind::Bad => c.danger,
                    })
            })
        },
    )
    .item_size_fixed(move || line_height(app))
    .style(|s| s.flex_col().padding_vert(8.0));
    Scroll::new(rows).style(|s| s.size_full())
}

fn problems(app: App) -> impl IntoView {
    let rows = VirtualStack::full(
        move || app.jobs.problems.get().into_iter().enumerate().collect::<floem::imbl::Vector<_>>(),
        |(i, problem)| (*i, problem.path.clone(), format!("{:?}", problem.diagnostic)),
        move |(i, problem)| problem_view(app, i, problem),
    )
    .item_size_fixed(|| ROW)
    .style(|s| s.flex_col().width_full());
    let heads = Stack::horizontal()
        .children((
            Label::new(move || app.t(texts::COL_FILE)).style(|s| s.width(FILE)),
            Label::new(move || app.t(texts::COL_LINE)).style(|s| s.width(NUMBER)),
            Label::new(move || app.t(texts::COL_MESSAGE)),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(ROW)
                .flex_shrink(0.0)
                .items_center()
                .gap(8.0)
                .padding_left(12.0 + 16.0 + 8.0)
                .color(c.muted)
                .border_bottom(1.0)
                .border_color(c.border)
                .apply_if(app.jobs.problems.with(Vec::is_empty), |s| s.hide())
        });
    let none = Label::new(move || app.t(texts::NO_PROBLEMS)).style(move |s| {
        s.padding(12.0)
            .color(app.colours().muted)
            .apply_if(!app.jobs.problems.with(Vec::is_empty), |s| s.hide())
    });
    let list = Scroll::new(Stack::vertical().children((rows, none)).style(|s| s.width_full()))
        .style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    Stack::vertical().children((heads, list)).style(|s| s.size_full())
}

fn problem_view(app: App, index: usize, problem: Problem) -> impl IntoView {
    let error = problem.diagnostic.severity == Severity::Error;
    let name = problem.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let line = match problem.diagnostic.line {
        0 => String::new(),
        line => line.to_string(),
    };
    let apple = problem.diagnostic.message.contains("ext/pb_ds") && cfg!(target_os = "macos");
    let message = problem.diagnostic.message;
    Stack::horizontal()
        .children((
            icon(if error { icons::ERROR } else { icons::WARNING }, 16.0).style(move |s| {
                let c = app.colours();
                s.color(if error { c.danger } else { c.warning })
            }),
            Label::new(name).style(|s| s.width(FILE).flex_shrink(0.0).text_ellipsis()),
            Label::new(line).style(|s| s.width(NUMBER).flex_shrink(0.0)),
            Label::new(
                move || if apple { app.t(texts::PB_DS).to_string() } else { message.clone() },
            )
            .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis()),
        ))
        .style(move |s| {
            s.width_full()
                .height(ROW)
                .items_center()
                .gap(8.0)
                .padding_horiz(12.0)
                .cursor(CursorStyle::Pointer)
                .apply_if(app.jobs.problem.get() == Some(index), |s| {
                    s.background(app.colours().chosen)
                })
                .hover(|s| s.background(app.colours().hover))
        })
        .on_click(move |_| app.go_to_problem(index))
}

fn status_text(app: App) -> String {
    let text = match app.jobs.status.get() {
        Status::None => return String::new(),
        Status::Building => app.t(texts::BUILDING).into(),
        Status::Running => app.t(texts::RUNNING).into(),
        Status::BuildFailed => app.t(texts::BUILD_FAILED).into(),
        Status::Testing => return app.t(texts::TESTING).into(),
        // Without answers there is nothing to count.
        Status::Tested(_, 0) => return String::new(),
        Status::Tested(passed, all) => {
            return fill(app.t(texts::TESTED), &[&passed.to_string(), &all.to_string()]);
        }
        Status::Stressing(test, all) => {
            return fill(app.t(texts::STRESSING), &[&test.to_string(), &all.to_string()]);
        }
        Status::Stressed(good) => {
            return app.t(if good { texts::STRESS_SAME } else { texts::STRESS_FOUND }).into();
        }
        Status::Paused(None) => app.t(texts::PAUSED).into(),
        Status::Paused(Some(crash)) => app.t(crash_text(crash)).into(),
        Status::Ended(ending, took) => {
            let seconds = format!("{:.2}", took.as_secs_f64());
            match ending {
                Ending::Stopped => fill(app.t(texts::STOPPED), &[&seconds]),
                // The program's log says it.
                Ending::Finished(_) => String::new(),
                Ending::Crashed(crash, _) => {
                    fill(app.t(texts::CRASHED_AFTER), &[app.t(crash_text(crash)), &seconds])
                }
            }
        }
    };
    if app.jobs.output_cut.get() { format!("{text} {}", app.t(texts::OUTPUT_CUT)) } else { text }
}

pub fn crash_text(crash: Crash) -> Text {
    match crash {
        Crash::Memory => texts::CRASH_MEMORY,
        Crash::StackOverflow => texts::CRASH_STACK,
        Crash::DivisionByZero => texts::CRASH_DIVISION,
        Crash::Aborted => texts::CRASH_ABORT,
        Crash::Trap => texts::CRASH_TRAP,
        Crash::MissingLibrary => texts::CRASH_LIBRARY,
    }
}

/// Windows shows the large codes of its own errors in hexadecimal, which is what one searches for.
pub fn exit_code(code: u32) -> String {
    if code > 0xffff { format!("{code:#x}") } else { code.to_string() }
}
