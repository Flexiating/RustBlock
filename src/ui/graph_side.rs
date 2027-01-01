//! The column to the right of the drawing: the graph as a list of edges, and what makes a graph or
//! gives it to something else.

use std::cell::Cell;
use std::rc::Rc;

use floem::prelude::*;
use floem::views::editor::command::{Command as EditorCommand, CommandExecuted};
use floem::views::editor::core::command::EditCommand;
use floem::views::editor::text::Document;
use floem::views::editor::text_document::TextDocument;
use rustblock_core::graph::list::{Problem, WeightIssue};
use rustblock_core::graph::random::{Kind, Options};
use rustblock_core::graph::{MAX_EDGES, MAX_NODES, link};

use super::drop_down::{Item, Owner, opens};
use super::icons;
use super::widgets::{
    Name, button_look, choices, field, icon, small_button, text_button, tick_box,
};
use crate::app::App;
use crate::editor::small_editor;
use crate::texts::{self, Text, fill};

const WIDTH: f64 = 280.0;
/// In a small window, to leave more for the drawing.
const NARROW: f64 = 240.0;
const SMALL: f64 = 900.0;
const PADDING: f64 = 12.0;
const LIST: f64 = 220.0;
/// Of the menu with the tests, where the message that there are none has to fit.
const TESTS_MENU: f64 = 336.0;
const SHARE_MENU: f64 = 230.0;
/// How many lines with a mistake are explained.
const ISSUES: usize = 3;
/// How many nodes the help for their weights names.
const NAMES: usize = 8;
const MAX_WEIGHT: usize = 1_000_000;

pub fn graph_side(app: App) -> impl IntoView {
    let line = Empty::new().style(move |s| {
        s.width_full()
            .height(1.0)
            .flex_shrink(0.0)
            .margin_top(6.0)
            .margin_bottom(12.0)
            .background(app.colours().border)
    });
    let said = said(app);
    let said_id = said.view_id();
    let form = random_form(app);
    let form_id = form.view_id();
    let content = Stack::vertical()
        .children((
            heading(app),
            edge_list(app),
            issues(app),
            options(app),
            line,
            buttons(app, form),
            said,
        ))
        .style(|s| s.width_full().items_start().padding_horiz(PADDING).padding_bottom(PADDING));
    Scroll::new(content)
        // In a low window they would be out of sight.
        .scroll_to_view(move || app.graph.random_open.get().then_some(form_id))
        .scroll_to_view(move || app.graph.said.with(Option::is_some).then_some(said_id))
        .style(move |s| {
            let c = app.colours();
            let small = app.window_width.get() < SMALL;
            s.width(if small { NARROW } else { WIDTH })
                .flex_shrink(0.0)
                .height_full()
                .background(c.sidebar)
                .border_left(1.0)
                .border_color(c.border)
        })
}

/// Explains something in more than one line.
fn note(
    app: App,
    child: impl IntoView + 'static,
    text: impl Fn() -> String + Clone + 'static,
) -> impl IntoView {
    Tooltip::new(child, move || {
        Label::new(text.clone()).style(move |s| {
            let c = app.colours();
            s.width(WIDTH - 2.0 * PADDING)
                // It begins at the pointer, and the end of the window is near.
                .margin_left(-120.0)
                .text_wrap()
                .font_size(12.0)
                .color(c.foreground)
                .background(c.surface_2)
                .border(1.0)
                .border_color(c.border)
                .border_radius(6.0)
                .padding_horiz(8.0)
                .padding_vert(4.0)
        })
    })
}

fn heading(app: App) -> impl IntoView {
    let title = Label::new(move || app.t(texts::G_LIST));
    let title = note(app, title, move || app.t(texts::G_LIST_HELP).into());
    let clear = small_button(app, icons::TRASH, texts::G_CLEAR, move || {
        let graph = app.graph;
        // With nothing there, it would only be one more thing to undo.
        let is_empty = graph.graph.with_untracked(|graph| graph.nodes.is_empty())
            && graph.issues.with_untracked(Vec::is_empty);
        if !is_empty {
            graph.clear();
        }
    });
    Stack::horizontal()
        .children((title, Empty::new().style(|s| s.flex_grow(1.0)), clear))
        .style(|s| s.width_full().height(41.0).flex_shrink(0.0).items_center())
}

