//! The values of variables, as a tree that can be opened, and how each is shown on one line.

/// Longer previews don't fit on the screen.
const MAX_PREVIEW: usize = 300;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Variable {
    pub name: String,
    /// On one line, such as `{1, 2, 3}`.
    pub value: String,
    /// Without the parts that students don't write, such as allocators. Empty for parts of others.
    pub kind: String,
    pub parts: Vec<Variable>,
}

impl Variable {
    pub fn leaf(name: impl Into<String>, value: &str) -> Self {
        Self { name: name.into(), value: tidy_leaf(value), ..Self::default() }
    }

    /// Something that has parts, with its preview.
    pub fn whole(name: impl Into<String>, parts: Vec<Self>) -> Self {
        let value = preview(&parts);
        Self { name: name.into(), value, parts, ..Self::default() }
    }
}

fn preview(parts: &[Variable]) -> String {
    let pair = matches!(parts, [a, b] if a.name == "first" && b.name == "second");
    let mut text = String::from(if pair { "(" } else { "{" });
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            text.push_str(", ");
        }
        // The place in a list says nothing that one can't see. The key of a map does.
        let place = part.name.strip_prefix('[').and_then(|name| name.strip_suffix(']'));
        let place = place
            .is_some_and(|name| name.starts_with(|c: char| c.is_ascii_digit()) && part.kind != KEY);
        if !pair && !place && !part.name.is_empty() {
            text.push_str(&part.name);
            text.push_str(" = ");
        }
        text.push_str(&part.value);
        if text.len() > MAX_PREVIEW {
            let end = text.char_indices().map(|(i, _)| i).take_while(|i| *i <= MAX_PREVIEW).last();
            text.truncate(end.unwrap_or(0));
            text.push('…');
            break;
        }
    }
    text.push(if pair { ')' } else { '}' });
    text
}

/// Marks the parts of a map in `kind`, whose names are keys and not places.
pub const KEY: &str = "key";

/// `120 'x'` is only `'x'` to a student.
fn tidy_leaf(value: &str) -> String {
    let value = without_address(value.trim());
    if let Some((number, letter)) = value.split_once(' ')
        && letter.starts_with('\'')
        && letter.ends_with('\'')
        && number.parse::<i32>().is_ok()
    {
        return letter.to_string();
    }
    if value.starts_with("std::") && !value.contains('{') {
        let empty = ["length 0", "with 0 elements", "is empty"];
        if value == "std::bitset" || empty.iter().any(|sign| value.contains(sign)) {
            return "{}".into();
        }
    }
    value.to_string()
}

/// GDB shows a reference as `@0x7ffe1234: 5`.
fn without_address(value: &str) -> &str {
    value
        .strip_prefix("@0x")
        .and_then(|rest| rest.split_once(": "))
        .map_or(value, |(_, value)| value)
}

/// Reads what GDB prints for a value.
pub fn from_gdb(name: impl Into<String>, text: &str) -> Variable {
    let name = name.into();
    let text = without_address(text.trim());
    let Some(open) = opening(text) else { return Variable::leaf(name, text) };
    let Some(close) = closing(text, open) else { return Variable::leaf(name, text) };
    // `{int (int)} 0x1234 <f>` is a pointer to a function.
    if !text[close + 1..].trim().is_empty() {
        return Variable::leaf(name, text);
    }
    // The places of a `bitset` that are 1.
    let map = text.starts_with("std::")
        && (text[..open].contains("map") || text[..open].contains("bitset"));
    let mut parts = Vec::new();
    let mut place = 0usize;
    for item in split(&text[open + 1..close]) {
        let (item, more) = match item.strip_suffix("...") {
            // A string that was cut ends in `"...` and is itself whole.
            Some(rest) if !rest.ends_with('"') => (rest.trim(), true),
            _ => (item, false),
        };
        if item.starts_with("static ") {
            continue;
        }
        if !item.is_empty() {
            match named(item) {
                Some((part, value)) => {
                    let mut part = from_gdb(part, value);
                    if map {
                        part.kind = KEY.into();
                    }
                    parts.push(part);
                    place += 1;
                }
                None => {
                    let (value, count) = repeated(item);
                    let part = if count > 1 {
                        format!("[{place}..{}]", place + count - 1)
                    } else {
                        format!("[{place}]")
                    };
                    let mut part = from_gdb(part, value);
                    if count > 1 {
                        part.value.push_str(&format!(" × {count}"));
                    }
                    parts.push(part);
                    place += count;
                }
            }
        }
        if more {
            parts.push(Variable { value: "…".into(), ..Variable::default() });
        }
    }
    Variable::whole(name, parts)
}

