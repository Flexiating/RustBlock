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

    /// What Tab changes, and Shift+Tab with `back`, in order. Without a selection Tab goes on to
    /// the next stop. Otherwise the lines move by a step, and nothing that is selected is replaced.
    pub fn tab(
        self,
        text: &str,
        chosen: &[Range<usize>],
        back: bool,
    ) -> Vec<(Range<usize>, String)> {
        let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |found| found + 1);
        let mut all = Vec::new();
        if !back && chosen.iter().all(Range::is_empty) {
            for caret in chosen {
                let before = &text[line_start(caret.start)..caret.start];
                all.push((caret.clone(), self.to_next_stop(before)));
            }
        } else {
            for chosen in chosen {
                let mut start = line_start(chosen.start);
                loop {
                    let end = text[start..].find('\n').map_or(text.len(), |found| start + found);
                    let line = &text[start..end];
                    let space = line.len() - line.trim_start_matches([' ', '\t']).len();
                    let (space, rest) = line.split_at(space);
                    let inside = start + space.len();
                    if back {
                        all.extend(
                            self.back_out(space).map(|(kept, new)| (start + kept..inside, new)),
                        );
                    } else if !rest.trim().is_empty() {
                        all.push((inside..inside, self.to_next_stop(space)));
                    }
                    start = end + 1;
                    // A selection that ends where a line starts has nothing of that line.
                    if start >= chosen.end {
                        break;
                    }
                }
            }
        }
        all.sort_by_key(|(range, _)| (range.start, range.end));
        all.dedup();
        all
    }

    /// The column after `before`, which starts a line.
    fn column(self, before: &str) -> usize {
        before.chars().fold(0, |column, c| match c {
            '\t' => (column / self.size + 1) * self.size,
            _ => column + 1,
        })
    }

    fn to_next_stop(self, before: &str) -> String {
        let space = &before[..before.len() - before.trim_start_matches([' ', '\t']).len()];
        let step = self.after(space);
        if step == "\t" {
            return step.into();
        }
        " ".repeat(self.size - self.column(before) % self.size)
    }

    /// How much of `space` stays when its line goes back to the stop before, and what follows it.
    fn back_out(self, space: &str) -> Option<(usize, String)> {
        let to = self.column(space).checked_sub(1)? / self.size * self.size;
        let kept = (0..space.len()).rev().find(|&kept| self.column(&space[..kept]) <= to)?;
        Some((kept, " ".repeat(to - self.column(&space[..kept]))))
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

    fn tabbed(indent: Indent, text: &str, chosen: Range<usize>, back: bool) -> String {
        let mut new = text.to_string();
        for (range, with) in indent.tab(text, &[chosen], back).into_iter().rev() {
            new.replace_range(range, &with);
        }
        new
    }

    #[test]
    fn tab_goes_to_the_next_stop() {
        let spaces = Indent { size: 4, tabs: false };
        let tabs = Indent { size: 4, tabs: true };
        assert_eq!(tabbed(spaces, "a;", 0..0, false), "    a;");
        assert_eq!(tabbed(spaces, "ab;", 2..2, false), "ab  ;");
        assert_eq!(tabbed(spaces, "ế;", 3..3, false), "ế   ;");
        assert_eq!(tabbed(tabs, "a;", 0..0, false), "\ta;");
        assert_eq!(tabbed(Indent { size: 2, tabs: false }, "a\n  b", 4..4, false), "a\n    b");
        // A line goes on as it starts.
        assert_eq!(tabbed(spaces, "\ta", 1..1, false), "\t\ta");
        assert_eq!(tabbed(tabs, "    a", 4..4, false), "        a");
    }

    #[test]
    fn chosen_lines_go_in_together() {
        let spaces = Indent { size: 4, tabs: false };
        assert_eq!(tabbed(spaces, "a;\n\n  b;\nc;\n", 0..9, false), "    a;\n\n    b;\nc;\n");
        assert_eq!(tabbed(spaces, "a b\n", 0..1, false), "    a b\n");
        assert_eq!(tabbed(Indent { size: 4, tabs: true }, "a\nb", 0..3, false), "\ta\n\tb");
    }

    #[test]
    fn shift_tab_goes_back_by_one_step() {
        let spaces = Indent { size: 4, tabs: false };
        assert_eq!(tabbed(spaces, "\t\t\ta;", 5..5, true), "\t\ta;");
        assert_eq!(tabbed(spaces, "        a;", 9..9, true), "    a;");
        assert_eq!(tabbed(spaces, "      a;", 0..0, true), "    a;");
        assert_eq!(tabbed(spaces, "    \ta;", 0..0, true), "    a;");
        assert_eq!(tabbed(spaces, "  \t\ta;", 0..0, true), "  \ta;");
        assert_eq!(tabbed(spaces, "a;", 2..2, true), "a;");
        assert_eq!(tabbed(spaces, "", 0..0, true), "");
        assert_eq!(tabbed(Indent { size: 2, tabs: false }, "    a;", 4..4, true), "  a;");
        assert_eq!(tabbed(Indent { size: 2, tabs: false }, "\t  a;", 4..4, true), "\ta;");
        assert_eq!(tabbed(spaces, "\ta\n\t\tb\n\tc\n", 0..6, true), "a\n\tb\n\tc\n");
    }

    #[test]
    fn two_cursors_on_a_line_move_it_once() {
        let spaces = Indent { size: 4, tabs: false };
        assert_eq!(spaces.tab("        a", &[1..1, 9..9], true), [(4..8, String::new())]);
        assert_eq!(spaces.tab("a\nb", &[0..0, 2..2], false).len(), 2);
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
