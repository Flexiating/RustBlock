//! What a graph looks like: shared by the drawing in the window and the exported picture.

use std::collections::HashMap;
use std::f64::consts::PI;

use super::{Graph, Node, round_to};

/// Of a node.
pub const RADIUS: f64 = 18.0;

type Point = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Line(Point),
    /// One point that pulls, then the end.
    Quad(Point, Point),
    Cubic(Point, Point, Point),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub from: Point,
    pub curve: Curve,
    /// The head of the arrow, its point first.
    pub arrow: Option<[Point; 3]>,
    /// Where its weight goes.
    pub label: Point,
}

/// Bows for edges between the same nodes, loops for an edge to itself, and all end at the rim.
pub fn edge_shapes(graph: &Graph) -> Vec<Shape> {
    let key = |u: usize, v: usize| (u.min(v), u.max(v));
    let mut groups: HashMap<_, usize> = HashMap::new();
    let numbers: Vec<_> = graph
        .edges
        .iter()
        .map(|edge| {
            let count = groups.entry(key(edge.u, edge.v)).or_default();
            *count += 1;
            *count - 1
        })
        .collect();
    let shape = |(edge, i): (&super::Edge, usize)| {
        let (a, b) = (&graph.nodes[edge.u], &graph.nodes[edge.v]);
        if edge.u == edge.v {
            let size = 30.0 + i as f64 * 14.0;
            let (top, end) = (a.y - RADIUS, (a.x + 9.0, a.y - RADIUS + 2.0));
            return Shape {
                from: (a.x - 9.0, a.y - RADIUS + 2.0),
                curve: Curve::Cubic((a.x - size, top - size), (a.x + size, top - size), end),
                arrow: graph.directed.then(|| arrow(end, (-0.45, 0.9))),
                label: (a.x, top - size * 0.78),
            };
        }
        // Counted from one side for the whole group, so an edge and its opposite bow apart.
        let side = if utf16(&a.name).lt(utf16(&b.name)) { 1.0 } else { -1.0 };
        let count = groups[&key(edge.u, edge.v)];
        let bow = (i as f64 - (count as f64 - 1.0) / 2.0) * 34.0 * side;
        let (x, y) = (b.x - a.x, b.y - a.y);
        let length = nonzero(x.hypot(y));
        let pull = (
            (a.x + b.x) / 2.0 - y / length * bow * 2.0,
            (a.y + b.y) / 2.0 + x / length * bow * 2.0,
        );
        let from = toward(a, pull, RADIUS);
        // The line stops at the back of the arrow, or it would stick out of its point.
        let end = toward(b, pull, if graph.directed { RADIUS + 9.0 } else { RADIUS });
        let way = nonzero((b.x - pull.0).hypot(b.y - pull.1));
        let aim = ((b.x - pull.0) / way, (b.y - pull.1) / way);
        Shape {
            from,
            curve: if bow == 0.0 { Curve::Line(end) } else { Curve::Quad(pull, end) },
            arrow: graph.directed.then(|| arrow(toward(b, pull, RADIUS + 2.0), aim)),
            label: ((a.x + 2.0 * pull.0 + b.x) / 4.0, (a.y + 2.0 * pull.1 + b.y) / 4.0),
        }
    };
    graph.edges.iter().zip(numbers).map(shape).collect()
}

/// JavaScript compares texts by these.
fn utf16(text: &str) -> impl Iterator<Item = u16> {
    text.encode_utf16()
}

fn nonzero(length: f64) -> f64 {
    if length == 0.0 { 1.0 } else { length }
}

fn toward(node: &Node, (x, y): Point, away: f64) -> Point {
    let length = nonzero((x - node.x).hypot(y - node.y));
    (node.x + (x - node.x) / length * away, node.y + (y - node.y) / length * away)
}

fn arrow((x, y): Point, (dx, dy): Point) -> [Point; 3] {
    let back = (x - dx * 10.0, y - dy * 10.0);
    [(x, y), (back.0 - dy * 5.0, back.1 + dx * 5.0), (back.0 + dy * 5.0, back.1 - dx * 5.0)]
}

fn short(number: f64) -> f64 {
    round_to(number, 2)
}

fn pair((x, y): Point) -> String {
    format!("{} {}", short(x), short(y))
}

impl Shape {
    /// As the site and SVG write it.
    pub fn path(&self) -> String {
        let from = pair(self.from);
        match self.curve {
            Curve::Line(end) => format!("M {from} L {}", pair(end)),
            Curve::Quad(pull, end) => format!("M {from} Q {} {}", pair(pull), pair(end)),
            Curve::Cubic(a, b, end) => {
                format!("M {from} C {} {} {}", pair(a), pair(b), pair(end))
            }
        }
    }

