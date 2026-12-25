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

/// What goes in front of the new line when Enter is pressed after `before`, on the same line.
pub fn new_line_indent(before: &str, language: Language) -> String {
    let space = &before[..before.len() - before.trim_start().len()];
    let code = before.trim_end();
    let deeper = match language {
        Language::Cpp => code.ends_with(['{', '(', '[']),
        Language::Python => code.ends_with([':', '{', '(', '[']),
        Language::Other => false,
    };
    let unit = if space.contains('\t') { "\t" } else { INDENT };
    format!("{space}{}", if deeper { unit } else { "" })
}

/// How many bytes to remove in front of a `}` typed after `before`, which is only space.
pub fn closing_dedent(before: &str) -> usize {
    if before.is_empty() || !before.trim().is_empty() {
        0
    } else if before.ends_with('\t') {
        1
    } else {
        let spaces = before.len() - before.trim_end_matches(' ').len();
        match spaces % INDENT.len() {
            0 => INDENT.len().min(spaces),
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
        assert_eq!(new_line_indent("    if (a) {", Language::Cpp), "        ");
        assert_eq!(new_line_indent("\tfor x in y:  ", Language::Python), "\t\t");
        assert_eq!(new_line_indent("  a = 1", Language::Python), "  ");
        assert_eq!(new_line_indent("case 1:", Language::Cpp), "");
        assert_eq!(closing_dedent("        "), 4);
        assert_eq!(closing_dedent("      "), 2);
        assert_eq!(closing_dedent("\t\t"), 1);
        assert_eq!(closing_dedent("  a "), 0);
        assert_eq!(closing_dedent(""), 0);
    }
}
