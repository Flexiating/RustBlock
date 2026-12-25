//! The drawing in the graph editor: what it shows, and what the pointer and the keys do with it.
//!
//! The site's `GraphCanvas.tsx` does the same there.

use std::cell::RefCell;
use std::collections::HashMap;

use floem::ViewId;
use floem::context::PaintCx;
use floem::event::EventPropagation;
use floem::kurbo::{
    Affine, BezPath, Circle, CubicBez, ParamCurveNearest, Point, Rect, Size, Stroke, Vec2,
};
use floem::prelude::*;
use floem::style::CursorStyle;
use floem::text::{Alignment, Attrs, AttrsList, FamilyOwned, TextLayout};
use floem::ui_events::pointer::{PointerButton, PointerGesture};
use rustblock_core::graph::algorithms::{EdgeState, NodeState};
use rustblock_core::graph::shapes::{self, Area, Curve, RADIUS, Shape};
use rustblock_core::graph::{Graph, Node};

use crate::app::App;
use crate::editor::CODE_FONT;
use crate::graph::{Selected, Tool};
use crate::texts;
use crate::theme::Palette;

/// Around the nodes, when the view follows the graph.
const AROUND: f64 = 56.0;
const LEAST: (f64, f64) = (420.0, 300.0);
/// How wide the view can be made.
const NEAREST: f64 = 120.0;
const FARTHEST: f64 = 12000.0;
const MAIN: Modifiers =
    if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };
/// A click this far beside a node or an edge still hits it.
const REACH: f64 = 8.0;
/// A press that moves less than this is a click: on a node, and in pixels on the background.
const NODE_STILL: f64 = 3.0;
const PAN_STILL: f64 = 4.0;
/// The most that one turn of the wheel counts, in pixels, and what a pixel does.
const TURN: f64 = 60.0;
const PER_PIXEL: f64 = 0.003;

// Where things are

/// What of the graph is seen, and how large the canvas is.
#[derive(Clone, Copy, Debug)]
struct Frame {
    area: Area,
    size: Size,
}

impl Frame {
    fn scale(self) -> f64 {
        let scale = (self.size.width / self.area.width).min(self.size.height / self.area.height);
        scale.max(1e-6)
    }

    fn middle(self) -> Point {
        middle(self.area)
    }

    /// From places in the graph to those in the canvas.
    fn affine(self) -> Affine {
        Affine::translate((self.size.width / 2.0, self.size.height / 2.0))
            * Affine::scale(self.scale())
            * Affine::translate(-self.middle().to_vec2())
    }

    fn graph_point(self, at: Point) -> Point {
        let from_middle = at.to_vec2() - self.size.to_vec2() / 2.0;
        self.middle() + from_middle / self.scale()
    }
}

fn middle(area: Area) -> Point {
    Point::new(area.x + area.width / 2.0, area.y + area.height / 2.0)
}

/// Makes the view larger or smaller around a point, which stays where it is.
fn zoomed(area: Area, factor: f64, around: Point) -> Area {
    let width = (area.width * factor).clamp(NEAREST, FARTHEST);
    let by = width / area.width;
    Area {
        x: around.x - (around.x - area.x) * by,
        y: around.y - (around.y - area.y) * by,
        width,
        height: area.height * by,
    }
}

/// What a turn of the wheel does. Down shows more.
fn wheel_factor(down: f64) -> f64 {
    (down.clamp(-TURN, TURN) * PER_PIXEL).exp()
}

