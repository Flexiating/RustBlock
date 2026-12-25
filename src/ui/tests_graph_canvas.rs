//! Draws in the graph editor with the pointer and the keys, without a screen.

use std::time::Duration;

use floem::kurbo::Point;
use floem::prelude::*;
use rustblock_core::graph::algorithms::Algorithm;
use rustblock_core::graph::keep::Layout;
use rustblock_core::graph::{Edge, Graph, Node};

use super::graph_canvas::{fit, window_point, zoom};
use super::tests::{MAIN, Page};
use crate::graph::{GraphTab, Selected, Tool};

const NONE: Modifiers = Modifiers::empty();

/// Three nodes that stay where they are, and an edge from the first to the second.
fn page() -> (Page, GraphTab) {
    let mut page = Page::new();
    let tab = page.app.graph;
    page.app.show_graph();
    page.step();
    tab.set_layout(Layout::Fixed);
    let nodes = [("1", 0.0, 0.0), ("2", 200.0, 0.0), ("3", 100.0, 150.0)];
    tab.graph.set(Graph {
        directed: false,
        nodes: nodes.into_iter().map(|(name, x, y)| Node::new(name, x, y)).collect(),
        edges: vec![Edge { u: 0, v: 1, weight: None }],
    });
    page.step();
    (page, tab)
}

impl Page {
    /// Presses at the first place in the graph, goes to the others and lets go.
    fn draw(&mut self, places: &[(f64, f64)]) {
        // Together with the last click, this would be a double click.
        self.window.advance_clock(Duration::from_secs(1));
        let places: Vec<_> = places.iter().map(|place| self.at_graph(*place)).collect();
        self.window.pointer_down(places[0].x, places[0].y);
        self.step();
        for place in &places[1..] {
            self.window.pointer_move(place.x, place.y);
            self.step();
        }
        let last = places[places.len() - 1];
        self.window.pointer_up(last.x, last.y);
        self.step();
    }

    fn at_graph(&self, (x, y): (f64, f64)) -> Point {
        window_point(self.app, Point::new(x, y))
    }

    fn letter(&mut self, letter: &str) {
        self.window.key_press(Key::Character(letter.into()), Code::Unidentified, NONE);
        self.step();
    }
}

fn place(tab: GraphTab, node: usize) -> (f64, f64) {
    tab.graph.with_untracked(|graph| (graph.nodes[node].x, graph.nodes[node].y))
}

fn counts(tab: GraphTab) -> (usize, usize) {
    tab.graph.with_untracked(|graph| (graph.nodes.len(), graph.edges.len()))
}

fn near(a: (f64, f64), b: (f64, f64)) {
    assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.01, "{a:?} {b:?}");
}

#[test]
fn a_click_selects_and_a_drag_moves_with_one_step_to_undo() {
    let (mut page, tab) = page();
    page.draw(&[(1.0, 1.0)]);
    assert_eq!(tab.selected.get_untracked(), Some(Selected::Node(0)));
    assert!(!tab.can_undo(), "nothing was changed");
    page.draw(&[(100.0, 2.0)]);
    assert_eq!(tab.selected.get_untracked(), Some(Selected::Edge(0)));

    page.draw(&[(105.0, 150.0), (155.0, 120.0), (305.0, 60.0)]);
    // From where it was taken, and the view did not move meanwhile.
    near(place(tab, 2), (300.0, 60.0));
    assert_eq!(tab.selected.get_untracked(), Some(Selected::Node(2)));
    assert!(tab.view.get_untracked().is_none());
    tab.undo();
    near(place(tab, 2), (100.0, 150.0));
    assert!(!tab.can_undo());

    page.draw(&[(200.0, 100.0)]);
    assert_eq!(tab.selected.get_untracked(), None);
}

