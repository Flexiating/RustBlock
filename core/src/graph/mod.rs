//! The graph editor: graphs, their edge list, links, layouts, algorithms and shapes.
//!
//! This is the graph editor of the site Minhfxb CP (`src/lib/graph/`) in Rust. Both have to give the
//! same, so that a link made in one opens in the other: `site.json` holds the site's answers.

pub mod algorithms;
pub mod keep;
pub mod layout;
pub mod link;
pub mod list;
pub mod random;
pub mod shapes;
#[cfg(test)]
mod tests;

pub const MAX_NODES: usize = 200;
pub const MAX_EDGES: usize = 1000;
/// Of a node's name and of every weight, in letters.
pub const MAX_NAME: usize = 12;
/// Colours are 1 to this.
pub const COLOURS: u8 = 6;

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// No other node has it.
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub weight: Option<String>,
    pub colour: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    /// Its ends, as places in `Graph::nodes`.
    pub u: usize,
    pub v: usize,
    pub weight: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graph {
    pub directed: bool,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

impl Node {
    pub fn new(name: impl Into<String>, x: f64, y: f64) -> Self {
        Self { name: name.into(), x, y, weight: None, colour: None }
    }
}

impl Graph {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|node| node.name == name)
    }

    /// The smallest free number.
    pub fn free_name(&self) -> String {
        let first = usize::from(self.find("0").is_none());
        let free = (first..).map(|k| k.to_string()).find(|name| self.find(name).is_none());
        free.unwrap_or_default()
    }

    /// Adds a node and says where it is in `nodes`. There is a limit.
    pub fn add_node(&mut self, x: f64, y: f64) -> Option<usize> {
        if self.nodes.len() >= MAX_NODES {
            return None;
        }
        let name = self.free_name();
        self.nodes.push(Node::new(name.clone(), x, y));
        self.sort();
        self.find(&name)
    }

    pub fn add_edge(&mut self, u: usize, v: usize) -> Option<usize> {
        if self.edges.len() >= MAX_EDGES {
            return None;
        }
        self.edges.push(Edge { u, v, weight: None });
        Some(self.edges.len() - 1)
    }

    /// Takes a node and its edges away.
    pub fn remove_node(&mut self, at: usize) {
        self.nodes.remove(at);
        self.edges.retain(|edge| edge.u != at && edge.v != at);
        for end in self.edges.iter_mut().flat_map(|edge| [&mut edge.u, &mut edge.v]) {
            *end -= usize::from(*end > at);
        }
    }

    /// `name` has to be free. Says where the node is now.
    pub fn rename(&mut self, at: usize, name: &str) -> Option<usize> {
        self.nodes[at].name = name.into();
        self.sort();
        self.find(name)
    }

    fn sort(&mut self) {
        let names = self.nodes.iter().map(|node| node.name.as_str());
        let order = in_order(&names.collect::<Vec<_>>());
        let mut old: Vec<_> = std::mem::take(&mut self.nodes).into_iter().map(Some).collect();
        self.nodes = order.iter().filter_map(|at| old[*at].take()).collect();
        move_ends(&mut self.edges, &order);
    }
}

/// The places of `names`: 1, 2, 10 when every name is a number, else as they come.
fn in_order(names: &[&str]) -> Vec<usize> {
    let mut order: Vec<_> = (0..names.len()).collect();
    let number = |name: &str| {
        name.bytes().all(|b| b.is_ascii_digit()).then(|| name.parse::<u64>().ok()).flatten()
    };
    let numbers: Option<Vec<_>> = names.iter().map(|name| number(name)).collect();
    if let Some(numbers) = numbers {
        order.sort_by_key(|at| numbers[*at]);
    }
    order
}

/// The nodes are in this `order` now.
fn move_ends(edges: &mut [Edge], order: &[usize]) {
    let mut place = vec![0; order.len()];
    order.iter().enumerate().for_each(|(new, old)| place[*old] = new);
    for end in edges.iter_mut().flat_map(|edge| [&mut edge.u, &mut edge.v]) {
        *end = place[*end];
    }
}

/// What may be a name or a weight.
pub fn is_name(text: &str) -> bool {
    (1..=MAX_NAME).contains(&text.chars().count()) && !text.contains(is_space)
}

/// What stands between the words of an edge list.
fn is_space(letter: char) -> bool {
    letter.is_whitespace() || matches!(letter, ',' | ';' | '\u{feff}')
}

/// As JavaScript rounds: a half goes up, and there is no -0.
fn round(number: f64) -> f64 {
    (number + 0.5).floor() + 0.0
}

/// With this many places at most.
fn round_to(number: f64, places: i32) -> f64 {
    let by = 10_f64.powi(places);
    round(number * by) / by
}