/// The nearest node, if the point is on it or close to it.
fn node_at(graph: &Graph, at: Point) -> Option<usize> {
    let far = |node: &Node| at.distance(Point::new(node.x, node.y));
    let near = graph.nodes.iter().map(far).enumerate().filter(|(_, far)| *far < RADIUS + REACH);
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

fn edge_at(graph: &Graph, at: Point) -> Option<usize> {
    let far = |shape: &Shape| {
        let path = path(shape);
        let parts = path.segments().map(|part| part.nearest(at, 0.1).distance_sq);
        parts.fold(f64::INFINITY, f64::min)
    };
    let shapes = shapes::edge_shapes(graph);
    let near = shapes.iter().map(far).enumerate().filter(|(_, far)| *far <= REACH * REACH);
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

fn path(shape: &Shape) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(shape.from);
    match shape.curve {
        Curve::Line(end) => path.line_to(end),
        Curve::Quad(pull, end) => path.quad_to(pull, end),
        // The drawing with the graphics card makes a single, wrong curve of a cubic one.
        Curve::Cubic(a, b, end) => {
            let cubic = CubicBez::new(shape.from, a, b, end);
            for (_, _, part) in cubic.to_quads(0.05) {
                path.quad_to(part.p1, part.p2);
            }
        }
    }
    path
}

// For the buttons

fn area(app: App) -> Area {
    let follow = || app.graph.graph.with(|graph| shapes::bounds(&graph.nodes, AROUND, LEAST));
    app.graph.view.get().unwrap_or_else(follow)
}

/// About the middle. Less than 1 shows less, but larger.
pub fn zoom(app: App, factor: f64) {
    let now = Effect::untrack(|| area(app));
    app.graph.view.set(Some(zoomed(now, factor, middle(now))));
}

/// Shows all of the graph, and follows it.
pub fn fit(app: App) {
    app.graph.view.set(None);
}

/// Where a place in the graph is in the window.
#[cfg(test)]
pub fn window_point(app: App, at: Point) -> Point {
    let id = app.graph.canvas.get_untracked().expect("the page is there");
    let area = Effect::untrack(|| area(app));
    let frame = Frame { area, size: id.size().unwrap_or_default() };
    id.visual_transform() * (frame.affine() * at)
}

// What the pointer does

#[derive(Clone, Copy)]
enum Drag {
    /// `by`: from the pointer to the middle of the node. `still` is the view that stays while the
    /// node moves, or the node would run away from the pointer. Before that, it is only a click.
    Node {
        at: usize,
        by: Vec2,
        still: Option<Area>,
    },
    /// From where in the canvas, and the view at that time.
    Pan {
        from: Point,
        view: Area,
        moved: bool,
    },
    Link {
        from: usize,
        moved: bool,
    },
    /// `more`: something was painted by this stroke.
    Paint {
        colour: u8,
        more: bool,
    },
}

#[derive(Clone, Copy)]
struct Hand {
    app: App,
    drag: RwSignal<Option<Drag>>,
    /// Where in the graph the pointer is, while an edge is being drawn.
    pointer: RwSignal<Option<Point>>,
    /// The node under the pointer.
    over: RwSignal<Option<usize>>,
}

impl Hand {
    fn area(self) -> Area {
        match self.drag.get() {
            Some(Drag::Node { still: Some(still), .. }) if self.app.graph.view.get().is_none() => {
                still
            }
            _ => area(self.app),
        }
    }

    fn frame(self, id: ViewId) -> Frame {
        let size = id.size().unwrap_or_default();
        Frame { area: Effect::untrack(|| self.area()), size }
    }

    fn node_at(self, at: Point) -> Option<usize> {
        self.app.graph.graph.with_untracked(|graph| node_at(graph, at))
    }

    fn edge_at(self, at: Point) -> Option<usize> {
        self.app.graph.graph.with_untracked(|graph| edge_at(graph, at))
    }

    /// The view stays as it is, so that several nodes can be placed one after another.
    fn plant(self, at: Point, frame: Frame) {
        if self.app.graph.add_node(at.x, at.y).is_some() {
            self.app.graph.view.set(Some(frame.area));
        }
    }

    fn down(self, place: Point, frame: Frame, clicks: u8) {
        let graph = self.app.graph;
        let at = frame.graph_point(place);
        let node = self.node_at(at);
        match graph.tool.get_untracked() {
            Tool::Move => {
                if let Some(node) = node {
                    let middle = graph.graph.with_untracked(|graph| {
                        Point::new(graph.nodes[node].x, graph.nodes[node].y)
                    });
                    graph.select(Some(Selected::Node(node)));
                    self.drag.set(Some(Drag::Node { at: node, by: middle - at, still: None }));
                    return;
                }
                let edge = self.edge_at(at);
                if edge.is_none() && clicks == 2 {
                    self.plant(at, frame);
                    return;
                }
                graph.select(edge.map(Selected::Edge));
                self.drag.set(Some(Drag::Pan { from: place, view: frame.area, moved: false }));
            }
            Tool::Node => match node {
                Some(node) => graph.select(Some(Selected::Node(node))),
                None => self.plant(at, frame),
            },
            Tool::Edge => match node {
                Some(from) => self.drag.set(Some(Drag::Link { from, moved: false })),
                None => graph.from.set(None),
            },
            Tool::Colour => {
                let Some(node) = node else { return };
                let brush = graph.brush.get_untracked();
                let now = self.colour_of(node);
                let colour = if now == brush { 0 } else { brush };
                self.drag.set(Some(Drag::Paint { colour, more: false }));
                self.paint(node, colour, false);
            }
            Tool::Erase => {
                let edge = || self.edge_at(at).map(Selected::Edge);
                if let Some(what) = node.map(Selected::Node).or_else(edge) {
                    self.over.set(None);
                    graph.remove(what);
                }
            }
        }
    }

    fn colour_of(self, node: usize) -> u8 {
        self.app.graph.graph.with_untracked(|graph| graph.nodes[node].colour.unwrap_or(0))
    }

    /// Only what changes, or there would be nothing to see when it is undone.
    fn paint(self, node: usize, colour: u8, more: bool) {
        if self.colour_of(node) != colour {
            self.app.graph.paint(node, colour, more);
            self.drag.set(Some(Drag::Paint { colour, more: true }));
        }
    }

    fn moved(self, place: Point, frame: Frame) {
        let graph = self.app.graph;
        let at = frame.graph_point(place);
        let node = self.node_at(at);
        let drag = self.drag.get_untracked();
        if !matches!(drag, Some(Drag::Node { .. } | Drag::Pan { .. })) {
            self.is_over(node);
        }
        match drag {
            None => {
                if graph.from.get_untracked().is_some() {
                    self.pointer.set(Some(at));
                }
            }
            Some(Drag::Node { at: node, by, still }) => {
                let to = at + by;
                if still.is_none() {
                    let now = graph.graph.with_untracked(|graph| {
                        graph.nodes.get(node).map(|node| Point::new(node.x, node.y))
                    });
                    if now.is_none_or(|now| now.distance(to) < NODE_STILL) {
                        return;
                    }
                    self.drag.set(Some(Drag::Node { at: node, by, still: Some(frame.area) }));
                    graph.grab(node);
                }
                graph.drag(node, to.x, to.y);
            }
            Some(Drag::Pan { from, view, moved }) => {
                let by = place - from;
                if !moved && by.hypot() < PAN_STILL {
                    return;
                }
                if !moved {
                    self.drag.set(Some(Drag::Pan { from, view, moved: true }));
                }
                let by = by / Frame { area: view, ..frame }.scale();
                graph.view.set(Some(Area { x: view.x - by.x, y: view.y - by.y, ..view }));
            }
            Some(Drag::Link { from, moved }) => {
                if !moved && node == Some(from) {
                    return;
                }
                if !moved {
                    self.drag.set(Some(Drag::Link { from, moved: true }));
                    graph.from.set(Some(from));
                }
                self.pointer.set(Some(at));
            }
            Some(Drag::Paint { colour, more }) => {
                if let Some(node) = node {
                    self.paint(node, colour, more);
                }
            }
        }
    }

    fn is_over(self, node: Option<usize>) {
        if self.over.get_untracked() != node {
            self.over.set(node);
        }
    }

    fn up(self, place: Point, frame: Frame) {
        let graph = self.app.graph;
        let Some(Drag::Link { from, moved }) = self.drag.get_untracked() else {
            self.end();
            return;
        };
        self.end();
        if moved {
            match self.node_at(frame.graph_point(place)) {
                Some(to) => graph.add_edge(from, to),
                None => graph.from.set(None),
            }
        } else if let Some(first) = graph.from.get_untracked() {
            graph.add_edge(first, from);
        } else {
            graph.from.set(Some(from));
        }
    }

    /// Nothing is held any more.
    fn end(self) {
        self.pointer.set(None);
        let Some(drag) = self.drag.get_untracked() else { return };
        self.drag.set(None);
        if matches!(drag, Drag::Node { still: Some(_), .. }) {
            self.app.graph.drop_node();
        }
    }

    /// The system took the pointer away in the middle of something.
    fn broken_off(self) {
        if matches!(self.drag.get_untracked(), Some(Drag::Link { moved: true, .. })) {
            self.app.graph.from.set(None);
        }
        self.end();
    }

    fn zoom(self, factor: f64, place: Point, frame: Frame) {
        // The view that a pan began with is another one afterwards.
        if !matches!(self.drag.get_untracked(), Some(Drag::Pan { .. })) {
            let around = frame.graph_point(place);
            self.app.graph.view.set(Some(zoomed(frame.area, factor, around)));
        }
    }

    /// Whether the key was for the drawing.
    fn key(self, key: &Key, held: Modifiers) -> bool {
        let graph = self.app.graph;
        // What is held must not disappear.
        let busy = self.drag.with_untracked(Option::is_some);
        if held.difference(Modifiers::SHIFT) == MAIN {
            let Key::Character(typed) = key else { return false };
            let back = match (typed.to_lowercase().as_str(), held.contains(Modifiers::SHIFT)) {
                ("z", again) => !again,
                ("y", false) => false,
                _ => return false,
            };
            if !busy {
                if back { graph.undo() } else { graph.redo() }
            }
            return true;
        }
        let plays =
            held.is_empty() && graph.answer.with_untracked(|answer| matches!(answer, Some(Ok(_))));
        match key {
            Key::Character(typed) if typed == " " && plays => graph.play(),
            Key::Character(typed) if held.difference(Modifiers::SHIFT).is_empty() => {
                let tool = match typed.to_lowercase().as_str() {
                    "v" => Tool::Move,
                    "n" => Tool::Node,
                    "e" => Tool::Edge,
                    "c" => Tool::Colour,
                    "x" => Tool::Erase,
                    _ => return false,
                };
                if !busy {
                    graph.tool.set(tool);
                    graph.from.set(None);
                }
            }
            Key::Named(NamedKey::ArrowLeft) if plays => graph.next(false),
            Key::Named(NamedKey::ArrowRight) if plays => graph.next(true),
            Key::Named(NamedKey::Delete | NamedKey::Backspace) if held.is_empty() => {
                let what = graph.selected.get_untracked().filter(|what| {
                    graph.graph.with_untracked(|graph| match *what {
                        Selected::Node(at) => at < graph.nodes.len(),
                        Selected::Edge(at) => at < graph.edges.len(),
                    })
                });
                let Some(what) = what else { return false };
                if !busy {
                    self.is_over(None);
                    graph.remove(what);
                }
            }
            Key::Named(NamedKey::Escape) if held.is_empty() => {
                if graph.from.with_untracked(Option::is_some) {
                    self.end();
                    graph.from.set(None);
                } else if graph.selected.with_untracked(Option::is_some) {
                    graph.select(None);
                } else {
                    return false;
                }
            }
            _ => return false,
        }
        true
    }
}

// The view

pub fn graph_canvas(app: App) -> impl IntoView {
    let hand = Hand {
        app,
        drag: RwSignal::new(None),
        pointer: RwSignal::new(None),
        over: RwSignal::new(None),
    };
    let picture = Memo::new(move |_| {
        let step = app.graph.step.get();
        app.graph.answer.with(|answer| match answer {
            Some(Ok(run)) => Some(run.picture(step)),
            _ => None,
        })
    });
    let letters = RefCell::new(Letters::default());
    let canvas = Canvas::new(move |cx, size| {
        let frame = Frame { area: hand.area(), size };
        let mut letters = letters.borrow_mut();
        letters.tidy();
        cx.clip(&size.to_rect());
        app.graph.graph.with(|graph| {
            picture.with(|picture| {
                let c = app.colours();
                let mut pen = Pen { cx, letters: &mut letters, frame, c };
                let selected = app.graph.selected.get();
                let from = app.graph.from.get();
                let rubber = from.and_then(|from| graph.nodes.get(from)).zip(hand.pointer.get());
                let shapes = shapes::edge_shapes(graph);
                pen.edges(&shapes, picture.as_ref().map(|p| p.edges.as_slice()), selected);
                if let Some((from, to)) = rubber {
                    let mut line = BezPath::new();
                    line.move_to((from.x, from.y));
                    line.line_to(to);
                    pen.stroke(&line, c.primary, 2.0);
                }
                pen.edge_weights(graph, &shapes);
                let look = Look { selected, from, over: hand.over.get() };
                pen.nodes(graph, picture.as_ref().map(|p| p.nodes.as_slice()), look);
                pen.node_texts(graph, picture.as_ref().map(|p| p.tags.as_slice()));
            });
        });
        cx.clear_clip();
    });
    let id = canvas.view_id();
    app.graph.canvas.set(Some(id));
    let canvas = canvas
        .style(move |s| {
            let held = hand.drag.with(Option::is_some);
            s.size_full()
                .keyboard_navigable()
                .focus_visible(|s| s.outline(0.0))
                .background(app.colours().background)
                .cursor(match app.graph.tool.get() {
                    Tool::Move if held => CursorStyle::Grabbing,
                    Tool::Move => CursorStyle::Grab,
                    _ if hand.over.get().is_some() => CursorStyle::Pointer,
                    _ => CursorStyle::Crosshair,
                })
        })
        .on_event_stop(listener::PointerDown, move |cx, press| {
            id.request_focus();
            if press.button != Some(PointerButton::Primary) {
                return;
            }
            if let Some(pointer) = press.pointer.pointer_id {
                cx.request_pointer_capture(pointer);
            }
            hand.down(press.state.logical_point(), hand.frame(id), press.state.count);
        })
        .on_event_stop(listener::PointerMove, move |_, moved| {
            hand.moved(moved.current.logical_point(), hand.frame(id));
        })
        .on_event_stop(listener::PointerUp, move |_, press| {
            if press.button == Some(PointerButton::Primary) {
                hand.up(press.state.logical_point(), hand.frame(id));
            }
        })
        .on_event_cont(listener::PointerCancel, move |_, _| hand.broken_off())
        .on_event_cont(listener::LostPointerCapture, move |_, _| hand.broken_off())
        .on_event_cont(listener::PointerLeave, move |_, _| {
            hand.is_over(None);
            if hand.drag.with_untracked(Option::is_none) {
                hand.pointer.set(None);
            }
        })
        .on_event_stop(listener::PointerWheel, move |_, wheel| {
            let factor = wheel_factor(wheel.scroll_delta(None, None).y);
            hand.zoom(factor, wheel.state.logical_point(), hand.frame(id));
        })
        .on_event_stop(listener::PinchGesture, move |_, pinch| {
            if let PointerGesture::Pinch(more) = pinch.gesture {
                let factor = 1.0 / (1.0 + f64::from(more)).max(0.1);
                hand.zoom(factor, pinch.state.logical_point(), hand.frame(id));
            }
        })
        .on_event(listener::KeyDown, move |_, press| {
            if hand.key(&press.key, press.modifiers) {
                EventPropagation::Stop
            } else {
                EventPropagation::Continue
            }
        });
    let empty = Label::new(move || app.t(texts::G_EMPTY)).style(move |s| {
        s.color(app.colours().muted).max_width(420.0).text_wrap().text_align(Alignment::Center)
    });
    let empty = Stack::new().children(empty).style(move |s| {
        let some = app.graph.graph.with(|graph| !graph.nodes.is_empty());
        s.absolute()
            .inset(0.0)
            .items_center()
            .justify_center()
            .padding_horiz(32.0)
            .pointer_events_none()
            .apply_if(some, |s| s.hide())
    });
    Stack::new().children((canvas, empty)).style(|s| s.size_full())
}

// What is drawn

#[derive(Clone, Copy)]
struct Look {
    selected: Option<Selected>,
    from: Option<usize>,
    over: Option<usize>,
}

/// Which font a text has. Names look like the texts of the window, numbers like the code.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Face {
    Name,
    Number,
}

