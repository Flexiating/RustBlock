//! The cases of the site's own tests, and a comparison with what the site's code gives.
//!
//! `site.json` was written by the site's TypeScript (`src/lib/graph/`), not by hand.

use std::collections::HashSet;

use serde_json::Value;

use super::algorithms::{Algorithm, EdgeState, Fault, NodeState, Run, run};
use super::layout::{force_part, force_step, settle, tree};
use super::list::{Issue, Problem, WeightIssue};
use super::random::{Kind, Options, random};
use super::shapes::{bounds, edge_shapes, svg, weight_spots};
use super::{Graph, MAX_EDGES, MAX_NODES, link, list};

fn make(text: &str, directed: bool, header: bool) -> Graph {
    list::apply(&Graph { directed, ..Graph::default() }, &list::parse(text, header))
}

fn names(graph: &Graph) -> Vec<&str> {
    graph.nodes.iter().map(|n| n.name.as_str()).collect()
}

/// The numbers of the site's tests, with the rounding of JavaScript.
fn seeded(seed: u64) -> impl FnMut() -> f64 {
    let mut seed = seed as f64;
    move || {
        seed = (seed * 1_103_515_245.0 + 12_345.0) % 2_147_483_648.0;
        seed / 2_147_483_648.0
    }
}

fn site() -> Value {
    serde_json::from_str(include_str!("site.json")).unwrap()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

#[track_caller]
fn near(got: f64, want: &Value, what: &str) {
    assert!((got - want.as_f64().unwrap()).abs() < 1e-6, "{what}: {got}, not {want}");
}

#[test]
fn gives_what_the_site_gives() {
    for case in site()["cases"].as_array().unwrap() {
        let source = text(&case["text"]);
        let header = case["header"].as_bool().unwrap();
        let mut graph = make(source, case["directed"].as_bool().unwrap(), header);
        for (i, node) in graph.nodes.iter_mut().enumerate().filter(|(i, _)| i % 3 == 1) {
            node.weight = Some((i * 7).to_string());
            node.colour = Some((i % 6 + 1) as u8);
        }
        assert_eq!(serde_json::json!(names(&graph)), case["names"], "{source}");
        assert_eq!(list::format(&graph, false), text(&case["plain"]));
        assert_eq!(list::input(&graph, true), text(&case["full"]));
        assert_eq!(list::starts_with_header(source), case["starts"].as_bool().unwrap());
        assert_eq!(link::encode(&graph), text(&case["link"]), "{source}");

        let start = case["start"].as_str().and_then(|s| graph.find(s));
        let mut laid = graph.clone();
        tree(&mut laid, start);
        let mut settled = graph.clone();
        settle(&mut settled, 60);
        for (graph, want) in [(laid, &case["tree"]), (settled, &case["settled"])] {
            for (node, want) in graph.nodes.iter().zip(want.as_array().unwrap()) {
                near(node.x, &want[0], &node.name);
                near(node.y, &want[1], &node.name);
            }
        }

        for (shape, want) in edge_shapes(&graph).iter().zip(case["shapes"].as_array().unwrap()) {
            assert_eq!(shape.path(), text(&want[0]), "{source}");
            assert_eq!(shape.arrow_path().unwrap_or_default(), text(&want[1]), "{source}");
            near(shape.label.0, &want[2], "x of a weight");
            near(shape.label.1, &want[3], "y of a weight");
        }
        for (node, spot) in graph.nodes.iter().zip(weight_spots(&graph)) {
            let want = &case["spots"][&node.name];
            assert_eq!(spot.is_some(), !want.is_null());
            if let Some(spot) = spot {
                near(spot.x, &want[0], "x of a node's weight");
                near(spot.y, &want[1], "y of a node's weight");
                assert_eq!(if spot.from_left { "start" } else { "end" }, text(&want[2]));
            }
        }
        assert_eq!(svg(&graph), text(&case["svg"]));

        for algorithm in Algorithm::ALL {
            let name = format!("{algorithm:?}").to_lowercase();
            let want = &case["runs"][&name];
            match run(algorithm, &graph, start) {
                Ok(run) => {
                    let steps: Vec<_> =
                        (0..run.steps.len()).map(|i| told(&graph, &run, i)).collect();
                    assert_eq!(serde_json::json!(steps), want["steps"], "{name} of {source}");
                    assert_eq!(run.cost, text(&want["cost"]));
                    assert_eq!(format!("{:?}", run.line).to_lowercase(), text(&want["list"]));
                }
                Err(fault) => {
                    let (kind, at) = match &fault {
                        Fault::Weight(at) => ("weight", at.as_str()),
                        Fault::Negative(at) => ("negative", at.as_str()),
                        Fault::Empty => ("empty", ""),
                        Fault::Start => ("start", ""),
                        Fault::Directed => ("directed", ""),
                        Fault::Undirected => ("undirected", ""),
                        Fault::Cycle => ("cycle", ""),
                    };
                    assert_eq!((kind, at), (text(&want["error"]), text(&want["at"])), "{name}");
                }
            }
        }
    }
}

/// A step in the words of `site.json`.
fn told(graph: &Graph, run: &Run, at: usize) -> String {
    let picture = run.picture(at);
    let step = &run.steps[at];
    let mut key = format!("{:?}", step.note);
    key[..1].make_ascii_lowercase();
    let nodes: String = picture
        .nodes
        .iter()
        .map(|state| match state {
            None => '-',
            Some(NodeState::Waiting) => 'w',
            Some(NodeState::Active) => 'a',
            Some(NodeState::Done) => 'd',
            Some(NodeState::Cut) => 'c',
        })
        .collect();
    let edges: String = picture
        .edges
        .iter()
        .map(|state| match state {
            None => '-',
            Some(EdgeState::Active) => 'a',
            Some(EdgeState::Tree) => 't',
            Some(EdgeState::Skipped) => 's',
        })
        .collect();
    let line: Vec<_> = step.line.iter().map(|at| graph.nodes[*at].name.as_str()).collect();
    [key, step.values.join("|"), line.join(" "), nodes, edges, picture.tags.join(" ")].join("; ")
}

#[test]
fn random_graphs_are_those_of_the_site() {
    for want in site()["random"].as_array().unwrap() {
        let kind = match text(&want["kind"]) {
            "tree" => Kind::Tree,
            "connected" => Kind::Connected,
            "dag" => Kind::Dag,
            _ => Kind::Any,
        };
        let number = |name: &str| want[name].as_u64().unwrap() as usize;
        let options = Options {
            kind,
            nodes: number("n"),
            edges: number("m"),
            weights: true,
            node_weights: true,
            max_weight: 9,
        };
        let graph = random(&options, seeded(number("seed") as u64));
        assert_eq!(list::format(&graph, false), text(&want["edges"]), "{kind:?}");
        assert_eq!(list::format_weights(&graph), text(&want["nodeWeights"]));
    }
}

#[test]
fn random_graphs_have_the_right_size_and_shape() {
    for kind in Kind::ALL {
        for seed in 1..=25_usize {
            let nodes = 1 + seed % 9;
            let options = Options {
                kind,
                nodes,
                edges: seed,
                weights: true,
                node_weights: false,
                max_weight: 5,
            };
            let mut graph = random(&options, seeded(seed as u64));
            graph.directed = kind == Kind::Dag;
            let most = nodes * (nodes - 1) / 2;
            let count = match kind {
                Kind::Tree => nodes - 1,
                Kind::Connected => seed.max(nodes - 1).min(most),
                Kind::Dag | Kind::Any => seed.min(most),
            };
            assert_eq!((graph.nodes.len(), graph.edges.len()), (nodes, count), "{kind:?}");
            let pairs: HashSet<_> =
                graph.edges.iter().map(|e| (e.u.min(e.v), e.u.max(e.v))).collect();
            assert!(pairs.len() == count && pairs.iter().all(|(u, v)| u != v));
            if matches!(kind, Kind::Tree | Kind::Connected) {
                let run = run(Algorithm::Bfs, &graph, Some(0)).unwrap();
                assert_eq!(run.steps.last().unwrap().values[1], nodes.to_string());
            }
            if kind == Kind::Dag {
                assert!(run(Algorithm::Topo, &graph, None).is_ok());
            }
        }
    }
    // More than there is room for, and nothing at all.
    let mut options = Options { kind: Kind::Any, nodes: 9999, edges: 99_999, ..Options::default() };
    let graph = random(&options, seeded(1));
    assert_eq!((graph.nodes.len(), graph.edges.len()), (MAX_NODES, MAX_EDGES));
    options.nodes = 0;
    assert_eq!(random(&options, seeded(1)).nodes.len(), 1);
}

#[test]
fn reads_nodes_edges_and_weights() {
    let list = list::parse("3 1 5\n\n10\r\n1, 2", false);
    assert_eq!(list.names, ["1", "2", "3", "10"]);
    let edges: Vec<_> = list.edges.iter().map(|e| (e.u, e.v, e.weight.as_deref())).collect();
    assert_eq!(edges, [(2, 0, Some("5")), (0, 1, None)]);
    assert!(list.issues.is_empty());
    assert_eq!(list::parse("b a", false).names, ["b", "a"]);
}

#[test]
fn a_first_line_with_two_numbers_adds_nodes() {
    assert_eq!(list::parse("4 1\n2 3", true).names, ["1", "2", "3", "4"]);
    assert_eq!(list::parse("3 1\n0 2", true).names, ["0", "1", "2"]);
    let issues = |text| list::parse(text, true).issues;
    assert_eq!(
        issues("3 2\n1 2"),
        [Issue { line: 1, problem: Problem::Count { wanted: 2, found: 1 } }]
    );
    assert_eq!(issues("a b c"), [Issue { line: 1, problem: Problem::Header }]);
}

#[test]
fn skips_bad_lines_and_keeps_the_limits() {
    let list = list::parse("1 2 3 4\n1 2\nwaytoolonglabel 2", false);
    assert_eq!(list.edges.len(), 1);
    let bad = |line, problem| Issue { line, problem };
    assert_eq!(list.issues, [bad(1, Problem::Tokens), bad(3, Problem::Name)]);
    let many: String = (0..MAX_NODES + 5).map(|i| format!("{i}\n")).collect();
    assert_eq!(list::parse(&many, false).names.len(), MAX_NODES);
    assert_eq!(list::parse("999999 0", true).names.len(), MAX_NODES);
    let many = "1 2\n".repeat(MAX_EDGES + 1);
    let list = list::parse(&many, false);
    assert_eq!(list.edges.len(), MAX_EDGES);
    assert_eq!(list.issues, [bad(MAX_EDGES + 1, Problem::Edges)]);
}

#[test]
fn what_is_written_reads_back_the_same() {
    let cases = [
        ("1 2 7\n2 3\n9", false),
        ("5 2\n1 2\n4 5", true),
        ("a b\nc", true),
        ("1 1\n1 2\n1 2", false),
        ("", false),
        ("7 7", false),
        ("3 0", true),
    ];
    for (text, header) in cases {
        let graph = make(text, false, header);
        for header in [false, true] {
            let back = list::parse(&list::format(&graph, header), header);
            let set = |all: Vec<&str>| all.into_iter().map(String::from).collect::<HashSet<_>>();
            assert_eq!(set(back.names.iter().map(|n| n.as_str()).collect()), set(names(&graph)));
            assert!(back.issues.is_empty(), "{text:?}");
            let again = list::apply(&graph, &back);
            assert_eq!(list::format(&again, header), list::format(&graph, header));
        }
    }
}

#[test]
fn nodes_that_stay_keep_their_place() {
    let mut graph = make("1 2", false, false);
    (graph.nodes[0].x, graph.nodes[0].y) = (500.0, 7.0);
    let next = list::apply(&graph, &list::parse("1 2\n1 3", false));
    assert_eq!((next.nodes[0].x, next.nodes[0].y), (500.0, 7.0));
    assert!((next.nodes[2].x - 500.0).hypot(next.nodes[2].y - 7.0) < 80.0);
    assert_eq!(next.free_name(), "4");
}

#[test]
fn removing_and_renaming_keep_the_edges_right() {
    let mut graph = make("1 2 a\n2 3 b\n3 4 c\n4 1 d", false, false);
    graph.remove_node(1);
    assert_eq!(list::format(&graph, false), "3 4 c\n4 1 d");
    graph.rename(0, "9");
    assert_eq!(names(&graph), ["3", "4", "9"]);
    assert_eq!(list::format(&graph, false), "3 4 c\n4 9 d");
    let at = graph.add_node(5.0, 6.0).unwrap();
    assert_eq!((at, names(&graph)), (0, vec!["1", "3", "4", "9"]));
    assert_eq!(list::format(&graph, false), "1\n3 4 c\n4 9 d");
}

#[test]
fn node_weights_are_one_line_in_the_order_of_the_nodes() {
    let mut graph = make("1\n2\n3\n4", false, false);
    assert_eq!(list::apply_weights(&mut graph, "5 - -7"), None);
    let weights: Vec<_> = graph.nodes.iter().map(|n| n.weight.as_deref()).collect();
    assert_eq!(weights, [Some("5"), None, Some("-7"), None]);
    assert_eq!(list::format_weights(&graph), "5 - -7");
    let mut two = make("1\n2", false, false);
    let many = Some(WeightIssue::Many { found: 3, wanted: 2 });
    assert_eq!(list::apply_weights(&mut two, "1 2 3"), many);
    assert_eq!(list::apply_weights(&mut two, "1234567890123 2"), Some(WeightIssue::Name));
    assert_eq!(two.nodes[0].weight, None);
}

#[test]
fn damaged_links_are_refused() {
    let coded = |text: &str| link::to_code(text.as_bytes());
    let long: Vec<_> = (0..201).map(|i| format!("[\"{i}\",0,0]")).collect();
    for bad in [
        "".into(),
        "!!!".into(),
        "abc".into(),
        coded("{}"),
        coded("[2,0,[],[]]"),
        coded("[1,0,[[\"1\",0,0],[\"1\",5,5]],[]]"),
        coded("[1,0,[[\"1\",0,0]],[[0,4]]]"),
        coded("[1,0,[[\"1\",0,0]],[[0,-1]]]"),
        coded("[1,0,[[\"1\",0,0]],[[0,0.5]]]"),
        coded("[1,0,[[\"1\",1e9,0]],[]]"),
        coded("[1,0,[[\"a b\",0,0]],[]]"),
        coded("[1,0,[[\"1\",0,0,\"a b\"]],[]]"),
        coded("[1,0,[[\"1\",0,0,\"\",7]],[]]"),
        coded("[1,0,[[\"1\",0,0,\"\",-1]],[]]"),
        coded("[1,0,[[\"1\",0,0,\"\",1.5]],[]]"),
        coded("[1,0,[[\"1\",0,0,4]],[]]"),
        coded(&format!("[1,0,[{}],[]]", long.join(","))),
        coded(&"[".repeat(40_000)),
        link::to_code(&[0xff, 0xfe]),
        "A".repeat(70_000),
    ] {
        assert_eq!(link::decode(&bad), None, "{bad:.60}");
    }
    assert!(link::decode(&coded("[1,0,[[\"1\",0,0,\"4\",6]],[]]")).is_some());
}

#[test]
fn a_link_brings_the_same_graph_back() {
    let mut graph = make("Hà Nội 5\nđ é -3", true, false);
    graph.nodes[0].weight = Some("9".into());
    graph.nodes[1].colour = Some(6);
    let back = link::decode(&link::encode(&graph)).unwrap();
    for node in &mut graph.nodes {
        (node.x, node.y) = ((node.x + 0.5).floor(), (node.y + 0.5).floor());
    }
    assert_eq!(back, graph);
    let link = link::of(&graph);
    assert!(link.starts_with("https://") && link.contains("/graph#g="));
    assert_eq!(link::code_in(&format!("  {link}\n")), Some(link::encode(&graph).as_str()));
    assert_eq!(link::code_in("1 2\n2 3"), None);
    assert_eq!(link::code_in("see #g=abc and more"), None);
}

#[test]
fn two_halves_of_a_layout_step_go_about_as_far_as_one() {
    let start = make("1 2\n2 3\n3 1\n4 1", false, false);
    let (mut whole, mut halves) = (start.clone(), start);
    settle(&mut whole, 20);
    halves.clone_from(&whole);
    let before = whole.clone();
    let longest = force_step(&mut whole, 1.0, None);
    for _ in 0..2 {
        force_part(&mut halves, 1.0, None, 0.5);
    }
    for ((a, b), old) in whole.nodes.iter().zip(&halves.nodes).zip(&before.nodes) {
        assert!((a.x - b.x).hypot(a.y - b.y) < longest * 0.2);
        assert!((b.x - old.x).hypot(b.y - old.y) <= longest * 1.01);
    }
}

#[test]
fn the_layout_spreads_nodes_and_comes_to_rest() {
    let mut graph = make("1 2\n2 3\n3 1\n4", false, false);
    graph.nodes.iter_mut().for_each(|n| (n.x, n.y) = (0.0, 0.0));
    settle(&mut graph, 300);
    for (i, a) in graph.nodes.iter().enumerate() {
        for b in &graph.nodes[..i] {
            assert!((a.x - b.x).hypot(a.y - b.y) > 40.0);
        }
    }
    // The answer is how far the node went that moved most.
    assert!(force_step(&mut graph, 0.01, None) < 0.5);
    let (x, y) = (graph.nodes[0].x, graph.nodes[0].y);
    graph.nodes[1].x += 50.0;
    assert!(force_step(&mut graph, 1.0, Some(0)) > 1.0);
    assert_eq!((graph.nodes[0].x, graph.nodes[0].y), (x, y));
}

#[test]
fn shortest_ways_agree_with_floyd_and_warshall() {
    for seed in 1..=40_u64 {
        let options = Options {
            kind: Kind::Any,
            nodes: 7,
            edges: 11,
            weights: true,
            node_weights: false,
            max_weight: 9,
        };
        let mut graph = random(&options, seeded(seed));
        graph.directed = seed % 2 == 0;
        let far = f64::INFINITY;
        let mut ways = [[far; 7]; 7];
        (0..7).for_each(|i| ways[i][i] = 0.0);
        for edge in &graph.edges {
            let weight: f64 = edge.weight.as_ref().unwrap().parse().unwrap();
            ways[edge.u][edge.v] = ways[edge.u][edge.v].min(weight);
            if !graph.directed {
                ways[edge.v][edge.u] = ways[edge.u][edge.v];
            }
        }
        for k in 0..7 {
            for i in 0..7 {
                for j in 0..7 {
                    ways[i][j] = ways[i][j].min(ways[i][k] + ways[k][j]);
                }
            }
        }
        let run = run(Algorithm::Dijkstra, &graph, Some(0)).unwrap();
        let picture = run.picture(run.steps.len() - 1);
        for (tag, way) in picture.tags.iter().zip(ways[0]) {
            assert_eq!(*tag, if way == far { "∞".into() } else { way.to_string() });
        }
    }
}

#[test]
fn the_largest_graph_is_no_trouble() {
    let options = Options {
        kind: Kind::Connected,
        nodes: MAX_NODES,
        edges: MAX_EDGES,
        weights: true,
        node_weights: true,
        max_weight: 1_000_000,
    };
    let graph = random(&options, seeded(7));
    let start = std::time::Instant::now();
    for algorithm in Algorithm::ALL {
        if let Ok(run) = run(algorithm, &graph, Some(0)) {
            run.picture(run.steps.len() - 1);
        }
    }
    // A thousandth of this is usual. It only has to be nothing that grows out of hand.
    assert!(start.elapsed().as_secs() < 5);
    assert_eq!(link::decode(&link::encode(&graph)).unwrap().edges.len(), MAX_EDGES);
}

#[test]
fn bounds_hold_every_node_and_do_not_blow_up_a_small_graph() {
    let mut graph = make("1 2", false, false);
    (graph.nodes[0].x, graph.nodes[0].y) = (-900.0, 0.0);
    (graph.nodes[1].x, graph.nodes[1].y) = (900.0, 40.0);
    let all = bounds(&graph.nodes, 56.0, (420.0, 300.0));
    assert!(all.x < -900.0 && all.x + all.width > 900.0 && all.height == 300.0);
    assert_eq!(bounds(&[], 56.0, (420.0, 300.0)).width, 420.0);
}

#[test]
fn takes_the_graph_out_of_the_input_of_a_problem() {
    use list::{InputFault, from_input};
    let read =
        |text: &str| from_input(text).map(|(graph, header)| (list::input(&graph, header), header));
    let same = |text: &str| assert_eq!(read(text), Ok((text.to_string(), true)));
    same("3 2\n1 2\n2 3");
    same("4 2\n1 2 7\n2 3 5");
    // With the weights of the nodes.
    same("4 3\n5 6 7 8\n1 2\n2 3\n3 4");
    // A tree has only the number of nodes in front.
    assert_eq!(read("3\n1 2\n1 3\n"), Ok(("3 2\n1 2\n1 3".into(), true)));
    // More on the first line, and queries behind the edges.
    assert_eq!(read("3 2 1 3\n1 2\n2 3\n2\n1 3"), Ok(("3 2\n1 2\n2 3".into(), true)));
    // Without a first line.
    assert_eq!(read("1 2\n2 3\n5 1"), Ok(("1 2\n2 3\n5 1".into(), false)));
    for text in ["", "5", "5\n1 2 3 4 5", "xin chào các bạn nhé", "3 2 1 4\n1 2"] {
        assert_eq!(read(text), Err(InputFault::NotAGraph), "{text:?}");
    }
    let large: String = (1..=300).map(|i| format!("{i} {}\n", i + 1)).collect();
    assert_eq!(read(&format!("301 300\n{large}")), Err(InputFault::TooLarge));
}
