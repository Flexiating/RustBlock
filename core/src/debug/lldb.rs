//! LLDB, through `lldb-dap` and the Debug Adapter Protocol.

use std::collections::BTreeSet;
use std::io::BufRead;

use serde_json::{Value, json};

use super::values::{KEY, Variable, tidy_kind};
use super::{Answer, Backend, Go, Happened, Link, MAX_FRAMES, MAX_PARTS, Place, Task, crash_of};
use super::{file_name, function_name};
use crate::compile::DEBUG_NAME;

/// Parts of parts of parts. Each level costs one question for every part.
const MAX_DEPTH: usize = 4;
/// Questions for the variables of one pause.
const MAX_QUESTIONS: usize = 400;
const MAX_QUESTIONS_EACH: usize = 50;

#[derive(Default)]
pub struct Lldb {
    number: u64,
    thread: u64,
    questions: usize,
    asked: usize,
    /// The numbers of the functions in the last list of calls.
    frames: Vec<u64>,
    at_main: bool,
}

impl Lldb {
    fn send(&mut self, link: &mut Link, command: &str, arguments: &Value) -> Answer<u64> {
        self.number += 1;
        let message = json!({
            "seq": self.number, "type": "request", "command": command, "arguments": arguments
        });
        link.send(&message.to_string())?;
        Ok(self.number)
    }

    fn ask(&mut self, link: &mut Link, command: &str, arguments: &Value) -> Answer<Value> {
        let number = self.send(link, command, arguments)?;
        let answer = link.wait(|message| is_answer(message, number).then(|| message.clone()))?;
        checked(&answer)
    }
}

fn is_answer(message: &Value, number: u64) -> bool {
    message["type"] == "response" && message["request_seq"] == number
}

fn checked(answer: &Value) -> Answer<Value> {
    if answer["success"] == false {
        let reason = answer["body"]["error"]["format"].as_str().or(answer["message"].as_str());
        return Err(reason.unwrap_or("error").into());
    }
    Ok(answer["body"].clone())
}

impl Backend for Lldb {
    fn start(&mut self, link: &mut Link, task: &Task, lines: &BTreeSet<usize>) -> Answer<()> {
        let start = json!({
            "adapterID": "lldb", "clientID": "rustblock", "pathFormat": "path",
            "linesStartAt1": true, "columnsStartAt1": true, "supportsRunInTerminalRequest": false,
        });
        self.ask(link, "initialize", &start)?;
        let launch = json!({
            "program": task.program, "cwd": task.folder, "args": [], "stopOnEntry": false,
            "initCommands": [format!("settings set target.max-children-count {MAX_PARTS}")],
        });
        // Its answer can come before or after the program is ready for breakpoints.
        let launched = self.send(link, "launch", &launch)?;
        let mut failed = None;
        link.wait(|message| {
            if is_answer(message, launched) {
                failed = checked(message).err();
            }
            (failed.is_some() || message["event"] == "initialized").then_some(())
        })?;
        if let Some(error) = failed {
            return Err(error);
        }
        self.set_breakpoints(link, lines)?;
        // An exception that is caught is no reason to stop, unless the student wants that.
        let filters: &[&str] = if task.options.catch_exceptions { &["cpp_throw"] } else { &[] };
        self.ask(link, "setExceptionBreakpoints", &json!({ "filters": filters }))?;
        if task.stop_at_main {
            self.at_main = true;
            let main = json!({ "breakpoints": [{ "name": "main" }] });
            self.ask(link, "setFunctionBreakpoints", &main)?;
        }
        self.ask(link, "configurationDone", &json!({})).map(|_| ())
    }

    fn go(&mut self, link: &mut Link, go: Go) -> Answer<()> {
        let command = match go {
            Go::Continue | Go::To(_) => "continue",
            Go::Next => "next",
            Go::Into => "stepIn",
            Go::Out => "stepOut",
        };
        self.ask(link, command, &json!({ "threadId": self.thread })).map(|_| ())
    }

    fn set_breakpoints(&mut self, link: &mut Link, lines: &BTreeSet<usize>) -> Answer<()> {
        let lines: Vec<Value> = lines.iter().map(|line| json!({ "line": line })).collect();
        let source = json!({ "name": DEBUG_NAME, "path": DEBUG_NAME });
        self.ask(link, "setBreakpoints", &json!({ "source": source, "breakpoints": lines }))
            .map(|_| ())
    }

    fn listens_while_running(&self) -> bool {
        true
    }

    fn places(&mut self, link: &mut Link) -> Answer<Vec<Place>> {
        if std::mem::take(&mut self.at_main) {
            self.ask(link, "setFunctionBreakpoints", &json!({ "breakpoints": [] }))?;
        }
        let which = json!({ "threadId": self.thread, "startFrame": 0, "levels": MAX_FRAMES });
        let answer = self.ask(link, "stackTrace", &which)?;
        let frames = answer["stackFrames"].as_array().cloned().unwrap_or_default();
        self.frames = frames.iter().map(|frame| frame["id"].as_u64().unwrap_or(0)).collect();
        Ok(frames
            .iter()
            .map(|frame| {
                let source = &frame["source"];
                let file = source["name"].as_str().or(source["path"].as_str()).unwrap_or("");
                Place {
                    function: function_name(frame["name"].as_str().unwrap_or("")),
                    file: file_name(file),
                    line: frame["line"].as_u64().unwrap_or(0) as usize,
                }
            })
            .collect())
    }

