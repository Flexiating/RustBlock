//! The state of the graph editor: its tab, history, texts, links and player.

use std::time::Duration;

use floem::Clipboard;
use floem::prelude::*;
use rustblock_core::graph::algorithms::{Algorithm, Fault};
use rustblock_core::graph::keep::Layout;
use rustblock_core::graph::layout::{COLD, force_step};
use rustblock_core::graph::list::{Problem, WeightIssue};
use rustblock_core::graph::random::Kind;
use rustblock_core::graph::{Graph, MAX_EDGES, MAX_NODES, link};
use rustblock_core::samples::{Sample, Samples};
use rustblock_core::session::Store;

use super::tests::{MAIN, Page, TOP, read};
use super::toolbar;
use crate::app::{App, Overlay};
use crate::commands::{Command, can};
use crate::graph::{GraphTab, Selected, Tool, fault_text};
use crate::tab::Tab;
use crate::texts;

const FIRST: &str = "6 8\n1 2 4\n1 3 2\n3 2 1\n2 4 5\n3 4 8\n4 5 3\n4 6 6\n5 6 1";
const NONE: Modifiers = Modifiers::empty();

fn opened() -> (Page, GraphTab) {
    let mut page = Page::new();
    page.app.run(Command::GraphEditor);
    page.step();
    let graph = page.app.graph;
    (page, graph)
}

fn drawing(graph: GraphTab) -> Graph {
    graph.graph.get_untracked()
}

fn text(graph: GraphTab) -> String {
    graph.text.get_untracked()
}

fn sizes(graph: GraphTab) -> (usize, usize) {
    graph.graph.with_untracked(|graph| (graph.nodes.len(), graph.edges.len()))
}

fn at(graph: GraphTab, name: &str) -> usize {
    graph.graph.with_untracked(|graph| graph.find(name)).unwrap()
}

fn can_undo(graph: GraphTab) -> bool {
    Effect::untrack(|| graph.can_undo())
}

fn can_redo(graph: GraphTab) -> bool {
    Effect::untrack(|| graph.can_redo())
}

fn pass(page: &mut Page, milliseconds: u64) {
    page.window.advance_clock(Duration::from_millis(milliseconds));
    page.step();
}

/// Until the nodes rest, with a limit.
#[track_caller]
fn rest(page: &mut Page) {
    for _ in 0..100 {
        if !page.app.graph.is_moving() {
            return;
        }
        pass(page, 100);
    }
    panic!("the nodes go on moving");
}

/// How often the drawing changes in a second.
fn changes(page: &mut Page) -> usize {
    let graph = page.app.graph.graph;
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = count.clone();
    Effect::new(move |_| {
        graph.track();
        seen.set(seen.get() + 1);
    });
    pass(page, 1000);
    count.get() - 1
}

/// Whether `text` is what was said last, whatever is in its blanks.
fn said(app: App, text: texts::Text, bad: bool) -> bool {
    let first = app.t(text).split("{}").next().unwrap().to_string();
    app.graph.said.with_untracked(|said| {
        said.as_ref().is_some_and(|said| said.bad == bad && said.text.starts_with(&first))
    })
}

fn texts_of(tab: &Tab) -> Vec<String> {
    tab.tests.list.get_untracked().into_iter().map(|test| test.sample().input).collect()
}

fn in_front(page: &Page) -> bool {
    Effect::untrack(|| page.app.graph_in_front())
}

fn restarted(page: Page) -> Page {
    assert!(page.app.may_leave());
    let files = page.app.tabs.with_untracked(Vec::len);
    let Page { window, home, .. } = page;
    drop(window);
    // A program that another test starts can hold the lock of the closed window for a moment. Then
    // the store is another one, without the files.
    let store = (0..200).find_map(|_| {
        let store = Store::open(&home.path().join("data")).ok();
        let store = store.filter(|store| store.load().tabs.len() == files);
        if store.is_none() {
            std::thread::sleep(Duration::from_millis(10));
        }
        store
    });
    Page::from(home, store)
}

// The layout

#[test]
fn the_first_opening_shows_a_settled_sample() {
    let (mut page, graph) = opened();
    assert!(in_front(&page));
    assert_eq!(sizes(graph), (6, 8));
    assert_eq!(text(graph), FIRST);
    assert!(graph.header.get_untracked());
    assert!(graph.issues.with_untracked(Vec::is_empty));
    assert!(!graph.is_moving() && !can_undo(graph) && !can_redo(graph));
    assert!(force_step(&mut drawing(graph), COLD, None) < 1.0);
    assert_eq!(changes(&mut page), 0);
    let kept = page.home.path().join("data/graph.json");
    assert!(!kept.exists(), "nobody drew anything yet");
}

#[test]
fn the_nodes_come_to_rest_and_stay_there() {
    let (mut page, graph) = opened();
    let before = drawing(graph);
    graph.set_layout(Layout::Springs);
    graph.add_edge(0, 5);
    assert!(graph.is_moving());
    pass(&mut page, 100);
    assert_ne!(drawing(graph).nodes, before.nodes);
    rest(&mut page);
    assert_eq!(changes(&mut page), 0);

    // Nothing pulls at one node or at none.
    for list in ["1 0\n1", "0 0"] {
        graph.type_text(list.into());
        rest(&mut page);
        assert_eq!(changes(&mut page), 0, "{list}");
        graph.set_layout(Layout::Springs);
        rest(&mut page);
        assert_eq!(changes(&mut page), 0, "{list}");
    }
}

#[test]
fn a_held_node_moves_the_others_until_it_is_dropped() {
    let (mut page, graph) = opened();
    graph.grab(0);
    graph.drag(0, 400.0, 300.0);
    pass(&mut page, 3000);
    let place = |graph: GraphTab| drawing(graph).nodes.iter().map(|n| (n.x, n.y)).next().unwrap();
    assert_eq!(place(graph), (400.0, 300.0));
    graph.drop_node();
    graph.set_layout(Layout::Springs);
    rest(&mut page);
    assert_ne!(place(graph), (400.0, 300.0));
}

