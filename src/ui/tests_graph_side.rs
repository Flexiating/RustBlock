//! Uses the column beside the drawing, and the menus that open there, without a screen.

use floem::prelude::*;
use rustblock_core::graph::keep::Layout;
use rustblock_core::graph::random::{Kind, Options};
use rustblock_core::samples::Sample;

use super::drop_down::{Item, Owner};
use super::graph_side::issue_lines;
use super::tests::{Page, TOP};

const NONE: Modifiers = Modifiers::empty();
/// Inside the list, in a window that is 1200 wide.
const LIST: (f64, f64) = (1000.0, 300.0);

/// The graph editor, with this list and the keyboard in it.
fn graph(list: &str) -> Page {
    let mut page = Page::new();
    page.app.show_graph();
    page.step();
    page.app.graph.set_header(false);
    page.app.graph.set_layout(Layout::Fixed);
    page.app.graph.type_text(list.into());
    page.step();
    page.window.click(LIST.0, LIST.1);
    page.step();
    page
}

fn text(page: &Page) -> String {
    page.app.graph.text.get_untracked()
}

fn nodes(page: &Page) -> usize {
    page.app.graph.graph.with_untracked(|graph| graph.nodes.len())
}

fn undo(page: &mut Page) {
    page.command("z");
}

/// Clicks the label with this text in the column.
fn click(page: &mut Page, x: f64, y: f64) {
    page.window.click(x, y);
    page.step();
}

#[test]
fn what_is_typed_in_the_list_is_drawn_and_the_cursor_stays() {
    let mut page = graph("1 2");
    page.write("\n2 3");
    assert_eq!(text(&page), "1 2\n2 3");
    assert_eq!(nodes(&page), 3);
    page.key(NamedKey::ArrowUp, NONE);
    page.key(NamedKey::End, NONE);
    page.write(" 7");
    page.write("5");
    assert_eq!(text(&page), "1 2 75\n2 3");
}

#[test]
fn the_list_follows_the_drawing_and_what_is_typed_next_goes_into_it() {
    let mut page = graph("1 2");
    page.app.graph.add_node(5.0, 5.0);
    page.step();
    let drawn = text(&page);
    assert_eq!(nodes(&page), 3);
    // To the end of the list.
    if cfg!(target_os = "macos") {
        page.key(NamedKey::ArrowDown, Modifiers::META);
    } else {
        page.key(NamedKey::End, Modifiers::CONTROL);
    }
    page.write("\n8 9");
    assert_eq!(text(&page), format!("{drawn}\n8 9"));
}

#[test]
fn undo_in_the_list_takes_back_what_was_typed_and_then_stops() {
    let mut page = graph("1 2");
    page.app.graph.add_node(5.0, 5.0);
    page.step();
    let drawn = text(&page);
    page.write("x");
    assert_ne!(text(&page), drawn);
    undo(&mut page);
    assert_eq!(text(&page), drawn);
    // The drawing is not undone as well.
    undo(&mut page);
    undo(&mut page);
    assert_eq!(text(&page), drawn);
    assert_eq!(nodes(&page), 3);
    page.command("y");
    assert_ne!(text(&page), drawn);
}

#[test]
fn undo_in_the_list_undoes_the_drawing_when_nothing_was_typed_since() {
    let mut page = graph("1 2");
    page.app.graph.add_node(5.0, 5.0);
    page.app.graph.add_node(9.0, 5.0);
    page.step();
    undo(&mut page);
    assert_eq!(nodes(&page), 3);
    undo(&mut page);
    assert_eq!(nodes(&page), 2);
    page.command("y");
    assert_eq!(nodes(&page), 3);
}

#[test]
fn a_link_in_the_list_opens_and_leaves() {
    let mut page = graph("1 2");
    let link = page.app.graph.graph.with_untracked(rustblock_core::graph::link::of);
    page.app.graph.type_text("4 5\n5 6".into());
    page.step();
    // Pasted, so all of it at once.
    let paste = |page: &mut Page, text: &str| {
        page.window.type_text(text);
        page.step();
    };
    paste(&mut page, &link);
    assert_eq!(text(&page), "1 2");
    assert_eq!(nodes(&page), 2);
    // Its own text shows that again too.
    page.write("\n2 9");
    assert_eq!(nodes(&page), 3, "{}", text(&page));
    assert!(!text(&page).contains("http"));

    // Its message says that Undo brings back what was there.
    page.write("\n");
    paste(&mut page, &link);
    assert_eq!(text(&page), "1 2");
    undo(&mut page);
    assert_eq!(nodes(&page), 3);

    // A bad one goes away too, and leaves the graph alone.
    let before = text(&page);
    paste(&mut page, "https://example.com/graph#g=no");
    assert_eq!(text(&page), before);
    assert!(page.app.graph.said.get_untracked().unwrap().bad);
    page.write("\n7 8");
    assert_eq!(text(&page), format!("{before}\n7 8"));
}

#[test]
fn says_which_lines_are_wrong() {
    let page = graph("1 2 3 4\n1 2 3 4\n1 2");
    assert_eq!(Effect::untrack(|| issue_lines(page.app)).len(), 2);
    let page = graph("1 2 3 4\n1 2 3 4\n1 2 3 4\n1 2 3 4\n1234567890123 1");
    let lines = Effect::untrack(|| issue_lines(page.app));
    assert_eq!(lines.len(), 4);
    assert!(lines[0].contains('1'), "{}", lines[0]);
    assert!(lines[3].contains('2'), "{}", lines[3]);
}