/// The text follows the graph, and the graph what is typed.
fn edge_list(app: App) -> impl IntoView {
    let graph = app.graph;
    let editor = small_editor(app, "", move |_, _| app.focus_editor(), |_| ());
    let ed = editor.editor().clone();
    let scope = Cell::new(None::<Scope>);
    // Each text that was not typed here comes in a document of its own. So Ctrl+Z takes back what
    // was typed after it, and never puts back the list of another drawing.
    Effect::new(move |_| {
        let text = graph.text.get();
        if scope.get().is_some() && ed.text().to_string() == text {
            return;
        }
        let new = Scope::new();
        let doc = TextDocument::new(new, text);
        let typed = Rc::new(Cell::new(false));
        let was_typed = typed.clone();
        let doc_text = doc.clone();
        doc.add_on_update(move |_| {
            typed.set(true);
            let text = doc_text.text().to_string();
            // A link opens also when it is pasted into a list that has something in it.
            let link = text.split_whitespace().find(|word| link::code_in(word).is_some());
            app.type_graph(link.map(String::from).unwrap_or(text));
        });
        // Until something is typed, there is only the drawing to undo.
        doc.add_pre_command(ed.id(), move |pressed| {
            match pressed.cmd {
                EditorCommand::Edit(EditCommand::Undo) if !was_typed.get() => graph.undo(),
                EditorCommand::Edit(EditCommand::Redo) if !was_typed.get() => graph.redo(),
                _ => return CommandExecuted::No,
            }
            CommandExecuted::Yes
        });
        ed.update_doc(Rc::new(doc), None);
        if let Some(old) = scope.replace(Some(new)) {
            // It may be the one in which something is typed at this moment.
            Timer::next_frame(move || old.dispose());
        }
    });
    Stack::new().children(editor).style(move |s| {
        let c = app.colours();
        s.width_full()
            .height(LIST)
            .flex_shrink(0.0)
            .padding_horiz(8.0)
            .padding_vert(8.0)
            .background(c.background)
            .border(1.0)
            .border_radius(6.0)
            .border_color(c.border)
            .focus_within(|s| s.border_color(c.primary))
    })
}

fn problem_text(app: App, problem: Problem) -> String {
    let text = match problem {
        Problem::Tokens => texts::G_I_TOKENS,
        Problem::Name => texts::G_I_NAME,
        Problem::Header => texts::G_I_HEADER,
        Problem::Nodes => texts::G_I_NODES,
        Problem::Edges => texts::G_I_EDGES,
        Problem::Count { wanted, found } => {
            return fill(app.t(texts::G_I_COUNT), &[&wanted.to_string(), &found.to_string()]);
        }
    };
    app.t(text).into()
}

/// What is wrong in the list, one line each.
pub fn issue_lines(app: App) -> Vec<String> {
    app.graph.issues.with(|issues| {
        let mut lines: Vec<_> = issues
            .iter()
            .take(ISSUES)
            .map(|issue| {
                let problem = problem_text(app, issue.problem);
                fill(app.t(texts::G_I_LINE), &[&issue.line.to_string(), &problem])
            })
            .collect();
        if issues.len() > ISSUES {
            lines.push(fill(app.t(texts::G_I_MORE), &[&(issues.len() - ISSUES).to_string()]));
        }
        lines
    })
}

/// A message in small letters. Without a text it takes no room.
fn message(app: App, text: impl Fn() -> String + Copy + 'static, top: f64) -> Label {
    Label::new(text).style(move |s| {
        s.width_full()
            .margin_top(top)
            .font_size(12.0)
            .text_wrap()
            .color(app.colours().danger)
            .apply_if(text().is_empty(), |s| s.hide())
    })
}

fn issues(app: App) -> impl IntoView {
    message(app, move || issue_lines(app).join("\n"), 8.0)
}

fn options(app: App) -> impl IntoView {
    let graph = app.graph;
    let text = move |text: Text| move || app.t(text);
    let directed = tick_box(
        app,
        text(texts::G_DIRECTED),
        move || graph.graph.with(|graph| graph.directed),
        move |on| graph.set_directed(on),
    );
    let header = tick_box(
        app,
        text(texts::G_HEADER),
        move || graph.header.get(),
        move |on| graph.set_header(on),
    );
    let weights = tick_box(
        app,
        text(texts::G_WEIGHTS),
        move || graph.weights_open.get(),
        move |on| graph.show_weights(on),
    );
    Stack::vertical()
        .children((directed, header, weights, node_weights(app)))
        .style(|s| s.width_full().items_start().margin_top(6.0))
}

