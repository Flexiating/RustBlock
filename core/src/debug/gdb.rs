//! GDB, through its machine interface (GDB/MI).

use std::collections::BTreeSet;
use std::io::BufRead;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::values::{self, Variable};
use super::{Answer, Backend, Go, Happened, Link, MAX_FRAMES, MAX_PARTS, Place, Task, crash_of};
use super::{file_name, function_name};
use crate::compile::DEBUG_NAME;

#[derive(Default)]
pub struct Gdb {
    token: u64,
    breakpoints: Vec<String>,
    /// The student's global variables, once they were asked for.
    globals: Option<Vec<(String, String)>>,
    /// What GDB printed as text for the last command.
    text: String,
    /// How many parts of an array or a container GDB shows now.
    parts: usize,
}

impl Gdb {
    fn ask(&mut self, link: &mut Link, command: &str) -> Answer<Value> {
        self.token += 1;
        let token = self.token;
        self.text.clear();
        link.send(&format!("{token}{command}"))?;
        let text = &mut self.text;
        let answer = link.wait(|message| {
            if message["type"] == "~" {
                text.push_str(message["text"].as_str().unwrap_or(""));
            }
            (message["token"] == token).then(|| message.clone())
        })?;
        if answer["class"] == "error" {
            return Err(answer["results"]["msg"].as_str().unwrap_or("error").into());
        }
        Ok(answer["results"].clone())
    }

    /// For what an older GDB may not know.
    fn try_all(&mut self, link: &mut Link, commands: &[&str]) {
        for command in commands {
            let _ = self.ask(link, command);
        }
    }
}

impl Backend for Gdb {
    fn start(&mut self, link: &mut Link, task: &Task, lines: &BTreeSet<usize>) -> Answer<()> {
        let elements = format!("-gdb-set print elements {MAX_PARTS}");
        self.parts = MAX_PARTS;
        self.try_all(
            link,
            &[
                "-gdb-set confirm off",
                "-gdb-set pagination off",
                "-gdb-set width 0",
                "-gdb-set max-value-size 8388608",
                "-gdb-set print null-stop on",
                "-gdb-set charset UTF-8",
                "-gdb-set print sevenbit-strings off",
                "-gdb-set print static-members off",
                "-gdb-set print address on",
                "-gdb-set print frame-arguments none",
                "-gdb-set startup-with-shell off",
                // A watch can call a function that crashes.
                "-gdb-set unwindonsignal on",
                &elements,
            ],
        );
        self.ask(link, &format!("-file-exec-and-symbols {}", quoted(&task.program)))?;
        self.ask(link, &format!("-environment-cd {}", quoted(&task.folder)))?;
        if let Some(folder) = task.libraries.as_deref().and_then(printers) {
            // Some GDBs for Windows know how to show a vector, but have to be told.
            let python = format!(
                "python import sys; sys.path.insert(0, r'{}'); from libstdcxx.v6.printers import register_libstdcxx_printers; register_libstdcxx_printers(None)",
                folder.display()
            );
            // So that `v[i]` works, although the program has no function for it.
            let methods = "python from libstdcxx.v6.xmethods import register_libstdcxx_xmethods; register_libstdcxx_xmethods(None)";
            for python in [&*python, methods] {
                self.try_all(link, &[&format!("-interpreter-exec console {}", quote(python))]);
            }
        }
        // What the student asks for comes last. A wrong command is no reason to not debug.
        for command in task.options.commands.lines().map(str::trim).filter(|c| !c.is_empty()) {
            let _ = self.ask(link, &format!("-interpreter-exec console {}", quote(command)));
        }
        if task.options.catch_exceptions {
            self.try_all(link, &["-interpreter-exec console \"catch throw\""]);
        }
        let _ = self.set_breakpoints(link, lines);
        if task.stop_at_main {
            self.ask(link, "-break-insert -t main")?;
        }
        self.ask(link, "-exec-run").map(|_| ())
    }

    fn go(&mut self, link: &mut Link, go: Go) -> Answer<()> {
        let command = match go {
            Go::Continue | Go::To(_) => "-exec-continue",
            Go::Next => "-exec-next",
            Go::Into => "-exec-step",
            Go::Out => "-exec-finish",
        };
        match self.ask(link, command) {
            // There is nothing outside `main` to go to.
            Err(_) if go == Go::Out => self.ask(link, "-exec-continue").map(|_| ()),
            answer => answer.map(|_| ()),
        }
    }

