//! Under the drawing: an algorithm, its steps and what each of them says.

use floem::kurbo::Point;
use floem::prelude::*;
use floem::style::{CursorStyle, Style};
use floem::taffy::FlexWrap;
use rustblock_core::graph::algorithms::{Algorithm, Line, Note, Run, Step};

use super::drop_down::{Item, Owner, choice_box};
use super::graph_tools::button;
use super::icons;
use super::widgets::hint;
use crate::app::App;
use crate::graph::fault_text;
use crate::texts::{self, Text, fill};
use crate::theme::Palette;

const PADDING: f64 = 12.0;
/// A line of text, without which nothing under it would keep its place.
const TEXT: f64 = 18.0;
/// Between a sentence and the queue beside it.
const BESIDE: f64 = 20.0;
/// Below this, some words are left out.
const NARROW: f64 = 570.0;
const SMALL: f64 = 380.0;
/// How many nodes of a queue or stack are named.
const NAMED: usize = 12;
/// How wide a letter is, a little more than on average.
const LETTER: f64 = 7.0;
const SPEEDS: [f64; 4] = [0.5, 1.0, 2.0, 4.0];
/// The knob on the track.
const KNOB: f64 = 10.0;

fn name(algorithm: Option<Algorithm>) -> Text {
    match algorithm {
        None => texts::G_A_NONE,
        Some(Algorithm::Bfs) => texts::G_A_BFS,
        Some(Algorithm::Dfs) => texts::G_A_DFS,
        Some(Algorithm::Dijkstra) => texts::G_A_DIJKSTRA,
        Some(Algorithm::Kruskal) => texts::G_A_KRUSKAL,
        Some(Algorithm::Topo) => texts::G_A_TOPO,
        Some(Algorithm::Bridges) => texts::G_A_BRIDGES,
    }
}

fn sentence(note: Note) -> Text {
    match note {
        Note::Start => texts::G_N_START,
        Note::Visit => texts::G_N_VISIT,
        Note::Discover => texts::G_N_DISCOVER,
        Note::Seen => texts::G_N_SEEN,
        Note::Finish => texts::G_N_FINISH,
        Note::Relax => texts::G_N_RELAX,
        Note::NoRelax => texts::G_N_NO_RELAX,
        Note::Take => texts::G_N_TAKE,
        Note::Reject => texts::G_N_REJECT,
        Note::Remove => texts::G_N_REMOVE,
        Note::Free => texts::G_N_FREE,
        Note::EndReach => texts::G_N_END_REACH,
        Note::EndDijkstra => texts::G_N_END_DIJKSTRA,
        Note::EndKruskal => texts::G_N_END_KRUSKAL,
        Note::EndForest => texts::G_N_END_FOREST,
        Note::EndTopo => texts::G_N_END_TOPO,
        Note::EndBridges => texts::G_N_END_BRIDGES,
    }
}

/// What a step says.
fn says(app: App, step: &Step) -> String {
    let values: Vec<_> = step.values.iter().map(String::as_str).collect();
    fill(app.t(sentence(step.note)), &values)
}

/// What waits in the queue or on the stack. `name` gives the name of a node.
fn waits(app: App, line: Line, step: &Step, name: impl Fn(usize) -> String) -> String {
    let what = match line {
        Line::Queue => texts::G_QUEUE,
        Line::Stack => texts::G_STACK,
        Line::None => return String::new(),
    };
    let mut names: Vec<_> = step.line.iter().take(NAMED).map(|at| name(*at)).collect();
    if names.is_empty() {
        names.push(app.t(texts::G_LINE_EMPTY).into());
    }
    if step.line.len() > NAMED {
        names.push(format!("+{}", step.line.len() - NAMED));
    }
    format!("{}: {}", app.t(what), names.join(" "))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Waiting,
    Active,
    Done,
    Cut,
    Chosen,
    Skipped,
}

/// What the colours of an algorithm mean.
fn legend(algorithm: Algorithm) -> &'static [Mark] {
    use Mark::{Active, Chosen, Cut, Done, Skipped, Waiting};
    match algorithm {
        Algorithm::Bfs | Algorithm::Dfs | Algorithm::Dijkstra => {
            &[Waiting, Active, Done, Chosen, Skipped]
        }
        Algorithm::Kruskal => &[Done, Chosen, Skipped],
        Algorithm::Topo => &[Waiting, Active, Done, Chosen],
        Algorithm::Bridges => &[Cut, Chosen],
    }
}