/// The texts that were drawn before. Making the letters again takes long.
#[derive(Default)]
struct Letters {
    /// By font, size in half pixels, and colour.
    all: HashMap<(Face, u32, u32), HashMap<String, TextLayout>>,
}

impl Letters {
    /// More than this is left over from zooming.
    const KEPT: usize = 4000;

    fn tidy(&mut self) {
        if self.all.values().map(HashMap::len).sum::<usize>() > Self::KEPT {
            self.all.clear();
        }
    }

    fn text(&mut self, text: &str, face: Face, halves: u32, colour: Color) -> &TextLayout {
        let same = self.all.entry((face, halves, colour.to_rgba8().to_u32())).or_default();
        if !same.contains_key(text) {
            let mono = [FamilyOwned::Name(CODE_FONT.into()), FamilyOwned::Monospace];
            let look = Attrs::new().color(colour).font_size(halves as f32 / 2.0);
            let look = if face == Face::Number { look.family(&mono) } else { look };
            let mut layout = TextLayout::new();
            layout.set_text(text, AttrsList::new(look), None);
            same.insert(text.into(), layout);
        }
        &same[text]
    }
}

/// Where a text is, from a point on its baseline.
#[derive(Clone, Copy)]
enum Side {
    Middle,
    Right,
    Left,
}

