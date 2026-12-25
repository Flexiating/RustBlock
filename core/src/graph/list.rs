//! The edge list: one edge on each line, as `u v` or `u v w`, and a name alone for a node.

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

use super::{Edge, Graph, MAX_EDGES, MAX_NODES, Node, in_order, is_name, is_space, move_ends};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// More than three words.
    Tokens,
    Name,
    Header,
    /// Too many of them.
    Nodes,
    Edges,
    /// The first line says another number of edges.
    Count {
        wanted: usize,
        found: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Issue {
    /// From 1.
    pub line: usize,
    pub problem: Problem,
}

/// What a text says. The ends of `edges` are places in `names`.
#[derive(Debug)]
pub struct List {
    pub names: Vec<String>,
    pub edges: Vec<Edge>,
    /// The lines that were left out, or say something wrong.
    pub issues: Vec<Issue>,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_space).filter(|word| !word.is_empty())
}

/// `header`: the first line has the numbers of nodes and edges.
pub fn parse(text: &str, header: bool) -> List {
    let mut names: Vec<&str> = Vec::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut edges = Vec::new();
    let mut issues = Vec::new();
    let mut wanted = None;
    let mut before_header = header;
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    for (i, line) in text.split('\n').enumerate() {
        let line_number = i + 1;
        let mut issue = |problem| issues.push(Issue { line: line_number, problem });
        let words: Vec<_> = words(line).collect();
        if words.is_empty() {
            continue;
        }
        if std::mem::take(&mut before_header) {
            let small = |w: &&str| w.len() <= 6 && w.bytes().all(|b| b.is_ascii_digit());
            let numbers: Vec<usize> =
                words.iter().filter(|w| small(w)).filter_map(|w| w.parse().ok()).collect();
            match numbers[..] {
                [n] if words.len() == 1 => wanted = Some((n, None, line_number)),
                [n, m] if words.len() == 2 => wanted = Some((n, Some(m), line_number)),
                _ => issue(Problem::Header),
            }
            continue;
        }
        if words.len() > 3 {
            issue(Problem::Tokens);
            continue;
        }
        if !words.iter().all(|word| is_name(word)) {
            issue(Problem::Name);
            continue;
        }
        let ends = &words[..words.len().min(2)];
        let new: HashSet<_> = ends.iter().filter(|end| !places.contains_key(*end)).collect();
        if names.len() + new.len() > MAX_NODES {
            issue(Problem::Nodes);
            continue;
        }
        if ends.len() == 2 && edges.len() >= MAX_EDGES {
            issue(Problem::Edges);
            continue;
        }
        let mut place = |name| {
            *places.entry(name).or_insert_with(|| {
                names.push(name);
                names.len() - 1
            })
        };
        let u = place(ends[0]);
        if let Some(v) = ends.get(1) {
            let weight = words.get(2).map(|w| w.to_string());
            edges.push(Edge { u, v: place(v), weight });
        }
    }
    let mut names: Vec<String> = names.into_iter().map(String::from).collect();
    if let Some((nodes, count, line)) = wanted {
        let mut issue = |problem| issues.push(Issue { line, problem });
        if nodes > MAX_NODES {
            issue(Problem::Nodes);
        }
        // The nodes without an edge: the smallest free numbers, from 0 when the list has a 0.
        let mut used: HashSet<String> = names.iter().cloned().collect();
        let mut next = usize::from(!used.contains("0"));
        while names.len() < nodes.min(MAX_NODES) {
            let name = next.to_string();
            next += 1;
            if used.insert(name.clone()) {
                names.push(name);
            }
        }
        if let Some(wanted) = count.filter(|count| *count != edges.len()) {
            issue(Problem::Count { wanted, found: edges.len() });
        }
    }
    let order = in_order(&names.iter().map(String::as_str).collect::<Vec<_>>());
    move_ends(&mut edges, &order);
    let names = order.iter().map(|at| std::mem::take(&mut names[*at])).collect();
    List { names, edges, issues }
}

/// Whether the text already begins with a line `n m` that fits the edges under it.
pub fn starts_with_header(text: &str) -> bool {
    let first = text.trim().lines().next().unwrap_or("");
    let first: Vec<_> = words(first).collect();
    let list = parse(text, true);
    first.len() == 2 && list.issues.is_empty() && first[0].parse() == Ok(list.names.len())
}

/// The text for a graph. Reading it gives the same nodes and edges.
pub fn format(graph: &Graph, header: bool) -> String {
    let name = |at: usize| graph.nodes[at].name.as_str();
    let rows: Vec<_> = graph
        .edges
        .iter()
        .map(|edge| {
            let ends = format!("{} {}", name(edge.u), name(edge.v));
            edge.weight.iter().fold(ends, |ends, weight| format!("{ends} {weight}"))
        })
        .collect();
    let first = header.then(|| format!("{} {}", graph.nodes.len(), graph.edges.len()));
    let lines = |alone: Vec<String>| {
        first.iter().cloned().chain(alone).chain(rows.iter().cloned()).collect::<Vec<_>>()
    };
    let plain = lines(Vec::new()).join("\n");
    let back: HashSet<_> = parse(&plain, header).names.into_iter().collect();
    if back.len() == graph.nodes.len() && graph.nodes.iter().all(|n| back.contains(&n.name)) {
        return plain;
    }
    let touched: HashSet<_> = graph.edges.iter().flat_map(|edge| [edge.u, edge.v]).collect();
    let alone = (0..graph.nodes.len()).filter(|at| !touched.contains(at));
    lines(alone.map(|at| name(at).to_string()).collect()).join("\n")
}

