use std::path::Path;

use super::*;
use crate::compile::{self, Stopper};
use crate::settings::{CompilerSettings, Debugging};
use crate::toolchain;

const CODE: &str = r#"#include <bits/stdc++.h>
using namespace std;
int n, a[5];
struct P { int x; string s; };
int twice(int x) {
    int y = x * 2;
    return y;
}
int main() {
    cout << "n = ";
    cin >> n;
    vector<int> v = {1, 2, n};
    map<string, int> m = {{"số", 4}};
    P p{3, "xin chào"};
    vector<pair<int, char>> q = {{1, 'x'}};
    v.push_back(twice(n));
    int last = v.back();
    cout << last << endl;
    return 3;
}
"#;

struct Bench {
    folder: tempfile::TempDir,
    running: Running,
    debugger: Debugger,
    events: Receiver<Event>,
}

fn tools() -> Vec<DebugTool> {
    let compiler = toolchain::compiler(None).expect("a C++ compiler");
    let mut all: Vec<_> = toolchain::debugger(&compiler, None).into_iter().collect();
    // Both can be tested on Linux, where RustBlock is developed.
    let lldb = PathBuf::from("/usr/bin/lldb-dap-18");
    if lldb.is_file() {
        all.push(DebugTool::Lldb(lldb));
    }
    assert!(!all.is_empty(), "a debugger");
    all
}

impl Bench {
    fn new(tool: &DebugTool, code: &str, input: Option<&str>, lines: &[usize]) -> Self {
        Self::with(tool, code, input, lines, &Debugging::default())
    }

    fn with(
        tool: &DebugTool,
        code: &str,
        input: Option<&str>,
        lines: &[usize],
        options: &Debugging,
    ) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let work = folder.path().join("Bài tập số 1");
        std::fs::create_dir(&work).unwrap();
        let source = work.join("bài 1.cpp");
        std::fs::write(&source, code).unwrap();
        let compiler = toolchain::compiler(None).unwrap();
        let cache = folder.path().join("cache");
        let built = compile::build_for_debugger(
            &CompilerSettings::default(),
            &compiler,
            &source,
            &cache,
            &Stopper::default(),
        )
        .unwrap();
        let task = Task {
            tool: tool.clone(),
            program: built.program.expect("it compiles"),
            folder: work,
            libraries: compiler.path.parent().map(Path::to_path_buf),
            input: input.map(Into::into),
            output_file: None,
            temporary: None,
            breakpoints: lines.iter().copied().collect(),
            stop_at_main: lines.is_empty(),
            run_to: None,
            watches: vec!["n + 1".into()],
            code: code.into(),
            options: options.clone(),
            cache,
        };
        let (sender, events) = channel();
        let (running, debugger) = start(task, move |event| {
            let _ = sender.send(event);
        })
        .unwrap();
        Self { folder, running, debugger, events }
    }

    fn next(&self) -> Event {
        loop {
            match self.events.recv_timeout(Duration::from_secs(50)).expect("an event") {
                Event::Output | Event::Resumed => {}
                event => return event,
            }
        }
    }

    #[track_caller]
    fn pause(&self) -> Arc<Pause> {
        match self.next() {
            Event::Paused(pause) => pause,
            other => panic!("{other:?}, output {:?}", self.output()),
        }
    }

    #[track_caller]
    fn go(&self, go: Go) -> Arc<Pause> {
        self.debugger.send(Command::Go(go));
        self.pause()
    }

    fn output(&self) -> String {
        self.running.terminal.lock().unwrap().lines().collect::<Vec<_>>().join("\n")
    }
}

fn line(pause: &Pause) -> usize {
    pause.frames[pause.frame].line
}

#[track_caller]
fn value(of: &[Variable], name: &str) -> String {
    let found = of.iter().find(|variable| variable.name == name);
    found.unwrap_or_else(|| panic!("no {name} in {of:#?}")).value.clone()
}