#[test]
fn a_tree_and_a_fixed_drawing_do_not_move_by_themselves() {
    let (mut page, graph) = opened();
    graph.set_layout(Layout::Tree);
    assert!(!graph.is_moving());
    let tree = drawing(graph);
    assert_eq!(tree.nodes[0].y, 0.0);
    // Another edge gives other layers.
    graph.add_edge(0, 5);
    assert_ne!(drawing(graph).nodes, tree.nodes);
    // A new node stays where it was put, until something else changes.
    let new = graph.add_node(700.0, 700.0).unwrap();
    assert_eq!(drawing(graph).nodes[new].x, 700.0);
    graph.remove(Selected::Edge(0));
    assert_ne!(drawing(graph).nodes[new].x, 700.0);

    graph.set_layout(Layout::Fixed);
    let fixed = drawing(graph);
    graph.add_edge(0, 1);
    graph.remove(Selected::Edge(0));
    assert_eq!(drawing(graph).nodes, fixed.nodes);
    assert_eq!(changes(&mut page), 0);

    // Choosing it stops what is moving.
    graph.set_layout(Layout::Springs);
    pass(&mut page, 100);
    graph.set_layout(Layout::Fixed);
    pass(&mut page, 100);
    assert!(!graph.is_moving());
}

#[test]
fn a_closed_tab_finishes_moving_at_once() {
    let (mut page, graph) = opened();
    graph.add_edge(0, 5);
    page.app.close_graph();
    pass(&mut page, 100);
    assert!(!graph.is_moving());
    assert_eq!(changes(&mut page), 0);
}

// History

#[test]
fn every_change_is_undone_and_done_again() {
    let (mut page, graph) = opened();
    let app = page.app;
    graph.set_layout(Layout::Fixed);
    type Change = Box<dyn Fn()>;
    let changes: [(&str, Change); 19] = [
        ("typing", Box::new(move || graph.type_text("2 1\n1 2".into()))),
        ("weights", Box::new(move || graph.type_weights("7 - 8".into()))),
        (
            "add a node",
            Box::new(move || {
                graph.add_node(5.0, 6.0);
            }),
        ),
        ("remove a node", Box::new(move || graph.remove(Selected::Node(2)))),
        ("add an edge", Box::new(move || graph.add_edge(1, 1))),
        ("remove an edge", Box::new(move || graph.remove(Selected::Edge(1)))),
        (
            "rename",
            Box::new(move || {
                graph.select(Some(Selected::Node(0)));
                assert!(graph.rename("a"));
            }),
        ),
        (
            "weigh a node",
            Box::new(move || {
                graph.select(Some(Selected::Node(1)));
                assert!(graph.weigh("5"));
            }),
        ),
        (
            "weigh an edge",
            Box::new(move || {
                graph.select(Some(Selected::Edge(0)));
                assert!(graph.weigh("50"));
            }),
        ),
        ("reverse", Box::new(move || graph.reverse(0))),
        ("directed", Box::new(move || graph.set_directed(true))),
        (
            "paint",
            Box::new(move || {
                graph.paint(0, 2, false);
                graph.paint(1, 2, true);
                graph.paint(2, 2, true);
            }),
        ),
        ("tree", Box::new(move || graph.set_layout(Layout::Tree))),
        (
            "drag",
            Box::new(move || {
                graph.grab(1);
                graph.drag(1, 50.0, 60.0);
                graph.drag(1, 70.0, 80.0);
                graph.drop_node();
            }),
        ),
        ("clear", Box::new(move || graph.clear())),
        ("random", Box::new(move || graph.make_random())),
        ("a test", Box::new(move || app.graph_from("3 2\n1 2\n2 3\n"))),
        ("a link", Box::new(move || app.type_graph(link::of(&Graph::default())))),
        (
            "a node in nothing",
            Box::new(move || {
                graph.add_node(0.0, 0.0);
            }),
        ),
    ];
    for (name, change) in changes {
        graph.paint(0, 5, false);
        pass(&mut page, 1100);
        let (before, old_text) = (drawing(graph), text(graph));
        change();
        page.step();
        let (after, new_text) = (drawing(graph), text(graph));
        assert_ne!(before, after, "{name}");
        assert!(!can_redo(graph), "{name}");
        graph.undo();
        assert_eq!(drawing(graph), before, "{name}");
        if name != "a test" {
            assert_eq!(text(graph), old_text, "{name}");
        }
        assert!(can_redo(graph));
        graph.redo();
        assert_eq!(drawing(graph), after, "{name}");
        assert_eq!(text(graph), new_text, "{name}");
        assert!(!can_redo(graph), "{name}");
        // The weights follow both ways.
        let weights = rustblock_core::graph::list::format_weights(&after);
        assert_eq!(graph.weights.get_untracked(), weights, "{name}");
        assert!(graph.issues.with_untracked(Vec::is_empty) && graph.weight_issue.get().is_none());
        pass(&mut page, 1100);
    }
}

#[test]
fn letters_that_follow_each_other_are_one_step() {
    let (mut page, graph) = opened();
    let start = drawing(graph);
    for end in ["2 1\n1", "2 1\n1 ", "2 1\n1 2"] {
        graph.type_text(end.into());
        pass(&mut page, 600);
    }
    pass(&mut page, 1100);
    graph.type_text("3 1\n1 2".into());
    graph.undo();
    assert_eq!(text(graph), "2 1\n1 2");
    graph.undo();
    assert_eq!(text(graph), FIRST);
    assert_eq!(drawing(graph), start);
    assert!(!can_undo(graph));
    // Typing right after undo is a new step, and right after another change too.
    graph.type_text("2 1\n1 2".into());
    graph.add_node(0.0, 0.0);
    graph.type_text("4 1\n1 2".into());
    graph.undo();
    assert_eq!(sizes(graph), (3, 1));
    graph.undo();
    assert_eq!(sizes(graph), (2, 1));
    graph.undo();
    assert_eq!(sizes(graph), (6, 8));
}

#[test]
fn undo_goes_a_hundred_steps_back() {
    let (_page, graph) = opened();
    graph.set_layout(Layout::Fixed);
    for i in 0..130 {
        graph.paint(0, 1 + i % 2, false);
    }
    let count = std::iter::from_fn(|| can_undo(graph).then(|| graph.undo())).count();
    assert_eq!(count, 100);
    let count = std::iter::from_fn(|| can_redo(graph).then(|| graph.redo())).count();
    assert_eq!(count, 100);
    graph.undo();
    graph.clear_colours();
    assert!(!can_redo(graph));
}

