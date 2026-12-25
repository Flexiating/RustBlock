//! A small terminal: turns what a program prints into lines of text.
//!
//! It knows what programs and the Windows console use to move around and erase. Colours are left out.

use std::collections::VecDeque;

/// Wide enough that lines are not broken, because Windows breaks them itself at this width.
pub const COLUMNS: u16 = 1000;
pub const ROWS: u16 = 60;

/// Lines that are kept. Older ones are dropped, so an endless loop can't fill the memory.
const MAX_LINES: usize = 5_000;
const MAX_LINE: usize = 10_000;

#[derive(Debug, Default)]
enum Parser {
    #[default]
    Text,
    Escape,
    /// `ESC [`, with its numbers so far.
    Control(String),
    /// `ESC ]`, a window title and the like, up to a bell or `ESC \`.
    Title,
    TitleEscape,
    /// One more character belongs to it.
    Skip,
}

#[derive(Debug, Default)]
pub struct Terminal {
    lines: VecDeque<Vec<char>>,
    /// The first of the `ROWS` lines that the program can still move to.
    top: usize,
    row: usize,
    column: usize,
    parser: Parser,
    /// The start of a letter whose other bytes have not come yet.
    partial: Vec<u8>,
    dropped: bool,
}

impl Terminal {
    pub fn write(&mut self, bytes: &[u8]) {
        let mut data = std::mem::take(&mut self.partial);
        data.extend_from_slice(bytes);
        let mut rest = data.as_slice();
        while !rest.is_empty() {
            match std::str::from_utf8(rest) {
                Ok(text) => {
                    text.chars().for_each(|c| self.character(c));
                    break;
                }
                Err(error) => {
                    let (good, bad) = rest.split_at(error.valid_up_to());
                    String::from_utf8_lossy(good).chars().for_each(|c| self.character(c));
                    let Some(length) = error.error_len() else {
                        self.partial = bad.to_vec();
                        break;
                    };
                    self.character('\u{fffd}');
                    rest = &bad[length..];
                }
            }
        }
    }

    pub fn lines(&self) -> impl ExactSizeIterator<Item = String> + '_ {
        self.lines.iter().map(|line| line.iter().collect())
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Whether the start of the output is gone.
    pub fn is_cut(&self) -> bool {
        self.dropped
    }

    /// The line and column where typed text appears.
    pub fn cursor(&self) -> (usize, usize) {
        (self.top + self.row, self.column)
    }

    fn character(&mut self, c: char) {
        match std::mem::take(&mut self.parser) {
            Parser::Text => self.text(c),
            Parser::Escape => {
                self.parser = match c {
                    '[' => Parser::Control(String::new()),
                    ']' | 'P' | '^' | '_' => Parser::Title,
                    '(' | ')' | '#' | '%' => Parser::Skip,
                    _ => Parser::Text,
                }
            }
            Parser::Control(mut numbers) => match c {
                '\x40'..='\x7e' => self.control(&numbers, c),
                _ => {
                    if numbers.len() < 64 {
                        numbers.push(c);
                    }
                    self.parser = Parser::Control(numbers);
                }
            },
            Parser::Title => {
                self.parser = match c {
                    '\x07' => Parser::Text,
                    '\x1b' => Parser::TitleEscape,
                    _ => Parser::Title,
                }
            }
            Parser::TitleEscape | Parser::Skip => {}
        }
    }

    fn text(&mut self, c: char) {
        match c {
            '\x1b' => self.parser = Parser::Escape,
            '\n' => {
                self.line();
                if self.row + 1 < usize::from(ROWS) {
                    self.row += 1;
                } else {
                    self.top += 1;
                }
                self.line();
            }
            '\r' => self.column = 0,
            '\x08' => self.column = self.column.saturating_sub(1),
            '\t' => {
                let next = (self.column / 8 + 1) * 8;
                while self.column < next {
                    self.put(' ');
                }
            }
            c if c.is_control() => {}
            c => self.put(c),
        }
    }

    fn put(&mut self, c: char) {
        if self.column >= MAX_LINE {
            return;
        }
        let column = self.column;
        let line = self.line();
        if line.len() <= column {
            line.resize(column + 1, ' ');
        }
        line[column] = c;
        self.column += 1;
    }

    /// The line with the cursor, which is made if it is not there.
    fn line(&mut self) -> &mut Vec<char> {
        let wanted = self.top + self.row;
        while self.lines.len() <= wanted {
            self.lines.push_back(Vec::new());
        }
        while self.lines.len() > MAX_LINES {
            self.lines.pop_front();
            self.dropped = true;
            // `MAX_LINES` is more than `ROWS`, so the line at the front is above `top`.
            self.top -= 1;
        }
        let at = self.top + self.row;
        &mut self.lines[at]
    }

