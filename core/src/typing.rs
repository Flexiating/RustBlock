//! What the editor adds or moves by itself while code is typed: closing brackets and quotes, the `;`
//! after a `struct`, `#endif`, and the indentation. It follows Code::Blocks 20.03; what differs on
//! purpose is in `docs/design.md`.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::Language;
use crate::editing::Indent;
use crate::highlight::Kind;

/// The names and the defaults of Code::Blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Typing {
    pub auto_indent: bool,
    pub smart_indent: bool,
    pub brace_completion: bool,
    pub backspace_unindents: bool,
    pub selection_completion: bool,
}

impl Default for Typing {
    fn default() -> Self {
        Self {
            auto_indent: true,
            smart_indent: true,
            brace_completion: true,
            backspace_unindents: true,
            selection_completion: false,
        }
    }
}

/// `range` becomes `text`, and afterwards `selection` is chosen, or holds the cursor when empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub range: Range<usize>,
    pub text: String,
    pub selection: Range<usize>,
}

impl Change {
    fn new(range: Range<usize>, text: String, caret: usize) -> Self {
        Self { range, text, selection: caret..caret }
    }

    /// Only moves the cursor.
    fn step(at: usize, by: usize) -> Self {
        Self::new(at..at, String::new(), at + by)
    }
}

/// The code around the cursor.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub text: &'a str,
    pub at: usize,
    pub language: Language,
    /// What a letter typed at `at` would be: part of a comment, a string, or neither.
    pub inside: Option<Kind>,
    pub indent: Indent,
}

/// The characters for which [`typed`] and [`around`] may do something.
pub fn matters(typed: char) -> bool {
    "()[]{}<>'\"".contains(typed)
}

fn partner(open: char) -> Option<char> {
    Some(match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        '\'' | '"' => open,
        _ => return None,
    })
}

fn space(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// `line` up to its `//` or `#` comment, without the space around it.
fn code(line: &str, language: Language) -> &str {
    let marker = crate::edit::comment_marker(language).as_bytes();
    let bytes = line.as_bytes();
    let (mut quote, mut at) = (None, 0);
    while at < bytes.len() {
        match (quote, bytes[at]) {
            (Some(_), b'\\') => at += 1,
            (Some(q), c) if q == c => quote = None,
            (None, c @ (b'"' | b'\'')) => quote = Some(c),
            (None, _) if bytes[at..].starts_with(marker) => return line[..at].trim(),
            _ => {}
        }
        at += 1;
    }
    line.trim()
}

fn word(code: &str) -> &str {
    let end = code.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(code.len());
    &code[..end]
}

/// The end of the bracket that `text` starts with.
fn bracket_end(text: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(at + 1);
            }
        }
    }
    None
}

