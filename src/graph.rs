//! The state of the graph editor: the drawing with its history, the edge list that is kept in step
//! with it, the layout that runs, and the algorithm that is played.
//!
//! The site's `useGraphEditor.ts` does the same there.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use floem::prelude::*;
use floem::{FileDialog, FileSpec, ViewId};
use rustblock_core::Language;
use rustblock_core::files::write_atomic;
use rustblock_core::graph::algorithms::{self, Algorithm, Fault, Run};
use rustblock_core::graph::keep::{Kept, Layout};
use rustblock_core::graph::layout::{self, COLD, START};
use rustblock_core::graph::list::{self, InputFault, Issue, WeightIssue};
use rustblock_core::graph::random::{self, Kind, Options};
use rustblock_core::graph::shapes::{self, Area};
use rustblock_core::graph::{COLOURS, Graph, MAX_EDGES, MAX_NODES, link};
use rustblock_core::samples::Sample;

use crate::app::{App, Message};
use crate::tab::{Tab, TabId};
use crate::texts::{self, Text, fill};

/// What the first start shows, as on the site.
const FIRST: &str = "1 2 4\n1 3 2\n3 2 1\n2 4 5\n3 4 8\n4 5 3\n4 6 6\n5 6 1";
const FILE: &str = "graph.json";
const HISTORY: usize = 100;
/// How long a step of the layout is seen. Each picture of the screen shows the part of it, or the
/// several steps, that its time is worth.
const LAYOUT_STEP: Duration = Duration::from_micros(16_500);
/// The least and the most that it goes for one picture, so that it always moves on and never jumps.
const STEPS: (f64, f64) = (0.25, 10.0);
const COOLING: f64 = 0.98;
/// When no node goes farther than this in a step, the layout is done.
const STILL: f64 = 0.05;
/// Changes that follow each other this soon are one step to undo.
const BURST: Duration = Duration::from_secs(1);
const SAVE_DELAY: Duration = Duration::from_secs(1);
const MESSAGE: Duration = Duration::from_secs(6);
/// How far from the middle a node may be. A link or kept drawing with one farther away is not read.
const FARTHEST: f64 = 1e5;
/// How long a step of an algorithm is shown at the usual speed.
const STEP: Duration = Duration::from_millis(900);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Move,
    Node,
    Edge,
    Colour,
    Erase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selected {
    Node(usize),
    Edge(usize),
}

impl Selected {
    fn is_in(self, graph: &Graph) -> bool {
        match self {
            Self::Node(at) => at < graph.nodes.len(),
            Self::Edge(at) => at < graph.edges.len(),
        }
    }
}

/// Something to read under the buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    pub bad: bool,
}

#[derive(Default)]
struct Inner {
    loaded: Cell<bool>,
    heat: Cell<f64>,
    runs: Cell<bool>,
    /// When the layout last moved.
    moved_at: Cell<Option<Instant>>,
    held: Cell<Option<usize>>,
    save_waits: Cell<bool>,
    /// While it runs, the next letter belongs to the same step to undo.
    burst: Cell<Option<Timer>>,
    playing: Cell<Option<Timer>>,
    saying: Cell<Option<Timer>>,
}

/// How many steps the layout goes for the next picture. Where drawing takes long, there are fewer
/// pictures and not a longer wait.
fn steps(since_last: Option<Duration>) -> f64 {
    let steps = since_last.unwrap_or(LAYOUT_STEP).div_duration_f64(LAYOUT_STEP);
    steps.clamp(STEPS.0, STEPS.1)
}

/// A timer goes on when it is only forgotten.
fn start_again(timer: &Cell<Option<Timer>>, new: Option<Timer>) {
    if let Some(old) = timer.replace(new) {
        old.cancel();
    }
}

type Answer = Option<Result<Rc<Run>, Fault>>;

