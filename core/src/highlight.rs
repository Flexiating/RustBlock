//! Colours C++ and Python one line at a time. What a line leaves open, such as a `/*`, is carried
//! to the next line in a [`State`].

use std::ops::Range;

use crate::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    Type,
    Function,
    Text,
    Number,
    Comment,
    Directive,
}

/// What is still open at the end of a line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Normal,
    /// Inside `/* */`.
    Comment,
    /// Inside a `//` comment that ends in `\`.
    LineComment,
    /// Inside `R"x( )x"`, with the text that ends it.
    Raw(String),
    /// Inside `"""` or `'''`.
    Triple(u8),
}

pub type Span = (Range<usize>, Kind);

pub(crate) const CPP_KEYWORDS: &[&str] = &[
    "alignas",
    "alignof",
    "and",
    "asm",
    "break",
    "case",
    "catch",
    "class",
    "co_await",
    "co_return",
    "co_yield",
    "concept",
    "const",
    "const_cast",
    "consteval",
    "constexpr",
    "constinit",
    "continue",
    "decltype",
    "default",
    "delete",
    "do",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "final",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "not",
    "nullptr",
    "operator",
    "or",
    "override",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "requires",
    "return",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "using",
    "virtual",
    "volatile",
    "while",
    "xor",
];
pub(crate) const CPP_TYPES: &[&str] = &[
    "array",
    "auto",
    "bitset",
    "bool",
    "char",
    "deque",
    "double",
    "float",
    "int",
    "int16_t",
    "int32_t",
    "int64_t",
    "int8_t",
    "list",
    "long",
    "map",
    "multimap",
    "multiset",
    "pair",
    "priority_queue",
    "queue",
    "set",
    "short",
    "signed",
    "size_t",
    "stack",
    "string",
    "stringstream",
    "tuple",
    "uint16_t",
    "uint32_t",
    "uint64_t",
    "uint8_t",
    "unordered_map",
    "unordered_set",
    "unsigned",
    "vector",
    "void",
    "wchar_t",
];
pub(crate) const PYTHON_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];
pub(crate) const PYTHON_TYPES: &[&str] = &[
    "bool",
    "bytes",
    "complex",
    "dict",
    "float",
    "frozenset",
    "int",
    "list",
    "object",
    "set",
    "str",
    "tuple",
];

/// Colours `line` (without its line break) and returns what it leaves open.
pub fn line(language: Language, state: &State, line: &str, out: &mut Vec<Span>) -> State {
    match language {
        Language::Other => State::Normal,
        _ => Lexer { language, line, bytes: line.as_bytes(), at: 0, out }.run(state),
    }
}

struct Lexer<'a> {
    language: Language,
    line: &'a str,
    bytes: &'a [u8],
    at: usize,
    out: &'a mut Vec<Span>,
}