#[test]
fn a_test_gives_its_graph() {
    let (mut page, tab) = Page::with("a.cpp", "");
    page.app.show_graph();
    page.step();
    // Without tests the menu says so, and does nothing.
    let button = find(&mut page, Owner::GraphTests, 372);
    click(&mut page, button.0, button.1);
    page.key(NamedKey::ArrowDown, NONE);
    page.key(NamedKey::Enter, NONE);
    assert_eq!(owner(&page), Some(Owner::GraphTests));
    page.key(NamedKey::Escape, NONE);
    assert_eq!(owner(&page), None);

    let sample = Sample { input: "3 2\n1 2\n2 3\n".into(), answer: String::new() };
    page.app.add_sample(&tab, &sample);
    page.step();
    click(&mut page, button.0, button.1);
    page.key(NamedKey::ArrowDown, NONE);
    page.key(NamedKey::Enter, NONE);
    assert_eq!(owner(&page), None);
    assert_eq!(text(&page), "3 2\n1 2\n2 3");
}

#[test]
fn makes_a_random_graph_from_any_numbers() {
    let mut page = graph("1 2");
    for (count, edges) in [(1, 0), (200, 1000)] {
        for kind in Kind::ALL {
            let all = Options {
                kind,
                nodes: count,
                edges,
                weights: true,
                node_weights: true,
                max_weight: 1,
            };
            page.app.graph.options.set(all);
            page.app.graph.make_random();
            page.step();
            assert_eq!(nodes(&page), count);
        }
    }
    assert!(page.app.graph.weights_open.get_untracked());
}

fn owner(page: &Page) -> Option<Owner> {
    Effect::untrack(|| page.app.menus.owner())
}

/// Where the button is that opens this menu, looking from this height downwards. What is above
/// the button must not be clicked, because it changes the page.
fn find(page: &mut Page, wanted: Owner, from: i32) -> (f64, f64) {
    for y in (from..712).step_by(8) {
        let at = (950.0, TOP + f64::from(y));
        page.window.click(at.0, at.1);
        page.step();
        let found = owner(page) == Some(wanted);
        page.app.menus.close();
        page.step();
        if found {
            return at;
        }
    }
    panic!("{wanted:?} is not in the window");
}

#[test]
fn a_long_menu_scrolls_to_the_row_that_the_keys_choose() {
    let mut page = graph("1 2");
    let chosen = RwSignal::new(None);
    let window = page.app.menus.window.get_untracked().unwrap();
    let show = |page: &mut Page, ticked: Option<usize>| {
        let items = (0..200)
            .map(|i| Item::choice(i.to_string(), ticked == Some(i), move || chosen.set(Some(i))));
        let corner = floem::kurbo::Point::new(100.0, 100.0);
        page.app.menus.show(Owner::GraphStart, items.collect(), window, corner, 120.0);
        page.step();
    };
    // Up from the first is the last one, which has to be in view then.
    show(&mut page, None);
    page.key(NamedKey::ArrowDown, NONE);
    page.key(NamedKey::ArrowUp, NONE);
    click(&mut page, 150.0, 100.0 + 520.0 - 15.0);
    assert_eq!(chosen.get_untracked(), Some(199));
    assert_eq!(owner(&page), None);

    show(&mut page, None);
    click(&mut page, 150.0, 100.0 + 18.0);
    assert_eq!(chosen.get_untracked(), Some(0));

    // What is chosen already can be seen at once.
    show(&mut page, Some(150));
    click(&mut page, 150.0, 100.0 + 520.0 - 15.0);
    assert_eq!(chosen.get_untracked(), Some(150));
    // Pointing at a row does not move the menu.
    show(&mut page, None);
    page.window.pointer_move(150.0, 100.0 + 519.0 - 4.0);
    page.step();
    click(&mut page, 150.0, 100.0 + 18.0);
    assert_eq!(chosen.get_untracked(), Some(0));
}

#[test]
fn no_number_typed_in_the_form_breaks_it() {
    let mut page = graph("1 2");
    page.app.graph.random_open.set(true);
    page.step();
    let type_nodes = |page: &mut Page, text: &str| {
        // The field for the number of nodes, which the column has scrolled to.
        click(page, 960.0, 616.0);
        page.key(NamedKey::End, NONE);
        for _ in 0..4 {
            page.key(NamedKey::Backspace, NONE);
        }
        page.write(text);
        page.key(NamedKey::Enter, NONE);
        nodes(page)
    };
    assert_eq!(type_nodes(&mut page, "12"), 12);
    assert_eq!(type_nodes(&mut page, "99999999999999999999999999"), 200);
    assert_eq!(type_nodes(&mut page, "0"), 1);
    assert_eq!(type_nodes(&mut page, "7"), 7);
    assert_eq!(type_nodes(&mut page, ""), 7);
    assert_eq!(type_nodes(&mut page, "abc"), 7);
}

#[test]
fn a_menu_closes_when_the_window_changes() {
    let mut page = graph("1 2");
    page.window.set_size(1200.0, 700.0);
    page.step();
    let button = find(&mut page, Owner::GraphShare, 592);
    click(&mut page, button.0, button.1);
    page.window.set_size(1200.0, 640.0);
    page.step();
    assert_eq!(owner(&page), None);
}

#[test]
fn weights_of_nodes_can_be_typed_and_go_away_with_the_tick() {
    let mut page = graph("1 2");
    let weights = |page: &Page| {
        page.app.graph.graph.with_untracked(|g| {
            g.nodes.iter().map(|n| n.weight.clone().unwrap_or_default()).collect::<Vec<_>>()
        })
    };
    page.app.graph.show_weights(true);
    page.step();
    // Under the third tick box.
    click(&mut page, 1000.0, TOP + 436.0);
    page.write("5 6");
    assert_eq!(weights(&page), ["5", "6"]);
    page.app.graph.show_weights(false);
    page.step();
    assert_eq!(weights(&page), ["", ""]);
}