struct Pen<'a, 'b> {
    cx: &'a mut PaintCx<'b>,
    letters: &'a mut Letters,
    frame: Frame,
    c: &'static Palette,
}

impl Pen<'_, '_> {
    /// Lines keep their width when the view is larger, and get thinner when it is smaller.
    fn thin(&self, width: f64, most: f64) -> f64 {
        (width * self.frame.scale().clamp(0.4, most)).max(1.0)
    }

    fn stroke(&mut self, path: &BezPath, colour: Color, width: f64) {
        let path = self.frame.affine() * path;
        let seen = self.frame.size.to_rect().inflate(width, width);
        if path.control_box().overlaps(seen) {
            self.cx.stroke(&path, colour, &Stroke::new(width));
        }
    }

    fn edges(
        &mut self,
        shapes: &[Shape],
        states: Option<&[Option<EdgeState>]>,
        selected: Option<Selected>,
    ) {
        let c = self.c;
        for (i, shape) in shapes.iter().enumerate() {
            let on = selected == Some(Selected::Edge(i));
            let (colour, width) = match states.and_then(|states| *states.get(i)?) {
                Some(EdgeState::Tree) => (c.primary, self.thin(3.0, 4.0 / 3.0)),
                Some(EdgeState::Active) => (c.foreground, self.thin(3.5, 1.0)),
                Some(EdgeState::Skipped) => (c.skipped, self.thin(2.0, 1.0)),
                None if on && states.is_none() => (c.primary, self.thin(3.0, 1.0)),
                None => (c.muted, self.thin(2.0, 1.0)),
            };
            let path = path(shape);
            if on && states.is_some() {
                self.stroke(&path, c.selection, width + 6.0);
            }
            self.stroke(&path, colour, width);
            if let Some([tip, a, b]) = shape.arrow {
                let mut arrow = BezPath::new();
                arrow.move_to(tip);
                arrow.line_to(a);
                arrow.line_to(b);
                arrow.close_path();
                let arrow = self.frame.affine() * arrow;
                if arrow.control_box().overlaps(self.frame.size.to_rect()) {
                    self.cx.fill(&arrow, colour, 0.0);
                }
            }
        }
    }