/// The line with a weight for each node.
fn node_weights(app: App) -> impl IntoView {
    let graph = app.graph;
    let typed = RwSignal::new(graph.weights.get_untracked());
    Effect::new(move |_| {
        let weights = graph.weights.get();
        if typed.get_untracked() != weights {
            typed.set(weights);
        }
    });
    Effect::new(move |_| {
        let text = typed.get();
        Effect::untrack(|| graph.type_weights(text));
    });
    let input = field(app, TextInput::new(typed))
        .style(|s| s.width_full().font_family(crate::editor::CODE_FONT.to_string()));
    let help = move || {
        let names = graph.graph.with(|graph| {
            let names: Vec<_> = graph.nodes.iter().take(NAMES).map(|n| n.name.as_str()).collect();
            let more = if graph.nodes.len() > NAMES { " …" } else { "" };
            names.join(" ") + more
        });
        fill(app.t(texts::G_WEIGHTS_HELP), &[&names])
    };
    let wrong = move || match graph.weight_issue.get() {
        Some(WeightIssue::Many { found, wanted }) => {
            fill(app.t(texts::G_WEIGHTS_MANY), &[&found.to_string(), &wanted.to_string()])
        }
        Some(WeightIssue::Name) => app.t(texts::G_WEIGHTS_NAME).into(),
        None => String::new(),
    };
    Stack::vertical()
        .children((note(app, input, help).style(|s| s.width_full()), message(app, wrong, 4.0)))
        .style(move |s| {
            s.width_full().margin_vert(4.0).apply_if(!graph.weights_open.get(), |s| s.hide())
        })
}

/// A button that opens a menu.
fn menu_button(
    app: App,
    text: Text,
    chevron: bool,
    width: f64,
    owner: Owner,
    items: impl Fn() -> Vec<Item> + 'static,
) -> Stack {
    let mark = icon(icons::CHEVRON_DOWN, 14.0)
        .style(move |s| s.color(app.colours().muted).apply_if(!chevron, |s| s.hide()));
    let view = Stack::horizontal()
        .children((Label::new(move || app.t(text)), mark))
        .style(move |s| button_look(s, app.colours(), false).padding_horiz(10.0));
    opens(app, view, owner, width, items)
}

fn buttons(app: App, random_form: Stack) -> impl IntoView {
    let graph = app.graph;
    let button = move |text: Text, action: Rc<dyn Fn()>| {
        Button::new()
            .children(Label::new(move || app.t(text)))
            .on_click(move |_| action())
            .style(move |s| button_look(s, app.colours(), false).padding_horiz(10.0))
    };
    let link = button(texts::G_COPY_LINK, Rc::new(move || app.copy_graph_link()));
    Stack::vertical()
        .children((
            menu_button(app, texts::G_FROM_TEST, false, TESTS_MENU, Owner::GraphTests, move || {
                test_menu(app)
            }),
            button(texts::G_TO_TEST, Rc::new(move || app.graph_to_test())),
            note(app, link, move || app.t(texts::G_KEPT).into()),
            button(
                texts::G_RANDOM,
                Rc::new(move || graph.random_open.update(|open| *open = !*open)),
            )
            .style(move |s| {
                s.apply_if(graph.random_open.get(), |s| s.background(app.colours().chosen))
            }),
            random_form,
            menu_button(app, texts::G_SHARE, true, SHARE_MENU, Owner::GraphShare, move || {
                share_menu(app)
            }),
        ))
        .style(|s| s.width_full().items_start().gap(8.0))
}

fn test_menu(app: App) -> Vec<Item> {
    let tests = app.graph_tests();
    if tests.is_empty() {
        return vec![Item::disabled(app.t(texts::G_NO_TEST))];
    }
    let rows = tests
        .into_iter()
        .map(|(name, input)| Item::choice(name, false, move || app.graph_from(&input)));
    rows.collect()
}

fn share_menu(app: App) -> Vec<Item> {
    let is_empty = app.graph.graph.with(|graph| graph.nodes.is_empty());
    // An empty graph is nothing to share.
    let row = |text: Text, action: Rc<dyn Fn()>| {
        if is_empty {
            Item::disabled(app.t(text))
        } else {
            Item::choice(app.t(text), false, move || action())
        }
    };
    vec![
        row(texts::G_COPY_LIST, Rc::new(move || app.copy_graph_list())),
        Item::choice(app.t(texts::G_PASTE_LINK), false, move || app.paste_graph_link()),
        Item::Line,
        row(texts::G_PNG, Rc::new(move || app.save_graph(true))),
        row(texts::G_SVG, Rc::new(move || app.save_graph(false))),
    ]
}