/// An `if`, `for`, `while`, `else` or `do` whose one statement comes on the next line.
fn is_header(code: &str) -> bool {
    let mut code = code.trim_start_matches('}').trim_start();
    if word(code) == "else" {
        code = code[4..].trim_start();
        if code.is_empty() {
            return true;
        }
    }
    let name = word(code);
    let mut rest = code[name.len()..].trim_start();
    match name {
        "do" => return rest.is_empty(),
        "if" => rest = rest.strip_prefix("constexpr").unwrap_or(rest).trim_start(),
        "for" | "while" => {}
        _ => return false,
    }
    bracket_end(rest, '(', ')') == Some(rest.len())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Label {
    Access,
    Case,
}

fn label(code: &str) -> Option<Label> {
    let name = word(code);
    match name {
        "public" | "protected" | "private" | "default" if code[name.len()..].trim() == ":" => {
            Some(if name == "default" { Label::Case } else { Label::Access })
        }
        "case" if code.ends_with(':') && !code.ends_with("::") => Some(Label::Case),
        _ => None,
    }
}

/// Where the `{` around `at` is.
fn block_start(text: &str, at: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in text.as_bytes()[..at].iter().enumerate().rev() {
        match c {
            b'}' => depth += 1,
            b'{' if depth == 0 => return Some(i),
            b'{' => depth -= 1,
            _ => {}
        }
    }
    None
}

impl<'a> Place<'a> {
    fn line_start(&self) -> usize {
        self.start_of(self.at)
    }

    fn start_of(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |i| i + 1)
    }

    fn line_at(&self, at: usize) -> &'a str {
        self.text[self.start_of(at)..].split('\n').next().unwrap_or("")
    }

    fn before(&self) -> &'a str {
        &self.text[self.line_start()..self.at]
    }

    fn after(&self) -> &'a str {
        self.text[self.at..].split('\n').next().unwrap_or("")
    }

    fn next(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    /// The lines with text above the line of `at`, the nearest first.
    fn lines_above(&self, at: usize) -> impl Iterator<Item = &'a str> + use<'a> {
        let above = &self.text[..self.start_of(at)];
        above.rsplit('\n').filter(|line| !line.trim().is_empty())
    }

    /// The indentation of the outermost `if`, `for`... that holds only the statement which starts on
    /// the line of `at`, with the indentation `inner`.
    fn header_indent(&self, at: usize, inner: &str) -> Option<&'a str> {
        let mut found: Option<&str> = None;
        for line in self.lines_above(at) {
            let indent = space(line);
            let deeper = found.unwrap_or(inner);
            if indent.len() >= deeper.len() || !is_header(code(line, self.language)) {
                break;
            }
            found = Some(indent);
        }
        found
    }

    /// Whether the `{` at the cursor starts a `class`, `struct`, `union` or `enum`.
    fn opens_type(&self) -> bool {
        let start = self.text[..self.at].rfind([';', '{', '}']).map_or(0, |i| i + 1);
        let lines = self.text[start..self.at].split('\n').map(|line| code(line, self.language));
        let all = lines.filter(|line| !line.starts_with('#')).collect::<Vec<_>>().join(" ");
        let mut rest = all.trim();
        loop {
            let name = word(rest);
            let after = rest[name.len()..].trim_start();
            rest = match name {
                "typedef" => after,
                "public" | "protected" | "private" => match after.strip_prefix(':') {
                    Some(after) => after.trim_start(),
                    None => return false,
                },
                "template" => match bracket_end(after, '<', '>') {
                    Some(end) => after[end..].trim_start(),
                    None => return false,
                },
                "class" | "struct" | "union" | "enum" => return !after.contains('('),
                _ => return false,
            };
        }
    }

    fn open_brace(&self, typing: &Typing) -> Option<Change> {
        let (before, after) = (self.before(), self.after());
        let alone = before.trim().is_empty();
        let header = (alone && typing.smart_indent && self.language == Language::Cpp)
            .then(|| self.lines_above(self.at).next())
            .flatten()
            .filter(|line| {
                is_header(code(line, self.language)) && space(line).len() <= before.len()
            })
            .map(space);
        let indent = header.unwrap_or(before);
        let start = if alone { self.line_start() } else { self.at };
        let lead = if alone { indent } else { "" };
        if !typing.brace_completion || !self.has_room() {
            header.filter(|indent| *indent != before)?;
            return Some(Change::new(start..self.at, format!("{lead}{{"), start + lead.len() + 1));
        }
        let ends = self.language == Language::Cpp && after.trim().is_empty() && self.opens_type();
        let end = if ends { "};" } else { "}" };
        if alone && after.trim().is_empty() && self.language == Language::Cpp {
            let inner = if typing.auto_indent { self.indent.after(indent) } else { "".into() };
            let top = format!("{indent}{{\n{indent}{inner}");
            let caret = start + top.len();
            let text = format!("{top}\n{indent}{end}");
            return Some(Change::new(start..self.at + after.len(), text, caret));
        }
        let caret = start + lead.len() + 1;
        Some(Change::new(start..self.at, format!("{lead}{{{end}"), caret))
    }

    fn close_brace(&self, typing: &Typing) -> Option<Change> {
        let (before, after) = (self.before(), self.after());
        if !before.trim().is_empty() || !typing.smart_indent {
            return None;
        }
        let open = block_start(self.text, self.at);
        let gap = self.text[self.at..].len() - self.text[self.at..].trim_start().len();
        let next = self.at + gap;
        // The block is closed below already, so that one is taken instead of a second.
        if typing.brace_completion
            && open.is_some()
            && gap > after.len()
            && after.trim().is_empty()
            && self.text[next..].starts_with('}')
            && self.text.matches('{').count() <= self.text.matches('}').count()
        {
            let start = self.start_of(next);
            let from = self.line_start();
            let caret = from + (next - start) + 1;
            return Some(Change::new(from..start, String::new(), caret));
        }
        let start = self.line_start();
        let indent = match open {
            Some(open) => space(self.line_at(open)),
            None => &before[..before.len() - crate::edit::closing_dedent(before, self.indent.size)],
        };
        (indent != before)
            .then(|| Change::new(start..self.at, format!("{indent}}}"), start + indent.len() + 1))
    }

    /// Whether a closing bracket fits in front of what follows the cursor.
    fn has_room(&self) -> bool {
        self.next().is_none_or(|c| c.is_whitespace() || ")]};,".contains(c))
    }

    fn quote(&self, quote: char) -> Option<Change> {
        let at = self.at;
        let before = self.before();
        if self.next() == Some(quote) && !before.ends_with('\\') {
            // The end of a string, or of an empty pair.
            return Some(Change::step(at, 1));
        }
        if self.inside == Some(Kind::Text) {
            return None;
        }
        let pair = [quote, quote].iter().collect::<String>();
        if self.language == Language::Python && before.ends_with(&pair) {
            return Some(Change::new(at..at, format!("{quote}{pair}{quote}"), at + 1));
        }
        let left = before.chars().next_back();
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let last = before.rsplit(|c| !is_word(c)).next().unwrap_or("");
        let prefix = self.language == Language::Python
            && ["r", "f", "b", "u", "rb", "br", "fr", "rf"]
                .contains(&last.to_ascii_lowercase().as_str());
        let blocked = |c: char| is_word(c) || "\\\"'".contains(c);
        if left.is_some_and(blocked) && !prefix {
            return None;
        }
        let fits = self.next().is_none_or(|c| !blocked(c) && !"([{".contains(c));
        fits.then(|| Change::new(at..at, pair, at + 1))
    }
}