#[test]
fn moving_nodes_make_no_steps_and_undo_stops_them() {
    let (mut page, graph) = opened();
    let start = drawing(graph);
    graph.add_edge(0, 5);
    rest(&mut page);
    graph.undo();
    assert_eq!(drawing(graph), start);
    assert!(!can_undo(graph));
    graph.add_edge(0, 5);
    pass(&mut page, 200);
    assert!(graph.is_moving());
    graph.undo();
    let now = drawing(graph);
    pass(&mut page, 1000);
    assert_eq!(drawing(graph), now);
    assert!(!graph.is_moving());
}

#[test]
fn undo_ends_a_drag() {
    let (_page, graph) = opened();
    let start = drawing(graph);
    graph.grab(5);
    graph.drag(5, 900.0, 900.0);
    graph.undo();
    graph.drag(5, 800.0, 800.0);
    assert_eq!(drawing(graph), start);
}

#[test]
fn the_menu_and_the_buttons_undo_the_drawing_only_when_it_is_in_front() {
    let (mut page, graph) = opened();
    graph.add_node(0.0, 0.0);
    page.step();
    page.window.click(toolbar::place(Command::Undo), TOP + 19.0);
    page.step();
    assert_eq!(sizes(graph), (6, 8));
    page.window.click(toolbar::place(Command::Redo), TOP + 19.0);
    page.step();
    assert_eq!(sizes(graph), (7, 8));
    // A menu on a Mac runs its commands whatever `can` says.
    page.app.close_graph();
    page.app.run(Command::Undo);
    assert_eq!(sizes(graph), (7, 8));
    page.open("a.cpp", "");
    page.app.run(Command::GraphEditor);
    page.app.run(Command::NewFile);
    page.app.run(Command::Undo);
    assert_eq!(sizes(graph), (7, 8));
}

// The texts

#[test]
fn a_list_with_faults_keeps_its_good_lines() {
    let (_page, graph) = opened();
    let list = "3 5\n1 2\n1 2 3 4\nabcdefghijklm 2\n2 3";
    graph.type_text(list.into());
    assert_eq!(sizes(graph), (3, 2));
    assert_eq!(text(graph), list, "what was typed stays");
    let issues: Vec<_> =
        graph.issues.get_untracked().iter().map(|issue| (issue.line, issue.problem)).collect();
    let count = Problem::Count { wanted: 5, found: 2 };
    assert_eq!(issues, [(3, Problem::Tokens), (4, Problem::Name), (1, count)]);
    // A change by drawing writes it anew.
    graph.add_edge(0, 2);
    assert_eq!(text(graph), "3 3\n1 2\n2 3\n1 3");
    assert!(graph.issues.with_untracked(Vec::is_empty));
}

#[test]
fn the_first_line_comes_and_goes_with_its_tick() {
    let (mut page, graph) = opened();
    let plain = FIRST.split_once('\n').unwrap().1;
    graph.set_header(false);
    assert_eq!(text(graph), plain);
    assert!(!can_undo(graph), "the drawing is the same");
    graph.set_header(true);
    assert_eq!(text(graph), FIRST);
    assert!(!can_undo(graph));

    // Pasted with its first line, and ticked afterwards.
    graph.set_header(false);
    graph.type_text("4 2\n1 2\n2 3".into());
    assert_eq!(sizes(graph), (4, 3));
    pass(&mut page, 1100);
    graph.set_header(true);
    assert_eq!(sizes(graph), (4, 2));
    assert_eq!(text(graph), "4 2\n1 2\n2 3");
    // Again the same is nothing.
    graph.set_header(true);
    graph.undo();
    assert_eq!(sizes(graph), (4, 3));
    // Without a tick, a node alone has a line.
    graph.redo();
    graph.set_header(false);
    assert_eq!(text(graph), "4\n1 2\n2 3");
}

#[test]
fn a_graph_has_limits() {
    let (_page, graph) = opened();
    graph.set_layout(Layout::Fixed);
    graph.set_header(false);
    let nodes: Vec<_> = (1..=MAX_NODES + 5).map(|n| n.to_string()).collect();
    graph.type_text(nodes.join("\n"));
    assert_eq!(sizes(graph), (MAX_NODES, 0));
    assert_eq!(graph.issues.with_untracked(Vec::len), 5);
    graph.type_text(vec!["1 2"; MAX_EDGES + 1].join("\n"));
    assert_eq!(sizes(graph), (2, MAX_EDGES));
    assert_eq!(graph.issues.with_untracked(|all| all[0].problem), Problem::Edges);

    // By drawing, it is no change that could be undone.
    graph.undo();
    graph.type_text(vec!["1 2"; MAX_EDGES].join("\n"));
    graph.undo();
    graph.redo();
    graph.from.set(Some(0));
    graph.undo();
    graph.redo();
    let before = drawing(graph);
    graph.undo();
    graph.redo();
    graph.add_edge(0, 1);
    assert_eq!(drawing(graph), before);
    graph.undo();
    assert_eq!(sizes(graph), (6, 8), "adding nothing left no step");
    graph.set_header(false);
    graph.type_text(nodes[..MAX_NODES].join("\n"));
    assert!(graph.add_node(0.0, 0.0).is_none());
    graph.undo();
    assert_eq!(sizes(graph), (6, 8));
}

#[test]
fn weights_of_nodes_are_a_line() {
    let (_page, graph) = opened();
    assert!(!graph.weights_open.get_untracked());
    graph.type_weights("4 - x".into());
    assert_eq!(graph.weights.get_untracked(), "4 - x");
    let weights: Vec<_> = drawing(graph).nodes.into_iter().map(|node| node.weight).collect();
    assert_eq!(weights[..3], [Some("4".into()), None, Some("x".into())]);
    graph.type_weights("1 2 3 4 5 6 7".into());
    assert_eq!(graph.weight_issue.get_untracked(), Some(WeightIssue::Many { found: 7, wanted: 6 }));
    graph.show_weights(false);
    assert!(drawing(graph).nodes.iter().all(|node| node.weight.is_none()));
    assert!(graph.weight_issue.get_untracked().is_none());
    graph.undo();
    assert!(!graph.weights_open.get_untracked(), "typed in one go");
    graph.redo();
    graph.select(Some(Selected::Node(1)));
    graph.weigh("9");
    assert!(graph.weights_open.get_untracked());
    assert_eq!(graph.weights.get_untracked(), "- 9");
}

