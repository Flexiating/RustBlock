//! Uses the tools, the player and the bar over the drawing of the graph editor without a screen.

use floem::kurbo::Rect;
use floem::prelude::*;
use rustblock_core::graph::algorithms::Algorithm;
use rustblock_core::graph::keep::Layout;

use super::drop_down::Owner;
use super::tests::Page;
use crate::graph::{Selected, Tool};
use crate::ui::graph_page;

const NONE: Modifiers = Modifiers::empty();
/// From the left end of the row to the middle of the first tool, and from there to the next.
const TOOL: f64 = 8.0 + 14.0;
const NEXT: f64 = 30.0;

/// The graph editor with the graph of the first start, whose nodes stay where they are.
fn page() -> Page {
    let mut page = Page::new();
    page.app.show_graph();
    page.app.graph.set_layout(Layout::Fixed);
    settle(&mut page);
    page
}

fn settle(page: &mut Page) {
    for _ in 0..4 {
        page.step();
    }
}

fn drawing(page: &Page) -> Rect {
    page.app.graph.canvas.get_untracked().unwrap().visual_rect()
}

fn click(page: &mut Page, x: f64, y: f64) {
    page.window.click(x, y);
    settle(page);
}

fn tool(page: &mut Page, at: usize) {
    let drawing = drawing(page);
    click(page, drawing.x0 + TOOL + at as f64 * NEXT, drawing.y0 - 20.0);
}

/// Clicks the first row of the player, so far from its left end.
fn player(page: &mut Page, x: f64) {
    let drawing = drawing(page);
    click(page, drawing.x0 + 12.0 + x, drawing.y1 + 1.0 + 12.0 + 14.0);
}

fn names(page: &Page) -> Vec<String> {
    page.app
        .graph
        .graph
        .with_untracked(|graph| graph.nodes.iter().map(|node| node.name.clone()).collect())
}

fn has_keyboard(page: &Page) -> bool {
    page.window.is_focused(page.app.graph.canvas.get_untracked().unwrap())
}

fn owner(page: &Page) -> Option<Owner> {
    Effect::untrack(|| page.app.menus.owner())
}

#[test]
fn graph_player_tools_are_chosen_and_give_the_keyboard_back() {
    let mut page = page();
    let graph = page.app.graph;
    let all = [Tool::Move, Tool::Node, Tool::Edge, Tool::Colour, Tool::Erase];
    for (at, wanted) in all.into_iter().enumerate().rev() {
        graph.from.set(Some(0));
        tool(&mut page, at);
        assert_eq!(graph.tool.get_untracked(), wanted);
        assert_eq!(graph.from.get_untracked(), None);
        assert!(has_keyboard(&page), "{wanted:?}");
    }
}

#[test]
fn graph_player_undo_and_layout_are_on_the_row() {
    let mut page = page();
    let graph = page.app.graph;
    graph.clear();
    settle(&mut page);
    assert!(names(&page).is_empty());
    let drawing = drawing(&page);
    let undo = drawing.x0 + TOOL + 5.0 * NEXT + 15.0;
    click(&mut page, undo, drawing.y0 - 20.0);
    assert_eq!(names(&page).len(), 6);
    click(&mut page, undo + NEXT, drawing.y0 - 20.0);
    assert!(names(&page).is_empty());
    click(&mut page, undo + 2.0 * NEXT + 60.0, drawing.y0 - 20.0);
    assert_eq!(owner(&page), Some(Owner::GraphLayout));
    page.key(NamedKey::ArrowDown, NONE);
    page.key(NamedKey::ArrowDown, NONE);
    page.key(NamedKey::Enter, NONE);
    assert_eq!(graph.layout.get_untracked(), Layout::Tree);
}

#[test]
fn graph_player_runs_an_algorithm_step_by_step() {
    let mut page = page();
    let graph = page.app.graph;
    player(&mut page, 40.0);
    assert_eq!(owner(&page), Some(Owner::GraphAlgorithm));
    // None is the first row.
    for key in [NamedKey::ArrowDown, NamedKey::ArrowDown, NamedKey::Enter] {
        page.key(key, NONE);
    }
    settle(&mut page);
    assert_eq!(graph.algorithm.get_untracked(), Some(Algorithm::Bfs));
    // So that the arrow keys go through the steps at once.
    assert!(has_keyboard(&page));
    let height = drawing(&page).height();

    // The start: its box is between the words and the buttons.
    let start = (128..260).step_by(12).find(|x| {
        player(&mut page, f64::from(*x));
        owner(&page) == Some(Owner::GraphStart)
    });
    let start = f64::from(start.expect("a box for the start"));
    page.key(NamedKey::ArrowDown, NONE);
    page.key(NamedKey::ArrowDown, NONE);
    page.key(NamedKey::Enter, NONE);
    assert_eq!(Effect::untrack(|| graph.start_node()), Some(1));

    // On from there: the button that adds a step.
    let on = (0..40).map(|by| start + 70.0 + 6.0 * f64::from(by)).find(|x| {
        player(&mut page, *x);
        graph.step.get_untracked() == 1 && !graph.playing.get_untracked()
    });
    let on = on.expect("a button for the next step");
    assert!(has_keyboard(&page));
    // Each step keeps the drawing as large as it is.
    let last = Effect::untrack(|| graph.last_step());
    for step in 1..last {
        player(&mut page, on);
        assert_eq!(graph.step.get_untracked(), step + 1);
        assert_eq!(drawing(&page).height(), height, "step {step}");
    }
    player(&mut page, on);
    assert_eq!(graph.step.get_untracked(), last);
}