    fn locals(&mut self, link: &mut Link, frame: usize) -> Answer<(Vec<Variable>, Vec<Variable>)> {
        let all = self.scope(link, frame, "Locals")?;
        let names = self.argument_names(link, frame);
        Ok(all.into_iter().partition(|variable| names.contains(&variable.name)))
    }

    fn watch(&mut self, link: &mut Link, frame: usize, what: &str) -> Answer<Variable> {
        let Some(&id) = self.frames.get(frame) else { return Ok(Variable::leaf(what, "<?>")) };
        let which = json!({ "expression": what, "frameId": id, "context": "watch" });
        let number = self.send(link, "evaluate", &which)?;
        let answer = link.wait(|message| is_answer(message, number).then(|| message.clone()))?;
        let mut found = match checked(&answer) {
            Ok(found) => found,
            Err(error) => return Ok(Variable::leaf(what, &format!("<{}>", reason(&error)))),
        };
        found["value"] = found["result"].take();
        (self.questions, self.asked) = (0, 0);
        self.variable(link, what, &found, 0)
    }

    fn globals(&mut self, link: &mut Link, frame: usize) -> Answer<Vec<Variable>> {
        let mut all = self.scope(link, frame, "Globals")?;
        all.retain(|variable| !variable.name.starts_with("std::") && !variable.name.contains("__"));
        Ok(all)
    }

    fn happened(&mut self, link: &mut Link, message: &Value) -> Option<Happened> {
        if message["type"] != "event" {
            return None;
        }
        let body = &message["body"];
        match message["event"].as_str()? {
            "process" => {
                if let Some(pid) = body["systemProcessId"].as_u64() {
                    link.program_is(pid as u32);
                }
                None
            }
            "stopped" => {
                self.thread = body["threadId"].as_u64().unwrap_or(self.thread);
                // One that is thrown may still be caught.
                let thrown = body["description"].as_str().is_some_and(|d| d.contains("C++ Throw"));
                let crash = (body["reason"] == "exception" && !thrown).then(|| {
                    let text = |key: &str| body[key].as_str().unwrap_or("");
                    crash_of(&format!("{} {}", text("description"), text("text")))
                });
                Some(Happened::Paused(crash))
            }
            "exited" => Some(Happened::Exited(body["exitCode"].as_i64().unwrap_or(0) as u32)),
            // Without an exit code, when the program was lost.
            "terminated" => Some(Happened::Exited(0)),
            _ => None,
        }
    }
}

impl Lldb {
    /// Each answer takes a moment, and an array of vectors has many. No variable may use up the
    /// time of all.
    fn may_ask(&self) -> bool {
        self.asked < MAX_QUESTIONS_EACH && self.questions < MAX_QUESTIONS
    }

    fn scope(&mut self, link: &mut Link, frame: usize, name: &str) -> Answer<Vec<Variable>> {
        let Some(&id) = self.frames.get(frame) else { return Ok(Vec::new()) };
        let scopes = self.ask(link, "scopes", &json!({ "frameId": id }))?;
        let scope = scopes["scopes"].as_array().into_iter().flatten().find(|s| s["name"] == name);
        let Some(reference) = scope.and_then(|s| s["variablesReference"].as_u64()) else {
            return Ok(Vec::new());
        };
        self.questions = 0;
        self.parts(link, reference, 0)
    }

    fn parts(&mut self, link: &mut Link, reference: u64, depth: usize) -> Answer<Vec<Variable>> {
        self.questions += 1;
        self.asked += 1;
        let which = json!({ "variablesReference": reference, "start": 0, "count": MAX_PARTS });
        let answer = self.ask(link, "variables", &which)?;
        let mut all: Vec<Variable> = Vec::new();
        for found in answer["variables"].as_array().into_iter().flatten() {
            let name = found["name"].as_str().unwrap_or("");
            // LLDB tells two variables with the same name apart. The inner one comes last.
            let name = name.split(" @ ").next().unwrap_or(name).trim_start_matches("::");
            // A mark of the compiler on globals that hold a `string`.
            let name = name.strip_suffix("[abi:cxx11]").unwrap_or(name);
            // What a function gave back, after stepping out of it.
            let name = if name == "(Return Value)" { "return" } else { name };
            if depth == 0 {
                self.asked = 0;
            }
            let variable = self.variable(link, name, found, depth)?;
            match all.iter_mut().find(|other| depth == 0 && other.name == name) {
                Some(other) => *other = variable,
                None => all.push(variable),
            }
        }
        Ok(all)
    }