// What is selected, and places that are gone

#[test]
fn what_is_selected_goes_with_its_name() {
    let (mut page, graph) = opened();
    graph.select(Some(Selected::Node(at(graph, "3"))));
    let picked = graph.picked.get_untracked();
    graph.type_text("2 1\n3 5".into());
    assert_eq!(graph.selected.get_untracked(), Some(Selected::Node(0)));
    assert_eq!(graph.picked.get_untracked(), picked);
    graph.type_text("2 1\n4 5".into());
    assert_eq!(graph.selected.get_untracked(), None);
    assert!(graph.picked.get_untracked() > picked);

    graph.type_text("3 2\n1 2\n2 3".into());
    graph.select(Some(Selected::Edge(1)));
    graph.from.set(Some(2));
    graph.type_text("3 1\n1 2\n3".into());
    assert_eq!(graph.selected.get_untracked(), None, "that edge is gone");
    assert_eq!(graph.from.get_untracked(), Some(2));
    graph.type_text("2 1\n1 2".into());
    assert_eq!(graph.from.get_untracked(), None);

    // Renamed, the node goes behind the others, and the field keeps the keyboard.
    pass(&mut page, 1100);
    graph.select(Some(Selected::Node(0)));
    graph.from.set(Some(1));
    let picked = graph.picked.get_untracked();
    assert!(graph.rename("1") && graph.rename("10") && graph.rename("100"));
    assert!(!graph.rename("2") && !graph.rename("") && !graph.rename("a b"));
    assert!(!graph.rename("abcdefghijklm"));
    assert_eq!(graph.selected.get_untracked(), Some(Selected::Node(1)));
    assert_eq!(graph.from.get_untracked(), Some(0));
    assert_eq!(graph.picked.get_untracked(), picked);
    assert_eq!(text(graph), "2 1\n100 2");
    graph.undo();
    assert_eq!(text(graph), "2 1\n1 2", "one step");
}

#[test]
fn places_that_are_gone_change_nothing() {
    let (_page, graph) = opened();
    graph.set_algorithm(Some(Algorithm::Bfs));
    let before = drawing(graph);
    for gone in [Selected::Node(6), Selected::Edge(8), Selected::Node(usize::MAX)] {
        graph.remove(gone);
        graph.select(Some(gone));
        assert!(graph.weigh("5"));
        assert!(graph.rename("x"));
    }
    graph.paint(6, 1, false);
    graph.paint(6, 1, true);
    graph.reverse(8);
    graph.grab(6);
    graph.drag(6, 1.0, 1.0);
    graph.drop_node();
    graph.add_edge(0, 6);
    graph.add_edge(9, 0);
    graph.go(1000);
    assert_eq!(drawing(graph), before);
    assert!(!can_undo(graph));
}

#[test]
fn a_node_far_away_can_still_be_kept() {
    let (page, graph) = opened();
    graph.set_layout(Layout::Fixed);
    graph.grab(0);
    graph.drag(0, 1e9, -1e9);
    graph.drop_node();
    graph.add_node(-1e7, 0.0);
    graph.paint(1, 200, false);
    let now = drawing(graph);
    let page = restarted(page);
    page.app.run(Command::GraphEditor);
    assert_eq!(drawing(page.app.graph).nodes.len(), now.nodes.len());
}

// Links

#[test]
fn a_link_brings_the_same_graph_back() {
    let (mut page, graph) = opened();
    graph.set_layout(Layout::Fixed);
    graph.set_directed(true);
    graph.type_weights("1 2 ổ".into());
    graph.paint(2, 6, false);
    page.app.copy_graph_link();
    assert!(said(page.app, texts::G_COPIED, false));
    let copied = Clipboard::get_contents().unwrap();
    let same = link::decode(link::code_in(&copied).unwrap()).unwrap();
    graph.clear();
    page.app.type_graph(copied.clone());
    page.step();
    assert!(said(page.app, texts::G_OPENED, false));
    assert_eq!(drawing(graph), same);
    assert!(text(graph).starts_with("6 8\n1 2 4"));
    assert!(!graph.is_moving());
    graph.undo();
    assert_eq!(sizes(graph), (0, 0));

    // With the button, and into the middle of the list that is there.
    page.app.paste_graph_link();
    assert_eq!(drawing(graph), same);
    graph.clear();
    graph.type_text("2 1\n1 2".into());
    page.app.type_graph(format!("2 1\n1 2{copied}\n"));
    assert_eq!(drawing(graph), same);
    graph.undo();
    assert_eq!(sizes(graph), (2, 1));

    page.app.copy_graph_list();
    assert_eq!(Clipboard::get_contents().unwrap(), "2 1\n1 2");
    // Text that is no link.
    page.app.paste_graph_link();
    assert!(said(page.app, texts::G_BAD_LINK, true));
    pass(&mut page, 6100);
    assert!(graph.said.get_untracked().is_none());
}

#[test]
fn a_bad_link_changes_nothing() {
    let (mut page, graph) = opened();
    let good = link::of(&drawing(graph));
    let (page_of_site, code) = good.split_once("#g=").unwrap();
    let mut bad = vec![
        format!("{page_of_site}#g="),
        format!("{page_of_site}#g=#g={code}"),
        format!("{page_of_site}#g={}", "A".repeat(70_000)),
        format!("{page_of_site}#g=%F0%9F%98%80"),
        "#g=ổổổ".into(),
        "https://x/#g=\u{202e}\0".into(),
        format!("{good}😀"),
    ];
    // Cut at each place, and with one letter changed.
    bad.extend((0..code.len()).map(|at| format!("{page_of_site}#g={}", &code[..at])));
    for (at, with) in (0..code.len()).flat_map(|at| [(at, "!"), (at, "_"), (at, "A")]) {
        let mut code = code.to_string();
        code.replace_range(at..=at, with);
        bad.push(format!("{page_of_site}#g={code}"));
    }
    let before = drawing(graph);
    let mut refused = 0;
    for link in bad {
        page.app.type_graph(link.clone());
        if said(page.app, texts::G_BAD_LINK, true) {
            refused += 1;
            assert_eq!(drawing(graph), before, "{link}");
            assert_eq!(text(graph), FIRST);
            assert!(!can_undo(graph));
        } else {
            // One letter can give another good graph.
            assert!(said(page.app, texts::G_OPENED, false), "{link}");
            graph.undo();
            assert_eq!(drawing(graph), before, "{link}");
        }
    }
    assert!(refused > code.len(), "{refused}");
    page.step();
}