#[test]
fn steps_and_shows_variables() {
    for tool in tools() {
        let bench = Bench::new(&tool, CODE, Some("5\n"), &[16]);
        let pause = bench.pause();
        assert_eq!(line(&pause), 16, "{tool:?}");
        assert_eq!(value(&pause.locals, "v"), "{1, 2, 5}");
        assert_eq!(value(&pause.locals, "m"), "{[\"số\"] = 4}");
        assert_eq!(value(&pause.locals, "p"), "{x = 3, s = \"xin chào\"}");
        assert_eq!(value(&pause.locals, "q"), "{(1, 'x')}");
        assert!(pause.locals.iter().all(|v| v.name != "last"), "declared further down");
        assert_eq!(value(&pause.globals, "n"), "5");
        assert_eq!(value(&pause.globals, "a"), "{0, 0, 0, 0, 0}");
        let v = pause.locals.iter().find(|v| v.name == "v").unwrap();
        assert_eq!((v.kind.as_str(), v.parts.len()), ("vector<int>", 3));

        let inside = bench.go(Go::Into);
        assert_eq!((inside.frames[0].function.as_str(), line(&inside)), ("twice", 6), "{tool:?}");
        assert_eq!((inside.arguments.len(), value(&inside.arguments, "x").as_str()), (1, "5"));
        assert!(inside.locals.iter().all(|v| v.name != "x"));
        bench.debugger.send(Command::Frame(1));
        let outside = bench.pause();
        assert_eq!((outside.frame, line(&outside)), (1, 16));
        assert_eq!(value(&outside.locals, "v"), "{1, 2, 5}");
        assert_eq!(line(&bench.go(Go::Next)), 7);
        bench.go(Go::Out);
        let after = bench.go(Go::Next);
        assert_eq!(line(&after), 17, "{tool:?}");
        assert_eq!(value(&after.locals, "v"), "{1, 2, 5, 10}");
        bench.debugger.send(Command::Go(Go::Continue));
        assert!(matches!(bench.next(), Event::Ended(Ending::Finished(3), _)), "{tool:?}");
        assert_eq!(bench.output(), "n = 10\n", "{tool:?}");
    }
}