    /// The variable that LLDB describes in `found`, with its parts.
    fn variable(
        &mut self,
        link: &mut Link,
        name: &str,
        found: &Value,
        depth: usize,
    ) -> Answer<Variable> {
        let kind = tidy_kind(found["type"].as_str().unwrap_or(""));
        let value = found["value"].as_str().unwrap_or("");
        let inside = found["variablesReference"].as_u64().filter(|inside| *inside > 0);
        // A string has parts that nobody wants to see, and so has what a pointer leads to.
        let whole = value.contains('"')
            || kind.ends_with('*')
            || (kind.starts_with("string") && !kind.ends_with(']'));
        let mut variable = match inside {
            Some(inside) if !whole && depth < MAX_DEPTH && self.may_ask() => {
                let mut parts = self.parts(link, inside, depth + 1)?;
                if kind.contains("map<") && !kind.starts_with("pair<") {
                    parts = parts.into_iter().map(keyed).collect();
                }
                let size = size_of(value).filter(|size| *size > parts.len());
                if size.is_some() || parts.len() == MAX_PARTS {
                    parts.push(Variable { value: "…".into(), ..Variable::default() });
                }
                Variable::whole(name, parts)
            }
            Some(_) if !whole => Variable::leaf(name, "{…}"),
            _ => Variable::leaf(name, text_only(value)),
        };
        if depth == 0 {
            variable.kind = kind;
        }
        Ok(variable)
    }

    /// LLDB lists the arguments of a function among its variables, and only its own command tells
    /// them apart.
    fn argument_names(&mut self, link: &mut Link, frame: usize) -> Vec<String> {
        let Some(&id) = self.frames.get(frame) else { return Vec::new() };
        let command = "`frame variable --no-locals --depth 0";
        let which = json!({ "expression": command, "frameId": id, "context": "repl" });
        let answer = self.ask(link, "evaluate", &which).unwrap_or_default();
        names(answer["result"].as_str().unwrap_or(""))
    }
}

/// The names in lines such as `(int) x = 5`. What belongs to one of them is indented.
fn names(text: &str) -> Vec<String> {
    let lines = text.lines().filter(|line| line.starts_with('('));
    let name = |line: &str| line.split_once(" = ")?.0.rsplit([' ', ')']).next().map(Into::into);
    lines.filter_map(name).collect()
}

/// What is wrong with an expression, without where in it.
fn reason(error: &str) -> &str {
    let line = error.lines().find(|line| line.contains("error:")).or(error.lines().next());
    let line = line.unwrap_or("error");
    let line = line.rsplit_once("error:").map_or(line, |(_, text)| text).trim();
    // `<user expression 0>:1:1: ` in front.
    let place = line.starts_with("<user expression").then(|| line.splitn(4, ':').nth(3)).flatten();
    place.unwrap_or(line).trim()
}

/// A `char *` is shown with where it points to, and a text that ends before its array with `...`.
fn text_only(value: &str) -> &str {
    let value = match value.strip_suffix("...") {
        Some(text) if text.ends_with('"') && text.len() < MAX_PARTS => text,
        _ => value,
    };
    match value.split_once(" \"") {
        Some((address, _)) if address.starts_with("0x") => &value[address.len() + 1..],
        _ => value,
    }
}

/// `size=3`
fn size_of(value: &str) -> Option<usize> {
    value.split_once("size=")?.1.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()
}

/// `["a"] = 1` for a part of a map, which is a pair to LLDB.
fn keyed(part: Variable) -> Variable {
    match <[Variable; 2]>::try_from(part.parts) {
        Ok([first, second]) if first.name == "first" => {
            Variable { name: format!("[{}]", first.value), kind: KEY.into(), ..second }
        }
        Ok(parts) => Variable { parts: parts.into(), ..Variable::leaf(part.name, &part.value) },
        Err(parts) => Variable { parts, ..Variable::leaf(part.name, &part.value) },
    }
}

/// The next message. `None` when LLDB has ended.
pub fn read(from: &mut impl BufRead) -> Option<Value> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if from.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if let Some(number) = line.strip_prefix("Content-Length:") {
            length = number.trim().parse::<usize>().ok();
        } else if line.is_empty()
            && let Some(length) = length.take()
        {
            let mut body = vec![0; length];
            from.read_exact(&mut body).ok()?;
            // Not every byte of a program's memory is text.
            return serde_json::from_str(&String::from_utf8_lossy(&body))
                .ok()
                .or(Some(Value::Null));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_names_and_reasons() {
        let text = "(int) x = 5\n(const std::vector<int> &) v = size=1: {\n  [0] = (a = 1)\n}\n(int *) p = 0x0\n";
        assert_eq!(names(text), ["x", "v", "p"]);
        assert_eq!(names(""), Vec::<String>::new());
        let error = "error: <user expression 0>:1:1: use of undeclared identifier 'q'\nq\n^\n";
        assert_eq!(reason(error), "use of undeclared identifier 'q'");
        assert_eq!(reason("no process"), "no process");
    }
}