    fn set_breakpoints(&mut self, link: &mut Link, lines: &BTreeSet<usize>) -> Answer<()> {
        if !self.breakpoints.is_empty() {
            let old = std::mem::take(&mut self.breakpoints).join(" ");
            self.ask(link, &format!("-break-delete {old}"))?;
        }
        for line in lines {
            if let Ok(made) = self.ask(link, &format!("-break-insert {DEBUG_NAME}:{line}"))
                && let Some(number) = made["bkpt"]["number"].as_str()
            {
                self.breakpoints.push(number.into());
            }
        }
        Ok(())
    }

    fn listens_while_running(&self) -> bool {
        false
    }

    fn places(&mut self, link: &mut Link) -> Answer<Vec<Place>> {
        let answer = self.ask(link, &format!("-stack-list-frames 0 {}", MAX_FRAMES - 1))?;
        let text = |frame: &Value, key: &str| frame[key].as_str().unwrap_or("").to_string();
        Ok(answer["stack"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|frame| Place {
                function: function_name(&text(frame, "func")),
                file: file_name(&text(frame, "file")),
                line: text(frame, "line").parse().unwrap_or(0),
            })
            .collect())
    }

    fn locals(&mut self, link: &mut Link, frame: usize) -> Answer<(Vec<Variable>, Vec<Variable>)> {
        self.ask(link, &format!("-stack-select-frame {frame}"))?;
        let answer = self.ask(link, "-stack-list-variables --simple-values")?;
        let mut all: Vec<Variable> = Vec::new();
        let mut arguments = Vec::new();
        for variable in answer["variables"].as_array().into_iter().flatten() {
            let name = variable["name"].as_str().unwrap_or("");
            // GCC's own variables behind `for (int x : v)`.
            let hidden = name.is_empty() || name.starts_with("__for_");
            // The inner one of two with the same name comes first, and is the one that counts.
            if hidden || all.iter().chain(&arguments).any(|other| other.name == name) {
                continue;
            }
            let kind = values::tidy_kind(variable["type"].as_str().unwrap_or(""));
            let value = match variable["value"].as_str() {
                Some(value) if !is_address(value) => value.to_string(),
                _ => self.start(link, name, &kind),
            };
            let mut shown = values::from_gdb(name, &value);
            shown.kind = values::bound_kind(&kind).unwrap_or(kind);
            if variable["arg"] == "1" { &mut arguments } else { &mut all }.push(shown);
        }
        Ok((arguments, all))
    }

    fn watch(&mut self, link: &mut Link, frame: usize, what: &str) -> Answer<Variable> {
        self.ask(link, &format!("-stack-select-frame {frame}"))?;
        // A breakpoint in a function that the watch calls would stop there, and mix up the calls.
        let calls = what.contains('(') && !self.breakpoints.is_empty();
        let breakpoints = self.breakpoints.join(" ");
        if calls {
            self.ask(link, &format!("-break-disable {breakpoints}"))?;
        }
        let (mut kind, mut known) = self.kind(link, what);
        let mut asked = what.to_string();
        // GCC leaves out what the program does not call, such as `size` of a queue.
        if known.is_err()
            && let Some((of, method)) = method(what)
            && let (of_kind, Ok(())) = self.kind(link, of)
            && let Some(inner) = without_method(of, &of_kind, method)
        {
            (kind, known) = self.kind(link, &inner);
            asked = inner;
        }
        let value = match known {
            Ok(()) => self.start(link, &format!("({asked})"), &kind),
            Err(error) => format!("<{error}>"),
        };
        if calls {
            self.ask(link, &format!("-break-enable {breakpoints}"))?;
        }
        Ok(Variable { kind, ..values::from_gdb(what, &value) })
    }

    fn globals(&mut self, link: &mut Link, _: usize) -> Answer<Vec<Variable>> {
        let known = match self.globals.take() {
            Some(known) => known,
            None => {
                let _ = self.ask(link, "-interpreter-exec console \"info variables\"");
                own_globals(&self.text)
            }
        };
        let shown = known
            .iter()
            .map(|(name, kind)| {
                let value = self.start(link, name, kind);
                Variable { kind: kind.clone(), ..values::from_gdb(name.as_str(), &value) }
            })
            .collect();
        self.globals = Some(known);
        Ok(shown)
    }