// Kept

#[test]
fn the_drawing_is_back_after_a_restart() {
    let (page, graph) = opened();
    graph.set_header(false);
    graph.set_layout(Layout::Fixed);
    graph.type_text("a b 5\nc".into());
    graph.type_weights("1".into());
    // At once, without waiting for the timer.
    let kept = page.home.path().join("data/graph.json");
    assert!(!kept.exists());
    let before = drawing(graph);
    let mut page = restarted(page);
    let graph = page.app.graph;
    assert!(!graph.open.get_untracked() && sizes(graph) == (0, 0), "nothing before it is opened");
    page.app.run(Command::GraphEditor);
    page.step();
    let names = |graph: &Graph| {
        graph.nodes.iter().map(|n| (n.name.clone(), n.weight.clone())).collect::<Vec<_>>()
    };
    assert_eq!(names(&drawing(graph)), names(&before));
    assert_eq!(drawing(graph).edges, before.edges);
    assert_eq!(text(graph), "c\na b 5");
    assert!(graph.weights_open.get_untracked() && !can_undo(graph));
    assert!(!graph.header.get_untracked());
    assert_eq!(graph.layout.get_untracked(), Layout::Fixed);

    // Closing the tab and opening it again changes nothing, and reads nothing.
    let now = drawing(graph);
    page.app.close_graph();
    std::fs::write(&kept, "").unwrap();
    page.app.run(Command::GraphEditor);
    page.step();
    assert_eq!(drawing(graph), now);
}

#[test]
#[cfg_attr(target_os = "macos", ignore = "the menus are at the top of the screen")]
fn a_drawing_opened_from_a_menu_is_kept_soon_after_a_change() {
    let mut page = Page::new();
    let kept = page.home.path().join("data/graph.json");
    // The last row of Tools.
    page.window.key_press(Key::Character("t".into()), Code::Unidentified, Modifiers::ALT);
    page.step();
    page.key(NamedKey::ArrowUp, NONE);
    page.key(NamedKey::Enter, NONE);
    assert!(in_front(&page));
    pass(&mut page, 2000);
    assert!(!kept.exists());
    let graph = page.app.graph;
    graph.paint(0, 1, false);
    pass(&mut page, 1100);
    let first = read(&kept);
    graph.set_header(false);
    pass(&mut page, 1100);
    assert_ne!(read(&kept), first);
}

#[test]
fn a_damaged_drawing_gives_the_sample() {
    for bad in ["", "{", "[]", r#"{"graph":"WzFd","header":true}"#, "\u{0}"] {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("data")).unwrap();
        std::fs::write(home.path().join("data/graph.json"), bad).unwrap();
        let mut page = Page::at(home);
        page.app.run(Command::GraphEditor);
        page.step();
        assert_eq!(text(page.app.graph), FIRST, "{bad}");
    }
}

#[test]
fn an_emptied_drawing_stays_empty() {
    let (page, graph) = opened();
    graph.clear();
    let page = restarted(page);
    page.app.run(Command::GraphEditor);
    assert_eq!(sizes(page.app.graph), (0, 0));
}

// Tabs

#[test]
fn it_opens_from_the_toolbar_and_the_start_page() {
    let mut page = Page::new();
    page.window.set_size(1366.0, 760.0);
    page.step();
    page.window.click(toolbar::place(Command::GraphEditor), TOP + 19.0);
    page.step();
    assert!(in_front(&page));
    // The cross is at the right end of its tab.
    let mut x = 700.0;
    while in_front(&page) && x > 200.0 {
        page.window.click(x, TOP + 38.0 + 15.0);
        page.step();
        x -= 6.0;
    }
    assert!(!page.app.graph.open.get_untracked());
    // It is the last of the big rows.
    let mut y = 740.0;
    while !in_front(&page) && y > 300.0 {
        page.window.click(780.0, y);
        page.step();
        y -= 10.0;
    }
    assert!(in_front(&page));
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 0);
    // The start page is gone: a click there does nothing any more.
    for y in (200..740).step_by(20) {
        page.window.click(1074.0, y.into());
        page.step();
    }
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 0);
}

#[test]
fn the_graph_hides_the_file_and_gives_it_back() {
    let (mut page, one) = Page::with("a.cpp", "int a;");
    let two = page.open("b.cpp", "int b;");
    page.app.activate(one.id);
    page.step();
    page.write("x");
    let written = one.text().to_string();
    page.app.run(Command::GraphEditor);
    page.step();
    assert!(in_front(&page));
    assert!(page.app.active_tab().is_none());
    // Nothing typed here goes to the file.
    page.write("zz");
    page.command("s");
    page.command("d");
    page.key(NamedKey::F9, NONE);
    assert_eq!(one.text().to_string(), written);
    assert!(one.dirty.get_untracked() && !page.app.jobs.is_busy());
    page.command("w");
    assert_eq!(page.app.active.get_untracked(), Some(one.id));
    assert!(!page.app.graph.open.get_untracked() && page.overlay().is_none());
    page.write("y");
    assert!(one.text().to_string().contains('y'));

    // The file it came from is closed meanwhile.
    page.app.run(Command::GraphEditor);
    page.app.activate(two.id);
    page.app.run(Command::GraphEditor);
    page.app.close(two.id);
    page.step();
    assert!(in_front(&page), "closing a file behind it changes nothing");
    page.app.close_graph();
    page.step();
    assert_eq!(page.app.active.get_untracked(), Some(one.id));

    // Closed while a file is in front, that stays.
    page.app.run(Command::GraphEditor);
    page.app.activate(one.id);
    page.app.close_graph();
    assert_eq!(page.app.active.get_untracked(), Some(one.id));
}

