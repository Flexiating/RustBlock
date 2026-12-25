//! Random graphs without double edges, for trying a program.

use std::collections::HashSet;

use super::{Edge, Graph, MAX_EDGES, MAX_NODES, list};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Connected,
    Tree,
    Dag,
    Any,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Connected, Self::Tree, Self::Dag, Self::Any];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub kind: Kind,
    pub nodes: usize,
    /// Held to what the kind allows.
    pub edges: usize,
    pub weights: bool,
    pub node_weights: bool,
    pub max_weight: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            kind: Kind::default(),
            nodes: 8,
            edges: 10,
            weights: false,
            node_weights: false,
            max_weight: 10,
        }
    }
}

/// Numbers from 0 to 1 that need no package: xorshift, good enough to draw graphs.
pub fn numbers(seed: u64) -> impl FnMut() -> f64 {
    let mut state = seed | 1;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1_u64 << 53) as f64
    }
}

/// The nodes are 1 to `nodes`. `number` gives numbers from 0 to 1, without 1. A DAG is not directed
/// yet, only its edges are the right way round.
pub fn random(options: &Options, mut number: impl FnMut() -> f64) -> Graph {
    let n = options.nodes.clamp(1, MAX_NODES);
    let mut below = |count: usize| (number() * count as f64) as usize;
    let most = (n * (n - 1) / 2).min(MAX_EDGES);
    let spanning = matches!(options.kind, Kind::Tree | Kind::Connected);
    let count = match options.kind {
        Kind::Tree => n - 1,
        _ => options.edges.max(if spanning { n - 1 } else { 0 }).min(most),
    };
    let mut place: Vec<_> = (0..n).collect();
    for i in (1..n).rev() {
        place.swap(i, below(i + 1));
    }
    let mut pairs = Vec::with_capacity(count);
    let mut taken = HashSet::new();
    let mut add = |a: usize, b: usize, pairs: &mut Vec<_>| {
        let pair = (a.min(b), a.max(b));
        if a != b && taken.insert(pair) {
            pairs.push(pair);
        }
    };
    if spanning {
        (1..n).for_each(|i| add(i, below(i), &mut pairs));
    }
    if count as f64 > most as f64 * 0.6 {
        // Nearly all pairs: choosing among the free ones ends sooner than guessing.
        let known: HashSet<_> = pairs.iter().copied().collect();
        let mut rest: Vec<_> = (0..n)
            .flat_map(|a| (a + 1..n).map(move |b| (a, b)))
            .filter(|pair| !known.contains(pair))
            .collect();
        while pairs.len() < count {
            pairs.push(rest.swap_remove(below(rest.len())));
        }
    } else {
        while pairs.len() < count {
            let (a, b) = (below(n), below(n));
            add(a, b, &mut pairs);
        }
    }
    let top = options.max_weight.max(1);
    let edges = pairs.into_iter().map(|(a, b)| {
        // The edges of a DAG keep the mixed order; the others go either way.
        let back = options.kind != Kind::Dag && below(1 << 20) < 1 << 19;
        let (a, b) = if back { (b, a) } else { (a, b) };
        let weight = options.weights.then(|| (1 + below(top)).to_string());
        Edge { u: place[a], v: place[b], weight }
    });
    let edges = edges.collect();
    let names = (1..=n).map(|name| name.to_string()).collect();
    let mut graph =
        list::apply(&Graph::default(), &list::List { names, edges, issues: Vec::new() });
    if options.node_weights {
        for node in &mut graph.nodes {
            node.weight = Some((1 + below(top)).to_string());
        }
    }
    graph
}