#[derive(Clone, Copy)]
pub struct GraphTab {
    /// Its tab is there. It is in front when no file is.
    pub open: RwSignal<bool>,
    /// The logs, which are hidden at first to leave room.
    pub logs: RwSignal<bool>,
    /// The file that was in front before.
    pub behind: RwSignal<Option<TabId>>,
    pub canvas: RwSignal<Option<ViewId>>,
    pub graph: RwSignal<Graph>,
    pub text: RwSignal<String>,
    pub header: RwSignal<bool>,
    pub issues: RwSignal<Vec<Issue>>,
    pub weights: RwSignal<String>,
    pub weight_issue: RwSignal<Option<WeightIssue>>,
    /// The line of node weights is shown.
    pub weights_open: RwSignal<bool>,
    pub layout: RwSignal<Layout>,
    pub tool: RwSignal<Tool>,
    /// The colour of the brush. 0 takes colours away.
    pub brush: RwSignal<u8>,
    pub selected: RwSignal<Option<Selected>>,
    /// Goes up when something else is selected, and not when only its place in the graph changes.
    pub picked: RwSignal<u64>,
    /// The node from which an edge is being drawn.
    pub from: RwSignal<Option<usize>>,
    /// `None` follows the graph.
    pub view: RwSignal<Option<Area>>,
    pub algorithm: RwSignal<Option<Algorithm>>,
    start: RwSignal<String>,
    pub answer: RwSignal<Answer>,
    pub step: RwSignal<usize>,
    pub playing: RwSignal<bool>,
    pub speed: RwSignal<f64>,
    pub random_open: RwSignal<bool>,
    pub options: RwSignal<Options>,
    pub said: RwSignal<Option<Said>>,
    past: RwSignal<Vec<Graph>>,
    future: RwSignal<Vec<Graph>>,
    inner: RwSignal<Rc<Inner>>,
}

impl GraphTab {
    pub fn new() -> Self {
        Self {
            open: RwSignal::new(false),
            logs: RwSignal::new(false),
            behind: RwSignal::new(None),
            canvas: RwSignal::new(None),
            graph: RwSignal::new(Graph::default()),
            text: RwSignal::new(String::new()),
            header: RwSignal::new(true),
            issues: RwSignal::new(Vec::new()),
            weights: RwSignal::new(String::new()),
            weight_issue: RwSignal::new(None),
            weights_open: RwSignal::new(false),
            layout: RwSignal::new(Layout::default()),
            tool: RwSignal::new(Tool::Move),
            brush: RwSignal::new(1),
            selected: RwSignal::new(None),
            picked: RwSignal::new(0),
            from: RwSignal::new(None),
            view: RwSignal::new(None),
            algorithm: RwSignal::new(None),
            start: RwSignal::new(String::new()),
            answer: RwSignal::new(None),
            step: RwSignal::new(0),
            playing: RwSignal::new(false),
            speed: RwSignal::new(1.0),
            random_open: RwSignal::new(false),
            options: RwSignal::new(Options::default()),
            said: RwSignal::new(None),
            past: RwSignal::new(Vec::new()),
            future: RwSignal::new(Vec::new()),
            inner: RwSignal::new(Rc::new(Inner::default())),
        }
    }

    fn inner(self) -> Rc<Inner> {
        self.inner.get_untracked()
    }

    /// Reads the last drawing, the first time only.
    fn load(self, path: &Path) {
        if self.inner().loaded.replace(true) {
            return;
        }
        let kept = Kept::load(path);
        self.header.set(kept.header);
        self.layout.set(kept.layout);
        let graph = kept.graph().unwrap_or_else(|| {
            let mut graph = list::apply(&Graph::default(), &list::parse(FIRST, false));
            layout::settle(&mut graph, 300);
            graph
        });
        self.show(graph);
    }

    /// Everything that follows the graph, after another one took its place.
    fn show(self, graph: Graph) {
        self.set_graph(graph);
        self.write_text();
        self.write_weights();
    }

    /// What is selected stays so under its name. The algorithm runs again if it can give something
    /// else, which it can't after changes to places, colours and weights of nodes.
    fn set_graph(self, graph: Graph) {
        let (selected, from, same) = self.graph.with_untracked(|old| {
            let now = |at: usize| graph.find(&old.nodes.get(at)?.name);
            let selected = match self.selected.get_untracked() {
                Some(Selected::Node(at)) => now(at).map(Selected::Node),
                edge => edge.filter(|what| what.is_in(&graph)),
            };
            let names = old.nodes.iter().map(|node| &node.name);
            let same = old.directed == graph.directed
                && old.edges == graph.edges
                && names.eq(graph.nodes.iter().map(|node| &node.name));
            (selected, self.from.get_untracked().and_then(now), same)
        });
        if selected.is_none() && self.selected.get_untracked().is_some() {
            self.select(None);
        }
        if selected != self.selected.get_untracked() {
            self.selected.set(selected);
        }
        if from != self.from.get_untracked() {
            self.from.set(from);
        }
        self.graph.set(graph);
        if !same {
            self.look_again();
        }
    }