pub fn graph_player(app: App) -> impl IntoView {
    let graph = app.graph;
    let width = RwSignal::new(1000.0);
    let narrow = Memo::new(move |_| width.get() < NARROW);
    let runs = Memo::new(move |_| graph.answer.with(|answer| matches!(answer, Some(Ok(_)))));
    // The step that takes the most room, so that all of them get as much.
    let longest = Memo::new(move |_| {
        let run = graph.answer.with(|answer| answer.clone()?.ok())?;
        run.steps.iter().map(|step| room(app, &run, step)).reduce(f64::max)
    });
    let two_lines = move || longest.get().is_some_and(|room| room > width.get() - 2.0 * PADDING);
    // In a small window the drawing needs the room more.
    let legend = legend_row(app).style(move |s| s.apply_if(width.get() < SMALL, |s| s.hide()));
    let steps = Stack::vertical()
        .children((said(app, two_lines), track(app), legend))
        .style(move |s| s.width_full().gap(8.0).apply_if(!runs.get(), |s| s.hide()));
    Stack::vertical()
        .children((controls(app, narrow), fault(app), steps))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .min_width(0.0)
                .flex_shrink(0.0)
                .gap(8.0)
                .padding(PADDING)
                .background(c.background)
                .border_top(1.0)
                .border_color(c.border)
        })
        .on_event_cont(listener::LayoutChanged, move |_, layout| {
            let now = layout.new_box.width();
            if now != width.get_untracked() {
                width.set(now);
            }
        })
}

fn node_name(app: App, at: usize) -> String {
    app.graph.graph.with_untracked(|graph| {
        graph.nodes.get(at).map(|node| node.name.clone()).unwrap_or_default()
    })
}

/// About how wide a step would be on one line.
fn room(app: App, run: &Run, step: &Step) -> f64 {
    let line = waits(app, run.line, step, |at| node_name(app, at));
    let letters = says(app, step).chars().count() + line.chars().count();
    letters as f64 * LETTER + BESIDE
}

fn controls(app: App, narrow: Memo<bool>) -> impl IntoView {
    let graph = app.graph;
    let plays = Memo::new(move |_| graph.last_step() > 0);
    let algorithm = choice_box(
        app,
        Owner::GraphAlgorithm,
        // Of the menu, whose names are longer than most.
        220.0,
        move || app.t(name(graph.algorithm.get())).into(),
        move || {
            let now = graph.algorithm.get();
            let all = [None].into_iter().chain(Algorithm::ALL.map(Some));
            let item = |algorithm| {
                let choose = move || graph.set_algorithm(algorithm);
                Item::choice(app.t(name(algorithm)), algorithm == now, choose)
            };
            all.map(item).collect()
        },
    )
    .style(|s| s.width(120.0));
    let start = choice_box(
        app,
        Owner::GraphStart,
        150.0,
        move || {
            let at = graph.start_node();
            graph.graph.with(|graph| Some(graph.nodes.get(at?)?.name.clone())).unwrap_or_default()
        },
        move || {
            let now = graph.start_node();
            let names = graph
                .graph
                .with(|graph| graph.nodes.iter().map(|node| node.name.clone()).collect::<Vec<_>>());
            let item = |(at, name): (usize, String)| {
                Item::choice(name.clone(), Some(at) == now, move || graph.set_start(&name))
            };
            names.into_iter().enumerate().map(item).collect()
        },
    )
    .style(|s| s.width(60.0));
    let has_start = Memo::new(move |_| {
        graph.algorithm.get().is_some_and(Algorithm::needs_start)
            && graph.graph.with(|graph| !graph.nodes.is_empty())
    });
    let start = Stack::horizontal()
        .children((
            Label::new(move || app.t(texts::G_START_AT))
                .style(move |s| s.apply_if(narrow.get(), |s| s.hide())),
            hint(app, start, move || app.t(texts::G_START_AT)),
        ))
        .style(move |s| {
            s.items_center().gap(8.0).flex_shrink(0.0).apply_if(!has_start.get(), |s| s.hide())
        });
    let speed = choice_box(
        app,
        Owner::GraphSpeed,
        110.0,
        move || speed_text(graph.speed.get()),
        move || {
            let now = graph.speed.get();
            let item = |speed| {
                Item::choice(speed_text(speed), speed == now, move || graph.speed.set(speed))
            };
            SPEEDS.map(item).into()
        },
    )
    .style(|s| s.width(60.0));
    let plain = |c: &Palette| c.foreground;
    let moves = Stack::horizontal()
        .children((
            button(
                app,
                || icons::STEP_BACK,
                plain,
                move || graph.step.get() > 0,
                || false,
                move || app.t(texts::G_BACK),
                move || graph.next(false),
            ),
            button(
                app,
                move || if graph.playing.get() { icons::PAUSE } else { icons::PLAY },
                |c| c.tool_green,
                || true,
                || false,
                move || {
                    let playing = graph.playing.get_untracked();
                    app.t(if playing { texts::G_PAUSE } else { texts::G_PLAY })
                },
                move || graph.play(),
            ),
            button(
                app,
                || icons::STEP_ON,
                plain,
                move || graph.step.get() < graph.last_step(),
                || false,
                move || app.t(texts::G_ON),
                move || graph.next(true),
            ),
            Label::new(move || step_text(app, narrow.get()))
                .style(move |s| s.margin_left(8.0).flex_shrink(0.0).color(app.colours().muted)),
            Empty::new().style(|s| s.flex_grow(1.0)),
            hint(app, speed, move || app.t(texts::G_SPEED)),
        ))
        .style(move |s| {
            s.items_center()
                .gap(if narrow.get() { 0.0 } else { 6.0 })
                .flex_grow(1.0)
                .flex_shrink(0.0)
                .apply_if(!plays.get(), |s| s.hide())
        });
    Stack::horizontal()
        .children((hint(app, algorithm, move || app.t(texts::G_ALGORITHM)), start, moves))
        // The buttons go on under it when there is no room beside it.
        .style(|s| {
            s.width_full().min_height(28.0).flex_wrap(FlexWrap::Wrap).items_center().gap(8.0)
        })
}