#[test]
fn takes_typed_input_and_new_breakpoints() {
    for tool in tools() {
        let bench = Bench::new(&tool, CODE, None, &[]);
        // The line of `main` itself or the one after it.
        assert!([9, 10].contains(&line(&bench.pause())), "{tool:?}");
        bench.debugger.send(Command::Breakpoints([18].into()));
        bench.debugger.send(Command::Go(Go::Continue));
        for _ in 0..500 {
            if bench.output().contains("n = ") {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        bench.running.type_text("4é");
        bench.running.backspace();
        bench.running.type_text("\n");
        let pause = bench.pause();
        assert_eq!((line(&pause), value(&pause.locals, "last").as_str()), (18, "8"), "{tool:?}");
        // Without a stop in what comes after `main`.
        assert_eq!(line(&bench.go(Go::Next)), 19);
        assert_eq!(line(&bench.go(Go::Next)), 20);
        bench.debugger.send(Command::Go(Go::Next));
        assert!(matches!(bench.next(), Event::Ended(Ending::Finished(3), _)), "{tool:?}");
        assert_eq!(bench.output(), "n = 4\n8\n", "{tool:?}");
        let left = std::fs::read_dir(bench.folder.path().join("cache/tests")).unwrap().count();
        assert_eq!(left, 0);
    }
}

#[test]
fn runs_to_a_line_once() {
    let code = "int main() {\n    int sum = 0;\n    for (int i = 0; i < 3; i++) {\n        sum += i;\n        sum *= 2;\n    }\n    return sum;\n}\n";
    for tool in tools() {
        let bench = Bench::new(&tool, code, Some(""), &[2]);
        assert_eq!(line(&bench.pause()), 2);
        assert_eq!(line(&bench.go(Go::To(5))), 5, "{tool:?}");
        // The loop comes by again, and nothing stops there.
        assert_eq!(line(&bench.go(Go::To(7))), 7, "{tool:?}");
        bench.debugger.send(Command::Go(Go::Continue));
        assert!(matches!(bench.next(), Event::Ended(Ending::Finished(8), _)), "{tool:?}");

        // A breakpoint on the way counts, and stays when the target was the same line.
        let bench = Bench::new(&tool, code, Some(""), &[2, 4]);
        bench.pause();
        assert_eq!(line(&bench.go(Go::To(7))), 4, "{tool:?}");
        assert_eq!(line(&bench.go(Go::To(4))), 4, "{tool:?}");
        assert_eq!(line(&bench.go(Go::Continue)), 4, "{tool:?}");
    }
}

#[test]
fn watches_what_was_typed() {
    let code = "#include <bits/stdc++.h>\nusing namespace std;\nint d[100005];\nstruct P { int x, y; };\nint cut(int x) {\n    return x / 2;\n}\nint main() {\n    vector<int> v = {7, 8, 9};\n    P p{3, 4};\n    int u = 2;\n    d[u] = 5;\n    v[u] = cut(8);\n    return v[u] - 4;\n}\n";
    for tool in tools() {
        let bench = Bench::new(&tool, code, Some(""), &[6, 14]);
        bench.debugger.send(Command::Watches(["d[u]", "x"].map(Into::into).into()));
        let inside = bench.pause();
        assert_eq!(line(&inside), 6);
        assert_eq!(value(&inside.watches, "x"), "8", "{tool:?}");
        assert!(value(&inside.watches, "d[u]").starts_with('<'), "{tool:?}");
        bench.go(Go::Continue);
        let all = ["d[u]", "p", "u * 2 + d[2]", "v[u]", "d", "cut(d[u])", "nothing", "u +", "v"];
        bench.debugger.send(Command::Watches(all.map(Into::into).into()));
        let Event::Watched(found) = bench.next() else { panic!("{tool:?}") };
        let shown: Vec<_> = found.iter().map(|v| v.value.as_str()).collect();
        println!("{tool:?} {shown:?}");
        assert_eq!(found.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), all);
        assert_eq!(shown[..4], ["5", "{x = 3, y = 4}", "9", "4"], "{tool:?}");
        assert!(shown[4].starts_with("{0, 0, 5, 0"), "{tool:?} {}", shown[4]);
        assert_eq!(shown[5], "2", "{tool:?}");
        assert!(shown[6].starts_with('<') && shown[7].starts_with('<'), "{tool:?} {shown:?}");
        assert_eq!(shown[8], "{7, 8, 4}", "{tool:?}");
        assert_eq!((found[0].kind.as_str(), found[1].parts.len()), ("int", 2), "{tool:?}");
        bench.debugger.send(Command::Go(Go::Continue));
        assert!(matches!(bench.next(), Event::Ended(Ending::Finished(0), _)), "{tool:?}");
    }
}

#[test]
fn shows_where_a_crash_happened() {
    let code =
        "#include <vector>\nint f(int *p) {\n    return *p;\n}\nint main() {\n    f(nullptr);\n}\n";
    for tool in tools() {
        let bench = Bench::new(&tool, code, Some(""), &[1000]);
        let pause = bench.pause();
        assert_eq!((pause.crash, line(&pause)), (Some(Crash::Memory), 3), "{tool:?}");
        bench.debugger.send(Command::Go(Go::Continue));
        assert!(matches!(bench.next(), Event::Ended(Ending::Crashed(Crash::Memory, _), _)));
    }
}

#[test]
fn hides_what_the_compiler_adds_to_a_loop() {
    let code = "#include <vector>\nint main() {\n    std::vector<int> v = {5, 6};\n    for (int x : v) {\n        v[0] += x;\n    }\n}\n";
    for tool in tools() {
        let bench = Bench::new(&tool, code, Some(""), &[5]);
        let pause = bench.pause();
        let mut names: Vec<_> = pause.locals.iter().map(|v| v.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["v", "x"], "{tool:?}");
    }
}

#[test]
fn can_be_stopped_at_any_time() {
    for tool in tools() {
        for waits in [Duration::ZERO, Duration::from_millis(1500)] {
            let bench = Bench::new(&tool, "int main() { for (;;); }", None, &[1000]);
            std::thread::sleep(waits);
            let started = Instant::now();
            bench.running.stop();
            assert!(matches!(bench.next(), Event::Ended(Ending::Stopped, _)), "{tool:?}");
            assert!(started.elapsed() < Duration::from_millis(1500), "{tool:?}");
        }
    }
}

#[test]
fn large_arrays_show_their_start_quickly() {
    let code = "#include <bits/stdc++.h>\nusing namespace std;\nconst int N = 100005;\nint a[N], big[50000000];\nlong long dp[5005][5005];\nvector<int> adj[N];\nchar s[N];\nstring names[N];\nint main() {\n    a[0] = 7; dp[0][1] = 8; adj[1] = {2, 3}; strcpy(s, \"xin\"); names[2] = \"b\";\n    int here[1000] = {4};\n    here[1]++;\n    return here[0];\n}\n";
    for tool in tools() {
        let bench = Bench::new(&tool, code, Some(""), &[12]);
        let pause = bench.pause();
        let starts = |name: &str, start: &str| {
            let of = if name == "here" { &pause.locals } else { &pause.globals };
            let value = value(of, name);
            assert!(value.starts_with(start), "{tool:?} {name}: {value}");
        };
        starts("a", "{7, 0");
        starts("big", "{0");
        starts("dp", "{{0, 8, 0");
        starts("adj", "{{}, {2, 3}, {}");
        starts("s", "\"xin\"");
        starts("names", "{\"\", \"\", \"b\"");
        starts("here", "{4, 0");
        let started = std::time::Instant::now();
        bench.go(Go::Next);
        let took = started.elapsed();
        println!("{tool:?} {took:?}");
        assert!(took < Duration::from_secs(5), "{tool:?} {took:?}");
    }
}

/// This took minutes for each step once.
#[test]
fn containers_in_containers_show_their_start_quickly() {
    let code = "#include <bits/stdc++.h>\nusing namespace std;\nint main() {\n    int n = 100;\n    vector<vector<vector<long long>>> dp(n, vector<vector<long long>>(n, vector<long long>(n, 1)));\n    queue<int> q;\n    q.push(7);\n    map<int, int> m{{5, 6}};\n    for (auto [x, y] : m)\n        n += x + y;\n    return n - 111;\n}\n";
    for tool in tools().into_iter().filter(|tool| matches!(tool, DebugTool::Gdb(_))) {
        let bench = Bench::new(&tool, code, Some(""), &[10]);
        bench.debugger.send(Command::Watches(["q.size()", "q.front()"].map(Into::into).to_vec()));
        let mut pause = bench.pause();
        let started = std::time::Instant::now();
        pause = if pause.watches.len() == 2 { pause } else { bench.go(Go::Next) };
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
        assert!(value(&pause.locals, "dp").starts_with("{{{1, 1"));
        assert_eq!(value(&pause.watches, "q.size()"), "1");
        assert_eq!(value(&pause.watches, "q.front()"), "7");
    }
}

#[test]
fn shows_where_a_division_by_zero_happened() {
    let code = "int main() {\n    volatile int zero = 0;\n    return 5 / zero;\n}\n";
    for tool in tools() {
        let bench = Bench::new(&tool, code, Some(""), &[1000]);
        let pause = bench.pause();
        // Apple's processors only have the trap that Clang adds.
        let wanted = if cfg!(target_os = "macos") { Crash::Trap } else { Crash::DivisionByZero };
        assert_eq!((pause.crash, line(&pause)), (Some(wanted), 3), "{tool:?}");
        bench.debugger.send(Command::Go(Go::Continue));
        let end = bench.next();
        assert!(matches!(end, Event::Ended(Ending::Crashed(crash, _), _) if crash == wanted));
    }
}

#[test]
fn stops_where_an_exception_is_thrown() {
    let code = "#include <vector>\n#include <cstdio>\nint main() {\n    std::vector<int> v(3);\n    try {\n        v.at(9);\n    } catch (...) {\n    }\n    puts(\"on\");\n    return 0;\n}\n";
    let options = Debugging {
        catch_exceptions: true,
        commands: "nonsense\n\nset print elements 7".into(),
        ..Debugging::default()
    };
    for tool in tools() {
        let bench = Bench::with(&tool, code, Some(""), &[9], &options);
        assert_eq!(line(&bench.pause()), 6, "{tool:?}");
        assert_eq!(line(&bench.go(Go::Continue)), 9, "{tool:?}");
        // Without the setting, one that is caught does not stop it.
        let bench = Bench::new(&tool, code, Some(""), &[9]);
        assert_eq!(line(&bench.pause()), 9, "{tool:?}");
    }
}