#[test]
fn graph_player_track_follows_the_pointer() {
    let mut page = page();
    let graph = page.app.graph;
    graph.set_algorithm(Some(Algorithm::Dijkstra));
    settle(&mut page);
    let last = Effect::untrack(|| graph.last_step());
    let drawing = drawing(&page);
    // Under the buttons and the sentence.
    let y = drawing.y1 + 1.0 + 12.0 + 28.0 + 8.0 + 18.0 + 8.0 + 5.0;
    page.window.pointer_down(drawing.x1 - 14.0, y);
    settle(&mut page);
    assert_eq!(graph.step.get_untracked(), last);
    page.window.pointer_move(drawing.center().x, y);
    settle(&mut page);
    assert!(graph.step.get_untracked().abs_diff(last / 2) <= 1);
    page.window.pointer_move(0.0, y + 30.0);
    page.window.pointer_up(0.0, y + 30.0);
    settle(&mut page);
    assert_eq!(graph.step.get_untracked(), 0);
    // It was let go.
    page.window.pointer_move(drawing.x1 - 14.0, y);
    settle(&mut page);
    assert_eq!(graph.step.get_untracked(), 0);
}

#[test]
fn graph_player_stays_calm_without_steps() {
    let mut page = page();
    let graph = page.app.graph;
    let calm = drawing(&page).height();
    // Not directed, so there is a fault, and one line more.
    graph.set_algorithm(Some(Algorithm::Topo));
    settle(&mut page);
    let fault = drawing(&page).height();
    assert!(fault < calm && fault > calm - 40.0, "{calm} {fault}");
    // One picture and no steps.
    graph.set_algorithm(Some(Algorithm::Bridges));
    settle(&mut page);
    assert_eq!(Effect::untrack(|| graph.last_step()), 0);
    graph.set_algorithm(None);
    settle(&mut page);
    assert_eq!(drawing(&page).height(), calm);
    graph.set_algorithm(Some(Algorithm::Bfs));
    graph.clear();
    settle(&mut page);
    assert_eq!(drawing(&page).height(), fault);
}

/// Clicks into the name or the weight, near the bottom left of the drawing.
fn into_field(page: &mut Page, weight: bool) {
    let drawing = drawing(page);
    click(page, drawing.x0 + if weight { 200.0 } else { 70.0 }, drawing.y1 - 30.0);
    page.key(NamedKey::End, NONE);
}

#[test]
fn graph_player_renames_while_typing() {
    let mut page = page();
    let graph = page.app.graph;
    graph.select(Some(Selected::Node(0)));
    settle(&mut page);
    into_field(&mut page, false);
    // 1, 10: the node goes to the end of the list, and the field keeps the keyboard.
    page.write("0");
    settle(&mut page);
    assert_eq!(names(&page), ["2", "3", "4", "5", "6", "10"]);
    assert_eq!(graph.selected.get_untracked(), Some(Selected::Node(5)));
    page.write("5");
    settle(&mut page);
    assert_eq!(names(&page)[5], "105");
    // A name that another node has, and none at all, change nothing.
    for _ in 0..3 {
        page.key(NamedKey::Backspace, NONE);
    }
    settle(&mut page);
    assert_eq!(names(&page).len(), 6);
    let kept = names(&page);
    page.write("4");
    settle(&mut page);
    assert_eq!(names(&page), kept);
    page.write("4");
    settle(&mut page);
    assert!(names(&page).contains(&"44".to_string()));
    assert!(!has_keyboard(&page));
    page.key(NamedKey::Enter, NONE);
    settle(&mut page);
    assert!(has_keyboard(&page));

    into_field(&mut page, true);
    page.write("7");
    settle(&mut page);
    let weights = graph.graph.with_untracked(|graph| {
        graph.nodes.iter().filter_map(|node| node.weight.clone()).collect::<Vec<_>>()
    });
    assert_eq!(weights, ["7"]);
    page.key(NamedKey::Escape, NONE);
    settle(&mut page);
    assert!(has_keyboard(&page));
}