/// `5 <repeats 20 times>`
fn repeated(item: &str) -> (&str, usize) {
    item.strip_suffix(" times>")
        .and_then(|rest| rest.rsplit_once(" <repeats "))
        .and_then(|(value, count)| Some((value, count.parse().ok()?)))
        .unwrap_or((item, 1))
}

/// Splits `x = 5` and `["a"] = 5`, but not `std::vector of length 1, capacity 1 = {5}`.
fn named(item: &str) -> Option<(&str, &str)> {
    let end = if item.starts_with('[') {
        let mut depth = 0;
        let mut found = None;
        for (i, c) in outside_quotes(item) {
            match c {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                found = Some(i + 1);
                break;
            }
        }
        found?
    } else {
        item.find(" = ")?
    };
    let (name, rest) = item.split_at(end);
    let value = rest.strip_prefix(" = ")?;
    let is_name = !name.contains([' ', '{', '"']) || name.starts_with(['[', '<']);
    is_name.then_some((name, value))
}

/// The characters that are not in a string or a letter in quotes.
fn outside_quotes(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut quote = None;
    let mut escaped = false;
    text.char_indices().filter(move |&(_, c)| {
        if escaped {
            escaped = false;
            return false;
        }
        match quote {
            Some(q) => {
                escaped = c == '\\';
                if c == q {
                    quote = None;
                }
                false
            }
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                false
            }
            None => true,
        }
    })
}

/// The `{` of a value: at its start, or after what a container is called.
fn opening(text: &str) -> Option<usize> {
    if text.starts_with('{') {
        return Some(0);
    }
    if !text.starts_with("std::") && !text.starts_with("__gnu_") {
        return None;
    }
    outside_quotes(text).find(|(_, c)| *c == '{').map(|(i, _)| i)
}

fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in outside_quotes(text).skip_while(|(i, _)| *i < open) {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(i);
        }
    }
    None
}