    fn happened(&mut self, link: &mut Link, message: &Value) -> Option<Happened> {
        let results = &message["results"];
        if message["type"] == "=" && message["class"] == "thread-group-started" {
            if let Some(pid) = results["pid"].as_str().and_then(|pid| pid.parse().ok()) {
                link.program_is(pid);
            }
            return None;
        }
        if message["type"] != "*" || message["class"] != "stopped" {
            return None;
        }
        let signal = || crash_of(results["signal-name"].as_str().unwrap_or(""));
        match results["reason"].as_str().unwrap_or("") {
            "exited-normally" => Some(Happened::Exited(0)),
            "exited" => {
                let code = results["exit-code"].as_str().unwrap_or("0");
                Some(Happened::Exited(u32::from_str_radix(code, 8).unwrap_or(1)))
            }
            "exited-signalled" => Some(Happened::Killed(signal())),
            "signal-received" => Some(Happened::Paused(Some(signal()))),
            // Loading a library, on Windows.
            "solib-event" => None,
            _ => Some(Happened::Paused(None)),
        }
    }
}

impl Gdb {
    /// What `whatis` says.
    fn kind(&mut self, link: &mut Link, what: &str) -> (String, Answer<()>) {
        let typed = quote(&format!("whatis {what}"));
        let known = self.ask(link, &format!("-interpreter-exec console {typed}"));
        let kind = self.text.lines().find_map(|line| line.strip_prefix("type = "));
        (values::tidy_kind(kind.unwrap_or("")), known.map(|_| ()))
    }

    /// GDB takes a hundred parts at each level, and shows a container in a container so slowly that
    /// a step takes seconds, or minutes with a `vector` of three dimensions. So the more there is,
    /// the fewer parts of each level are shown.
    fn limit(&mut self, link: &mut Link, name: &str, kind: &str) {
        let levels = containers(kind);
        let mut most = MAX_PARTS;
        if levels > 1 {
            let mut sizes = Vec::new();
            let mut inner = name.to_string();
            let mut rest = kind;
            while sizes.len() < levels {
                if sizes.is_empty() && rest.ends_with(']') {
                    sizes.push(MAX_PARTS);
                } else if let Some(of) = rest.strip_prefix("vector<") {
                    let size = self.value(link, &format!("({inner}).size()")).parse();
                    // The first one can be shorter than the others, as in a list of edges.
                    sizes.push(size.unwrap_or(MAX_PARTS).clamp(16, MAX_PARTS));
                    rest = of;
                } else {
                    sizes.push(MAX_PARTS);
                    rest = "";
                }
                inner.push_str("[0]");
            }
            most = parts_of_each(&sizes);
        }
        if self.parts != most {
            self.parts = most;
            let _ = self.ask(link, &format!("-gdb-set print elements {most}"));
        }
    }

    fn start(&mut self, link: &mut Link, name: &str, kind: &str) -> String {
        self.limit(link, name, kind);
        let asked = start_of(name, kind);
        let mut value = self.value(link, &asked);
        if is_address(&value) {
            // A reference, of which only the place was told.
            value = self.value(link, &format!("*&{asked}"));
        }
        // Many equal values count as one, so GDB may not say that there are more.
        if asked != name && value.ends_with('}') && !value.ends_with("...}") {
            value.pop();
            value.push_str("...}");
        }
        value
    }

    fn value(&mut self, link: &mut Link, expression: &str) -> String {
        match self.ask(link, &format!("-data-evaluate-expression {}", quote(expression))) {
            Ok(answer) => answer["value"].as_str().unwrap_or("").into(),
            // One row of it is already too large.
            Err(error) if error.contains("max-value-size") => "…".into(),
            Err(error) => format!("<{error}>"),
        }
    }
}

/// Whether this is `@0x7ffe1234`, a reference without its value.
fn is_address(value: &str) -> bool {
    value.starts_with("@0x") && !value.contains(": ")
}

/// How many containers are inside each other in a type, with an array of them as one more.
fn containers(kind: &str) -> usize {
    const ALL: [&str; 13] = [
        "vector",
        "deque",
        "list",
        "forward_list",
        "array",
        "set",
        "multiset",
        "map",
        "multimap",
        "unordered_set",
        "unordered_map",
        "unordered_multiset",
        "unordered_multimap",
    ];
    let (mut open, mut now, mut most, mut name) = (Vec::new(), 0, 0, 0);
    for (at, c) in kind.char_indices() {
        match c {
            '<' => {
                let is = ALL.contains(&&kind[name..at]);
                open.push(is);
                now += usize::from(is);
                most = most.max(now);
            }
            '>' => now -= usize::from(open.pop() == Some(true)),
            _ => {}
        }
        if !c.is_alphanumeric() && c != '_' {
            name = at + c.len_utf8();
        }
    }
    most + usize::from(most > 0 && kind.ends_with(']'))
}