    fn edge_weights(&mut self, graph: &Graph, shapes: &[Shape]) {
        for (shape, edge) in shapes.iter().zip(&graph.edges) {
            if let Some(weight) = &edge.weight {
                let (x, y) = shape.label;
                let at = Point::new(x, y + 13.0 * 0.35);
                self.number(weight, 13.0, at, Side::Middle, self.c.foreground);
            }
        }
    }

    fn nodes(&mut self, graph: &Graph, states: Option<&[Option<NodeState>]>, look: Look) {
        let c = self.c;
        let affine = self.frame.affine();
        let scale = self.frame.scale();
        let seen = self.frame.size.to_rect().inflate(RADIUS * scale + 8.0, RADIUS * scale + 8.0);
        for (i, node) in graph.nodes.iter().enumerate() {
            let middle = affine * Point::new(node.x, node.y);
            if !seen.contains(middle) {
                continue;
            }
            let on = look.selected == Some(Selected::Node(i)) || look.from == Some(i);
            let (mut inside, mut outline, mut text) = (c.background, c.muted, c.foreground);
            let mut width = 2.0;
            if let Some(states) = states {
                (inside, outline, text) = match states.get(i).copied().flatten() {
                    Some(NodeState::Done) => (c.success, c.success, c.on_success),
                    Some(NodeState::Active) => (c.primary, c.primary, c.on_primary),
                    Some(NodeState::Waiting) => (c.bar, c.warning, c.foreground),
                    Some(NodeState::Cut) => (c.cut, c.danger, c.foreground),
                    None => (inside, outline, text),
                };
                if on {
                    // The outline already says something.
                    let ring = Circle::new(middle, (RADIUS + 4.0) * scale);
                    self.cx.fill(&ring, c.foreground, 0.0);
                    let gap = Circle::new(middle, ring.radius - self.thin(2.0, 1.0));
                    self.cx.fill(&gap, c.background, 0.0);
                }
            } else {
                let own = node.colour.unwrap_or(0);
                (inside, outline) = (c.node_fill(own), c.node_colour(own));
                if on {
                    (outline, width) = (c.primary, 3.0);
                } else if look.over == Some(i) {
                    width = 3.0;
                }
                if look.over == Some(i) && own == 0 {
                    inside = c.node_hover;
                }
            }
            // Two discs, because a stroke has only whole pixels.
            let width = self.thin(width, 1.25);
            let radius = RADIUS * scale;
            self.cx.fill(&Circle::new(middle, radius + width / 2.0), outline, 0.0);
            self.cx.fill(&Circle::new(middle, radius - width / 2.0), inside, 0.0);
            let size = shapes::name_size(&node.name);
            let at = Point::new(node.x, node.y + size * 0.35);
            self.text(&node.name, Face::Name, size, at, Side::Middle, text, None);
        }
    }

