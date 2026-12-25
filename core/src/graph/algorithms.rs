//! Algorithms step by step. A step holds only what changes, and a picture puts them together, so
//! that the longest run of the largest graph needs little memory.

use std::collections::VecDeque;

use super::{Graph, round_to};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    Bfs,
    Dfs,
    Dijkstra,
    Kruskal,
    Topo,
    Bridges,
}

impl Algorithm {
    pub const ALL: [Self; 6] =
        [Self::Bfs, Self::Dfs, Self::Dijkstra, Self::Kruskal, Self::Topo, Self::Bridges];

    pub fn needs_start(self) -> bool {
        matches!(self, Self::Bfs | Self::Dfs | Self::Dijkstra)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeState {
    /// In the queue or on the stack.
    Waiting,
    Active,
    Done,
    /// Without it, the graph falls apart.
    Cut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeState {
    /// Looked at in this step.
    Active,
    /// Part of the answer.
    Tree,
    Skipped,
}

/// What a step says. Its values are in the order of the blanks in the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    Start,
    Visit,
    Discover,
    Seen,
    Finish,
    Relax,
    NoRelax,
    Take,
    Reject,
    Remove,
    Free,
    EndReach,
    EndDijkstra,
    EndKruskal,
    EndForest,
    EndTopo,
    EndBridges,
}

#[derive(Clone, Debug)]
enum Change {
    Node(usize, NodeState),
    Edge(usize, EdgeState),
    /// Under the node: its distance, or its number in the order.
    Tag(usize, String),
}

#[derive(Debug)]
pub struct Step {
    changes: Vec<Change>,
    look: Option<usize>,
    /// The queue or stack, what comes next first.
    pub line: Vec<usize>,
    pub note: Note,
    pub values: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Queue,
    Stack,
    None,
}

#[derive(Debug)]
pub struct Run {
    pub steps: Vec<Step>,
    pub cost: &'static str,
    pub line: Line,
    nodes: usize,
    edges: usize,
}

/// Why an algorithm can't run. The text is the edge that is in the way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Empty,
    Start,
    Weight(String),
    Negative(String),
    /// It needs directions.
    Directed,
    /// It needs a graph without directions.
    Undirected,
    Cycle,
}

/// All of the graph at one step.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub nodes: Vec<Option<NodeState>>,
    pub edges: Vec<Option<EdgeState>>,
    /// Empty where there is none.
    pub tags: Vec<String>,
}

impl Run {
    pub fn picture(&self, at: usize) -> Picture {
        let mut picture = Picture {
            nodes: vec![None; self.nodes],
            edges: vec![None; self.edges],
            tags: vec![String::new(); self.nodes],
        };
        let last = at.min(self.steps.len().saturating_sub(1));
        for change in self.steps.iter().take(last + 1).flat_map(|step| &step.changes) {
            match change {
                Change::Node(at, state) => picture.nodes[*at] = Some(*state),
                Change::Edge(at, state) => picture.edges[*at] = Some(*state),
                Change::Tag(at, tag) => picture.tags[*at].clone_from(tag),
            }
        }
        if let Some(look) = self.steps.get(last).and_then(|step| step.look) {
            picture.edges[look] = Some(EdgeState::Active);
        }
        picture
    }
}

/// An edge as seen from one of its ends.
struct Arc {
    to: usize,
    edge: usize,
    weight: f64,
}

struct Recorder<'a> {
    graph: &'a Graph,
    steps: Vec<Step>,
    changes: Vec<Change>,
    edges: Vec<Option<EdgeState>>,
}

impl<'a> Recorder<'a> {
    fn new(graph: &'a Graph) -> Self {
        let edges = vec![None; graph.edges.len()];
        Self { graph, steps: Vec::new(), changes: Vec::new(), edges }
    }

    fn node(&mut self, at: usize, state: NodeState) {
        self.changes.push(Change::Node(at, state));
    }

    fn edge(&mut self, at: usize, state: EdgeState) {
        if self.edges[at] != Some(state) {
            self.edges[at] = Some(state);
            self.changes.push(Change::Edge(at, state));
        }
    }

    fn tag(&mut self, at: usize, tag: impl ToString) {
        self.changes.push(Change::Tag(at, tag.to_string()));
    }

    fn name(&self, at: usize) -> String {
        self.graph.nodes[at].name.clone()
    }

    fn step(&mut self, note: Note, values: Vec<String>, line: Vec<usize>, look: Option<usize>) {
        let changes = std::mem::take(&mut self.changes);
        self.steps.push(Step { changes, look, line, note, values });
    }
}

fn weight(edge: &super::Edge) -> f64 {
    edge.weight.as_ref().map_or(1.0, |weight| weight.parse().unwrap_or(f64::NAN))
}