/// How many parts of each level can be shown, for containers of these sizes in each other.
fn parts_of_each(sizes: &[usize]) -> usize {
    const TOGETHER: usize = 1600;
    let all = |most| sizes.iter().fold(1_usize, |all, size| all.saturating_mul(*size.min(&most)));
    (5..=MAX_PARTS).rev().find(|most| all(*most) <= TOGETHER).unwrap_or(5)
}

/// `q` and `size` for `q.size()`.
fn method(what: &str) -> Option<(&str, &str)> {
    let (of, method) = what.trim().strip_suffix("()")?.rsplit_once('.')?;
    Some((of.trim(), method.trim()))
}

/// The same as `of.method()`, from the parts of the containers of GCC.
fn without_method(of: &str, kind: &str, method: &str) -> Option<String> {
    let kind = kind.trim_end_matches([' ', '&']).trim_start_matches("const ");
    let kind = kind.split('<').next()?;
    let size = match kind {
        "queue" | "stack" | "priority_queue" => format!("({of}).c.size()"),
        "set" | "multiset" | "map" | "multimap" => {
            format!("({of})._M_t._M_impl._M_node_count")
        }
        _ if kind.starts_with("unordered_") => format!("({of})._M_h._M_element_count"),
        "vector" | "deque" if method == "empty" => format!("({of}).size()"),
        _ => return None,
    };
    Some(match (method, kind) {
        ("size", _) => size,
        ("empty", _) => format!("{size} == 0"),
        ("front" | "back", "queue") => format!("({of}).c.{method}()"),
        ("top", "stack") => format!("({of}).c.back()"),
        ("top", "priority_queue") => format!("({of}).c.front()"),
        _ => return None,
    })
}

/// GDB reads an array completely before it shows the start, and those of contest programs are large.
/// So this asks for no more than what is shown, and one more, which makes GDB write `...`.
fn start_of(name: &str, kind: &str) -> String {
    const ELEMENTS: usize = 500_000;
    let sizes = &kind[kind.rfind('>').unwrap_or(0)..];
    let sizes: Option<Vec<usize>> = sizes
        .split('[')
        .skip(1)
        .map(|size| size.trim_end().strip_suffix(']')?.parse().ok())
        .collect();
    let Some((&count, inner)) = sizes.as_deref().and_then(<[usize]>::split_first) else {
        return name.into();
    };
    let row = inner.iter().fold(1_usize, |all, size| all.saturating_mul(*size)).max(1);
    let shown = (ELEMENTS / row).clamp(1, MAX_PARTS + 1);
    if count > shown { format!("{name}[0]@{shown}") } else { name.into() }
}

/// The variables of the student's file in the answer to `info variables`, with their types.
fn own_globals(text: &str) -> Vec<(String, String)> {
    let mut own = false;
    let mut all = Vec::new();
    for line in text.lines() {
        if let Some(file) = line.strip_prefix("File ").and_then(|line| line.strip_suffix(':')) {
            own = file_name(file) == DEBUG_NAME;
        } else if !line.contains('\t') && line.ends_with(':') {
            // GDB/MI leaves "File " out.
            own = file_name(&line[..line.len() - 1]) == DEBUG_NAME;
        } else if own
            && let Some((number, declared)) = line.split_once(":\t")
            && number.trim().parse::<usize>().is_ok()
            && let Some(variable) = declaration(declared.trim_end_matches(';'))
            && all.len() < 60
        {
            all.push(variable);
        }
    }
    all
}

/// `a` and `int [10]` for `int a[10]`.
fn declaration(text: &str) -> Option<(String, String)> {
    let text = text.strip_prefix("static ").unwrap_or(text);
    // A mark of GCC on globals that hold a `string`.
    let text = &text.replace("[abi:cxx11]", "");
    let end = text.find('[').filter(|at| !text[..*at].contains('<')).unwrap_or(text.len());
    // In `vector<int> a[5]` the brackets come after the last `>`.
    let end = match text.rfind('>') {
        Some(at) => text[at..].find('[').map_or(text.len(), |more| at + more),
        None => end,
    };
    let (front, size) = text.split_at(end);
    let is_letter = |c: char| c.is_alphanumeric() || c == '_' || c == ':';
    let start = front.rfind(|c| !is_letter(c)).map_or(0, |at| at + 1);
    let name = &front[start..];
    if name.is_empty() || name.starts_with("std::") || name.contains("__") || start == 0 {
        return None;
    }
    let kind = format!("{}{}{size}", front[..start].trim(), if size.is_empty() { "" } else { " " });
    Some((name.into(), values::tidy_kind(&kind)))
}