    fn write_text(self) {
        let header = self.header.get_untracked();
        self.issues.set(Vec::new());
        self.text.set(self.graph.with_untracked(|graph| list::format(graph, header)));
    }

    fn write_weights(self) {
        self.weight_issue.set(None);
        self.weights.set(self.graph.with_untracked(list::format_weights));
        if self.graph.with_untracked(|graph| graph.nodes.iter().any(|n| n.weight.is_some())) {
            self.weights_open.set(true);
        }
    }

    /// Runs the algorithm again, because the graph is another one.
    fn look_again(self) {
        let start = Effect::untrack(|| self.start_node());
        let answer = self.algorithm.get_untracked().map(|algorithm| {
            self.graph.with_untracked(|graph| algorithms::run(algorithm, graph, start)).map(Rc::new)
        });
        self.playing.set(false);
        self.step.set(0);
        self.answer.set(answer);
    }

    /// Where an algorithm begins: the chosen node, or the first one.
    pub fn start_node(self) -> Option<usize> {
        let name = self.start.get();
        self.graph.with(|graph| graph.find(&name).or((!graph.nodes.is_empty()).then_some(0)))
    }

    pub fn set_start(self, name: &str) {
        self.start.set(name.into());
        self.look_again();
    }

    pub fn set_algorithm(self, algorithm: Option<Algorithm>) {
        self.algorithm.set(algorithm);
        self.look_again();
    }

    pub fn select(self, what: Option<Selected>) {
        self.selected.set(what);
        self.picked.update(|n| *n += 1);
    }

    // History

    /// Keeps the graph as it is now for undo.
    fn remember(self) {
        self.break_off();
        let now = self.graph.get_untracked();
        self.past.update(|past| {
            if past.len() >= HISTORY {
                past.remove(0);
            }
            past.push(now);
        });
        self.future.update(Vec::clear);
    }

    /// What is being typed or dragged ends, because its place in the graph can be another one now.
    fn break_off(self) {
        start_again(&self.inner().burst, None);
        self.inner().held.set(None);
    }

    /// Like [`Self::remember`], but once for changes that follow each other, such as letters.
    fn remember_burst(self) {
        let inner = self.inner();
        if inner.burst.get().is_none() {
            self.remember();
        }
        let end = Timer::after(BURST, move || self.inner().burst.set(None));
        start_again(&inner.burst, Some(end));
    }

    pub fn can_undo(self) -> bool {
        self.past.with(|past| !past.is_empty())
    }

    pub fn can_redo(self) -> bool {
        self.future.with(|future| !future.is_empty())
    }

    pub fn undo(self) {
        self.swap(self.past, self.future);
    }

    pub fn redo(self) {
        self.swap(self.future, self.past);
    }

    fn swap(self, from: RwSignal<Vec<Graph>>, to: RwSignal<Vec<Graph>>) {
        let Some(graph) = from.try_update(Vec::pop).flatten() else { return };
        let now = self.graph.get_untracked();
        to.update(|all| all.push(now));
        self.rest();
        self.break_off();
        self.from.set(None);
        self.select(None);
        self.show(graph);
    }

    // Changes

    /// A change made by drawing or by a button. The texts follow. `still`: the nodes stay where they
    /// are, unless they are in layers.
    fn change(self, still: bool, change: impl FnOnce(&mut Graph)) {
        self.remember();
        let mut graph = self.graph.get_untracked();
        change(&mut graph);
        self.arrange(&mut graph, still);
        self.show(graph);
        if !still {
            self.stir(START);
        }
    }

    fn arrange(self, graph: &mut Graph, still: bool) {
        if !still && self.layout.get_untracked() == Layout::Tree {
            layout::tree(graph, None);
        }
    }