#[test]
fn the_background_moves_the_view_and_a_double_click_adds_a_node() {
    let (mut page, tab) = page();
    let one = page.at_graph((0.0, 0.0));
    page.draw(&[(200.0, 100.0), (150.0, 120.0), (100.0, 60.0)]);
    assert!(tab.view.get_untracked().is_some());
    let by = page.at_graph((0.0, 0.0)) - one;
    assert!(by.x < -50.0 && by.y < -20.0, "{by:?}");
    assert!(!tab.can_undo());

    let at = page.at_graph((220.0, 100.0));
    page.window.advance_clock(Duration::from_secs(1));
    page.window.double_click(at.x, at.y);
    page.step();
    assert_eq!(counts(tab), (4, 1));
    near(place(tab, 3), (220.0, 100.0));
    assert_eq!(tab.selected.get_untracked(), Some(Selected::Node(3)));
}

#[test]
fn places_nodes_one_after_another_in_a_view_that_stays() {
    let (mut page, tab) = page();
    page.letter("n");
    assert_eq!(tab.tool.get_untracked(), Tool::Node);
    let next = page.at_graph((250.0, 170.0));
    page.draw(&[(-20.0, 120.0)]);
    assert_eq!(page.at_graph((250.0, 170.0)), next);
    page.draw(&[(250.0, 170.0)]);
    assert_eq!(counts(tab), (5, 1));
    near(place(tab, 4), (250.0, 170.0));
    // On a node it adds none.
    page.draw(&[(0.0, 0.0)]);
    assert_eq!(counts(tab), (5, 1));
    assert_eq!(tab.selected.get_untracked(), Some(Selected::Node(0)));
}

#[test]
fn connects_by_dragging_and_by_two_clicks() {
    let (mut page, tab) = page();
    let last = || {
        tab.graph.with_untracked(|graph| graph.edges.last().map(|edge| (edge.u, edge.v))).unwrap()
    };
    page.letter("e");
    page.draw(&[(200.0, 0.0), (150.0, 80.0), (100.0, 150.0)]);
    assert_eq!((counts(tab), last()), ((3, 2), (1, 2)));
    assert_eq!(tab.from.get_untracked(), None);
    assert_eq!(tab.selected.get_untracked(), Some(Selected::Edge(1)));

    page.draw(&[(100.0, 150.0)]);
    assert_eq!(tab.from.get_untracked(), Some(2));
    page.draw(&[(0.0, 0.0)]);
    assert_eq!((counts(tab), last()), ((3, 3), (2, 0)));
    // To itself, by two clicks on it, or by going out of it and back.
    page.draw(&[(0.0, 0.0)]);
    page.draw(&[(0.0, 0.0)]);
    assert_eq!((counts(tab), last()), ((3, 4), (0, 0)));
    page.draw(&[(200.0, 0.0), (200.0, 60.0), (200.0, 0.0)]);
    assert_eq!((counts(tab), last()), ((3, 5), (1, 1)));

    // Into nothing, and given up.
    page.draw(&[(200.0, 0.0), (200.0, 80.0)]);
    assert_eq!((counts(tab), tab.from.get_untracked()), ((3, 5), None));
    page.draw(&[(200.0, 0.0)]);
    page.key(NamedKey::Escape, NONE);
    assert_eq!(tab.from.get_untracked(), None);
    assert!(tab.selected.get_untracked().is_some(), "only one thing for each press");
    page.key(NamedKey::Escape, NONE);
    assert_eq!(tab.selected.get_untracked(), None);
}

#[test]
fn a_stroke_of_the_brush_is_one_step_to_undo() {
    let (mut page, tab) = page();
    let colours =
        || tab.graph.with_untracked(|g| g.nodes.iter().map(|n| n.colour).collect::<Vec<_>>());
    page.letter("c");
    tab.brush.set(3);
    page.draw(&[(0.0, 0.0), (0.0, 2.0), (100.0, 80.0), (200.0, 0.0)]);
    assert_eq!(colours(), [Some(3), Some(3), None]);
    // The same colour again takes it away.
    page.draw(&[(0.0, 0.0)]);
    assert_eq!(colours(), [None, Some(3), None]);
    tab.undo();
    tab.undo();
    assert_eq!(colours(), [None, None, None]);
    assert!(!tab.can_undo());
    // Taking away what is not there is no change.
    tab.brush.set(0);
    page.draw(&[(0.0, 0.0)]);
    assert!(!tab.can_undo());
}