    pub fn arrow_path(&self) -> Option<String> {
        self.arrow.map(|[tip, a, b]| format!("M {} L {} L {} Z", pair(tip), pair(a), pair(b)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The place that the drawing takes, and not less than `least`, or a small graph would be huge.
pub fn bounds(nodes: &[Node], around: f64, least: (f64, f64)) -> Area {
    if nodes.is_empty() {
        let (width, height) = least;
        return Area { x: -width / 2.0, y: -height / 2.0, width, height };
    }
    let far = f64::INFINITY;
    let ends = |place: fn(&Node) -> f64| {
        nodes.iter().map(place).fold((far, -far), |(a, b), at| (a.min(at), b.max(at)))
    };
    let ((x0, x1), (y0, y1)) = (ends(|node| node.x), ends(|node| node.y));
    let width = (x1 - x0 + around * 2.0).max(least.0);
    let height = (y1 - y0 + around * 2.0).max(least.1);
    Area { x: (x0 + x1 - width) / 2.0, y: (y0 + y1 - height) / 2.0, width, height }
}

/// How large a name is written, so that it stays in its node.
pub fn name_size(name: &str) -> f64 {
    match name.chars().count() {
        0..=2 => 14.0,
        3 => 12.0,
        4..=5 => 9.0,
        _ => 7.0,
    }
}

/// Where the weight of a node goes, from its middle: the baseline of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    /// The text begins there; else it ends there.
    pub from_left: bool,
}

/// For each node with a weight the corner that is farthest from its edges, or the weight would look
/// like that of an edge.
pub fn weight_spots(graph: &Graph) -> Vec<Option<Spot>> {
    let mut angles: Vec<Option<Vec<f64>>> =
        graph.nodes.iter().map(|node| node.weight.is_some().then(Vec::new)).collect();
    for edge in &graph.edges {
        for (me, other) in [(edge.u, edge.v), (edge.v, edge.u)] {
            let (a, b) = (&graph.nodes[me], &graph.nodes[other]);
            if let Some(angles) = &mut angles[me] {
                // A loop leaves from the top.
                let loops = me == other;
                angles.push(if loops { -PI / 2.0 } else { (b.y - a.y).atan2(b.x - a.x) });
            }
        }
    }
    let spot = |angles: Vec<f64>| {
        let (mut best, mut room) = ((1.0, -1.0), -1.0);
        for corner in [(1.0, -1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let at = f64::atan2(corner.1, corner.0);
            let apart = |angle: &f64| (angle - at).sin().atan2((angle - at).cos()).abs();
            let free = angles.iter().map(apart).fold(PI, f64::min);
            // Clearly better, or the text jumps about while the nodes still move.
            if free > room + 0.15 {
                (best, room) = (corner, free);
            }
        }
        let away = RADIUS * 0.72 + 3.0;
        Spot {
            x: best.0 * away,
            y: if best.1 > 0.0 { away + 8.0 } else { -away },
            from_left: best.0 > 0.0,
        }
    };
    angles.into_iter().map(|angles| angles.map(spot)).collect()
}

/// The colours of nodes on paper: inside and outline.
const PAPER: [(&str, &str); super::COLOURS as usize] = [
    ("#fbd5d5", "#c62828"),
    ("#fbeab0", "#946200"),
    ("#cdeed8", "#1b7a43"),
    ("#d3e3fd", "#1f5fc4"),
    ("#e5dafb", "#6d3fc4"),
    ("#fbd6e8", "#b8326f"),
];

fn escape(text: &str) -> String {
    let mut out = String::new();
    for letter in text.chars() {
        if matches!(letter, '&' | '<' | '>' | '"' | '\'') {
            out.push_str(&format!("&#{};", u32::from(letter)));
        } else {
            out.push(letter);
        }
    }
    out
}

/// A picture in black on white, for paper and the statements of problems.
pub fn svg(graph: &Graph) -> String {
    const FONT: &str = "font-family=\"ui-monospace, Menlo, Consolas, monospace\"";
    let area = bounds(&graph.nodes, 48.0, (120.0, 120.0));
    let corner = pair((area.x, area.y));
    let size = pair((area.width, area.height));
    let (x, y) = (short(area.x), short(area.y));
    let (width, height) = (short(area.width), short(area.height));
    let shapes = edge_shapes(graph);
    let mut lines = vec![
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{corner} {size}\" width=\"{width}\" height=\"{height}\">"
        ),
        format!("<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" fill=\"#fff\"/>"),
    ];
    lines.extend(shapes.iter().map(|shape| {
        let line = format!(
            "<path d=\"{}\" fill=\"none\" stroke=\"#333\" stroke-width=\"1.5\"/>",
            shape.path()
        );
        match shape.arrow_path() {
            Some(arrow) => format!("{line}<path d=\"{arrow}\" fill=\"#333\"/>"),
            None => line,
        }
    }));
    let weights = shapes.iter().zip(&graph.edges);
    lines.extend(weights.filter_map(|(shape, edge)| {
        let (x, y) = (short(shape.label.0), short(shape.label.1));
        let weight = escape(edge.weight.as_ref()?);
        Some(format!("<text x=\"{x}\" y=\"{y}\" dy=\"0.35em\" text-anchor=\"middle\" {FONT} font-size=\"13\" fill=\"#111\" stroke=\"#fff\" stroke-width=\"5\" paint-order=\"stroke\">{weight}</text>"))
    }));
    lines.extend(graph.nodes.iter().map(|node| {
        let (x, y) = (short(node.x), short(node.y));
        let colours = node.colour.and_then(|colour| PAPER.get(usize::from(colour).wrapping_sub(1)));
        let (inside, outline) = colours.unwrap_or(&("#fff", "#111"));
        let (name, size) = (escape(&node.name), name_size(&node.name));
        format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"{RADIUS}\" fill=\"{inside}\" stroke=\"{outline}\" stroke-width=\"1.5\"/><text x=\"{x}\" y=\"{y}\" dy=\"0.35em\" text-anchor=\"middle\" {FONT} font-size=\"{size}\" fill=\"#111\">{name}</text>")
    }));
    lines.extend(graph.nodes.iter().zip(weight_spots(graph)).filter_map(|(node, spot)| {
        let (spot, weight) = (spot?, escape(node.weight.as_ref()?));
        let (x, y) = (short(node.x + spot.x), short(node.y + spot.y));
        let anchor = if spot.from_left { "start" } else { "end" };
        Some(format!("<text x=\"{x}\" y=\"{y}\" text-anchor=\"{anchor}\" {FONT} font-size=\"12\" fill=\"#555\" stroke=\"#fff\" stroke-width=\"4\" paint-order=\"stroke\">{weight}</text>"))
    }));
    lines.push("</svg>".into());
    lines.join("\n")
}