    fn control(&mut self, numbers: &str, command: char) {
        if numbers.starts_with(['?', '>', '=', '<']) {
            return;
        }
        let mut each = numbers.split(';').map(|n| n.parse::<usize>().ok());
        let first = each.next().flatten();
        let second = each.next().flatten();
        let count = first.unwrap_or(1).clamp(1, MAX_LINE);
        let last_row = usize::from(ROWS) - 1;
        let to = |n: Option<usize>, last: usize| n.unwrap_or(1).clamp(1, last + 1) - 1;
        match command {
            'A' => self.row = self.row.saturating_sub(count),
            'B' => self.row = (self.row + count).min(last_row),
            'C' => self.column = (self.column + count).min(MAX_LINE),
            'D' => self.column = self.column.saturating_sub(count),
            'G' => self.column = to(first, MAX_LINE),
            'd' => self.row = to(first, last_row),
            'H' | 'f' => {
                self.row = to(first, last_row);
                self.column = to(second, MAX_LINE);
            }
            'K' => self.erase_line(first.unwrap_or(0)),
            'J' => self.erase_screen(first.unwrap_or(0)),
            'X' => {
                let column = self.column;
                let line = self.line();
                let end = (column + count).min(line.len());
                if let Some(part) = line.get_mut(column..end) {
                    part.fill(' ');
                }
            }
            'P' => {
                let column = self.column;
                let line = self.line();
                let end = (column + count).min(line.len());
                if column < end {
                    line.drain(column..end);
                }
            }
            _ => {}
        }
    }

    fn erase_line(&mut self, part: usize) {
        let column = self.column;
        let line = self.line();
        match part {
            0 => line.truncate(column),
            1 => {
                let end = (column + 1).min(line.len());
                line[..end].fill(' ');
            }
            _ => line.clear(),
        }
    }

    fn erase_screen(&mut self, part: usize) {
        match part {
            0 => {
                self.erase_line(0);
                self.lines.truncate(self.top + self.row + 1);
            }
            1 => self.erase_line(1),
            _ => self.lines.truncate(self.top),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(parts: &[&str]) -> String {
        let mut terminal = Terminal::default();
        parts.iter().for_each(|p| terminal.write(p.as_bytes()));
        terminal.lines().collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn plain_text() {
        assert_eq!(shown(&["a\r\nb\tc\r\n"]), "a\nb       c\n");
        assert_eq!(shown(&["10%\r100%"]), "100%");
        assert_eq!(shown(&["ab\x08 \x08"]), "a ");
        assert_eq!(shown(&["\x1b[31mđỏ\x1b[0m\x1b]0;title\x07!"]), "đỏ!");
    }

    #[test]
    fn letters_that_arrive_in_pieces() {
        let mut terminal = Terminal::default();
        for byte in "tiếng Việt".bytes() {
            terminal.write(&[byte]);
        }
        terminal.write(&[0xff, b'!']);
        assert_eq!(terminal.lines().next().unwrap(), "tiếng Việt\u{fffd}!");
    }

    /// What the Windows console sends for a prompt, typed text and the next line.
    #[test]
    fn windows_console() {
        let start = "\x1b[?25l\x1b[2J\x1b[m\x1b[H\x1b]0;C:\\a.exe\x07\x1b[?25h";
        assert_eq!(shown(&[start, "n = ", "5", "\r\nok\x1b[K", "\x1b[4;3Hx"]), "n = 5\nok\n\n  x");
        assert_eq!(shown(&["abc\x1b[2D\x1b[K"]), "a");
        assert_eq!(shown(&["abc\x1b[3D\x1b[2X"]), "  c");
        assert_eq!(shown(&["one\r\ntwo\x1b[2J\x1b[Hx"]), "x");
    }

    #[test]
    fn endless_output_is_cut() {
        let mut terminal = Terminal::default();
        for i in 0..20_000 {
            terminal.write(format!("{i}\r\n").as_bytes());
        }
        assert_eq!(terminal.line_count(), MAX_LINES);
        assert!(terminal.is_cut());
        assert_eq!(terminal.lines().nth(MAX_LINES - 2).unwrap(), "19999");
        terminal.write(&[b'x'; 50_000]);
        assert_eq!(terminal.lines().last().unwrap().len(), MAX_LINE);
        terminal.write(b"\x1b[99999999C\x1b[99999999Bz");
    }
}