    /// Nodes that lie in layers are laid out again also by changes that let the others stay.
    fn stays(self) -> bool {
        self.layout.get_untracked() != Layout::Tree
    }

    /// The edge list was typed into. The graph follows it, without its bad lines.
    pub fn type_text(self, text: String) {
        if text == self.text.get_untracked() {
            return;
        }
        self.remember_burst();
        self.read_text(text);
    }

    fn read_text(self, text: String) {
        let list = list::parse(&text, self.header.get_untracked());
        let mut graph = self.graph.with_untracked(|graph| list::apply(graph, &list));
        self.arrange(&mut graph, false);
        self.set_graph(graph);
        self.text.set(text);
        self.issues.set(list.issues);
        self.write_weights();
        self.stir(0.6);
    }

    /// Ticked after pasting a list that already begins with `n m`, that line is read as such and not
    /// as an edge.
    pub fn set_header(self, header: bool) {
        if header == self.header.get_untracked() {
            return;
        }
        let text = self.text.get_untracked();
        self.header.set(header);
        if header && list::starts_with_header(&text) {
            self.remember();
            self.read_text(text);
        } else {
            self.write_text();
        }
    }

    pub fn type_weights(self, text: String) {
        if text == self.weights.get_untracked() {
            return;
        }
        self.remember_burst();
        let issue = self.graph.try_update(|graph| list::apply_weights(graph, &text));
        self.weights.set(text);
        self.weight_issue.set(issue.flatten());
    }

    pub fn show_weights(self, on: bool) {
        self.weights_open.set(on);
        if !on {
            self.type_weights(String::new());
        }
    }

    pub fn set_directed(self, on: bool) {
        self.change(self.stays(), |graph| graph.directed = on);
    }

    pub fn set_layout(self, layout: Layout) {
        self.layout.set(layout);
        self.view.set(None);
        self.rest();
        if layout != Layout::Fixed {
            self.change(false, |_| {});
        }
    }

    pub fn add_node(self, x: f64, y: f64) -> Option<usize> {
        if self.graph.with_untracked(|graph| graph.nodes.len() >= MAX_NODES) {
            return None;
        }
        let mut at = None;
        self.change(true, |graph| at = graph.add_node(inside(x), inside(y)));
        self.select(at.map(Selected::Node));
        at
    }

    pub fn add_edge(self, u: usize, v: usize) {
        self.from.set(None);
        let fits = self
            .graph
            .with_untracked(|graph| u.max(v) < graph.nodes.len() && graph.edges.len() < MAX_EDGES);
        if !fits {
            return;
        }
        let mut at = None;
        self.change(false, |graph| at = graph.add_edge(u, v));
        self.select(at.map(Selected::Edge));
    }

    pub fn remove(self, what: Selected) {
        if !self.graph.with_untracked(|graph| what.is_in(graph)) {
            return;
        }
        self.select(None);
        self.from.set(None);
        self.change(self.stays(), |graph| match what {
            Selected::Node(at) => graph.remove_node(at),
            Selected::Edge(at) => drop(graph.edges.remove(at)),
        });
    }

    /// Typing the name of the selected node. A name that can't be is no change.
    pub fn rename(self, name: &str) -> bool {
        let Some(Selected::Node(at)) = self.selected.get_untracked() else { return true };
        let (now, other) = self.graph.with_untracked(|graph| {
            (graph.nodes.get(at).map(|node| node.name.clone()), graph.find(name))
        });
        if now.is_none() || other == Some(at) {
            return true;
        }
        if other.is_some() || !rustblock_core::graph::is_name(name) {
            return false;
        }
        let was_start = Effect::untrack(|| self.start_node()) == Some(at);
        self.remember_burst();
        if was_start {
            self.start.set(name.into());
        }
        // First only the name, by which the rest finds its new place.
        self.graph.update(|graph| graph.nodes[at].name = name.into());
        let mut graph = self.graph.get_untracked();
        graph.rename(at, name);
        self.show(graph);
        self.look_again();
        true
    }