fn step_text(app: App, narrow: bool) -> String {
    let now = (app.graph.step.get() + 1).to_string();
    let all = (app.graph.last_step() + 1).to_string();
    if narrow { format!("{now}/{all}") } else { fill(app.t(texts::G_STEP), &[&now, &all]) }
}

fn speed_text(speed: f64) -> String {
    format!("{speed}x")
}

/// Why the algorithm can't run.
fn fault(app: App) -> impl IntoView {
    let text = move || {
        app.graph.answer.with(|answer| match answer {
            Some(Err(fault)) => fault_text(app, fault),
            _ => String::new(),
        })
    };
    let has = move || app.graph.answer.with(|answer| matches!(answer, Some(Err(_))));
    Label::new(text).style(move |s| {
        s.width_full()
            .min_width(0.0)
            .text_wrap()
            .color(app.colours().danger)
            .apply_if(!has(), |s| s.hide())
    })
}

/// The sentence of the step and what waits.
fn said(app: App, two_lines: impl Fn() -> bool + 'static) -> impl IntoView {
    let graph = app.graph;
    let with_step = move |text: &dyn Fn(&Run, &Step) -> String| {
        let step = graph.step.get();
        graph.answer.with(|answer| match answer {
            Some(Ok(run)) => run.steps.get(step).map(|step| text(run, step)).unwrap_or_default(),
            _ => String::new(),
        })
    };
    let sentence = Label::new(move || with_step(&|_, step| says(app, step)))
        .style(|s| s.min_width(0.0).max_width_full().text_wrap());
    // A long order of nodes is scrolled, so that the drawing keeps its size.
    let sentence = Scroll::new(sentence)
        .style(|s| s.min_width(0.0).max_height_full().flex_shrink(1000.0).flex_grow(0.0));
    let line = Label::new(move || {
        with_step(&|run, step| waits(app, run.line, step, |at| node_name(app, at)))
    });
    let line = line.style(move |s| {
        s.min_width(0.0).max_width(50.pct()).text_ellipsis().color(app.colours().muted)
    });
    Stack::horizontal().children((sentence, line)).style(move |s| {
        s.width_full().height(if two_lines() { 2.0 * TEXT } else { TEXT }).items_start().gap(BESIDE)
    })
}

/// How far it is. A press or a drag on it goes there.
fn track(app: App) -> impl IntoView {
    let graph = app.graph;
    let width = RwSignal::new(0.0);
    let held = RwSignal::new(false);
    let part = move || graph.step.get() as f64 / graph.last_step().max(1) as f64;
    let along = move |s: Style| {
        s.absolute().inset_left(0.0).inset_top((KNOB - 4.0) / 2.0).height(4.0).border_radius(2.0)
    };
    let go = move |to: Point| {
        let part = (to.x - KNOB / 2.0) / (width.get_untracked() - KNOB).max(1.0);
        let last = Effect::untrack(|| graph.last_step());
        graph.go((part.clamp(0.0, 1.0) * last as f64).round() as usize);
    };
    let knob_at = move || part() * (width.get() - KNOB).max(0.0);
    Stack::new()
        .children((
            Empty::new().style(move |s| along(s).width_full().background(app.colours().border)),
            Empty::new().style(move |s| {
                along(s).width(knob_at() + KNOB / 2.0).background(app.colours().muted)
            }),
            Empty::new().style(move |s| {
                s.absolute()
                    .inset_left(knob_at())
                    .inset_top(0.0)
                    .size(KNOB, KNOB)
                    .border_radius(KNOB / 2.0)
                    .background(app.colours().foreground)
            }),
        ))
        .style(move |s| {
            s.width_full()
                .height(KNOB)
                .cursor(CursorStyle::Pointer)
                .apply_if(graph.last_step() == 0, |s| s.hide())
        })
        .on_event_cont(listener::LayoutChanged, move |_, layout| {
            let now = layout.new_box.width();
            if now != width.get_untracked() {
                width.set(now);
            }
        })
        .on_event_stop(listener::PointerDown, move |cx, press| {
            if let Some(id) = press.pointer.pointer_id {
                cx.request_pointer_capture(id);
            }
            held.set(true);
            go(press.state.logical_point());
        })
        .on_event_stop(listener::PointerMove, move |_, moved| {
            if held.get_untracked() {
                go(moved.current.logical_point());
            }
        })
        .on_event_stop(listener::PointerUp, move |_, _| {
            held.set(false);
            app.focus_editor();
        })
}

