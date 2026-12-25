//! Problems and output, under the code.

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::diagnostics::Severity;
use rustblock_core::run::{Crash, Ending};

use super::widgets::{Edge, divider, icon, small_button};
use super::{debug_panel, icons};
use crate::app::{App, Panel};
use crate::jobs::{Problem, Status};
use crate::output;
use crate::texts::{self, Text, fill};

const ROW: f64 = 28.0;

pub fn panel(app: App) -> impl IntoView {
    let title = move |which: Panel, text: Text, count: Box<dyn Fn() -> usize>| {
        Label::new(move || match count() {
            0 => app.t(text).to_string(),
            n => format!("{}  {n}", app.t(text)),
        })
        .style(move |s| {
            let c = app.colours();
            let now = app.panel.get() == Some(which);
            s.height_full()
                .items_center()
                .border_bottom(2.0)
                .border_color(if now { c.primary } else { c.surface.multiply_alpha(0.0) })
                .color(if now { c.foreground } else { c.muted })
                .cursor(CursorStyle::Pointer)
        })
        .on_click(move |_| app.panel.set(Some(which)))
    };
    let status = Label::new(move || status_text(app)).style(move |s| {
        let c = app.colours();
        let bad = matches!(
            app.jobs.status.get(),
            Status::BuildFailed | Status::Ended(Ending::Crashed(..), _) | Status::Paused(Some(_))
        );
        s.color(if bad { c.danger } else { c.muted })
            .flex_shrink(1.0)
            .min_width(0.0)
            .text_ellipsis()
    });
    let copy = Stack::new()
        .children(small_button(app, icons::COPY, texts::COPY, move || output::copy(app)))
        .style(move |s| s.apply_if(app.panel.get() != Some(Panel::Output), |s| s.hide()));
    let header = Stack::horizontal()
        .children((
            title(
                Panel::Problems,
                texts::PROBLEMS,
                Box::new(move || app.jobs.problems.with(Vec::len)),
            ),
            title(Panel::Output, texts::OUTPUT, Box::new(|| 0)),
            title(Panel::Debug, texts::DEBUG, Box::new(|| 0)),
            debug_panel::steps(app),
            Empty::new().style(|s| s.flex_grow(1.0)),
            status,
            copy,
            small_button(app, icons::CLOSE, texts::CLOSE, move || {
                app.panel.set(None);
                app.focus_editor();
            }),
        ))
        .style(|s| {
            s.width_full()
                .height(32.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(16.0)
                .padding_left(16.0)
                .padding_right(8.0)
        });
    let shown = move |which: Panel| {
        move |s: floem::style::Style| {
            s.flex_grow(1.0)
                .flex_basis(0.0)
                .min_height(0.0)
                .width_full()
                .apply_if(app.panel.get() != Some(which), |s| s.hide())
        }
    };
    let output = Stack::new()
        .children(output::output(app))
        .style(|s| s.padding_left(16.0))
        .style(shown(Panel::Output));
    let problems = Stack::new().children(problems(app)).style(shown(Panel::Problems));
    let debug = Stack::new().children(debug_panel::debug_panel(app)).style(shown(Panel::Debug));
    let edge = divider(app, Edge::Top, app.panel_height, 96.0..=640.0);
    Stack::vertical().children((edge, header, output, problems, debug)).style(move |s| {
        let c = app.colours();
        s.width_full()
            .height(app.panel_height.get())
            .flex_shrink(0.0)
            .background(c.background)
            .border_top(1.0)
            .border_color(c.border)
            .apply_if(app.panel.get().is_none() || app.active.get().is_none(), |s| s.hide())
    })
}

fn problems(app: App) -> impl IntoView {
    let rows = VirtualStack::full(
        move || app.jobs.problems.get().into_iter().enumerate().collect::<floem::imbl::Vector<_>>(),
        |(i, problem)| (*i, problem.path.clone(), format!("{:?}", problem.diagnostic)),
        move |(i, problem)| problem_view(app, i, problem),
    )
    .item_size_fixed(|| ROW)
    .style(|s| s.flex_col().width_full());
    let none = Label::new(move || app.t(texts::NO_PROBLEMS)).style(move |s| {
        s.padding(16.0)
            .color(app.colours().muted)
            .apply_if(!app.jobs.problems.with(Vec::is_empty), |s| s.hide())
    });
    Scroll::new(Stack::vertical().children((rows, none)).style(|s| s.width_full()))
        .style(|s| s.size_full())
}

fn problem_view(app: App, index: usize, problem: Problem) -> impl IntoView {
    let error = problem.diagnostic.severity == Severity::Error;
    let name = problem.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let place = match problem.diagnostic.line {
        0 => String::new(),
        line => format!("{name}:{line}"),
    };
    let apple = problem.diagnostic.message.contains("ext/pb_ds") && cfg!(target_os = "macos");
    let message = problem.diagnostic.message;
    Stack::horizontal()
        .children((
            icon(if error { icons::ERROR } else { icons::WARNING }, 16.0).style(move |s| {
                let c = app.colours();
                s.color(if error { c.danger } else { c.warning })
            }),
            Label::new(place).style(move |s| s.color(app.colours().muted).flex_shrink(0.0)),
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
                .padding_horiz(16.0)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.background(app.colours().hover))
        })
        .on_click(move |_| app.go_to_problem(index))
}

fn status_text(app: App) -> String {
    let text = match app.jobs.status.get() {
        Status::None => return String::new(),
        Status::Building => app.t(texts::BUILDING).into(),
        Status::Running => app.t(texts::RUNNING).into(),
        Status::Built => app.t(texts::BUILT).into(),
        Status::BuildFailed => app.t(texts::BUILD_FAILED).into(),
        Status::Testing => return app.t(texts::TESTING).into(),
        // Without answers there is nothing to count.
        Status::Tested(_, 0) => return String::new(),
        Status::Tested(passed, all) => {
            return fill(app.t(texts::TESTED), &[&passed.to_string(), &all.to_string()]);
        }
        Status::Paused(None) => app.t(texts::PAUSED).into(),
        Status::Paused(Some(crash)) => app.t(crash_text(crash)).into(),
        Status::Ended(ending, took) => {
            let seconds = format!("{:.2}", took.as_secs_f64());
            match ending {
                Ending::Stopped => fill(app.t(texts::STOPPED), &[&seconds]),
                Ending::Finished(code) => {
                    fill(app.t(texts::FINISHED), &[&seconds, &exit_code(code)])
                }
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