    /// Typing the weight of what is selected.
    pub fn weigh(self, weight: &str) -> bool {
        let is_good = weight.is_empty() || rustblock_core::graph::is_name(weight);
        let Some(what) = self.selected.get_untracked().filter(|_| is_good) else {
            return is_good;
        };
        let mut graph = self.graph.get_untracked();
        let place = match what {
            Selected::Node(at) => graph.nodes.get_mut(at).map(|node| &mut node.weight),
            Selected::Edge(at) => graph.edges.get_mut(at).map(|edge| &mut edge.weight),
        };
        let Some(place) = place else { return true };
        let new = Some(weight.to_string()).filter(|weight| !weight.is_empty());
        if *place != new {
            *place = new;
            self.remember_burst();
            self.show(graph);
        }
        true
    }

    pub fn reverse(self, at: usize) {
        if !self.graph.with_untracked(|graph| Selected::Edge(at).is_in(graph)) {
            return;
        }
        self.change(true, |graph| {
            let edge = &mut graph.edges[at];
            std::mem::swap(&mut edge.u, &mut edge.v);
        });
    }

    /// `more`: the same stroke of the brush, so nothing new to undo.
    pub fn paint(self, at: usize, colour: u8, more: bool) {
        if !self.graph.with_untracked(|graph| Selected::Node(at).is_in(graph)) {
            return;
        }
        if !more {
            self.remember();
        }
        let colour = Some(colour).filter(|colour| (1..=COLOURS).contains(colour));
        self.graph.update(|graph| graph.nodes[at].colour = colour);
    }

    pub fn clear_colours(self) {
        self.change(true, |graph| graph.nodes.iter_mut().for_each(|node| node.colour = None));
    }

    pub fn clear(self) {
        self.replace(Graph {
            directed: self.graph.with_untracked(|g| g.directed),
            ..<_>::default()
        });
    }

    fn replace(self, new: Graph) {
        self.select(None);
        self.from.set(None);
        self.view.set(None);
        self.change(false, |graph| *graph = new);
    }

    /// In place of what is there, and with each node where it is in `new`.
    fn put(self, new: Graph) {
        self.rest();
        self.select(None);
        self.from.set(None);
        self.view.set(None);
        self.change(true, |graph| *graph = new);
    }

    pub fn make_random(self) {
        let seed = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        let options = self.options.get_untracked();
        let mut graph = random::random(&options, random::numbers(seed.as_nanos() as u64));
        graph.directed = match options.kind {
            Kind::Dag => true,
            Kind::Any => self.graph.with_untracked(|graph| graph.directed),
            Kind::Connected | Kind::Tree => false,
        };
        self.replace(graph);
    }

    // The layout

    /// Lets the springs work, if they are what lays out the nodes.
    fn stir(self, heat: f64) {
        let inner = self.inner();
        if self.layout.get_untracked() != Layout::Springs {
            return;
        }
        inner.heat.set(inner.heat.get().max(heat));
        if !inner.runs.replace(true) {
            inner.moved_at.set(None);
            Timer::next_frame(move || self.move_on());
        }
    }

    fn rest(self) {
        self.inner().heat.set(0.0);
    }

    fn move_on(self) {
        let inner = self.inner();
        let held = inner.held.get();
        let mut moved = 0.0;
        let last = inner.moved_at.replace(Some(Instant::now()));
        // Closed while it ran, it finishes at once.
        let open = self.open.get_untracked();
        let mut left = if open { steps(last.map(|at| at.elapsed())) } else { 300.0 };
        self.graph.update(|graph| {
            while left > 0.0 {
                let part = left.min(1.0);
                left -= part;
                let least = if held.is_some() { 0.15 } else { 0.0 };
                inner.heat.set((inner.heat.get() * COOLING.powf(part)).max(least));
                if inner.heat.get() < COLD {
                    break;
                }
                moved = layout::force_part(graph, inner.heat.get(), held, part);
                if moved < STILL {
                    break;
                }
            }
        });
        if moved < STILL || inner.heat.get() < COLD || !open {
            inner.heat.set(0.0);
            inner.runs.set(false);
        } else {
            Timer::next_frame(move || self.move_on());
        }
    }

    #[cfg(test)]
    pub fn is_moving(self) -> bool {
        self.inner().runs.get()
    }

    /// Dragging begins: that is one thing to undo.
    pub fn grab(self, at: usize) {
        if self.graph.with_untracked(|graph| Selected::Node(at).is_in(graph)) {
            self.remember();
            self.inner().held.set(Some(at));
        }
    }