/// What typing `typed` at the cursor does. `None` when it is only put in.
pub fn typed(place: Place, typed: char, typing: &Typing) -> Option<Change> {
    if place.language == Language::Other || place.inside == Some(Kind::Comment) {
        return None;
    }
    let at = place.at;
    if matches!(typed, '"' | '\'') {
        return typing.brace_completion.then(|| place.quote(typed)).flatten();
    }
    if place.inside == Some(Kind::Text) {
        return None;
    }
    match typed {
        '{' => place.open_brace(typing),
        '(' | '[' if typing.brace_completion && place.has_room() => {
            let pair = [typed, partner(typed)?].iter().collect();
            Some(Change::new(at..at, pair, at + 1))
        }
        ')' | ']' | '}' if typing.brace_completion && place.next() == Some(typed) => {
            Some(Change::step(at, 1))
        }
        '}' if place.language == Language::Cpp => place.close_brace(typing),
        _ => None,
    }
}

/// What typing `typed` does while `selected` is chosen: it goes around it.
pub fn around(
    place: Place,
    selected: Range<usize>,
    typed: char,
    typing: &Typing,
) -> Option<Change> {
    let (text, language) = (place.text, place.language);
    if !typing.selection_completion || selected.is_empty() {
        return None;
    }
    let open = match typed {
        ')' => '(',
        ']' => '[',
        '}' => '{',
        '>' => '<',
        _ => typed,
    };
    let close = partner(open)?;
    let chosen = &text[selected.clone()];
    if open == '{' && language == Language::Cpp {
        // Whole lines become a block.
        let end = selected.start + chosen.trim_end_matches('\n').len();
        let start = text[..selected.start].rfind('\n').map_or(0, |i| i + 1);
        let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
        let whole = text[start..selected.start].trim().is_empty()
            && text[end..line_end].trim().is_empty()
            && end > selected.start;
        if whole {
            let lines = &text[start..line_end];
            let indent = space(lines.split('\n').find(|l| !l.trim().is_empty()).unwrap_or(""));
            let mut block = format!("{indent}{{\n");
            for line in lines.split('\n') {
                if !line.trim().is_empty() {
                    block += &place.indent.after(indent);
                    block += line;
                }
                block.push('\n');
            }
            block += indent;
            block.push('}');
            let caret = start + block.len();
            return Some(Change::new(start..line_end, block, caret));
        }
    }
    let inner = if open == close {
        let escaped = format!("\\{open}");
        chosen.replace(&escaped, &open.to_string()).replace(open, &escaped)
    } else {
        chosen.to_string()
    };
    let start = selected.start + 1;
    let selection = start..start + inner.len();
    Some(Change { range: selected, text: format!("{open}{inner}{close}"), selection })
}

