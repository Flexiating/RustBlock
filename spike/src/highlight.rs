//! Colours C++ one line at a time. Good enough to measure with; a `/* */` over several lines is not followed.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Keyword,
    Text,
    Number,
    Comment,
    Directive,
}

const KEYWORDS: &[&str] = &[
    "auto",
    "bool",
    "break",
    "case",
    "char",
    "class",
    "const",
    "constexpr",
    "continue",
    "default",
    "delete",
    "do",
    "double",
    "else",
    "enum",
    "false",
    "float",
    "for",
    "if",
    "inline",
    "int",
    "long",
    "namespace",
    "new",
    "nullptr",
    "operator",
    "private",
    "public",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "switch",
    "template",
    "this",
    "true",
    "typedef",
    "typename",
    "unsigned",
    "using",
    "void",
    "while",
];

pub fn spans(line: &str) -> Vec<(Range<usize>, Kind)> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    if line.trim_start().starts_with('#') {
        return vec![(0..line.len(), Kind::Directive)];
    }
    while i < bytes.len() {
        let start = i;
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                out.push((i..line.len(), Kind::Comment));
                break;
            }
            quote @ (b'"' | b'\'') => {
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i = (i + 1).min(bytes.len());
                while !line.is_char_boundary(i) {
                    i += 1;
                }
                out.push((start..i, Kind::Text));
            }
            b'0'..=b'9' => {
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.') {
                    i += 1;
                }
                out.push((start..i, Kind::Number));
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                if KEYWORDS.contains(&&line[start..i]) {
                    out.push((start..i, Kind::Keyword));
                }
            }
            _ => i += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_each_kind() {
        let line = "int a = 10; // số";
        assert_eq!(
            spans(line),
            [
                (0..3, Kind::Keyword),
                (8..10, Kind::Number),
                (12..line.len(), Kind::Comment)
            ]
        );
        assert_eq!(spans("  #include <vector>")[0].1, Kind::Directive);
    }

    #[test]
    fn spans_stay_on_letters_when_a_string_is_not_closed() {
        for line in ["\"ế", "\"\\ế", "'\\", "\"tiếng Việt\" x"] {
            for (range, _) in spans(line) {
                assert!(line.get(range).is_some(), "{line}");
            }
        }
    }
}