#[test]
fn erases_what_is_clicked_and_deletes_what_is_selected() {
    let (mut page, tab) = page();
    page.letter("x");
    page.draw(&[(100.0, 3.0)]);
    assert_eq!(counts(tab), (3, 0));
    page.draw(&[(100.0, 80.0)]);
    assert_eq!(counts(tab), (3, 0));
    page.draw(&[(100.0, 150.0)]);
    assert_eq!(counts(tab), (2, 0));
    page.command("z");
    page.command("z");
    assert_eq!(counts(tab), (3, 1));
    page.window.key_press(Key::Character("Z".into()), Code::Unidentified, MAIN | Modifiers::SHIFT);
    page.step();
    assert_eq!(counts(tab), (3, 0));
    page.command("y");
    assert_eq!(counts(tab), (2, 0));
    page.command("z");

    page.letter("V");
    page.draw(&[(100.0, 150.0)]);
    page.key(NamedKey::Delete, NONE);
    assert_eq!(counts(tab), (2, 0));
    // Nothing is selected now.
    page.key(NamedKey::Backspace, NONE);
    assert_eq!(counts(tab), (2, 0));
}

#[test]
fn the_wheel_and_the_buttons_zoom() {
    let (mut page, tab) = page();
    let at = page.at_graph((200.0, 0.0));
    page.window.scroll_up(at.x, at.y, 60.0);
    page.step();
    let view = tab.view.get_untracked().unwrap();
    assert!(view.width < 420.0);
    let now = page.at_graph((200.0, 0.0));
    assert!(now.distance(at) < 0.01, "{now:?} {at:?}");

    zoom(page.app, 0.5);
    let nearer = tab.view.get_untracked().unwrap();
    assert!((nearer.width - view.width / 2.0).abs() < 1e-9);
    assert!((nearer.x + nearer.width / 2.0 - view.x - view.width / 2.0).abs() < 1e-9);
    fit(page.app);
    assert!(tab.view.get_untracked().is_none());
}

#[test]
fn keys_play_an_algorithm_and_others_go_on_to_the_window() {
    let (mut page, tab) = page();
    page.key(NamedKey::ArrowRight, NONE);
    page.letter(" ");
    assert!(!tab.playing.get_untracked());
    tab.set_algorithm(Some(Algorithm::Bfs));
    page.key(NamedKey::ArrowRight, NONE);
    page.key(NamedKey::ArrowRight, NONE);
    page.key(NamedKey::ArrowLeft, NONE);
    assert_eq!(tab.step.get_untracked(), 1);
    page.letter(" ");
    assert!(tab.playing.get_untracked());
    page.letter(" ");
    assert!(!tab.playing.get_untracked());

    page.command("w");
    assert!(!tab.open.get_untracked());
}

#[test]
fn a_name_that_is_typed_does_not_choose_a_tool() {
    let (mut page, tab) = page();
    tab.canvas.get_untracked().unwrap().clear_focus();
    page.step();
    page.letter("x");
    assert_eq!(tab.tool.get_untracked(), Tool::Move);
    // A click gives the keyboard back.
    page.draw(&[(200.0, 100.0)]);
    page.letter("x");
    assert_eq!(tab.tool.get_untracked(), Tool::Erase);
}

#[test]
fn an_empty_drawing_can_be_begun_by_a_click() {
    let (mut page, tab) = page();
    tab.clear();
    page.letter("n");
    page.draw(&[(0.0, 0.0)]);
    assert_eq!(counts(tab), (1, 0));
    near(place(tab, 0), (0.0, 0.0));
}