fn shown(number: f64) -> String {
    round_to(number, 6).to_string()
}

/// From each node, in the order of the edge list.
fn arcs(graph: &Graph, both_ways: bool) -> Vec<Vec<Arc>> {
    let mut all: Vec<Vec<Arc>> = graph.nodes.iter().map(|_| Vec::new()).collect();
    for (at, edge) in graph.edges.iter().enumerate() {
        let weight = weight(edge);
        all[edge.u].push(Arc { to: edge.v, edge: at, weight });
        if both_ways && edge.u != edge.v {
            all[edge.v].push(Arc { to: edge.u, edge: at, weight });
        }
    }
    all
}

pub fn run(algorithm: Algorithm, graph: &Graph, start: Option<usize>) -> Result<Run, Fault> {
    if graph.nodes.is_empty() {
        return Err(Fault::Empty);
    }
    let start = start.filter(|at| *at < graph.nodes.len());
    let first = match start {
        Some(at) => at,
        None if algorithm.needs_start() => return Err(Fault::Start),
        None => 0,
    };
    let bad = |is_bad: fn(f64) -> bool| {
        let edge = graph.edges.iter().find(|edge| is_bad(weight(edge)))?;
        let name = |at: usize| &graph.nodes[at].name;
        Some(format!("{} {} {}", name(edge.u), name(edge.v), edge.weight.as_deref().unwrap_or("")))
    };
    if matches!(algorithm, Algorithm::Dijkstra | Algorithm::Kruskal)
        && let Some(at) = bad(|weight| !weight.is_finite())
    {
        return Err(Fault::Weight(at));
    }
    let mut recorder = Recorder::new(graph);
    let r = &mut recorder;
    let (cost, line) = match algorithm {
        Algorithm::Bfs => {
            bfs(r, first);
            ("O(n + m)", Line::Queue)
        }
        Algorithm::Dfs => {
            dfs(r, first);
            ("O(n + m)", Line::Stack)
        }
        Algorithm::Dijkstra => {
            if let Some(at) = bad(|weight| weight < 0.0) {
                return Err(Fault::Negative(at));
            }
            dijkstra(r, first);
            ("O((n + m) log n)", Line::Queue)
        }
        Algorithm::Topo if !graph.directed => return Err(Fault::Directed),
        Algorithm::Kruskal | Algorithm::Bridges if graph.directed => return Err(Fault::Undirected),
        Algorithm::Kruskal => {
            kruskal(r);
            ("O(m log m)", Line::None)
        }
        Algorithm::Topo => {
            if !topo(r) {
                return Err(Fault::Cycle);
            }
            ("O(n + m)", Line::Queue)
        }
        Algorithm::Bridges => {
            bridges(r);
            ("O(n + m)", Line::None)
        }
    };
    let (nodes, edges) = (graph.nodes.len(), graph.edges.len());
    Ok(Run { steps: recorder.steps, cost, line, nodes, edges })
}

fn bfs(r: &mut Recorder, start: usize) {
    let all = arcs(r.graph, !r.graph.directed);
    let mut distance = vec![None; all.len()];
    let mut queue = VecDeque::from([start]);
    let line = |queue: &VecDeque<usize>| queue.iter().copied().collect::<Vec<_>>();
    distance[start] = Some(0);
    let mut found = 1;
    r.node(start, NodeState::Waiting);
    r.tag(start, 0);
    r.step(Note::Start, vec![r.name(start)], line(&queue), None);
    while let Some(u) = queue.pop_front() {
        let here = distance[u].unwrap_or(0);
        r.node(u, NodeState::Active);
        r.step(Note::Visit, vec![r.name(u), here.to_string()], line(&queue), None);
        for arc in &all[u] {
            if r.edges[arc.edge] == Some(EdgeState::Tree) {
                continue;
            }
            let (from, to) = (r.name(u), r.name(arc.to));
            if distance[arc.to].is_some() {
                r.step(Note::Seen, vec![to.clone(), from, to], line(&queue), Some(arc.edge));
                r.edge(arc.edge, EdgeState::Skipped);
                continue;
            }
            distance[arc.to] = Some(here + 1);
            found += 1;
            queue.push_back(arc.to);
            r.node(arc.to, NodeState::Waiting);
            r.tag(arc.to, here + 1);
            r.edge(arc.edge, EdgeState::Tree);
            let values = vec![from, to, (here + 1).to_string()];
            r.step(Note::Discover, values, line(&queue), Some(arc.edge));
        }
        r.node(u, NodeState::Done);
    }
    r.step(Note::EndReach, vec![r.name(start), found.to_string()], Vec::new(), None);
}

