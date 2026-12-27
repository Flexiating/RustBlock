//! Changes to the text that depend on the language.

use std::ops::Range;

use crate::Language;

pub const INDENT: &str = "    ";

pub fn comment_marker(language: Language) -> &'static str {
    match language {
        Language::Python => "#",
        _ => "//",
    }
}

/// The changes that comment every line of `block`, or remove the comments when every line has one.
pub fn toggle_comment(block: &str, marker: &str) -> Vec<(Range<usize>, String)> {
    let mut start = 0;
    let mut lines = Vec::new();
    for line in block.split('\n') {
        lines.push((start, line, line.len() - line.trim_start_matches([' ', '\t']).len()));
        start += line.len() + 1;
    }
    // An empty line stays empty, unless it is all there is.
    if lines.iter().any(|(_, line, _)| !line.trim().is_empty()) {
        lines.retain(|(_, line, _)| !line.trim().is_empty());
    }
    if lines.iter().all(|(_, line, indent)| line[*indent..].starts_with(marker)) {
        let remove = |(start, line, indent): (usize, &str, usize)| {
            let after = &line[indent + marker.len()..];
            let end = indent + marker.len() + usize::from(after.starts_with(' '));
            (start + indent..start + end, String::new())
        };
        return lines.into_iter().map(remove).collect();
    }
    let column = lines.iter().map(|(_, _, indent)| *indent).min().unwrap_or(0);
    lines
        .into_iter()
        .map(|(start, ..)| (start + column..start + column, format!("{marker} ")))
        .collect()
}

/// The lines of `block` that have text, with where they start.
fn lines_with_text(block: &str) -> impl Iterator<Item = (usize, &str)> {
    let lines = block.split('\n').scan(0, |next, line| {
        let start = *next;
        *next += line.len() + 1;
        Some((start, line))
    });
    lines.filter(|(_, line)| !line.trim().is_empty())
}

/// The changes that comment every line of `block`, also those that are comments already.
pub fn comment(block: &str, marker: &str) -> Vec<(Range<usize>, String)> {
    lines_with_text(block).map(|(start, _)| (start..start, marker.to_string())).collect()
}

/// The changes that take one marker away from every line of `block` that has one.
pub fn uncomment(block: &str, marker: &str) -> Vec<(Range<usize>, String)> {
    let remove = |(start, line): (usize, &str)| {
        let code = line.trim_start_matches([' ', '\t']);
        let after = code.strip_prefix(marker)?;
        // One space is from `toggle_comment`. More are the indentation of the code.
        let space = after.starts_with(' ') && !after[1..].starts_with([' ', '\t']);
        let start = start + line.len() - code.len();
        Some((start..start + marker.len() + usize::from(space), String::new()))
    };
    lines_with_text(block).filter_map(remove).collect()
}

/// The lines that `chosen` is in, with the line break after them. One that ends at the start of a line
/// does not have that line in it.
pub fn whole_lines(text: &str, chosen: Range<usize>) -> Range<usize> {
    let start = text[..chosen.start].rfind('\n').map_or(0, |at| at + 1);
    if chosen.end > chosen.start && text[..chosen.end].ends_with('\n') {
        return start..chosen.end;
    }
    let end = text[chosen.end..].find('\n').map_or(text.len(), |at| chosen.end + at + 1);
    start..end
}

/// How many bytes of `before`, which is only space, take it one step to the left.
pub fn closing_dedent(before: &str, size: usize) -> usize {
    if before.is_empty() || !before.trim().is_empty() {
        0
    } else if before.ends_with('\t') {
        1
    } else {
        let spaces = before.len() - before.trim_end_matches(' ').len();
        match spaces % size {
            0 => size.min(spaces),
            part => part,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toggled(block: &str, marker: &str) -> String {
        let mut text = block.to_string();
        for (range, new) in toggle_comment(block, marker).into_iter().rev() {
            text.replace_range(range, &new);
        }
        text
    }

    fn edited(block: &str, edits: Vec<(Range<usize>, String)>) -> String {
        let mut text = block.to_string();
        for (range, new) in edits.into_iter().rev() {
            text.replace_range(range, &new);
        }
        text
    }

    #[test]
    fn comments_only_add_and_uncomments_only_remove() {
        let code = "    int a;\n\n//b\n c";
        let once = edited(code, comment(code, "//"));
        assert_eq!(once, "//    int a;\n\n////b\n// c");
        // The spaces of the code itself stay.
        assert_eq!(edited(&once, uncomment(&once, "//")), "    int a;\n\n//b\nc");
        // What the toggle made goes with its space.
        assert_eq!(edited("  // a\n  b", uncomment("  // a\n  b", "//")), "  a\n  b");
        assert_eq!(edited("", comment("", "#")), "");
    }

    #[test]
    fn takes_whole_lines() {
        let text = "ab\ncd\nef";
        assert_eq!(whole_lines(text, 4..4), 3..6);
        assert_eq!(whole_lines(text, 3..3), 3..6);
        assert_eq!(whole_lines(text, 1..4), 0..6);
        assert_eq!(whole_lines(text, 1..3), 0..3);
        assert_eq!(whole_lines(text, 7..7), 6..8);
        assert_eq!(whole_lines("", 0..0), 0..0);
    }

    #[test]
    fn comments() {
        let code = "    int a;\n\n        f();";
        let commented = "    // int a;\n\n    //     f();";
        assert_eq!(toggled(code, "//"), commented);
        assert_eq!(toggled(commented, "//"), code);
        assert_eq!(toggled("# a\nb", "#"), "# # a\n# b");
        assert_eq!(toggled("#a", "#"), "a");
        assert_eq!(toggled("", "//"), "// ");
        assert_eq!(toggled("\u{3000}ế\n é", "#"), "# \u{3000}ế\n#  é");
    }

    #[test]
    fn indents() {
        assert_eq!(closing_dedent("        ", 4), 4);
        assert_eq!(closing_dedent("      ", 4), 2);
        assert_eq!(closing_dedent("\t\t", 4), 1);
        assert_eq!(closing_dedent("  a ", 4), 0);
        assert_eq!(closing_dedent("", 4), 0);
    }
}
