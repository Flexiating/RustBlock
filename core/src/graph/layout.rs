//! Where the nodes go: springs that work a step at a time, or the layers of a tree.

use super::Graph;

const LENGTH: f64 = 96.0;
/// The heat to begin with, and that at which the nodes rest.
pub const START: f64 = 1.0;
pub const COLD: f64 = 0.01;

/// One step: nodes push each other away, and edges pull. `heat`, from 1 to 0, limits how far a node
/// goes, so the drawing comes to rest. The node that is `held` stays. Gives the longest move.
pub fn force_step(graph: &mut Graph, heat: f64, held: Option<usize>) -> f64 {
    force_part(graph, heat, held, 1.0)
}

/// A `part`, up to 1, of what [`force_step`] does, for screens with more pictures than steps. Gives
/// the longest move of a whole step.
pub fn force_part(graph: &mut Graph, heat: f64, held: Option<usize>, part: f64) -> f64 {
    let nodes = &mut graph.nodes;
    let mut forces = vec![(0.0, 0.0); nodes.len()];
    let push = |forces: &mut Vec<(f64, f64)>, i: usize, j: usize, (x, y): (f64, f64)| {
        forces[i].0 += x;
        forces[i].1 += y;
        forces[j].0 -= x;
        forces[j].1 -= y;
    };
    for i in 0..nodes.len() {
        let a = &nodes[i];
        for (j, b) in nodes.iter().enumerate().skip(i + 1) {
            let (mut x, mut y) = (a.x - b.x, a.y - b.y);
            // On the same spot, they part in a direction that is always the same.
            if x * x + y * y < 0.01 {
                (y, x) = (i as f64 + j as f64 * 2.4).sin_cos();
            }
            let force = (LENGTH * LENGTH / (x * x + y * y)).min(4.0);
            push(&mut forces, i, j, (x * force, y * force));
        }
        // A light pull to the middle keeps separate parts on the screen.
        forces[i].0 -= a.x * 0.06;
        forces[i].1 -= a.y * 0.06;
    }
    for edge in graph.edges.iter().filter(|edge| edge.u != edge.v) {
        let (a, b) = (&nodes[edge.u], &nodes[edge.v]);
        let (x, y) = (b.x - a.x, b.y - a.y);
        let force = x.hypot(y) / LENGTH;
        push(&mut forces, edge.u, edge.v, (x * force, y * force));
    }
    let limit = 2.0 + 34.0 * heat;
    let mut longest = 0.0_f64;
    for (i, (node, (x, y))) in nodes.iter_mut().zip(forces).enumerate() {
        if Some(i) == held {
            continue;
        }
        let way = x.hypot(y) * 0.1;
        let kept = if way > limit { limit / way } else { 1.0 };
        node.x += x * 0.1 * kept * part;
        node.y += y * 0.1 * kept * part;
        longest = longest.max(way * kept);
    }
    longest
}

/// The springs at rest, all at once.
pub fn settle(graph: &mut Graph, steps: usize) {
    for i in 0..steps {
        force_step(graph, START * (1.0 - i as f64 / steps as f64), None);
    }
}

/// Layers from `root` down, whichever way the edges go. The other parts follow to the right.
pub fn tree(graph: &mut Graph, root: Option<usize>) {
    let count = graph.nodes.len();
    let mut beside = vec![Vec::new(); count];
    let mut has_parent = vec![false; count];
    for edge in graph.edges.iter().filter(|edge| edge.u != edge.v) {
        beside[edge.u].push(edge.v);
        beside[edge.v].push(edge.u);
        has_parent[edge.v] = true;
    }
    // With directions, a node to which nothing leads is a better root than the first one.
    let free = (0..count).filter(|at| graph.directed && !has_parent[*at]);
    let order: Vec<_> = root.into_iter().chain(free).chain(0..count).collect();
    let mut seen = vec![false; count];
    let mut depth = vec![0_usize; count];
    let mut kids = vec![Vec::new(); count];
    let mut place = vec![(0.0, 0.0); count];
    let mut column = 0.0;
    for root in order {
        if std::mem::replace(&mut seen[root], true) {
            continue;
        }
        let mut queue = std::collections::VecDeque::from([root]);
        while let Some(u) = queue.pop_front() {
            for &v in &beside[u] {
                if !std::mem::replace(&mut seen[v], true) {
                    depth[v] = depth[u] + 1;
                    kids[u].push(v);
                    queue.push_back(v);
                }
            }
        }
        // Children first: a leaf takes the next column, a parent the middle over its children.
        let mut stack = vec![(root, false)];
        while let Some((u, done)) = stack.pop() {
            let y = depth[u] as f64 * 88.0;
            match (kids[u].first(), kids[u].last()) {
                (Some(first), Some(last)) if done => {
                    place[u] = ((place[*first].0 + place[*last].0) / 2.0, y);
                }
                (Some(_), _) => {
                    stack.push((u, true));
                    stack.extend(kids[u].iter().rev().map(|kid| (*kid, false)));
                }
                _ => {
                    place[u] = (column * 64.0, y);
                    column += 1.0;
                }
            }
        }
        column += 0.6;
    }
    for (node, (x, y)) in graph.nodes.iter_mut().zip(place) {
        (node.x, node.y) = (x, y);
    }
}