/// The number that was typed, inside the limits. `None` when there is none.
fn number(text: &str, least: usize, most: usize) -> Option<usize> {
    let text = text.trim();
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // One that is too long for the type is too large in any case.
    Some(text.parse().unwrap_or(usize::MAX).clamp(least, most))
}

fn random_form(app: App) -> Stack {
    let graph = app.graph;
    let options = graph.options;
    let kinds = [
        (Kind::Connected, texts::G_K_CONNECTED),
        (Kind::Tree, texts::G_K_TREE),
        (Kind::Dag, texts::G_K_DAG),
        (Kind::Any, texts::G_K_ANY),
    ];
    let kinds = kinds.map(|(kind, text)| (kind, Rc::new(move || app.t(text)) as Name));
    let kind = choices(
        app,
        kinds.into(),
        move || options.with(|options| options.kind),
        move |kind| options.update(|options| options.kind = kind),
    )
    // Else the four are a little too wide.
    .style(|s| s.font_size(12.0));
    let has_edges = move || options.with(|options| options.kind != Kind::Tree);
    let has_weights = move || options.with(|options| options.weights || options.node_weights);
    let numbers = Stack::horizontal()
        .children((
            number_field(app, texts::G_N, 1..=MAX_NODES, |options| &mut options.nodes),
            number_field(app, texts::G_M, 0..=MAX_EDGES, |options| &mut options.edges)
                .style(move |s| s.apply_if(!has_edges(), |s| s.hide())),
        ))
        .style(|s| s.width_full().gap(8.0));
    let weights = tick_box(
        app,
        move || app.t(texts::G_WITH_WEIGHTS),
        move || options.with(|options| options.weights),
        move |on| options.update(|options| options.weights = on),
    );
    let node_weights = tick_box(
        app,
        move || app.t(texts::G_WITH_NODE_WEIGHTS),
        move || options.with(|options| options.node_weights),
        move |on| options.update(|options| options.node_weights = on),
    );
    let most = number_field(app, texts::G_MAX_WEIGHT, 1..=MAX_WEIGHT, |o| &mut o.max_weight);
    let make = text_button(app, texts::G_GENERATE, true, move || graph.make_random());
    Stack::vertical()
        .children((
            kind,
            numbers,
            Stack::vertical().children((weights, node_weights)).style(|s| s.items_start()),
            Stack::horizontal()
                .children(most)
                .style(move |s| s.width_full().apply_if(!has_weights(), |s| s.hide())),
            make,
        ))
        .style(move |s| {
            s.width_full()
                .items_start()
                .gap(8.0)
                .padding_vert(4.0)
                .apply_if(!graph.random_open.get(), |s| s.hide())
        })
}

/// A number of the random graph, with its name above. Enter makes the graph.
fn number_field(
    app: App,
    name: Text,
    limits: std::ops::RangeInclusive<usize>,
    of: fn(&mut Options) -> &mut usize,
) -> Stack {
    let options = app.graph.options;
    let now = move || of(&mut options.get_untracked()).to_string();
    let typed = RwSignal::new(now());
    Effect::new(move |_| {
        if let Some(number) = number(&typed.get(), *limits.start(), *limits.end()) {
            options.update(|options| *of(options) = number);
        }
    });
    // What is really used: a number outside the limits, or none, does not stay there.
    let settle = move || {
        if typed.get_untracked() != now() {
            typed.set(now());
        }
    };
    let input = field(app, TextInput::new(typed))
        .style(|s| s.width_full())
        .on_event_cont(listener::FocusLost, move |_, _| settle())
        .on_enter(move || {
            settle();
            app.graph.make_random();
        });
    let name = Label::new(move || app.t(name))
        .style(move |s| s.font_size(12.0).color(app.colours().muted));
    Stack::vertical()
        .children((name, input))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).gap(4.0))
}

fn said(app: App) -> Label {
    let said = app.graph.said;
    message(app, move || said.get().map(|said| said.text).unwrap_or_default(), 12.0).style(
        move |s| {
            let c = app.colours();
            let bad = said.with(|said| said.as_ref().is_some_and(|said| said.bad));
            s.color(if bad { c.danger } else { c.muted })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_number_stays_inside_the_limits() {
        assert_eq!(number("12", 1, 200), Some(12));
        assert_eq!(number(" 0 ", 1, 200), Some(1));
        assert_eq!(number("99999999999999999999999999", 1, 200), Some(200));
        for none in ["", "  ", "-5", "1.5", "tám"] {
            assert_eq!(number(none, 1, 200), None, "{none}");
        }
    }
}
