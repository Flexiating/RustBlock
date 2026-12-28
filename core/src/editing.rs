//! How the editor shows a file, and what it does to it when saving, with the names of Code::Blocks.

use std::borrow::Cow;
use std::ops::{Range, RangeInclusive};

use serde::{Deserialize, Serialize};

use crate::search::SameWords;

/// Of new files. The others keep theirs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineEnds {
    /// As the computer does.
    #[default]
    System,
    CrLf,
    Lf,
}

impl LineEnds {
    pub fn is_crlf(self) -> bool {
        match self {
            Self::System => cfg!(windows),
            Self::CrLf => true,
            Self::Lf => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spaces {
    #[default]
    Hidden,
    /// Before the code and after it.
    Ends,
    Always,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Editing {
    /// Empty for the font that comes with RustBlock.
    pub font: String,
    pub tab_size: usize,
    pub use_tabs: bool,
    /// A file that is indented in one way goes on in that way.
    pub detect_indent: bool,
    pub strip_trailing: bool,
    pub final_newline: bool,
    pub line_ends: LineEnds,
    pub guides: bool,
    pub word_wrap: bool,
    pub line_numbers: bool,
    pub caret_line: bool,
    /// Marks the other places of a word that is chosen.
    pub highlight_word: bool,
    pub same_words: SameWords,
    /// Marks the bracket at the caret and its partner.
    pub highlight_braces: bool,
    /// The Home key goes to the first column, not to the first letter.
    pub simple_home: bool,
    /// Ctrl with an arrow stops inside `soLuong` too.
    pub camel_case: bool,
    pub spaces: Spaces,
    pub right_margin: bool,
    pub right_margin_column: usize,
    /// Marks what is beyond the column, with or without the line.
    pub beyond_margin: bool,
    /// Marks the lines that were changed, at the left.
    pub change_bar: bool,
    pub click_breakpoints: bool,
    pub caret_blinks: bool,
    /// It covers a letter, as in a terminal.
    pub caret_block: bool,
    /// So many lines above and below it stay in view.
    pub caret_buffer: usize,
    /// How long it is shown, then hidden, in milliseconds.
    pub caret_period: u64,
    /// In pixels.
    pub caret_width: usize,
    /// It glides to its next place while typing.
    pub caret_glides: bool,
    /// The last line can be scrolled up to the top.
    pub scroll_past_end: bool,
}

impl Default for Editing {
    /// Those of Code::Blocks, except for the caret and its line, and long lines, which it cuts off.
    fn default() -> Self {
        Self {
            font: String::new(),
            tab_size: 4,
            use_tabs: false,
            detect_indent: true,
            strip_trailing: true,
            final_newline: true,
            line_ends: LineEnds::default(),
            guides: false,
            word_wrap: true,
            line_numbers: true,
            caret_line: true,
            highlight_word: true,
            same_words: SameWords::default(),
            highlight_braces: true,
            simple_home: false,
            camel_case: false,
            spaces: Spaces::default(),
            right_margin: false,
            right_margin_column: 80,
            beyond_margin: false,
            change_bar: true,
            click_breakpoints: true,
            caret_blinks: true,
            caret_block: false,
            caret_buffer: 1,
            caret_period: 500,
            caret_width: 2,
            caret_glides: true,
            scroll_past_end: true,
        }
    }
}

/// One step of indentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Indent {
    /// In spaces.
    pub size: usize,
    pub tabs: bool,
}

impl Indent {
    /// Goes on as the line that starts with `space` does.
    pub fn after(self, space: &str) -> Cow<'static, str> {
        let tabs = space.contains('\t') || self.tabs && !space.contains(' ');
        if tabs { "\t".into() } else { " ".repeat(self.size).into() }
    }
}

impl Editing {
    pub const TAB_SIZE: RangeInclusive<usize> = 1..=8;
    pub const COLUMN: RangeInclusive<usize> = 1..=400;
    pub const CARET_PERIOD: RangeInclusive<u64> = 100..=1000;
    pub const CARET_WIDTH: RangeInclusive<usize> = 1..=3;
    pub const CARET_BUFFER: RangeInclusive<usize> = 0..=10;

    pub fn tidy(&mut self) {
        self.tab_size = self.tab_size.clamp(*Self::TAB_SIZE.start(), *Self::TAB_SIZE.end());
        self.right_margin_column =
            self.right_margin_column.clamp(*Self::COLUMN.start(), *Self::COLUMN.end());
        self.caret_period =
            self.caret_period.clamp(*Self::CARET_PERIOD.start(), *Self::CARET_PERIOD.end());
        self.caret_width =
            self.caret_width.clamp(*Self::CARET_WIDTH.start(), *Self::CARET_WIDTH.end());
        self.caret_buffer = self.caret_buffer.min(*Self::CARET_BUFFER.end());
        let letters = &mut self.same_words.letters;
        *letters = (*letters).clamp(*SameWords::LETTERS.start(), *SameWords::LETTERS.end());
    }

    pub fn indent(&self, lines: impl Iterator<Item = impl AsRef<str>>) -> Indent {
        let found = if self.detect_indent { uses_tabs(lines) } else { None };
        Indent { size: self.tab_size, tabs: found.unwrap_or(self.use_tabs) }
    }

    /// What saving changes. The line with the cursor keeps its spaces, because the student may be
    /// about to write there.
    pub fn before_saving(&self, text: &str, cursor: usize) -> Vec<(Range<usize>, String)> {
        let mut all: Vec<(Range<usize>, String)> = Vec::new();
        if self.strip_trailing {
            let mut start = 0;
            for line in text.split('\n') {
                let end = start + line.len();
                let kept = start + line.trim_end_matches([' ', '\t']).len();
                if kept < end && !(start..=end).contains(&cursor) {
                    all.push((kept..end, String::new()));
                }
                start = end + 1;
            }
        }
        if self.final_newline && !text.is_empty() && !text.ends_with('\n') {
            match all.last_mut() {
                Some((last, new)) if last.end == text.len() => new.push('\n'),
                _ => all.push((text.len()..text.len(), "\n".into())),
            }
        }
        all
    }
}

/// Whether the first lines that go in do so with tabs.
fn uses_tabs(lines: impl Iterator<Item = impl AsRef<str>>) -> Option<bool> {
    let (mut tabs, mut spaces) = (0, 0);
    for line in lines.take(2000) {
        match line.as_ref().as_bytes() {
            [b'\t', ..] => tabs += 1,
            [b' ', b' ', ..] => spaces += 1,
            _ => {}
        }
        if tabs + spaces >= 50 {
            break;
        }
    }
    (tabs != spaces).then_some(tabs > spaces)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_on_as_the_file_does() {
        let mut editing = Editing::default();
        let of = |editing: &Editing, text: &str| editing.indent(text.lines()).after("").to_string();
        assert_eq!(of(&editing, "a\n b"), "    ");
        assert_eq!(of(&editing, "a {\n\tb\n}"), "\t");
        editing.use_tabs = true;
        editing.tab_size = 2;
        assert_eq!(of(&editing, ""), "\t");
        assert_eq!(of(&editing, "a {\n  b\n}"), "  ");
        editing.detect_indent = false;
        let indent = editing.indent("a {\n  b\n}".lines());
        assert_eq!(indent.after(""), "\t");
        // The line above says more than the setting.
        assert_eq!(indent.after("  "), "  ");
    }

    #[test]
    fn saving_tidies_all_but_the_line_with_the_cursor() {
        let editing = Editing::default();
        let saved = |text: &str, cursor| {
            let mut text = text.to_string();
            for (range, new) in editing.before_saving(&text.clone(), cursor).into_iter().rev() {
                text.replace_range(range, &new);
            }
            text
        };
        assert_eq!(saved("a  \n  \t\nb \t", 0), "a  \n\nb\n");
        assert_eq!(saved("a  \n    \nb\n", 8), "a\n    \nb\n");
        assert_eq!(saved("", 0), "");
        assert_eq!(saved("a", 1), "a\n");
        let off = Editing { strip_trailing: false, final_newline: false, ..editing.clone() };
        assert!(off.before_saving("a  \nb", 9).is_empty());
    }
}