#[test]
fn closing_the_last_file_shows_the_graph_and_then_the_start_page() {
    let (mut page, tab) = Page::with("a.cpp", "");
    page.app.run(Command::GraphEditor);
    page.app.activate(tab.id);
    page.step();
    page.command("w");
    assert!(in_front(&page));
    page.command("w");
    assert!(!in_front(&page) && !page.app.graph.open.get_untracked());
    page.command("w");
    assert_eq!(page.app.active.get_untracked(), None);
}

#[test]
fn a_file_with_unsaved_work_asks_also_when_the_graph_is_in_front() {
    let (mut page, tab) = Page::with("a.cpp", "");
    page.write("x");
    page.app.run(Command::GraphEditor);
    page.app.close(tab.id);
    page.step();
    assert!(matches!(page.overlay(), Some(Overlay::Dialog(_))));
    page.key(NamedKey::Enter, NONE);
    assert!(in_front(&page) && page.app.tabs.with_untracked(Vec::is_empty));
}

#[test]
fn ctrl_tab_goes_through_the_files_and_the_graph() {
    let (mut page, one) = Page::with("a.cpp", "");
    let two = page.open("b.cpp", "");
    page.app.run(Command::GraphEditor);
    page.step();
    let back = Modifiers::CONTROL | Modifiers::SHIFT;
    let expected = [Some(one.id), Some(two.id), None, Some(one.id)];
    for wanted in expected {
        page.key(NamedKey::Tab, Modifiers::CONTROL);
        assert_eq!(page.app.active.get_untracked(), wanted);
    }
    for wanted in [None, Some(two.id), Some(one.id)] {
        page.key(NamedKey::Tab, back);
        assert_eq!(page.app.active.get_untracked(), wanted);
    }
    // Closed, it is left out.
    page.app.close_graph();
    page.key(NamedKey::Tab, back);
    assert_eq!(page.app.active.get_untracked(), Some(two.id));
}

#[test]
fn files_open_over_the_graph() {
    let (mut page, graph) = opened();
    page.command("n");
    assert!(page.app.active_tab().is_some() && graph.open.get_untracked());
    page.write("x");
    page.app.run(Command::GraphEditor);
    let tab = page.open("a.cpp", "");
    assert_eq!(page.app.active.get_untracked(), Some(tab.id));
    page.app.run(Command::GraphEditor);
    // The same file again.
    page.app.open(&tab.path.get_untracked().unwrap());
    assert_eq!(page.app.active.get_untracked(), Some(tab.id));
}

#[test]
fn the_next_session_begins_with_the_file_behind_the_graph() {
    let (mut page, _) = Page::with("a.cpp", "");
    let two = page.open("b.cpp", "");
    page.open("c.cpp", "");
    page.app.activate(two.id);
    page.app.run(Command::GraphEditor);
    page.step();
    let page = restarted(page);
    let name = Effect::untrack(|| page.app.name(&page.app.active_tab().unwrap()));
    assert_eq!(name, "b.cpp");
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 3);
}

#[test]
fn commands_know_that_the_graph_is_in_front() {
    use Command::*;
    let (mut page, graph) = opened();
    let app = page.app;
    let can = |command| Effect::untrack(|| can(app, command));
    for command in [Save, SaveAs, Cut, Copy, Paste, SelectAll, Find, Run, Build, Debug, Undo, Redo]
    {
        assert!(!can(command), "{command:?}");
    }
    assert!(!can(NextTab));
    for command in [CloseTab, NewFile, OpenFile, Panel, GraphEditor] {
        assert!(can(command), "{command:?}");
    }
    graph.add_node(0.0, 0.0);
    assert!(can(Undo) && !can(Redo));
    graph.undo();
    assert!(!can(Undo) && can(Redo));
    page.open("a.cpp", "");
    app.run(GraphEditor);
    assert!(can(NextTab) && can(PreviousTab));
    app.close_graph();
    assert!(can(Run) && can(Undo));
}

#[test]
fn the_graph_has_logs_of_its_own() {
    let (mut page, _) = Page::with("a.cpp", "");
    let app = page.app;
    let logs = app.logs.get_untracked();
    app.run(Command::GraphEditor);
    page.step();
    assert!(!app.graph.logs.get_untracked());
    page.key(NamedKey::F2, NONE);
    assert!(app.graph.logs.get_untracked());
    assert_eq!(app.logs.get_untracked(), logs);
    page.key(NamedKey::F2, NONE);
    page.command("w");
    page.key(NamedKey::F2, NONE);
    assert!(!app.graph.logs.get_untracked());
    assert_eq!(app.logs.get_untracked(), !logs);
}

// Tests of the open files

#[test]
fn the_tests_of_the_file_in_front_come_first() {
    let (mut page, one) = Page::with("a.cpp", "");
    let two = page.open("b.py", "");
    let other = page.open("c.txt", "");
    let sample = |input: &str| Sample { input: input.into(), answer: String::new() };
    for (tab, inputs) in [(&one, ["1", "2"]), (&two, ["3", "4"]), (&other, ["5", "6"])] {
        inputs.iter().for_each(|input| page.app.add_sample(tab, &sample(input)));
    }
    let tests = |app: App| {
        let all = Effect::untrack(|| app.graph_tests());
        all.into_iter().map(|(_, input)| input).collect::<Vec<_>>().concat()
    };
    page.app.run(Command::GraphEditor);
    assert_eq!(tests(page.app), "1234", "text files have none");
    page.app.activate(two.id);
    page.app.run(Command::GraphEditor);
    assert_eq!(tests(page.app), "3412");
    let names = Effect::untrack(|| page.app.graph_tests());
    assert!(names[1].0.starts_with("b.py, ") && names[1].0.ends_with('2'), "{}", names[1].0);
}