    /// The weights beside the nodes, and what an algorithm writes under them.
    fn node_texts(&mut self, graph: &Graph, tags: Option<&[String]>) {
        for (node, spot) in graph.nodes.iter().zip(shapes::weight_spots(graph)) {
            if let (Some(spot), Some(weight)) = (spot, &node.weight) {
                let at = Point::new(node.x + spot.x, node.y + spot.y);
                let side = if spot.from_left { Side::Right } else { Side::Left };
                self.number(weight, 12.0, at, side, self.c.muted);
            }
        }
        for (node, tag) in graph.nodes.iter().zip(tags.unwrap_or_default()) {
            if !tag.is_empty() {
                let at = Point::new(node.x, node.y + RADIUS + 15.0);
                self.number(tag, 12.0, at, Side::Middle, self.c.primary);
            }
        }
    }

    /// With the background behind it, so that no line goes through it.
    fn number(&mut self, text: &str, size: f64, at: Point, side: Side, colour: Color) {
        self.text(text, Face::Number, size, at, side, colour, Some(self.c.background));
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        text: &str,
        face: Face,
        size: f64,
        at: Point,
        side: Side,
        colour: Color,
        behind: Option<Color>,
    ) {
        /// Smaller than this, nobody can read it.
        const TINY: f64 = 4.0;
        let at = self.frame.affine() * at;
        let size = size * self.frame.scale();
        let seen = self.frame.size.to_rect().inflate(size * 8.0, size * 2.0);
        if size < TINY || !seen.contains(at) {
            return;
        }
        let layout = self.letters.text(text, face, (size * 2.0).round() as u32, colour);
        let width = layout.size().width;
        let left = match side {
            Side::Middle => at.x - width / 2.0,
            Side::Right => at.x,
            Side::Left => at.x - width,
        };
        if let Some(behind) = behind {
            let place = Rect::new(left, at.y - size * 0.75, left + width, at.y + size * 0.05);
            self.cx.fill(&place.inflate(size * 0.15, size * 0.12), behind, 0.0);
        }
        let baseline = layout.visual_line_metrics(0).map_or(size, |line| line.baseline.into());
        layout.draw(self.cx, Point::new(left, at.y - baseline));
    }
}