    pub fn drag(self, at: usize, x: f64, y: f64) {
        // Undo in the middle of dragging ends it.
        if self.inner().held.get() != Some(at) {
            return;
        }
        self.graph.update(|graph| {
            if let Some(node) = graph.nodes.get_mut(at) {
                (node.x, node.y) = (inside(x), inside(y));
            }
        });
        self.stir(0.25);
    }

    pub fn drop_node(self) {
        self.inner().held.set(None);
    }

    // The player

    pub fn last_step(self) -> usize {
        self.answer.with(|answer| match answer {
            Some(Ok(run)) => run.steps.len().saturating_sub(1),
            _ => 0,
        })
    }

    /// Goes to a step and stops there.
    pub fn go(self, step: usize) {
        self.playing.set(false);
        self.step.set(step.min(Effect::untrack(|| self.last_step())));
    }

    pub fn next(self, forward: bool) {
        let now = self.step.get_untracked();
        self.go(if forward { now + 1 } else { now.saturating_sub(1) });
    }

    pub fn play(self) {
        if self.playing.get_untracked() {
            self.playing.set(false);
            return;
        }
        let last = Effect::untrack(|| self.last_step());
        if last == 0 {
            return;
        }
        if self.step.get_untracked() >= last {
            self.step.set(0);
        }
        self.playing.set(true);
        self.play_on();
    }

    fn play_on(self) {
        let wait = STEP.div_f64(self.speed.get_untracked());
        let next = Timer::after(wait, move || {
            if !self.playing.get_untracked() || !self.open.get_untracked() {
                self.playing.set(false);
                return;
            }
            let last = Effect::untrack(|| self.last_step());
            self.step.update(|step| *step = (*step + 1).min(last));
            if self.step.get_untracked() < last {
                self.play_on();
            } else {
                self.playing.set(false);
            }
        });
        start_again(&self.inner().playing, Some(next));
    }

    // Around it

    /// Says something for a while.
    pub fn say(self, text: impl Into<String>, bad: bool) {
        self.said.set(Some(Said { text: text.into(), bad }));
        let end = Timer::after(MESSAGE, move || self.said.set(None));
        start_again(&self.inner().saying, Some(end));
    }
}

/// The core finds `n m` only over nodes that are numbers, but a drawing with other names makes such
/// inputs too.
fn from_input(input: &str) -> Result<(Graph, bool), InputFault> {
    let found = list::from_input(input);
    if matches!(found, Ok((_, true)) | Err(InputFault::TooLarge)) {
        return found;
    }
    let read = |text: &str| {
        list::starts_with_header(text)
            .then(|| list::apply(&Graph::default(), &list::parse(text, true)))
    };
    if let Some(graph) = read(input) {
        return Ok((graph, true));
    }
    // The second line can be the weights of the nodes.
    let lines: Vec<_> = input.lines().collect();
    if let [first, weights, edges @ ..] = &lines[..]
        && let Some(mut graph) = read(&format!("{first}\n{}", edges.join("\n")))
        && weights.split_whitespace().count() == graph.nodes.len()
    {
        list::apply_weights(&mut graph, weights);
        return Ok((graph, true));
    }
    found
}

fn inside(place: f64) -> f64 {
    place.clamp(-FARTHEST, FARTHEST)
}

impl App {
    /// In a view, it follows that.
    pub fn graph_in_front(self) -> bool {
        self.graph.open.get() && self.active.get().is_none()
    }

    /// The logs under the code, or those under the graph.
    pub fn logs_now(self) -> RwSignal<bool> {
        if self.graph_in_front() { self.graph.logs } else { self.logs }
    }

    pub fn show_graph(self) {
        let graph = self.graph;
        let path = self.folders().data.join(FILE);
        if !graph.inner().loaded.get() {
            graph.load(&path);
            Effect::new(move |before: Option<()>| {
                graph.graph.track();
                graph.header.track();
                graph.layout.track();
                if before.is_some() && !graph.inner().save_waits.replace(true) {
                    Timer::after(SAVE_DELAY, move || self.keep_graph());
                }
            });
        }
        if let Some(id) = self.active.get_untracked() {
            graph.behind.set(Some(id));
        }
        graph.open.set(true);
        self.active.set(None);
        self.focus_editor();
    }