impl Lexer<'_> {
    fn run(&mut self, state: &State) -> State {
        let still_open = match state {
            State::Normal => false,
            State::Comment => !self.until("*/", Kind::Comment, 0),
            State::LineComment => {
                self.push(0, self.line.len(), Kind::Comment);
                return self.after_line_comment();
            }
            State::Raw(end) => !self.until(end, Kind::Text, 0),
            State::Triple(quote) => !self.triple(*quote, 0),
        };
        if still_open {
            return state.clone();
        }
        let python = self.language == Language::Python;
        if !python && self.at == 0 && self.line.trim_start().starts_with('#') {
            self.directive();
        }
        while self.at < self.bytes.len() {
            let start = self.at;
            let rest = &self.bytes[start..];
            match rest[0] {
                b'#' if python => {
                    self.push(start, self.line.len(), Kind::Comment);
                    return State::Normal;
                }
                b'/' if !python && rest.starts_with(b"//") => {
                    self.push(start, self.line.len(), Kind::Comment);
                    return self.after_line_comment();
                }
                b'/' if !python && rest.starts_with(b"/*") => {
                    self.at += 2;
                    if !self.until("*/", Kind::Comment, start) {
                        return State::Comment;
                    }
                }
                quote @ (b'"' | b'\'') => {
                    if let Some(open) = self.string(quote, start) {
                        return open;
                    }
                }
                b'0'..=b'9' => self.number(),
                b'.' if rest.get(1).is_some_and(u8::is_ascii_digit) => self.number(),
                b'@' if python && self.line[..start].trim().is_empty() => {
                    self.at += 1;
                    self.word();
                    self.push(start, self.at, Kind::Directive);
                }
                c if is_word(c) => {
                    if let Some(open) = self.identifier(start) {
                        return open;
                    }
                }
                _ => self.at += 1,
            }
        }
        State::Normal
    }

    fn push(&mut self, start: usize, end: usize, kind: Kind) {
        if start < end {
            self.out.push((start..end, kind));
        }
    }

    fn after_line_comment(&self) -> State {
        if self.language == Language::Cpp && self.line.ends_with('\\') {
            State::LineComment
        } else {
            State::Normal
        }
    }

    /// Colours from `start` to the end of `end`, or the whole line if it is not there.
    fn until(&mut self, end: &str, kind: Kind, start: usize) -> bool {
        let found = self.line[self.at..].find(end);
        self.at = found.map_or(self.line.len(), |i| self.at + i + end.len());
        self.push(start, self.at, kind);
        found.is_some()
    }

    fn triple(&mut self, quote: u8, start: usize) -> bool {
        while self.at < self.bytes.len() {
            if self.bytes[self.at] == b'\\' {
                self.at += 2;
            } else if self.bytes[self.at..].starts_with(&[quote; 3]) {
                self.at += 3;
                self.push(start, self.at, Kind::Text);
                return true;
            } else {
                self.at += 1;
            }
        }
        self.at = self.line.len();
        self.push(start, self.at, Kind::Text);
        false
    }

    /// `start` is where the colour starts, before any prefix such as `f`.
    fn string(&mut self, quote: u8, start: usize) -> Option<State> {
        if self.language == Language::Python && self.bytes[self.at..].starts_with(&[quote; 3]) {
            self.at += 3;
            return (!self.triple(quote, start)).then_some(State::Triple(quote));
        }
        self.at += 1;
        while self.at < self.bytes.len() && self.bytes[self.at] != quote {
            self.at += if self.bytes[self.at] == b'\\' { 2 } else { 1 };
        }
        self.at = (self.at + 1).min(self.bytes.len());
        // A `\` in front of a letter of several bytes, on a string that is not closed.
        while !self.line.is_char_boundary(self.at) {
            self.at += 1;
        }
        self.push(start, self.at, Kind::Text);
        None
    }

    fn number(&mut self) {
        let start = self.at;
        while let Some(&c) = self.bytes.get(self.at) {
            let digit_mark = c == b'\''
                && self.language == Language::Cpp
                && self.bytes.get(self.at + 1).is_some_and(u8::is_ascii_alphanumeric);
            let exponent_sign = matches!(c, b'+' | b'-')
                && matches!(self.bytes[self.at - 1], b'e' | b'E')
                && !self.line[start..].starts_with("0x");
            if !(c.is_ascii_alphanumeric()
                || matches!(c, b'.' | b'_')
                || digit_mark
                || exponent_sign)
            {
                break;
            }
            self.at += 1;
        }
        self.push(start, self.at, Kind::Number);
    }

    fn word(&mut self) {
        while self.bytes.get(self.at).is_some_and(|&c| is_word(c)) {
            self.at += 1;
        }
    }

    fn identifier(&mut self, start: usize) -> Option<State> {
        self.word();
        let word = &self.line[start..self.at];
        let next = self.bytes.get(self.at).copied();
        if let Some(quote @ (b'"' | b'\'')) = next {
            if self.language == Language::Cpp && matches!(word, "R" | "LR" | "uR" | "UR" | "u8R") {
                let open = &self.line[self.at + 1..];
                if let Some(paren) = open.find('(') {
                    let end = format!("){}\"", &open[..paren]);
                    self.at += paren + 2;
                    return (!self.until(&end, Kind::Text, start)).then_some(State::Raw(end));
                }
            }
            let prefix = match self.language {
                Language::Cpp => matches!(word, "L" | "u" | "U" | "u8"),
                _ => word.len() <= 2 && word.bytes().all(|c| b"rRbBfFuUtT".contains(&c)),
            };
            if prefix {
                return self.string(quote, start);
            }
        }
        let (keywords, types) = match self.language {
            Language::Cpp => (CPP_KEYWORDS, CPP_TYPES),
            _ => (PYTHON_KEYWORDS, PYTHON_TYPES),
        };
        if keywords.binary_search(&word).is_ok() {
            self.push(start, self.at, Kind::Keyword);
        } else if types.binary_search(&word).is_ok() {
            self.push(start, self.at, Kind::Type);
        } else if self.line[self.at..].trim_start().starts_with('(') {
            self.push(start, self.at, Kind::Function);
        }
        None
    }

    /// `#include <vector>`: the directive, then the file. Anything after other directives is code.
    fn directive(&mut self) {
        let start = self.line.len() - self.line.trim_start().len();
        self.at = start + 1;
        while self.bytes.get(self.at) == Some(&b' ') {
            self.at += 1;
        }
        let name = self.at;
        self.word();
        let include = &self.line[name..self.at] == "include";
        if include && self.line[self.at..].trim_start().starts_with('<') {
            // One colour for all of it, as it says one thing.
            self.until(">", Kind::Directive, start);
        } else {
            self.push(start, self.at, Kind::Directive);
        }
    }
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// The state at the start of each line, worked out only as far as it is needed.
#[derive(Clone, Debug, Default)]
pub struct States(Vec<State>);