#[test]
fn a_test_becomes_a_drawing() {
    let (mut page, graph) = opened();
    graph.set_directed(true);
    page.app.graph_from("3 2\r\n5 6 7\r\n1 2\r\n2 3\r\n");
    assert_eq!(sizes(graph), (3, 2));
    assert_eq!(graph.weights.get_untracked(), "5 6 7");
    assert!(graph.weights_open.get_untracked() && drawing(graph).directed);
    page.app.graph_from("a b\nb c\n");
    assert_eq!(text(graph), "a b\nb c");
    assert!(!graph.header.get_untracked() && !graph.weights_open.get_untracked());
    let before = drawing(graph);
    page.app.graph_from("");
    assert!(said(page.app, texts::G_NOT_A_GRAPH, true));
    page.app.graph_from("5\n1 2 3 4 5\n");
    assert!(said(page.app, texts::G_NOT_A_GRAPH, true));
    let path: String = (1..500).map(|n| format!("{n} {}\n", n + 1)).collect();
    page.app.graph_from(&format!("500 499\n{path}"));
    assert!(said(page.app, texts::G_TOO_LARGE, true));
    assert_eq!(drawing(graph), before);
    page.step();
}

#[test]
fn a_drawing_becomes_a_test_of_the_file() {
    let (mut page, one) = Page::with("a.cpp", "");
    page.open("b.cpp", "");
    page.app.activate(one.id);
    page.app.run(Command::GraphEditor);
    page.app.graph_to_test();
    assert!(said(page.app, texts::G_TEST_ADDED, false));
    let words = page.app.graph.said.get_untracked().unwrap().text;
    assert!(words.contains('1') && words.contains("a.cpp"), "{words}");
    assert_eq!(texts_of(&one), [format!("{FIRST}\n")]);
    assert!(in_front(&page));
    pass(&mut page, 1100);
    let kept = Samples::load(&one.path.get_untracked().unwrap());
    assert_eq!(kept.tests[0].input, format!("{FIRST}\n"));
}

#[test]
fn a_drawing_needs_a_program_for_its_test() {
    let (mut page, _) = Page::with("a.txt", "");
    page.app.run(Command::GraphEditor);
    page.app.graph_to_test();
    assert!(said(page.app, texts::G_NO_FILE, true));
    page.step();
}

#[test]
fn a_test_gives_the_drawing_back() {
    let (page, tab) = Page::with("a.cpp", "");
    page.app.run(Command::GraphEditor);
    let graph = page.app.graph;
    for (list, header, weights) in [
        ("5 2\n1 2\n4 5 -7", true, ""),
        ("5 2\n1 2\n4 5 -7", true, "1 2 3 4 5"),
        ("2 1\n1 2", true, "3 4"),
        ("3 3\n1 2\n2 3\n1 3", true, "3 4 1"),
        ("3 0", true, ""),
        ("1 0", true, "8"),
        ("4\n0 1\n1 2", false, ""),
        ("x y 5\nz", false, ""),
        ("3 2\na b\nb c", true, ""),
        ("3 2\na b\nb c", true, "5 6 7"),
        ("4 2\na b\nb c 3", true, "5 6 7 8"),
        ("2 1\na b", true, ""),
    ] {
        graph.set_header(header);
        graph.type_text(list.into());
        graph.type_weights(weights.into());
        page.app.graph_to_test();
        let input = texts_of(&tab).pop().unwrap();
        let before = drawing(graph);
        graph.clear();
        page.app.graph_from(&input);
        let after = drawing(graph);
        // Names that are no numbers come in the order of the list.
        let nodes = |graph: &Graph| {
            let mut all: Vec<_> =
                graph.nodes.iter().map(|n| (n.name.clone(), n.weight.clone())).collect();
            all.sort();
            all
        };
        let edges = |graph: &Graph| {
            let name = |at: usize| graph.nodes[at].name.clone();
            let all = graph.edges.iter().map(|e| (name(e.u), name(e.v), e.weight.clone()));
            all.collect::<Vec<_>>()
        };
        assert_eq!(nodes(&after), nodes(&before), "{input}");
        assert_eq!(edges(&after), edges(&before), "{input}");
        assert_eq!(graph.header.get_untracked(), header, "{input}");
    }
}

#[test]
fn a_random_graph_is_as_directed_as_its_kind() {
    let (_page, graph) = opened();
    for (kind, was, directed) in [
        (Kind::Tree, true, false),
        (Kind::Connected, true, false),
        (Kind::Dag, false, true),
        (Kind::Any, false, false),
        (Kind::Any, true, true),
    ] {
        graph.set_directed(was);
        graph.options.update(|options| options.kind = kind);
        graph.make_random();
        assert_eq!(drawing(graph).directed, directed, "{kind:?}");
        assert_eq!(sizes(graph).0, 8);
    }
}

// The player

#[test]
fn it_plays_to_the_last_step_and_stops() {
    let (mut page, graph) = opened();
    graph.play();
    assert!(!graph.playing.get_untracked(), "nothing to play");
    graph.set_algorithm(Some(Algorithm::Bfs));
    let last = Effect::untrack(|| graph.last_step());
    assert!(last > 5);
    graph.next(false);
    assert_eq!(graph.step.get_untracked(), 0);
    graph.next(true);
    graph.next(true);
    assert_eq!(graph.step.get_untracked(), 2);
    graph.play();
    pass(&mut page, 850);
    assert_eq!(graph.step.get_untracked(), 3);
    // Stopping and going on again does not make it faster.
    graph.play();
    assert!(!graph.playing.get_untracked());
    graph.play();
    graph.play();
    graph.play();
    pass(&mut page, 850);
    assert_eq!(graph.step.get_untracked(), 4);
    graph.speed.set(4.0);
    pass(&mut page, 900 * last as u64);
    assert_eq!(graph.step.get_untracked(), last);
    assert!(!graph.playing.get_untracked());
    graph.next(true);
    assert_eq!(graph.step.get_untracked(), last);
    // From the end it begins again.
    graph.play();
    assert_eq!(graph.step.get_untracked(), 0);
    pass(&mut page, 900 / 4 - 80);
    assert_eq!(graph.step.get_untracked(), 0);
    pass(&mut page, 60);
    assert_eq!(graph.step.get_untracked(), 1);
    // A step by hand stops it.
    graph.go(3);
    pass(&mut page, 2000);
    assert_eq!(graph.step.get_untracked(), 3);
}