    /// Keeps the drawing for the next start, if it changed.
    pub fn keep_graph(self) {
        let graph = self.graph;
        if !graph.inner().save_waits.replace(false) {
            return;
        }
        let kept = Kept::new(
            &graph.graph.get_untracked(),
            graph.header.get_untracked(),
            graph.layout.get_untracked(),
        );
        // Not being able to keep a drawing is no reason to stop someone's work.
        let _ = kept.save(&self.folders().data.join(FILE));
    }

    pub fn close_graph(self) {
        let front = Effect::untrack(|| self.graph_in_front());
        self.graph.playing.set(false);
        self.graph.open.set(false);
        if front {
            let last = self.tabs.with_untracked(|tabs| tabs.last().map(|tab| tab.id));
            let behind = self.graph.behind.get_untracked().filter(|id| self.tab(*id).is_some());
            self.active.set(behind.or(last));
            self.focus_editor();
        }
    }

    /// The files whose tests the graph can use, the one that was in front first.
    fn tabs_with_tests(self) -> Vec<Tab> {
        let behind = self.graph.behind.get_untracked();
        let mut tabs = self.tabs.get_untracked();
        tabs.retain(|tab| tab.language() != Language::Other);
        tabs.sort_by_key(|tab| Some(tab.id) != behind);
        tabs
    }

    /// Every test that there is, with its name.
    pub fn graph_tests(self) -> Vec<(String, String)> {
        let mut all = Vec::new();
        for tab in self.tabs_with_tests() {
            for (i, test) in tab.tests.list.get_untracked().into_iter().enumerate() {
                let number = (i + 1).to_string();
                let name = fill(self.t(texts::TEST_NAME), &[&number]);
                all.push((format!("{}, {name}", self.name(&tab)), test.sample().input));
            }
        }
        all
    }

    /// Draws the graph of a test's input.
    pub fn graph_from(self, input: &str) {
        let graph = self.graph;
        match from_input(input) {
            Ok((mut new, header)) => {
                new.directed = graph.graph.with_untracked(|graph| graph.directed);
                graph.header.set(header);
                graph.weights_open.set(false);
                graph.replace(new);
            }
            Err(InputFault::NotAGraph) => graph.say(self.t(texts::G_NOT_A_GRAPH), true),
            Err(InputFault::TooLarge) => graph.say(self.t(texts::G_TOO_LARGE), true),
        }
    }

    /// Makes the graph a new test of the file that was in front.
    pub fn graph_to_test(self) {
        let Some(tab) = self.tabs_with_tests().into_iter().next() else {
            self.graph.say(self.t(texts::G_NO_FILE), true);
            return;
        };
        let header = self.graph.header.get_untracked();
        let input = self.graph.graph.with_untracked(|graph| list::input(graph, header));
        self.add_sample(&tab, &Sample { input: input + "\n", answer: String::new() });
        let number = tab.tests.list.with_untracked(Vec::len).to_string();
        let name = Effect::untrack(|| self.name(&tab));
        self.graph.say(fill(self.t(texts::G_TEST_ADDED), &[&number, &name]), false);
    }

    fn copy_for_graph(self, text: String) {
        let copied = floem::Clipboard::set_contents(text).is_ok();
        let says = if copied { texts::G_COPIED } else { texts::G_NOT_COPIED };
        self.graph.say(self.t(says), !copied);
    }

    pub fn copy_graph_link(self) {
        self.copy_for_graph(self.graph.graph.with_untracked(link::of));
    }

    pub fn copy_graph_list(self) {
        let header = self.graph.header.get_untracked();
        self.copy_for_graph(self.graph.graph.with_untracked(|graph| list::input(graph, header)));
    }

    pub fn paste_graph_link(self) {
        self.open_graph_link(&floem::Clipboard::get_contents().unwrap_or_default());
    }

    /// Opens a link that was copied from the site or from here.
    fn open_graph_link(self, text: &str) {
        let graph = link::code_in(text).and_then(link::decode);
        let says = if graph.is_some() { texts::G_OPENED } else { texts::G_BAD_LINK };
        self.graph.say(self.t(says), graph.is_none());
        if let Some(graph) = graph {
            self.graph.put(graph);
        }
    }