/// Where GCC keeps the Python code that shows its containers, beside a compiler in `folder`.
fn printers(folder: &Path) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let share = folder.parent()?.join("share");
    let folders = std::fs::read_dir(share).ok()?.flatten().map(|entry| entry.path());
    let mut all = folders.flat_map(|path| [path.join("python"), path]);
    all.find(|path| path.join("libstdcxx/v6/printers.py").is_file())
}

/// A string of GDB/MI.
fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn quoted(path: &Path) -> String {
    // GDB for Windows reads names in the computer's own language, which may not have all letters.
    let path = crate::compile::plain_path(path);
    // GDB takes both on Windows, and one of them needs no care.
    let path = path.to_string_lossy();
    quote(&if cfg!(windows) { path.replace('\\', "/") } else { path.into_owned() })
}

/// The next message. `None` when GDB has ended.
pub fn read(from: &mut impl BufRead) -> Option<Value> {
    let mut line = Vec::new();
    loop {
        line.clear();
        if from.read_until(b'\n', &mut line).ok()? == 0 {
            return None;
        }
        let mut rest = line.trim_ascii_end();
        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        let token = std::str::from_utf8(&rest[..digits]).ok().and_then(|n| n.parse::<u64>().ok());
        rest = &rest[digits..];
        let Some((&kind, mut rest)) = rest.split_first() else { continue };
        let kind_text = char::from(kind).to_string();
        match kind {
            b'~' => {
                let text = string(&mut rest).unwrap_or_default();
                return Some(json!({ "type": kind_text, "text": text }));
            }
            b'^' | b'*' | b'=' => {
                let end = rest.iter().position(|b| *b == b',').unwrap_or(rest.len());
                let class = String::from_utf8_lossy(&rest[..end]).into_owned();
                rest = &rest[end..];
                let mut results = Map::new();
                while let [b',', after @ ..] = rest {
                    rest = after;
                    let Some((name, value)) = result(&mut rest) else { break };
                    results.insert(name, value);
                }
                return Some(
                    json!({ "type": kind_text, "token": token, "class": class, "results": results }),
                );
            }
            _ => {}
        }
    }
}

/// `name=value`
fn result(rest: &mut &[u8]) -> Option<(String, Value)> {
    let end = rest.iter().position(|b| *b == b'=')?;
    let name = String::from_utf8_lossy(&rest[..end]).into_owned();
    *rest = &rest[end + 1..];
    Some((name, value(rest)?))
}

fn value(rest: &mut &[u8]) -> Option<Value> {
    match rest.first()? {
        b'"' => string(rest).map(Value::String),
        b'{' => {
            let mut all = Map::new();
            *rest = &rest[1..];
            while *rest.first()? != b'}' {
                let (name, value) = result(rest)?;
                all.insert(name, value);
                if *rest.first()? == b',' {
                    *rest = &rest[1..];
                }
            }
            *rest = &rest[1..];
            Some(Value::Object(all))
        }
        b'[' => {
            let mut all = Vec::new();
            *rest = &rest[1..];
            while *rest.first()? != b']' {
                // The names in a list are all the same.
                let named = !matches!(rest.first()?, b'"' | b'{' | b'[');
                all.push(if named { result(rest)?.1 } else { value(rest)? });
                if *rest.first()? == b',' {
                    *rest = &rest[1..];
                }
            }
            *rest = &rest[1..];
            Some(Value::Array(all))
        }
        _ => None,
    }
}

fn string(rest: &mut &[u8]) -> Option<String> {
    let mut at = 1;
    let mut bytes = Vec::new();
    loop {
        match *rest.get(at)? {
            b'"' => break,
            b'\\' => {
                at += 1;
                match *rest.get(at)? {
                    b'n' => bytes.push(b'\n'),
                    b't' => bytes.push(b'\t'),
                    b'r' => bytes.push(b'\r'),
                    first @ b'0'..=b'7' => {
                        let mut number = u32::from(first - b'0');
                        for _ in 0..2 {
                            let Some(digit @ b'0'..=b'7') = rest.get(at + 1) else { break };
                            number = number * 8 + u32::from(digit - b'0');
                            at += 1;
                        }
                        bytes.push(number as u8);
                    }
                    other => bytes.push(other),
                }
            }
            byte => bytes.push(byte),
        }
        at += 1;
    }
    *rest = &rest[at + 1..];
    // Letters that are inside a string of the program are escaped once more.
    Some(unescape(&String::from_utf8_lossy(&bytes)))
}