/// What Enter does at the cursor.
pub fn new_line(place: Place, typing: &Typing) -> Change {
    let at = place.at;
    let (before, after) = (place.before(), place.after());
    let base = space(before);
    let plain = |indent: &str| Change::new(at..at, format!("\n{indent}"), at + 1 + indent.len());
    if !typing.auto_indent {
        return plain("");
    }
    let code = code(before, place.language);
    let in_block_comment = place.inside == Some(Kind::Comment) && code == before.trim();
    if in_block_comment
        || place.inside == Some(Kind::Text)
        || !typing.smart_indent
        || place.language == Language::Other
    {
        return plain(base);
    }
    let ends = after.trim().is_empty();
    if place.language == Language::Cpp {
        if typing.brace_completion
            && ends
            && let Some(close) = end_of_condition(place)
        {
            return Change::new(at..at, format!("\n{base}\n{close}"), at + 1 + base.len());
        }
        if ends && let Some(label) = label(code) {
            let indent = label_indent(place, label).unwrap_or(base);
            let start = place.line_start();
            let text =
                format!("{indent}{}\n{indent}{}", before.trim_start(), place.indent.after(indent));
            let caret = start + text.len();
            return Change::new(start..at, text, caret);
        }
    }
    let opens = code.ends_with(['{', '(', '[']);
    if opens && after.trim_start().starts_with(['}', ')', ']']) {
        // The closing one goes on a line of its own.
        let space = after.len() - after.trim_start().len();
        let top = format!("\n{base}{}", place.indent.after(base));
        let caret = at + top.len();
        return Change::new(at..at + space, format!("{top}\n{base}"), caret);
    }
    let deeper = opens
        || match place.language {
            Language::Python => code.ends_with(':'),
            _ => ends && is_header(code),
        };
    if deeper {
        return plain(&format!("{base}{}", place.indent.after(base)));
    }
    if place.language == Language::Cpp && ends && code.ends_with([';', '}']) {
        // After the one statement of an `if` or a loop, back to where that stands.
        let from = match code {
            "}" => block_start(place.text, place.line_start() + before.rfind('}').unwrap_or(0)),
            _ => Some(at),
        };
        if let Some(indent) = from.and_then(|from| place.header_indent(from, base)) {
            return plain(indent);
        }
    }
    plain(base)
}

/// The `#endif` that is missing for the `#if` or `#else` before the cursor.
fn end_of_condition(place: Place) -> Option<String> {
    let directive = |line: &str| -> Option<String> {
        Some(word(line.trim_start().strip_prefix('#')?.trim_start()).to_string())
    };
    let before = place.before();
    let name = directive(before)?;
    if !name.starts_with("if") && !name.starts_with("el") {
        return None;
    }
    let mut depth = 1;
    for line in place.text[place.at..].split('\n').skip(1) {
        match directive(line) {
            Some(name) if name.starts_with("if") => depth += 1,
            Some(name) if name == "endif" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return None;
        }
    }
    let at = before.find(&name)?;
    let of = word(before[at + name.len()..].trim_start());
    let note = if of.is_empty() { String::new() } else { format!(" // {of}") };
    Some(format!("{}endif{note}", &before[..at]))
}