/// The whole input of a problem: `n m`, the weights of the nodes if there are any, then the edges.
pub fn input(graph: &Graph, header: bool) -> String {
    let list = format(graph, header);
    if !header || graph.nodes.iter().all(|node| node.weight.is_none()) {
        return list;
    }
    let weights: Vec<_> =
        graph.nodes.iter().map(|node| node.weight.as_deref().unwrap_or("0")).collect();
    let (first, rest) = list.split_once('\n').unwrap_or((&list, ""));
    format!("{first}\n{}\n{rest}", weights.join(" ")).trim_end_matches('\n').into()
}

/// One line with the weights of the nodes. A `-` is a node without one.
pub fn format_weights(graph: &Graph) -> String {
    let count = graph.nodes.iter().rposition(|node| node.weight.is_some()).map_or(0, |at| at + 1);
    let weights = graph.nodes[..count].iter().map(|node| node.weight.as_deref().unwrap_or("-"));
    weights.collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeightIssue {
    /// More weights than nodes.
    Many {
        found: usize,
        wanted: usize,
    },
    Name,
}

pub fn apply_weights(graph: &mut Graph, text: &str) -> Option<WeightIssue> {
    let words: Vec<_> = words(text).collect();
    for (at, node) in graph.nodes.iter_mut().enumerate() {
        let word = words.get(at).filter(|word| **word != "-" && is_name(word));
        node.weight = word.map(|word| word.to_string());
    }
    if !words.iter().all(|word| is_name(word)) {
        return Some(WeightIssue::Name);
    }
    (words.len() > graph.nodes.len())
        .then_some(WeightIssue::Many { found: words.len(), wanted: graph.nodes.len() })
}

/// The graph that the list describes. Nodes that stay keep their place, and new ones begin beside a
/// neighbour.
pub fn apply(graph: &Graph, list: &List) -> Graph {
    let golden = PI * (3.0 - 5_f64.sqrt());
    let old: HashMap<_, _> = graph.nodes.iter().map(|node| (node.name.as_str(), node)).collect();
    let mut near = vec![None; list.names.len()];
    for edge in &list.edges {
        near[edge.u].get_or_insert(edge.v);
        near[edge.v].get_or_insert(edge.u);
    }
    let nodes = list.names.iter().enumerate().map(|(i, name)| {
        if let Some(node) = old.get(name.as_str()) {
            return (*node).clone();
        }
        let angle = i as f64 * golden;
        let beside = near[i].and_then(|at| old.get(list.names[at].as_str()));
        let (x, y, away) = match beside {
            Some(node) => (node.x, node.y, 60.0),
            // A spiral like that of a sunflower.
            None => (0.0, 0.0, 46.0 * (i as f64 + 0.5).sqrt()),
        };
        Node::new(name, x + away * angle.cos(), y + away * angle.sin())
    });
    Graph { directed: graph.directed, nodes: nodes.collect(), edges: list.edges.clone() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputFault {
    NotAGraph,
    TooLarge,
}

/// Finds the graph in the input of a problem, and says whether the input begins with `n m`. That
/// line may have more on it, the weights of the nodes may follow, and queries may come behind the
/// edges. A tree may have only `n` in front.
pub fn from_input(text: &str) -> Result<(Graph, bool), InputFault> {
    let lines: Vec<Vec<&str>> = text
        .lines()
        .map(|line| words(line).collect())
        .filter(|line: &Vec<_>| !line.is_empty())
        .collect();
    let first = lines.first().ok_or(InputFault::NotAGraph)?;
    let number = |word: Option<&&str>| word.and_then(|word| word.parse::<usize>().ok());
    let is_edge = |line: &[&str], n: usize| {
        let ends = line.iter().take(2);
        (2..=3).contains(&line.len())
            && ends.map(Some).all(|end| number(end).is_some_and(|end| end <= n))
    };
    let mut fault = InputFault::NotAGraph;
    let tree = first.len() == 1;
    let counts = number(first.first())
        .and_then(|n| Some((n, if tree { n.checked_sub(1)? } else { number(first.get(1))? })));
    if let Some((n, m)) = counts.filter(|(n, m)| *n > 0 && (!tree || *m > 0)) {
        let weights = lines.get(1).filter(|line| line.len() == n);
        // Edges at once are the usual thing, also when they are as long as the line of weights.
        for (skipped, weights) in [(1, None), (2, weights)] {
            let edges = lines.get(skipped..skipped + m).unwrap_or(&[]);
            let fits = edges.len() == m && edges.iter().all(|line| is_edge(line, n));
            // Weights look like an edge when there are two or three of them. Then the number of
            // lines tells.
            let left_over = weights.is_none() && lines.len() == m + 2 && lines[1].len() == n;
            if !fits || (skipped == 2 && weights.is_none()) || left_over {
                continue;
            }
            if n > MAX_NODES || m > MAX_EDGES {
                fault = InputFault::TooLarge;
                continue;
            }
            let rows: Vec<_> = edges.iter().map(|line| line.join(" ")).collect();
            let list = parse(&format!("{n} {m}\n{}", rows.join("\n")), true);
            if list.issues.is_empty() && list.names.len() == n {
                let mut graph = apply(&Graph::default(), &list);
                if let Some(weights) = weights {
                    apply_weights(&mut graph, &weights.join(" "));
                }
                return Ok((graph, true));
            }
        }
        if fault == InputFault::TooLarge {
            return Err(fault);
        }
    }
    let list = parse(text, false);
    if list.issues.iter().any(|i| matches!(i.problem, Problem::Nodes | Problem::Edges)) {
        return Err(InputFault::TooLarge);
    }
    if !list.issues.is_empty() || list.edges.is_empty() {
        return Err(InputFault::NotAGraph);
    }
    Ok((apply(&Graph::default(), &list), false))
}