fn dfs(r: &mut Recorder, start: usize) {
    let all = arcs(r.graph, !r.graph.directed);
    let mut seen = vec![false; all.len()];
    let mut count = 0;
    // The node, and which of its edges is next.
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let line = |stack: &[(usize, usize)]| stack.iter().rev().map(|(u, _)| *u).collect::<Vec<_>>();
    let mut enter = |r: &mut Recorder, stack: &mut Vec<_>, seen: &mut Vec<bool>, u: usize| {
        count += 1;
        seen[u] = true;
        r.tag(u, count);
        stack.push((u, 0));
        r.node(u, NodeState::Active);
        count
    };
    enter(r, &mut stack, &mut seen, start);
    r.step(Note::Start, vec![r.name(start)], line(&stack), None);
    while let Some((u, next)) = stack.last_mut() {
        let u = *u;
        let Some(arc) = all[u].get(*next) else {
            stack.pop();
            r.node(u, NodeState::Done);
            if let Some((back, _)) = stack.last() {
                r.node(*back, NodeState::Active);
            }
            r.step(Note::Finish, vec![r.name(u)], line(&stack), None);
            continue;
        };
        *next += 1;
        if r.edges[arc.edge] == Some(EdgeState::Tree) {
            continue;
        }
        let (from, to) = (r.name(u), r.name(arc.to));
        if seen[arc.to] {
            if r.edges[arc.edge] != Some(EdgeState::Skipped) {
                r.step(Note::Seen, vec![to.clone(), from, to], line(&stack), Some(arc.edge));
            }
            r.edge(arc.edge, EdgeState::Skipped);
            continue;
        }
        r.node(u, NodeState::Waiting);
        r.edge(arc.edge, EdgeState::Tree);
        let number = enter(r, &mut stack, &mut seen, arc.to);
        let values = vec![from, to, number.to_string()];
        r.step(Note::Discover, values, line(&stack), Some(arc.edge));
    }
    let found = seen.iter().filter(|seen| **seen).count();
    r.step(Note::EndReach, vec![r.name(start), found.to_string()], Vec::new(), None);
}

fn dijkstra(r: &mut Recorder, start: usize) {
    let all = arcs(r.graph, !r.graph.directed);
    let mut distance = vec![f64::INFINITY; all.len()];
    let mut via = vec![None; all.len()];
    let mut done = vec![false; all.len()];
    // In the order in which they were found.
    let mut found = vec![start];
    distance[start] = 0.0;
    (0..all.len()).for_each(|at| r.tag(at, "∞"));
    r.tag(start, 0);
    r.node(start, NodeState::Waiting);
    let open = |found: &[usize], done: &[bool], distance: &[f64]| {
        let mut open: Vec<_> = found.iter().copied().filter(|at| !done[*at]).collect();
        open.sort_by(|a, b| distance[*a].total_cmp(&distance[*b]));
        open
    };
    r.step(Note::Start, vec![r.name(start)], open(&found, &done, &distance), None);
    while let Some(&u) = open(&found, &done, &distance).first() {
        done[u] = true;
        r.node(u, NodeState::Active);
        let values = vec![r.name(u), shown(distance[u])];
        r.step(Note::Visit, values, open(&found, &done, &distance), None);
        for arc in &all[u] {
            if done[arc.to] {
                if r.edges[arc.edge] != Some(EdgeState::Tree) {
                    r.edge(arc.edge, EdgeState::Skipped);
                }
                continue;
            }
            let (way, old) = (distance[u] + arc.weight, distance[arc.to]);
            if old <= way {
                let values = vec![r.name(arc.to), r.name(u), shown(way), shown(old)];
                r.step(Note::NoRelax, values, open(&found, &done, &distance), Some(arc.edge));
                r.edge(arc.edge, EdgeState::Skipped);
                continue;
            }
            match via[arc.to].replace(arc.edge) {
                Some(before) => r.edge(before, EdgeState::Skipped),
                None => found.push(arc.to),
            }
            distance[arc.to] = way;
            r.tag(arc.to, shown(way));
            r.node(arc.to, NodeState::Waiting);
            r.edge(arc.edge, EdgeState::Tree);
            let values = vec![r.name(arc.to), r.name(u), shown(way)];
            r.step(Note::Relax, values, open(&found, &done, &distance), Some(arc.edge));
        }
        r.node(u, NodeState::Done);
    }
    r.step(Note::EndDijkstra, vec![r.name(start), found.len().to_string()], Vec::new(), None);
}