fn legend_row(app: App) -> Stack {
    let graph = app.graph;
    let cost = move || {
        let cost = graph.answer.with(|answer| match answer {
            Some(Ok(run)) => run.cost,
            _ => "",
        });
        format!("{}: {cost}", app.t(texts::G_COST))
    };
    let has_colours =
        Memo::new(move |_| graph.graph.with(|g| g.nodes.iter().any(|node| node.colour.is_some())));
    let parts = move || {
        let marks = graph.algorithm.get().map_or(&[][..], legend);
        let mut all: Vec<_> = marks.iter().map(|mark| legend_item(app, *mark).into_any()).collect();
        all.push(Label::new(cost).into_any());
        if has_colours.get() {
            all.push(Label::new(move || app.t(texts::G_COLOURS_HIDDEN)).into_any());
        }
        all
    };
    // One row for all of them, which goes on under itself when it is narrow.
    Stack::horizontal().children(parts).style(move |s| {
        s.width_full()
            .flex_wrap(FlexWrap::Wrap)
            .column_gap(16.0)
            .row_gap(4.0)
            .items_center()
            .font_size(12.0)
            .color(app.colours().muted)
    })
}

fn legend_item(app: App, mark: Mark) -> impl IntoView {
    let text = match mark {
        Mark::Waiting => texts::G_WAITING,
        Mark::Active => texts::G_ACTIVE,
        Mark::Done => texts::G_DONE,
        Mark::Cut => texts::G_CUT,
        Mark::Chosen => texts::G_TREE_EDGE,
        Mark::Skipped => texts::G_SKIPPED,
    };
    let picture = Empty::new().style(move |s| {
        let c = app.colours();
        let s = s.flex_shrink(0.0);
        let round = |s: Style| s.size(12.0, 12.0).border_radius(6.0);
        match mark {
            Mark::Waiting => round(s).border(2.0).border_color(c.warning),
            Mark::Active => round(s).background(c.primary),
            Mark::Done => round(s).background(c.success),
            Mark::Cut => round(s).background(c.cut).border(1.5).border_color(c.danger),
            Mark::Chosen => s.width(18.0).height(3.0).background(c.primary),
            Mark::Skipped => s.width(18.0).height(2.0).background(c.skipped),
        }
    });
    Stack::horizontal()
        .children((picture, Label::new(move || app.t(text))))
        .style(|s| s.items_center().gap(6.0).flex_shrink(0.0))
}

#[cfg(test)]
mod tests {
    use rustblock_core::graph::Graph;
    use rustblock_core::graph::algorithms::{EdgeState, NodeState, run};
    use rustblock_core::graph::list;

    use super::*;

    /// The colours on the drawing are explained, and nothing that never comes.
    #[test]
    fn the_legend_has_what_the_steps_use() {
        for algorithm in Algorithm::ALL {
            // 3 and 4 hold the graph together.
            let text = "1 2 1\n2 3 2\n1 3 3\n3 4 1\n4 5 1";
            let mut graph = list::apply(&Graph::default(), &list::parse(text, false));
            graph.directed = algorithm == Algorithm::Topo;
            let run = run(algorithm, &graph, Some(0)).unwrap();
            let mut seen = Vec::new();
            for at in 0..run.steps.len() {
                let picture = run.picture(at);
                seen.extend(picture.nodes.iter().flatten().map(|state| match state {
                    NodeState::Waiting => Mark::Waiting,
                    NodeState::Active => Mark::Active,
                    NodeState::Done => Mark::Done,
                    NodeState::Cut => Mark::Cut,
                }));
                seen.extend(picture.edges.iter().flatten().filter_map(|state| match state {
                    EdgeState::Active => None,
                    EdgeState::Tree => Some(Mark::Chosen),
                    EdgeState::Skipped => Some(Mark::Skipped),
                }));
            }
            let explained = legend(algorithm);
            assert!(seen.iter().all(|mark| explained.contains(mark)), "{algorithm:?}");
            assert!(explained.iter().all(|mark| seen.contains(mark)), "{algorithm:?}");
        }
    }
}
