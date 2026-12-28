//! What the pointer is on, as something a debugger can work out.

use std::ops::Range;

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The name at the byte `at` of a line of code, with what it is a part of: for `x` in `a[i].x` that
/// is all of it, for `a` only `a`. A call is not, because working it out could change something.
pub fn expression_at(line: &str, at: usize) -> Option<Range<usize>> {
    let here = line.get(at..)?.chars().next()?;
    if !is_letter(here) {
        return None;
    }
    let end = at + line[at..].find(|c| !is_letter(c)).unwrap_or(line.len() - at);
    let mut start = word_start(line, at);
    if line[start..].starts_with(|c: char| c.is_numeric()) {
        return None;
    }
    loop {
        let before = line[..start].trim_end();
        let Some(whole) = [".", "->", "::"].iter().find_map(|sign| before.strip_suffix(sign))
        else {
            return Some(start..end);
        };
        let whole = whole.trim_end();
        let owner = without_places(whole)?;
        let first = word_start(line, owner.len());
        if first == owner.len() {
            // Of a call, or of the space around everything.
            return (whole.is_empty() || before.ends_with("::")).then_some(start..end);
        }
        start = first;
    }
}

/// Where the word that ends at `end` starts.
fn word_start(line: &str, end: usize) -> usize {
    line[..end]
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_letter(*c))
        .last()
        .map_or(end, |(i, _)| i)
}

/// `a` of `a[i][j]`. `None` when what is in the brackets could change something.
fn without_places(mut text: &str) -> Option<&str> {
    while text.ends_with(']') {
        let mut depth = 0;
        let open = text.char_indices().rev().find(|(_, c)| {
            match c {
                ']' => depth += 1,
                '[' => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
        if !is_quiet(&text[open.0..]) {
            return None;
        }
        text = text[..open.0].trim_end();
    }
    Some(text)
}

/// Whether working `text` out changes nothing in the program.
pub fn is_quiet(text: &str) -> bool {
    let bytes = text.as_bytes();
    let sets = (0..bytes.len()).any(|i| {
        bytes[i] == b'='
            && bytes.get(i + 1) != Some(&b'=')
            && !(i > 0 && matches!(bytes[i - 1], b'=' | b'!' | b'<' | b'>'))
    });
    !sets && !["(", "++", "--", "<<=", ">>=", ";", "\n"].iter().any(|sign| text.contains(sign))
}

/// The first name in it, to know whose value it is.
pub fn first_name(text: &str) -> &str {
    let text = text.trim_start_matches(|c| !is_letter(c));
    &text[..text.find(|c| !is_letter(c)).unwrap_or(text.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_name_with_its_owner() {
        let of = |line: &str, word: &str| {
            let at = line.rfind(word).unwrap();
            expression_at(line, at).map(|range| line[range].to_string())
        };
        let some = |text: &str| Some(text.to_string());
        assert_eq!(of("sum += a[i].x;", "x"), some("a[i].x"));
        assert_eq!(of("sum += a[i].x;", "a"), some("a"));
        assert_eq!(of("sum += a[i].x;", "i"), some("i"));
        assert_eq!(of("t[a[i]][j] -> next.val", "val"), some("t[a[i]][j] -> next.val"));
        assert_eq!(of("f(x).y", "y"), None);
        assert_eq!(of("a[i++].y", "y"), None);
        assert_eq!(of("::dem = 5", "dem"), some("dem"));
        assert_eq!(of("số_lượng", "lượng"), some("số_lượng"));
        assert_eq!(of("x = 100;", "00"), None);
        assert_eq!(expression_at("a + b", 1), None);
        assert_eq!(expression_at("a", 5), None);
    }

    #[test]
    fn knows_what_changes_something() {
        for text in ["a[i]", "a == b", "x <= y", "a[i].x + 1"] {
            assert!(is_quiet(text), "{text}");
        }
        for text in ["a = b", "f(x)", "i++", "x += 1", "a <<= 1"] {
            assert!(!is_quiet(text), "{text}");
        }
        assert_eq!(first_name("*(p->x)"), "p");
    }
}