#[cfg(test)]
mod tests {
    use rustblock_core::graph::Edge;

    use super::*;

    fn close(a: Point, b: Point) {
        assert!(a.distance(b) < 1e-6, "{a:?} {b:?}");
    }

    fn graph(edges: &[(usize, usize)]) -> Graph {
        let nodes = vec![Node::new("1", 0.0, 0.0), Node::new("2", 100.0, 0.0)];
        let edges = edges.iter().map(|(u, v)| Edge { u: *u, v: *v, weight: None }).collect();
        Graph { directed: false, nodes, edges }
    }

    #[test]
    fn the_view_is_as_large_as_fits_and_in_the_middle() {
        let area = Area { x: -10.0, y: 20.0, width: 100.0, height: 50.0 };
        let frame = Frame { area, size: Size::new(400.0, 400.0) };
        assert_eq!(frame.scale(), 4.0);
        close(frame.affine() * Point::new(40.0, 45.0), Point::new(200.0, 200.0));
        close(frame.affine() * Point::new(-10.0, 20.0), Point::new(0.0, 100.0));
        let place = Point::new(13.0, 77.0);
        close(frame.affine() * frame.graph_point(place), place);
        // Not laid out yet, nothing is divided by zero.
        let none = Frame { area, size: Size::ZERO };
        assert!(none.graph_point(Point::ZERO).is_finite());
    }