/// Where a label stands: like the one before it in the same block, or like the block.
fn label_indent(place: Place<'_>, wanted: Label) -> Option<&str> {
    let open = block_start(place.text, place.line_start())?;
    let mut depth = 0;
    for line in place.lines_above(place.at) {
        if line.as_ptr() as usize <= place.text[open..].as_ptr() as usize {
            break;
        }
        let code = code(line, place.language);
        let (opens, closes) = (code.matches('{').count(), code.matches('}').count());
        if depth == 0 && label(code.split_inclusive(':').next().unwrap_or("")) == Some(wanted) {
            return Some(space(line));
        }
        depth = (depth + closes).saturating_sub(opens);
    }
    Some(space(place.line_at(open)))
}

/// What Backspace takes away when it is more than one letter.
pub fn backspace(place: Place, typing: &Typing) -> Option<Change> {
    let at = place.at;
    let before = place.before();
    let last = before.chars().next_back()?;
    let gone = |range: Range<usize>| {
        let caret = range.start;
        Some(Change::new(range, String::new(), caret))
    };
    if typing.brace_completion
        && place.language != Language::Other
        && place.inside != Some(Kind::Comment)
        && last != '<'
        && !before[..before.len() - last.len_utf8()].ends_with('\\')
        && partner(last).is_some_and(|close| place.next() == Some(close))
        // Between two quotes that end one string and start another, both have to stay.
        && (!matches!(last, '"' | '\'') || place.inside == Some(Kind::Text))
    {
        return gone(at - 1..at + 1);
    }
    if typing.backspace_unindents && last == ' ' {
        let spaces = crate::edit::closing_dedent(before, place.indent.size);
        return (spaces > 1).then(|| gone(at - spaces..at)).flatten();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::highlight::States;

    const FOUR: Indent = Indent { size: 4, tabs: false };

    const ALL: Typing = Typing {
        auto_indent: true,
        smart_indent: true,
        brace_completion: true,
        backspace_unindents: true,
        selection_completion: true,
    };

    /// `|` is the cursor.
    fn place<T>(shown: &str, language: Language, run: impl FnOnce(Place) -> T) -> (String, T) {
        let at = shown.find('|').unwrap();
        let text = shown.replacen('|', "", 1);
        let line = text[..at].matches('\n').count();
        let column = at - text[..at].rfind('\n').map_or(0, |i| i + 1);
        let lines: Vec<&str> = text.split('\n').collect();
        let inside =
            States::default().kind_at(language, line, column, |i| lines[i].to_string().into());
        let result = run(Place { text: &text, at, language, inside, indent: FOUR });
        (text, result)
    }

    fn apply(mut text: String, change: Change) -> String {
        assert_eq!(change.selection.start, change.selection.end);
        text.replace_range(change.range, &change.text);
        text.insert(change.selection.start, '|');
        text
    }

    /// Types like the editor: `\n` is Enter and `\x08` is Backspace.
    fn type_in(shown: &str, keys: &str, language: Language, typing: &Typing) -> String {
        let mut now = shown.to_string();
        for key in keys.chars() {
            let (text, change) = place(&now, language, |place| match key {
                '\n' => Some(new_line(place, typing)),
                '\x08' => backspace(place, typing),
                _ => typed(place, key, typing),
            });
            let at = now.find('|').unwrap();
            let change = change.unwrap_or_else(|| match key {
                '\x08' => {
                    let start = now[..at].char_indices().next_back().map_or(0, |(i, _)| i);
                    Change::new(start..at, String::new(), start)
                }
                _ => Change::new(at..at, key.to_string(), at + key.len_utf8()),
            });
            now = apply(text, change);
        }
        now
    }

    #[track_caller]
    fn cpp(shown: &str, keys: &str, after: &str) {
        assert_eq!(type_in(shown, keys, Language::Cpp, &ALL), after);
    }

    #[track_caller]
    fn python(shown: &str, keys: &str, after: &str) {
        assert_eq!(type_in(shown, keys, Language::Python, &ALL), after);
    }

    #[test]
    fn brackets_close_and_are_typed_over() {
        cpp("|", "f(a[i", "f(a[i|])");
        cpp("|", "f(a[i])", "f(a[i])|");
        cpp("|;", "g(", "g(|);");
        cpp("|x", "(", "(|x");
        cpp("// |", "(\"", "// (\"|");
        cpp("s = \"|\";", "(", "s = \"(|\";");
        cpp("/* a\n|\n*/", "{", "/* a\n{|\n*/");
        assert_eq!(type_in("|", "(", Language::Other, &ALL), "(|");
        let off = Typing { brace_completion: false, ..ALL };
        assert_eq!(type_in("|", "f(\"{", Language::Cpp, &off), "f(\"{|");
    }

    #[test]
    fn quotes() {
        cpp("|", "cout<<\"a b\"", "cout<<\"a b\"|");
        cpp("|", "c='", "c='|'");
        cpp("|", "c='\\''", "c='\\''|");
        cpp("|", "\"a\\\"b\"", "\"a\\\"b\"|");
        cpp("|", "1'000", "1'000|");
        cpp("// don|", "'t", "// don't|");
        cpp("|", "#include \"", "#include \"|\"");
        cpp("|abc", "\"", "\"|abc");
        python("|", "f'", "f'|'");
        python("|", "\"\"\"", "\"\"\"|\"\"\"");
        python("|", "x = ''", "x = ''|");
    }

    #[test]
    fn types_end_with_a_semicolon() {
        cpp("|", "struct abc{", "struct abc{|};");
        cpp("|", "enum class E : int {", "enum class E : int {|};");
        cpp("|", "template <class T>\nstruct S {", "template <class T>\nstruct S {|};");
        cpp("|", "struct abc\n{", "struct abc\n{\n    |\n};");
        cpp("|", "struct P {\nint x;", "struct P {\n    int x;|\n};");
        cpp("|", "struct S f() {", "struct S f() {|}");
        cpp("|", "template <class T> void f() {", "template <class T> void f() {|}");
        cpp("|", "namespace a {", "namespace a {|}");
        cpp("struct A {|", "\x08{", "struct A {|};");
        cpp("struct A |;", "{", "struct A {|};");
    }

    #[test]
    fn blocks() {
        cpp("|", "int main()\n{return 0;", "int main()\n{\n    return 0;|\n}");
        cpp("|", "int main() {\nreturn 0;\n}", "int main() {\n    return 0;\n}|");
        cpp("|", "struct A {\nint x;\n}", "struct A {\n    int x;\n}|;");
        // One is really missing here.
        cpp("a {\n    b {\n    |\n}", "}", "a {\n    b {\n    }|\n}");
        cpp("  a {\n        x;\n        |", "}", "  a {\n        x;\n  }|");
        cpp("\ta {|}", "\n", "\ta {\n\t\t|\n\t}");
        cpp("f(|)", "\n", "f(\n    |\n)");
    }

    #[test]
    fn one_statement_after_a_loop() {
        cpp("|", "for (;;)\nif (a)\nb;\nc;", "for (;;)\n    if (a)\n        b;\nc;|");
        cpp("|", "if (a) // why\nb;\nelse\nc;\nd;", "if (a) // why\n    b;\nelse\n    c;\nd;|");
        cpp("|", "while (a)\n{b;", "while (a)\n{\n    b;|\n}");
        cpp(
            "|",
            "for (;;)\nfor (;;) {\nb;\n}\nc",
            "for (;;)\n    for (;;) {\n        b;\n    }\nc|",
        );
        cpp("|", "if (a) b;\nc;", "if (a) b;\nc;|");
        cpp("    a;|", "\nb", "    a;\n    b|");
        cpp("|", "do\na;\nwhile (b);\nc", "do\n    a;\nwhile (b);\nc|");
    }

    #[test]
    fn labels_stand_with_their_block() {
        let switch = "switch (a) {\n    case 1:\n        |\n}";
        cpp("switch (a) {\n        case 1:|\n}", "\n", "switch (a) {\ncase 1:\n    |\n}");
        cpp(
            switch,
            "b;\ncase 2:\n",
            "switch (a) {\n    case 1:\n        b;\n    case 2:\n        |\n}",
        );
        cpp("struct A {\n    public:|\n};", "\n", "struct A {\npublic:\n    |\n};");
        cpp("a = b ? c :|", "\n", "a = b ? c :\n|");
    }

    #[test]
    fn conditions_of_the_preprocessor_end() {
        cpp("|", "#ifndef A_H\n#define", "#ifndef A_H\n#define|\n#endif // A_H");
        cpp("#ifdef A|\n#endif", "\n", "#ifdef A\n|\n#endif");
        cpp("#if A\n#else|\n#endif", "\n", "#if A\n#else\n|\n#endif");
        cpp("#ifdef A|\n#ifdef B\n#endif", "\n", "#ifdef A\n|\n#endif // A\n#ifdef B\n#endif");
    }

    #[test]
    fn python_lines() {
        python("|", "for i in a:\nb(i)\nc", "for i in a:\n    b(i)\n    c|");
        python("|", "a = {\n1", "a = {\n    1|\n}");
        python("    if a: # why|", "\n", "    if a: # why\n        |");
    }

    #[test]
    fn backspaces() {
        cpp("f(|)", "\x08", "f|");
        cpp("s = \"|\"", "\x08", "s = |");
        // Letters of more than one byte once closed the whole program here.
        cpp("s = \"số|\"", "\x08", "s = \"s|\"");
        cpp("s = \"\\\"|\"", "\x08", "s = \"\\|\"");
        cpp("        |", "\x08", "    |");
        cpp("      |", "\x08", "    |");
        cpp("  a  |", "\x08", "  a |");
        cpp("\t\t|", "\x08", "\t|");
        let off = Typing { backspace_unindents: false, brace_completion: false, ..ALL };
        assert_eq!(type_in("    (|)", "\x08\x08", Language::Cpp, &off), "   |)");
    }

    #[test]
    fn what_is_chosen_gets_brackets() {
        let wrap = |text: &str, range: Range<usize>, c, typing: &Typing| {
            let language = Language::Cpp;
            let place = Place { text, at: range.start, language, inside: None, indent: FOUR };
            let change = around(place, range, c, typing)?;
            let mut text = text.to_string();
            text.replace_range(change.range, &change.text);
            Some((text, change.selection))
        };
        let got = |text: &str, selection| Some((text.to_string(), selection));
        assert_eq!(wrap("a+b;", 0..3, '(', &ALL), got("(a+b);", 1..4));
        assert_eq!(wrap("a+b;", 0..3, ')', &ALL), got("(a+b);", 1..4));
        assert_eq!(wrap("say \"é\"", 0..8, '"', &ALL), got("\"say \\\"é\\\"\"", 1..11));
        assert_eq!(wrap("f x", 2..3, '{', &ALL), got("f {x}", 3..4));
        assert_eq!(
            wrap("  a;\n\n  b;\nc", 2..11, '{', &ALL),
            got("  {\n      a;\n\n      b;\n  }\nc", 26..26)
        );
        assert_eq!(wrap("ab", 0..2, 'x', &ALL), None);
        assert_eq!(wrap("ab", 0..2, '(', &Typing::default()), None);
    }

    #[test]
    fn only_indentation_or_nothing() {
        let auto = Typing { smart_indent: false, brace_completion: false, ..ALL };
        assert_eq!(type_in("  a {|", "\n", Language::Cpp, &auto), "  a {\n  |");
        let none = Typing { auto_indent: false, ..auto };
        assert_eq!(type_in("  a {|", "\n", Language::Cpp, &none), "  a {\n|");
    }
}
