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
    fn start(&mut self, link: &mut Link, task: &Task) -> Answer<()> {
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
        self.set_breakpoints(link, &task.breakpoints)?;
        // An exception that is caught is no reason to stop.
        self.ask(link, "setExceptionBreakpoints", &json!({ "filters": [] }))?;
        if task.stop_at_main {
            self.at_main = true;
            let main = json!({ "breakpoints": [{ "name": "main" }] });
            self.ask(link, "setFunctionBreakpoints", &main)?;
        }
        self.ask(link, "configurationDone", &json!({})).map(|_| ())
    }

    fn go(&mut self, link: &mut Link, go: Go) -> Answer<()> {
        let command = match go {
            Go::Continue => "continue",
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

    fn locals(&mut self, link: &mut Link, frame: usize) -> Answer<Vec<Variable>> {
        self.scope(link, frame, "Locals")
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
                let crash = (body["reason"] == "exception").then(|| {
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
            match all.iter_mut().find(|other| depth == 0 && other.name == name) {
                Some(other) => *other = variable,
                None => all.push(variable),
            }
        }
        Ok(all)
    }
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
