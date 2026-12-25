//! Links that hold a whole graph, the same as those of the site. Browsers never send the part behind
//! the `#` to a server, and RustBlock only copies and reads links.

use serde_json::{Value, json};

use super::{COLOURS, Edge, Graph, MAX_EDGES, MAX_NODES, Node, is_name, round};

/// The graph editor of the site that people use now, says the README of Minhfxb CP.
const PAGE: &str = "https://staging.minhfxb-cp.pages.dev/graph";
const MARK: &str = "#g=";
const MAX_CODE: usize = 60_000;
/// How far from the middle a node may be.
const MAX_PLACE: f64 = 1e5;

pub fn of(graph: &Graph) -> String {
    format!("{PAGE}{MARK}{}", encode(graph))
}

/// The code when `text` is a link to a graph and nothing else.
pub fn code_in(text: &str) -> Option<&str> {
    let text = text.trim();
    let (_, code) = text.split_once(MARK)?;
    (!text.contains(char::is_whitespace)).then_some(code)
}

pub fn encode(graph: &Graph) -> String {
    let nodes = graph.nodes.iter().map(|node| {
        let mut all =
            vec![json!(node.name), json!(round(node.x) as i64), json!(round(node.y) as i64)];
        if node.weight.is_some() || node.colour.is_some() {
            all.push(json!(node.weight.as_deref().unwrap_or("")));
        }
        all.extend(node.colour.map(|colour| json!(colour)));
        Value::Array(all)
    });
    let edges = graph.edges.iter().map(|edge| match &edge.weight {
        Some(weight) => json!([edge.u, edge.v, weight]),
        None => json!([edge.u, edge.v]),
    });
    let all =
        json!([1, u8::from(graph.directed), nodes.collect::<Vec<_>>(), edges.collect::<Vec<_>>()]);
    to_code(all.to_string().as_bytes())
}

/// `None` when the code is damaged or beyond a limit. Nothing in it is trusted.
pub fn decode(code: &str) -> Option<Graph> {
    if code.len() > MAX_CODE { None } else { read(code) }
}

/// The same for the drawing that is kept here, which may be longer than a link.
pub(super) fn read(code: &str) -> Option<Graph> {
    let all: Value = serde_json::from_slice(&from_code(code)?).ok()?;
    let [version, directed, nodes, edges, ..] = all.as_array()?.as_slice() else { return None };
    let (nodes, edges) = (nodes.as_array()?, edges.as_array()?);
    if whole(version)? != 1 || nodes.len() > MAX_NODES || edges.len() > MAX_EDGES {
        return None;
    }
    let nodes = nodes.iter().map(node).collect::<Option<Vec<_>>>()?;
    if (1..nodes.len()).any(|i| nodes[..i].iter().any(|other| other.name == nodes[i].name)) {
        return None;
    }
    let edges = edges.iter().map(|value| edge(value, nodes.len())).collect::<Option<_>>()?;
    Some(Graph { directed: whole(directed) == Some(1), nodes, edges })
}

fn whole(value: &Value) -> Option<usize> {
    let number = value.as_f64()?;
    (number >= 0.0 && number.fract() == 0.0).then_some(number as usize)
}

fn node(value: &Value) -> Option<Node> {
    let all = value.as_array()?;
    let place = |at: usize| all.get(at)?.as_f64().filter(|place| place.abs() <= MAX_PLACE);
    let name = all.first()?.as_str().filter(|name| is_name(name))?;
    let weight = all.get(3).map_or(Some(""), Value::as_str)?;
    let colour = all.get(4).map_or(Some(0), whole)?;
    if !(weight.is_empty() || is_name(weight)) || colour > COLOURS.into() {
        return None;
    }
    Some(Node {
        weight: Some(weight.to_string()).filter(|weight| !weight.is_empty()),
        colour: Some(colour as u8).filter(|colour| *colour > 0),
        ..Node::new(name, place(1)?, place(2)?)
    })
}

fn edge(value: &Value, nodes: usize) -> Option<Edge> {
    let all = value.as_array()?;
    let end = |at: usize| all.get(at).and_then(whole).filter(|end| *end < nodes);
    let weight = match all.get(2) {
        None => None,
        Some(weight) => Some(weight.as_str().filter(|weight| is_name(weight))?.to_string()),
    };
    Some(Edge { u: end(0)?, v: end(1)?, weight })
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 for addresses, without the `=` at its end.
pub(super) fn to_code(bytes: &[u8]) -> String {
    let mut code = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let bits = (0..3).fold(0, |bits, i| bits << 8 | u32::from(*part.get(i).unwrap_or(&0)));
        for i in 0..=part.len() {
            code.push(char::from(LETTERS[(bits >> (18 - 6 * i) & 63) as usize]));
        }
    }
    code
}

fn from_code(code: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(code.len() / 4 * 3);
    let (mut bits, mut count) = (0_u32, 0);
    for letter in code.trim_end_matches('=').bytes() {
        let letter = match letter {
            b'+' => b'-',
            b'/' => b'_',
            letter => letter,
        };
        let value = LETTERS.iter().position(|known| *known == letter)?;
        bits = bits << 6 | value as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(bytes)
}