fn split(text: &str) -> Vec<&str> {
    let mut all = Vec::new();
    let (mut start, mut depth) = (0, 0);
    for (i, c) in outside_quotes(text) {
        match c {
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => depth -= 1,
            // `<error reading variable: ...>`, `<repeats 3 times>` and `Point<int>`.
            '<' => depth += 1,
            '>' if !text[..i].ends_with('-') => depth -= 1,
            ',' if depth == 0 && !text[i + 1..].starts_with(" capacity ") => {
                all.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = text[start..].trim();
    if !last.is_empty() {
        all.push(last);
    }
    all
}

/// The type of `x` or `y` in `auto [x, y]`, which debuggers call
/// `tuple_element<1, pair<int, string>>::type`.
pub fn bound_kind(kind: &str) -> Option<String> {
    let inside = kind.strip_prefix("tuple_element<")?;
    let (which, of) = inside.split_once(", ")?;
    let of = &of[of.find('<')? + 1..of.rfind(">::type")?.checked_sub(1)?];
    let mut depth = 0;
    let parts = of.split(|c| {
        depth += i32::from(c == '<') - i32::from(c == '>');
        c == ',' && depth == 0
    });
    let kind = parts.into_iter().nth(which.parse().ok()?)?.trim();
    Some(kind.strip_suffix(" const").unwrap_or(kind).to_string())
}

/// `vector<pair<int, string>>` for the long names that debuggers give.
pub fn tidy_kind(kind: &str) -> String {
    let kind = kind.replace("std::__cxx11::", "").replace("std::__1::", "").replace("std::", "");
    let mut out = String::new();
    let mut rest = kind.as_str();
    while let Some(c) = rest.chars().next() {
        let hidden = ["allocator<", "less<", "equal_to<", "hash<", "char_traits<"];
        let is_start = !out.ends_with(|c: char| c.is_alphanumeric() || c == '_');
        if is_start && hidden.iter().any(|name| rest.starts_with(name)) {
            // With its own brackets and the comma before it.
            let mut depth = 0;
            let end = rest.char_indices().find_map(|(i, c)| {
                match c {
                    '<' => depth += 1,
                    '>' => depth -= 1,
                    _ => {}
                }
                (c == '>' && depth == 0).then_some(i + 1)
            });
            rest = &rest[end.unwrap_or(rest.len())..];
            while out.ends_with([' ', ',']) {
                out.pop();
            }
            continue;
        }
        if c == ' ' && rest.trim_start().starts_with('>') {
            rest = rest.trim_start();
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out.replace("basic_string<char>", "string")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        from_gdb("v", text).value
    }

    #[test]
    fn reads_what_gdb_prints() {
        assert_eq!(shown("6"), "6");
        assert_eq!(shown("120 'x'"), "'x'");
        assert_eq!(shown("34 '\"'"), "'\"'");
        assert_eq!(shown("@0x7ffe12: 5"), "5");
        assert_eq!(shown("std::vector of length 3, capacity 4 = {1, 2, 3}"), "{1, 2, 3}");
        assert_eq!(shown("std::vector of length 0, capacity 0"), "{}");
        assert_eq!(
            shown(
                "std::vector of length 2, capacity 2 = {std::vector of length 2, capacity 2 = {1, 2}, std::vector of length 1, capacity 1 = {3}}"
            ),
            "{{1, 2}, {3}}"
        );
        assert_eq!(
            shown(
                "std::map with 2 elements = {[\"a, {b\"] = 2, [\"c]\"] = {first = 1, second = 98 'b'}}"
            ),
            "{[\"a, {b\"] = 2, [\"c]\"] = (1, 'b')}"
        );
        assert_eq!(shown("std::map with 1 element = {[5] = 2}"), "{[5] = 2}");
        assert_eq!(shown("std::set with 2 elements = {[0] = 4, [1] = 5}"), "{4, 5}");
        assert_eq!(shown("{x = 3, s = \"xin chào\"}"), "{x = 3, s = \"xin chào\"}");
        assert_eq!(
            shown("std::priority_queue wrapping: std::vector of length 1, capacity 1 = {7}"),
            "{7}"
        );
        assert_eq!(shown("{int (int)} 0x5555 <f(int)>"), "{int (int)} 0x5555 <f(int)>");
        assert_eq!(shown("<error reading variable: a, b>"), "<error reading variable: a, b>");
    }

    #[test]
    fn long_arrays() {
        let array = from_gdb("a", "{1, 0 <repeats 98 times>, 7, 8...}");
        assert_eq!(array.value, "{1, 0 × 98, 7, 8, …}");
        let names: Vec<_> = array.parts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["[0]", "[1..98]", "[99]", "[100]", ""]);
        let cut = from_gdb("s", "\"aaa\"...");
        assert!(cut.parts.is_empty());
        let long = format!("{{{}}}", vec!["số"; 500].join(", "));
        assert!(from_gdb("a", &long).value.len() < 400);
    }

    #[test]
    fn names_that_share_a_pair() {
        let kind = |text: &str| bound_kind(text).unwrap_or_default();
        assert_eq!(
            kind("tuple_element<1, pair<string const, map<int, int>>>::type &&"),
            "map<int, int>"
        );
        assert_eq!(kind("tuple_element<0, pair<string const, int>>::type"), "string");
        assert_eq!(kind("const tuple_element<0, x>"), "");
        assert_eq!(kind("tuple_element<9, pair<int, int>>::type"), "");
    }

    #[test]
    fn kinds_as_students_write_them() {
        for (long, short) in [
            ("std::vector<int, std::allocator<int> >", "vector<int>"),
            (
                "std::map<std::__cxx11::basic_string<char, std::char_traits<char>, std::allocator<char> >, int, std::less<std::__cxx11::basic_string<char, std::char_traits<char>, std::allocator<char> > >, std::allocator<std::pair<std::__cxx11::basic_string<char, std::char_traits<char>, std::allocator<char> > const, int> > >",
                "map<string, int>",
            ),
            ("std::__1::vector<std::__1::pair<int, char>>", "vector<pair<int, char>>"),
            ("int [10]", "int [10]"),
            ("P", "P"),
        ] {
            assert_eq!(tidy_kind(long), short);
        }
    }
}