fn kruskal(r: &mut Recorder) {
    fn find(up: &mut [usize], at: usize) -> usize {
        let mut top = at;
        while up[top] != top {
            top = up[top];
        }
        up[at] = top;
        top
    }
    let graph = r.graph;
    let mut up: Vec<_> = (0..graph.nodes.len()).collect();
    let mut order: Vec<_> = (0..graph.edges.len()).collect();
    order.sort_by(|a, b| weight(&graph.edges[*a]).total_cmp(&weight(&graph.edges[*b])));
    let (mut sum, mut took) = (0.0, 0);
    for at in order {
        let edge = &graph.edges[at];
        let (u, v) = (r.name(edge.u), r.name(edge.v));
        let (a, b) = (find(&mut up, edge.u), find(&mut up, edge.v));
        if a == b {
            r.step(Note::Reject, vec![u, v], Vec::new(), Some(at));
            r.edge(at, EdgeState::Skipped);
            continue;
        }
        up[a] = b;
        sum += weight(edge);
        took += 1;
        r.node(edge.u, NodeState::Done);
        r.node(edge.v, NodeState::Done);
        r.edge(at, EdgeState::Tree);
        let values = vec![u, v, weight(edge).to_string(), shown(sum)];
        r.step(Note::Take, values, Vec::new(), Some(at));
    }
    let trees = graph.nodes.len() - took;
    if trees > 1 {
        r.step(Note::EndForest, vec![trees.to_string(), shown(sum)], Vec::new(), None);
    } else {
        r.step(Note::EndKruskal, vec![shown(sum)], Vec::new(), None);
    }
}

/// `false` when there is a cycle.
fn topo(r: &mut Recorder) -> bool {
    let all = arcs(r.graph, false);
    let mut into = vec![0; all.len()];
    r.graph.edges.iter().for_each(|edge| into[edge.v] += 1);
    let mut queue: VecDeque<_> = (0..all.len()).filter(|at| into[*at] == 0).collect();
    let line = |queue: &VecDeque<usize>| queue.iter().copied().collect::<Vec<_>>();
    queue.iter().for_each(|at| r.node(*at, NodeState::Waiting));
    let names: Vec<_> = queue.iter().map(|at| r.name(*at)).collect();
    let names = if names.is_empty() { "–".into() } else { names.join(", ") };
    r.step(Note::Free, vec![names], line(&queue), None);
    let mut order = Vec::new();
    while let Some(u) = queue.pop_front() {
        order.push(r.name(u));
        r.node(u, NodeState::Active);
        r.tag(u, order.len());
        for arc in &all[u] {
            r.edge(arc.edge, EdgeState::Tree);
            into[arc.to] -= 1;
            if into[arc.to] == 0 {
                queue.push_back(arc.to);
                r.node(arc.to, NodeState::Waiting);
            }
        }
        r.step(Note::Remove, vec![r.name(u), order.len().to_string()], line(&queue), None);
        r.node(u, NodeState::Done);
    }
    if order.len() < all.len() {
        return false;
    }
    r.step(Note::EndTopo, vec![order.join(" ")], Vec::new(), None);
    true
}

/// Bridges and cut nodes, found by Tarjan's way, in one last picture. The tags number the parts.
fn bridges(r: &mut Recorder) {
    let all = arcs(r.graph, true);
    let mut number = vec![None; all.len()];
    let mut low = vec![0; all.len()];
    let mut cut = vec![false; all.len()];
    let (mut next, mut parts, mut count) = (0, 0, 0);
    for root in 0..all.len() {
        if number[root].is_some() {
            continue;
        }
        parts += 1;
        let mut kids = 0;
        // The node, the edge that led there, and which of its edges is next.
        let mut stack = vec![(root, None, 0)];
        while let Some((u, from, at)) = stack.last_mut() {
            let (u, from) = (*u, *from);
            let mine = *number[u].get_or_insert_with(|| {
                low[u] = next;
                next += 1;
                r.changes.push(Change::Tag(u, parts.to_string()));
                next - 1
            });
            if let Some(arc) = all[u].get(*at) {
                *at += 1;
                match number[arc.to] {
                    _ if Some(arc.edge) == from => {}
                    Some(other) => low[u] = low[u].min(other),
                    None => stack.push((arc.to, Some(arc.edge), 0)),
                }
                continue;
            }
            stack.pop();
            let (Some((parent, ..)), Some(edge)) = (stack.last(), from) else { continue };
            let parent = *parent;
            low[parent] = low[parent].min(low[u]);
            let above = number[parent].unwrap_or(0);
            debug_assert!(low[u] <= mine);
            if low[u] > above {
                r.edge(edge, EdgeState::Tree);
                count += 1;
            }
            if parent == root {
                kids += 1;
            } else if low[u] >= above {
                cut[parent] = true;
            }
        }
        cut[root] = kids > 1;
    }
    let cuts: Vec<_> = (0..all.len()).filter(|at| cut[*at]).collect();
    cuts.iter().for_each(|at| r.node(*at, NodeState::Cut));
    let values = [count, cuts.len(), parts].map(|n: usize| n.to_string());
    r.step(Note::EndBridges, values.into(), Vec::new(), None);
}