impl States {
    /// Forgets everything after the start of `line`, which was edited.
    pub fn edited(&mut self, line: usize) {
        self.0.truncate(line + 1);
    }

    /// The colours of line `wanted`. `text` gives a line without its line break.
    pub fn spans<'a>(
        &mut self,
        language: Language,
        wanted: usize,
        text: impl Fn(usize) -> std::borrow::Cow<'a, str>,
    ) -> Vec<Span> {
        if self.0.is_empty() {
            self.0.push(State::Normal);
        }
        let mut out = Vec::new();
        while self.0.len() <= wanted {
            let at = self.0.len() - 1;
            out.clear();
            let next = line(language, &self.0[at], &text(at), &mut out);
            self.0.push(next);
        }
        out.clear();
        line(language, &self.0[wanted], &text(wanted), &mut out);
        out
    }

    /// What a letter typed at `column` of line `wanted` would be part of.
    pub fn kind_at<'a>(
        &mut self,
        language: Language,
        wanted: usize,
        column: usize,
        text: impl Fn(usize) -> std::borrow::Cow<'a, str>,
    ) -> Option<Kind> {
        let before = format!("{}x", &text(wanted)[..column]);
        let spans = self
            .spans(language, wanted, |i| if i == wanted { before.clone().into() } else { text(i) });
        spans.into_iter().find(|(range, _)| range.contains(&column)).map(|(_, kind)| kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces of `text` that have a colour, over several lines.
    fn colours(language: Language, text: &str) -> Vec<(&str, Kind)> {
        let mut state = State::Normal;
        let mut all = Vec::new();
        for each in text.split('\n') {
            let mut out = Vec::new();
            state = line(language, &state, each, &mut out);
            all.extend(out.into_iter().map(|(range, kind)| (&each[range], kind)));
        }
        all
    }

    #[test]
    fn word_lists_are_sorted() {
        for list in [CPP_KEYWORDS, CPP_TYPES, PYTHON_KEYWORDS, PYTHON_TYPES] {
            assert!(list.is_sorted());
        }
    }

    #[test]
    fn cpp() {
        use Kind::*;
        assert_eq!(
            colours(Language::Cpp, "int a = 1'000 + 0x1F; // số"),
            [("int", Type), ("1'000", Number), ("0x1F", Number), ("// số", Comment)]
        );
        assert_eq!(
            colours(Language::Cpp, "  #include <bits/stdc++.h>"),
            [("#include <bits/stdc++.h>", Directive)]
        );
        assert_eq!(
            colours(Language::Cpp, "#define max(a) 1e-9"),
            [("#define", Directive), ("max", Function), ("1e-9", Number)]
        );
        assert_eq!(
            colours(Language::Cpp, "a /* b\nif\nc */ if"),
            [("/* b", Comment), ("if", Comment), ("c */", Comment), ("if", Keyword)]
        );
        assert_eq!(
            colours(Language::Cpp, "R\"x(a)\"\n)x\" if"),
            [("R\"x(a)\"", Text), (")x\"", Text), ("if", Keyword)]
        );
        assert_eq!(colours(Language::Cpp, "// a \\\nif\nif").len(), 3);
        assert_eq!(colours(Language::Cpp, "'\\'' \"\\\"/*\" if").len(), 3);
    }

    #[test]
    fn python() {
        use Kind::*;
        assert_eq!(
            colours(Language::Python, "def f(x): # chú thích"),
            [("def", Keyword), ("f", Function), ("# chú thích", Comment)]
        );
        assert_eq!(
            colours(Language::Python, "f'''a\nif\nb''' if"),
            [("f'''a", Text), ("if", Text), ("b'''", Text), ("if", Keyword)]
        );
        assert_eq!(colours(Language::Python, "@cache"), [("@cache", Directive)]);
    }

    #[test]
    fn spans_stay_on_letters_whatever_is_not_closed() {
        for text in [
            "\"ế",
            "\"\\ế",
            "'\\",
            "\"tiếng Việt\" x",
            "'''\\",
            "'''\\ế",
            "R\"(ế",
            "/*ế",
            "0ế",
            "biến",
        ] {
            for language in [Language::Cpp, Language::Python] {
                let mut out = Vec::new();
                line(language, &State::Normal, text, &mut out);
                for (range, _) in out {
                    assert!(text.get(range).is_some(), "{text}");
                }
            }
        }
    }

    #[test]
    fn an_edit_changes_the_lines_after_it() {
        let mut states = States::default();
        let lines = ["/*", "if", "*/"];
        let spans = states.spans(Language::Cpp, 1, |i| lines[i].into());
        assert_eq!(spans, [(0..2, Kind::Comment)]);
        states.edited(0);
        let lines = ["", "if", "*/"];
        let spans = states.spans(Language::Cpp, 1, |i| lines[i].into());
        assert_eq!(spans, [(0..2, Kind::Keyword)]);
    }
}