#[test]
fn graph_player_bar_closes_when_what_it_shows_is_gone() {
    let mut page = page();
    let graph = page.app.graph;
    graph.select(Some(Selected::Node(5)));
    settle(&mut page);
    into_field(&mut page, true);
    page.write("9");
    settle(&mut page);
    // The bar and its field go away while someone types there.
    graph.undo();
    settle(&mut page);
    assert_eq!(graph.selected.get_untracked(), None);
    assert!(has_keyboard(&page));

    // The last edge is selected, and then the list has only one.
    graph.select(Some(Selected::Edge(7)));
    settle(&mut page);
    page.app.type_graph("1 2\n3 4\n5 6".into());
    settle(&mut page);
    let drawing = drawing(&page);
    for x in (10..300).step_by(10) {
        click(&mut page, drawing.x0 + f64::from(x), drawing.y1 - 30.0);
    }
    for at in 0..graph.graph.with_untracked(|graph| graph.edges.len()) {
        graph.select(Some(Selected::Edge(at)));
        settle(&mut page);
    }
}

#[test]
fn graph_player_brush_and_colours() {
    let mut page = page();
    let graph = page.app.graph;
    tool(&mut page, 3);
    let drawing = drawing(&page);
    // The swatches: none, then 1 to 6.
    let swatch = |at: usize| drawing.x0 + 12.0 + 7.0 + 12.0 + 25.0 * at as f64;
    let y = drawing.y1 - 12.0 - 7.0 - 12.0;
    click(&mut page, swatch(4), y);
    assert_eq!(graph.brush.get_untracked(), 4);
    click(&mut page, swatch(0), y);
    assert_eq!(graph.brush.get_untracked(), 0);
    assert!(has_keyboard(&page));
    // Taking all colours away is there when there are any.
    graph.paint(2, 5, false);
    settle(&mut page);
    click(&mut page, swatch(7) + 30.0, y);
    assert!(graph.graph.with_untracked(|graph| graph.nodes.iter().all(|n| n.colour.is_none())));
}

#[test]
fn graph_player_hint_follows_the_tool() {
    let mut page = page();
    let hint = |page: &Page| Effect::untrack(|| graph_page::hint(page.app));
    let before = hint(&page);
    tool(&mut page, 4);
    assert_ne!(hint(&page), before);
}

#[test]
fn graph_player_plays_pauses_and_goes_back() {
    let mut page = page();
    let graph = page.app.graph;
    graph.set_algorithm(Some(Algorithm::Bfs));
    settle(&mut page);
    // The play button is somewhere in the first row, before the one that adds a step.
    let play = (180..400).step_by(6).map(f64::from).find(|x| {
        player(&mut page, *x);
        page.app.menus.close();
        graph.playing.get_untracked()
    });
    let play = play.expect("a button that plays");
    let wait = |page: &mut Page| {
        for _ in 0..20 {
            page.window.advance_clock(std::time::Duration::from_millis(50));
        }
        settle(page);
    };
    wait(&mut page);
    assert_eq!(graph.step.get_untracked(), 1);
    player(&mut page, play + 6.0);
    assert!(!graph.playing.get_untracked());
    wait(&mut page);
    assert_eq!(graph.step.get_untracked(), 1);
    player(&mut page, play - 28.0);
    assert_eq!(graph.step.get_untracked(), 0);

    // The speed is at the right end.
    let width = drawing(&page).width();
    player(&mut page, width - 24.0 - 30.0);
    assert_eq!(owner(&page), Some(Owner::GraphSpeed));
    page.key(NamedKey::ArrowUp, NONE);
    page.key(NamedKey::Enter, NONE);
    assert!(graph.speed.get_untracked() > 1.0);
}

#[test]
fn graph_player_zoom_buttons_change_the_view() {
    let mut page = page();
    let graph = page.app.graph;
    let drawing = drawing(&page);
    let width = || graph.view.get_untracked().map(|view| view.width);
    let y = drawing.y0 - 20.0;
    let fit = drawing.x1 - 22.0;
    click(&mut page, fit - NEXT, y);
    let near = width().expect("a view of its own");
    click(&mut page, fit - 2.0 * NEXT, y);
    assert!(width().unwrap() > near);
    click(&mut page, fit, y);
    assert_eq!(width(), None);
}

#[test]
fn graph_player_bar_turns_and_deletes_an_edge() {
    let mut page = page();
    let graph = page.app.graph;
    graph.set_directed(true);
    let ends = || graph.graph.with_untracked(|graph| (graph.edges[0].u, graph.edges[0].v));
    let count = || graph.graph.with_untracked(|graph| graph.edges.len());
    let before = ends();
    graph.select(Some(Selected::Edge(0)));
    settle(&mut page);
    let drawing = drawing(&page);
    let mut at = (180..420).step_by(6).map(|x| drawing.x0 + f64::from(x));
    let y = drawing.y1 - 30.0;
    at.find(|x| {
        click(&mut page, *x, y);
        ends() != before
    })
    .expect("a button that turns the edge");
    assert_eq!((ends(), count()), ((before.1, before.0), 8));
    // The next button. Clicks on the first one again only turn the edge back.
    at.find(|x| {
        click(&mut page, *x, y);
        count() == 7
    })
    .expect("a button that deletes");
    assert_eq!(graph.selected.get_untracked(), None);
}