    #[test]
    fn zooming_leaves_the_point_where_it_is_and_has_limits() {
        let area = Area { x: 0.0, y: 0.0, width: 400.0, height: 200.0 };
        let size = Size::new(800.0, 600.0);
        let (before, place) = (Frame { area, size }, Point::new(610.0, 170.0));
        let around = before.graph_point(place);
        for factor in [0.8, 1.25, 0.001, 1000.0] {
            let after = zoomed(area, factor, around);
            close(Frame { area: after, size }.graph_point(place), around);
            assert!((NEAREST..=FARTHEST).contains(&after.width));
            assert!((after.width / after.height - 2.0).abs() < 1e-9);
        }
        assert_eq!(zoomed(area, 0.001, around).width, NEAREST);
        assert_eq!(zoomed(area, 1000.0, around).width, FARTHEST);
    }

    #[test]
    fn the_wheel_zooms_evenly_and_never_jumps() {
        assert!(wheel_factor(40.0) > 1.0);
        assert!((wheel_factor(40.0) * wheel_factor(-40.0) - 1.0).abs() < 1e-9);
        assert_eq!(wheel_factor(10_000.0), wheel_factor(TURN));
        assert_eq!(wheel_factor(0.0), 1.0);
    }

    #[test]
    fn the_nearest_node_is_hit() {
        let graph = graph(&[]);
        assert_eq!(node_at(&graph, Point::new(0.0, 25.9)), Some(0));
        assert_eq!(node_at(&graph, Point::new(0.0, 26.1)), None);
        assert_eq!(node_at(&graph, Point::new(80.0, 5.0)), Some(1));
        let mut near = graph.clone();
        near.nodes[1].x = 20.0;
        assert_eq!(node_at(&near, Point::new(11.0, 0.0)), Some(1));
        assert_eq!(node_at(&near, Point::new(9.0, 0.0)), Some(0));
    }

    #[test]
    fn edges_are_hit_beside_them_also_when_they_bend() {
        let one = graph(&[(0, 1)]);
        assert_eq!(edge_at(&one, Point::new(50.0, 7.9)), Some(0));
        assert_eq!(edge_at(&one, Point::new(50.0, 8.1)), None);
        // Two bow apart, so there is nothing between them.
        let two = graph(&[(0, 1), (0, 1)]);
        let labels: Vec<_> = shapes::edge_shapes(&two).iter().map(|shape| shape.label).collect();
        assert_eq!(edge_at(&two, Point::new(50.0, 0.0)), None);
        for (i, label) in labels.iter().enumerate() {
            assert_eq!(edge_at(&two, Point::from(*label)), Some(i));
        }
        let loops = graph(&[(0, 0)]);
        let top = shapes::edge_shapes(&loops)[0].label;
        assert_eq!(edge_at(&loops, Point::from(top)), Some(0));
        // The middle of the loop is far from its line.
        assert_eq!(edge_at(&loops, Point::new(0.0, -100.0)), None);
    }

    #[test]
    fn a_loop_is_drawn_with_curves_that_every_renderer_knows() {
        let shape = &shapes::edge_shapes(&graph(&[(0, 0)]))[0];
        let Curve::Cubic(a, b, end) = shape.curve else { panic!("a loop") };
        let cubic = CubicBez::new(shape.from, a, b, end);
        let path = path(shape);
        assert!(!path.elements().iter().any(|e| matches!(e, floem::kurbo::PathEl::CurveTo(..))));
        for part in path.segments() {
            use floem::kurbo::ParamCurve;
            assert!(cubic.nearest(part.eval(0.5), 0.01).distance_sq < 0.05);
        }
    }
}