    /// The edge list was typed into. A link that is pasted there opens.
    pub fn type_graph(self, text: String) {
        // Often it is pasted into the list that is there.
        let link = text
            .split_whitespace()
            .find(|word| word.contains("://") && link::code_in(word).is_some())
            .unwrap_or(&text);
        if link::code_in(link).is_some() {
            self.open_graph_link(link);
            // Whatever came of it, the link goes away again.
            self.graph.text.update(|_| ());
        } else {
            self.graph.type_text(text);
        }
    }

    /// Saves the drawing in black on white.
    pub fn save_graph(self, png: bool) {
        let svg = self.graph.graph.with_untracked(shapes::svg);
        let (name, kind) = if png {
            ("graph.png", FileSpec { name: "PNG", extensions: &["png"] })
        } else {
            ("graph.svg", FileSpec { name: "SVG", extensions: &["svg"] })
        };
        let title = self.t(if png { texts::G_PNG } else { texts::G_SVG });
        let dialog = FileDialog::new().title(title).default_name(name).allowed_types(vec![kind]);
        self.dialog_folder(dialog).save(move |chosen| {
            let Some(path) = chosen.and_then(|file| file.paths().first().cloned()) else { return };
            let (svg, sender) = (svg.clone(), self.sender());
            std::thread::spawn(move || {
                let data = if png { picture(&svg) } else { Some(svg.into_bytes()) };
                let saved = data.is_some_and(|data| write_atomic(&path, &data).is_ok());
                let _ = sender.send(Message::GraphSaved(saved));
            });
        });
    }

    pub fn graph_saved(self, saved: bool) {
        let says = if saved { texts::G_SAVED } else { texts::G_NOT_SAVED };
        self.graph.say(self.t(says), !saved);
    }
}

/// The picture as PNG, twice as large so that it is sharp on paper.
fn picture(svg: &str) -> Option<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    const LARGEST: f32 = 8000.0;
    let mut options = usvg::Options::default();
    let fonts = options.fontdb_mut();
    fonts.load_font_data(include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf").to_vec());
    fonts.set_monospace_family(crate::editor::CODE_FONT);
    let tree = usvg::Tree::from_str(svg, &options).ok()?;
    let size = tree.size();
    let scale = 2_f32.min(LARGEST / size.width().max(size.height()));
    let pixels = |length: f32| (length * scale).ceil() as u32;
    let mut image = tiny_skia::Pixmap::new(pixels(size.width()), pixels(size.height()))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut image.as_mut());
    image.encode_png().ok()
}

/// What stands in the way of an algorithm.
pub fn fault_text(app: App, fault: &Fault) -> String {
    let (text, at): (Text, &str) = match fault {
        Fault::Empty => (texts::G_E_EMPTY, ""),
        Fault::Start => (texts::G_E_START, ""),
        Fault::Weight(at) => (texts::G_E_WEIGHT, at),
        Fault::Negative(at) => (texts::G_E_NEGATIVE, at),
        Fault::Directed => (texts::G_E_DIRECTED, ""),
        Fault::Undirected => (texts::G_E_UNDIRECTED, ""),
        Fault::Cycle => (texts::G_E_CYCLE, ""),
    };
    fill(app.t(text), &[at])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_goes_as_far_as_the_time_of_each_picture() {
        assert_eq!(steps(None), 1.0);
        assert_eq!(steps(Some(Duration::ZERO)), 0.25);
        assert_eq!(steps(Some(LAYOUT_STEP / 2)), 0.5);
        assert_eq!(steps(Some(LAYOUT_STEP * 3)), 3.0);
        assert_eq!(steps(Some(Duration::from_secs(60))), 10.0);
    }

    #[test]
    fn a_picture_has_the_names_in_it() {
        let make = |text| {
            let graph = list::apply(&Graph::default(), &list::parse(text, false));
            picture(&shapes::svg(&graph)).unwrap()
        };
        let one = make("1");
        assert!(one.starts_with(b"\x89PNG"));
        // Without a font, both would be the same empty node.
        assert_ne!(one, make("2"));
        assert!(picture("no picture").is_none());
    }
}