#[test]
fn only_another_graph_begins_again() {
    let (mut page, graph) = opened();
    graph.set_algorithm(Some(Algorithm::Dfs));
    graph.go(3);
    // Where nodes are, their colours and their weights are nothing to the algorithm.
    graph.paint(0, 1, false);
    graph.clear_colours();
    graph.type_weights("1 2".into());
    graph.select(Some(Selected::Node(0)));
    graph.weigh("7");
    graph.set_layout(Layout::Tree);
    graph.set_layout(Layout::Springs);
    graph.undo();
    graph.set_header(false);
    rest(&mut page);
    assert_eq!(graph.step.get_untracked(), 3);
    let again: [Box<dyn Fn()>; 5] = [
        Box::new(move || graph.add_edge(0, 5)),
        Box::new(move || graph.set_directed(true)),
        Box::new(move || graph.undo()),
        Box::new(move || graph.type_text("1 2\n2 3\n3 4".into())),
        Box::new(move || {
            graph.select(Some(Selected::Edge(0)));
            graph.weigh("3");
        }),
    ];
    for change in again {
        graph.go(3);
        graph.play();
        change();
        assert_eq!(graph.step.get_untracked(), 0);
        assert!(!graph.playing.get_untracked());
        // The steps are those of the graph that is there now.
        graph.answer.with_untracked(|answer| {
            let Some(Ok(run)) = answer else { panic!("{answer:?}") };
            let (nodes, edges) = sizes(graph);
            let picture = run.picture(usize::MAX);
            assert_eq!((picture.nodes.len(), picture.edges.len()), (nodes, edges));
        });
    }
}

#[test]
fn the_start_goes_with_its_name() {
    let (_page, graph) = opened();
    let start = |graph: GraphTab| {
        let at = Effect::untrack(|| graph.start_node())?;
        Some(drawing(graph).nodes[at].name.clone())
    };
    let first_value = |graph: GraphTab| {
        graph.answer.with_untracked(|answer| match answer {
            Some(Ok(run)) => run.steps[0].values[0].clone(),
            _ => String::new(),
        })
    };
    graph.set_algorithm(Some(Algorithm::Bfs));
    assert_eq!(first_value(graph), "1");
    graph.set_start("4");
    assert_eq!(first_value(graph), "4");
    graph.select(Some(Selected::Node(at(graph, "4"))));
    assert!(graph.rename("x"));
    assert_eq!(start(graph).as_deref(), Some("x"));
    assert_eq!(first_value(graph), "x", "the steps have the new name too");
    graph.remove(Selected::Node(at(graph, "x")));
    assert_eq!(first_value(graph), "1");
    graph.clear();
    assert_eq!(start(graph), None);
    assert!(matches!(graph.answer.get_untracked(), Some(Err(Fault::Empty))));
    graph.add_node(0.0, 0.0);
    assert_eq!(first_value(graph), "1");
}

#[test]
fn each_algorithm_says_what_it_needs() {
    let (page, graph) = opened();
    let fault = |graph: GraphTab| {
        graph.answer.with_untracked(|answer| match answer {
            Some(Err(fault)) => Some(fault.clone()),
            _ => None,
        })
    };
    let check = |algorithm, directed, list: &str, wanted: Option<Fault>| {
        graph.set_algorithm(Some(algorithm));
        graph.set_directed(directed);
        graph.type_text(list.into());
        assert_eq!(fault(graph), wanted, "{algorithm:?} {list}");
        if let Some(fault) = wanted {
            let text = fault_text(page.app, &fault);
            assert!(!text.is_empty() && !text.contains("{}"), "{text}");
            graph.play();
            graph.next(true);
            assert!(!graph.playing.get_untracked() && graph.step.get_untracked() == 0);
        }
    };
    for algorithm in Algorithm::ALL {
        check(algorithm, algorithm == Algorithm::Topo, "0 0", Some(Fault::Empty));
        check(algorithm, algorithm == Algorithm::Topo, "3 2\n1 2\n2 3", None);
    }
    check(Algorithm::Dijkstra, false, "2 1\n1 2 -4", Some(Fault::Negative("1 2 -4".into())));
    check(Algorithm::Dijkstra, false, "2 1\n1 2 x", Some(Fault::Weight("1 2 x".into())));
    check(Algorithm::Kruskal, false, "2 1\n1 2 x", Some(Fault::Weight("1 2 x".into())));
    check(Algorithm::Kruskal, false, "2 1\n1 2 -4", None);
    check(Algorithm::Kruskal, true, "2 1\n1 2", Some(Fault::Undirected));
    check(Algorithm::Bridges, true, "2 1\n1 2", Some(Fault::Undirected));
    check(Algorithm::Topo, false, "2 1\n1 2", Some(Fault::Directed));
    check(Algorithm::Topo, true, "2 2\n1 2\n2 1", Some(Fault::Cycle));
    graph.set_algorithm(None);
    assert!(graph.answer.with_untracked(Option::is_none));
}

#[test]
fn closing_the_tab_stops_the_player() {
    let (mut page, graph) = opened();
    graph.set_algorithm(Some(Algorithm::Bfs));
    graph.play();
    page.app.close_graph();
    assert!(!graph.playing.get_untracked());
    page.app.run(Command::GraphEditor);
    pass(&mut page, 3000);
    assert_eq!(graph.step.get_untracked(), 0);
}

#[test]
fn what_is_said_again_stays_as_long() {
    let (mut page, graph) = opened();
    graph.say("a", true);
    pass(&mut page, 5000);
    graph.say("a", true);
    pass(&mut page, 5000);
    assert!(graph.said.get_untracked().is_some());
    pass(&mut page, 1000);
    assert!(graph.said.get_untracked().is_none());
}

#[test]
fn the_window_tells_which_tool_is_in_the_hand() {
    let (mut page, graph) = opened();
    let hint = |page: &Page| Effect::untrack(|| super::graph_page::hint(page.app));
    graph.tool.set(Tool::Edge);
    let plain = hint(&page);
    graph.from.set(Some(1));
    assert_ne!(hint(&page), plain);
    // A place that is gone.
    graph.from.set(Some(77));
    page.step();
    assert_eq!(hint(&page), plain);
    page.key(NamedKey::Tab, MAIN);
}