/// Turns `\303\240` into `à`. GDB writes strings of the program like that when it does not know what
/// the console can show.
fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'\\'
            && let Some(digits) = bytes.get(at + 1..at + 4)
            && matches!(digits, [b'2'..=b'3', b'0'..=b'7', b'0'..=b'7'])
        {
            out.push((digits[0] - b'0') * 64 + (digits[1] - b'0') * 8 + (digits[2] - b'0'));
            at += 4;
        } else {
            // Both characters of an escape, so that `\\303` stays.
            let length = if bytes[at] == b'\\' { 2 } else { 1 };
            out.extend(bytes[at..].iter().take(length));
            at += length;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_the_start_of_large_arrays() {
        for (kind, asked) in [
            ("int", "a"),
            ("vector<int>", "a"),
            ("int [100]", "a"),
            ("int [100005]", "a[0]@101"),
            ("vector<int> [100005]", "a[0]@101"),
            ("int [2000][10000]", "a[0]@50"),
            ("int [2][100000000]", "a[0]@1"),
            ("int (&)[100005]", "a[0]@101"),
        ] {
            assert_eq!(start_of("a", kind), asked, "{kind}");
        }
    }

    #[test]
    fn shows_less_of_containers_in_containers() {
        for (kind, levels) in [
            ("int [5][5]", 0),
            ("vector<int>", 1),
            ("string", 0),
            ("vector<pair<int, int>> [100]", 2),
            ("queue<int, deque<int>>", 1),
            ("map<string, vector<set<int>>>", 3),
            ("pair<vector<int>, vector<int>>", 1),
        ] {
            assert_eq!(containers(kind), levels, "{kind}");
        }
        assert_eq!(parts_of_each(&[100, 16]), 100);
        assert_eq!(parts_of_each(&[100, 100]), 40);
        assert_eq!(parts_of_each(&[100, 100, 100]), 11);
        assert_eq!(parts_of_each(&[16, 100, 1]), 100);
    }

    #[test]
    fn calls_that_the_program_does_not_have() {
        let inner = |what: &str, kind: &str| {
            let (of, method) = method(what)?;
            without_method(of, kind, method)
        };
        assert_eq!(inner("q.size()", "queue<int, deque<int>>").unwrap(), "(q).c.size()");
        assert_eq!(inner("a[1].top()", "priority_queue<int>").unwrap(), "(a[1]).c.front()");
        assert_eq!(
            inner("m.empty()", "map<int, int> &").unwrap(),
            "(m)._M_t._M_impl._M_node_count == 0"
        );
        assert_eq!(inner("x.f()", "P"), None);
        assert_eq!(inner("x", "P"), None);
    }

    #[test]
    fn reads_messages() {
        let mut lines = &b"(gdb) \n12^done,stack=[frame={level=\"0\",func=\"f\"},frame={level=\"1\"}],x=[],s=\"\\\"xin ch\\\\303\\\\240o\\\"\"\n~\"a\\tb\\n\"\n*stopped,reason=\"exited\",exit-code=\"03\"\n"[..];
        let first = read(&mut lines).unwrap();
        assert_eq!((&first["token"], &first["class"]), (&json!(12), &json!("done")));
        assert_eq!(first["results"]["stack"][1]["level"], "1");
        assert_eq!(first["results"]["s"], "\"xin chào\"");
        assert_eq!(read(&mut lines).unwrap()["text"], "a\tb\n");
        assert_eq!(read(&mut lines).unwrap()["results"]["reason"], "exited");
        assert!(read(&mut lines).is_none());
    }

    #[test]
    fn finds_the_students_globals() {
        let text = "All defined variables:\n\nFile ../x.c:\n3:\tstatic int no;\n\nFile C:/a/rustblock-code.cpp:\n3:\tint a[100];\n4:\tstd::vector<int, std::allocator<int> > g[5];\n5:\tstatic long long n;\n6:\tchar *p;\n\tstatic std::ios_base::Init std::__ioinit;\n\nNon-debugging symbols:\n0x1  x\n";
        let found = own_globals(text);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            found,
            [
                pair("a", "int [100]"),
                pair("g", "vector<int> [5]"),
                pair("n", "long long"),
                pair("p", "char *"),
            ]
        );
    }
}
