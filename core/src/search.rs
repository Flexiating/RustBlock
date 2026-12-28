//! Finding text in the open file.

use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// More matches than this are not useful, and marking them would slow the window down.
pub const MAX_MATCHES: usize = 10_000;

/// What counts as a match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct How {
    pub match_case: bool,
    pub whole_word: bool,
}

/// Whether no letter goes on before or after `range`.
fn is_whole(text: &str, range: &Range<usize>) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let inside = &text[range.clone()];
    // What starts with a sign, such as `->`, has no word to go on.
    let before = text[..range.start].chars().next_back().is_some_and(part);
    let after = text[range.end..].chars().next().is_some_and(part);
    !(before && inside.starts_with(part) || after && inside.ends_with(part))
}

/// Every place where `wanted` is in `text`, from the start.
pub fn find_all(text: &str, wanted: &str, how: How) -> Vec<Range<usize>> {
    if wanted.is_empty() {
        return Vec::new();
    }
    if how.match_case {
        return text
            .match_indices(wanted)
            .map(|(at, m)| at..at + m.len())
            .filter(|range| !how.whole_word || is_whole(text, range))
            .take(MAX_MATCHES)
            .collect();
    }
    let wanted: Vec<char> = wanted.chars().flat_map(char::to_lowercase).collect();
    let mut all = Vec::new();
    let mut at = 0;
    while all.len() < MAX_MATCHES {
        let Some(first) = text[at..].chars().next() else {
            break;
        };
        match length_at(&text[at..], &wanted) {
            Some(length) => {
                let range = at..at + length;
                if !how.whole_word || is_whole(text, &range) {
                    all.push(range);
                }
                at += length;
            }
            None => at += first.len_utf8(),
        }
    }
    all
}

/// The length of the match at the start of `text`.
fn length_at(text: &str, wanted: &[char]) -> Option<usize> {
    let mut wanted = wanted.iter();
    for (at, c) in text.char_indices() {
        if wanted.len() == 0 {
            return Some(at);
        }
        for lower in c.to_lowercase() {
            if wanted.next() != Some(&lower) {
                return None;
            }
        }
    }
    (wanted.len() == 0).then_some(text.len())
}

/// A line with what was looked for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Hit {
    pub path: PathBuf,
    /// From 0.
    pub line: usize,
    /// Where the first match is in the line, in bytes.
    pub column: usize,
    /// The line, or the part of it around the match.
    pub text: String,
}

/// More lines than this are not read by anybody.
pub const MAX_HITS: usize = 1_000;
/// Large files are data, not code.
const MAX_FILE: u64 = 2 << 20;

/// The lines with `wanted` in `files`. `texts` holds what is not on the disk yet. Reads the disk, so
/// not for the window's thread. `goes_on` is asked before each file.
pub fn in_files(
    files: &[PathBuf],
    texts: &HashMap<PathBuf, String>,
    wanted: &str,
    how: How,
    goes_on: impl Fn() -> bool,
) -> Vec<Hit> {
    let mut hits = Vec::new();
    for path in files {
        if !goes_on() || hits.len() >= MAX_HITS {
            break;
        }
        match texts.get(path) {
            Some(text) => in_text(path, text, wanted, how, &mut hits),
            None => {
                let small = std::fs::metadata(path).is_ok_and(|m| m.len() <= MAX_FILE);
                let text = small.then(|| std::fs::read(path).ok()).flatten();
                if let Some(text) = text.and_then(|bytes| String::from_utf8(bytes).ok())
                    && !text.contains('\0')
                {
                    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                    in_text(path, text, wanted, how, &mut hits);
                }
            }
        }
    }
    hits.truncate(MAX_HITS);
    hits
}

fn in_text(path: &Path, text: &str, wanted: &str, how: How, hits: &mut Vec<Hit>) {
    // Over the whole text first, because most files have no match.
    if find_all(text, wanted, how).is_empty() {
        return;
    }
    for (line, text) in text.lines().enumerate() {
        if let Some(first) = find_all(text, wanted, how).first() {
            let text = around(text, first.start);
            hits.push(Hit { path: path.into(), line, column: first.start, text });
        }
    }
}

/// `line` without its indentation, or only what is near `at` when it is very long.
fn around(line: &str, at: usize) -> String {
    const BEFORE: usize = 40;
    const LENGTH: usize = 200;
    let mut start = line.len() - line.trim_start().len();
    if at > start + LENGTH / 2 {
        start = line.floor_char_boundary(at - BEFORE);
    }
    let end = line.floor_char_boundary((start + LENGTH).min(line.len()));
    line[start..end].trim_end().to_string()
}

/// The match to go to from `offset`: the first that starts there or later, else the first of all.
pub fn next(matches: &[Range<usize>], offset: usize) -> Option<usize> {
    let after = matches.partition_point(|m| m.start < offset);
    (!matches.is_empty()).then(|| after % matches.len())
}

/// The last match that ends at `offset` or before, else the last of all.
pub fn previous(matches: &[Range<usize>], offset: usize) -> Option<usize> {
    let before = matches.partition_point(|m| m.end <= offset);
    (!matches.is_empty()).then(|| before.checked_sub(1).unwrap_or(matches.len() - 1))
}

/// A larger file is not looked through each time something is chosen.
const SAME_WORDS_UP_TO: usize = 300_000;

/// Which places of a chosen word are marked, with the choices of Code::Blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SameWords {
    pub match_case: bool,
    pub whole_word: bool,
    /// Something shorter is not looked for.
    pub letters: usize,
}

impl Default for SameWords {
    fn default() -> Self {
        Self { match_case: true, whole_word: true, letters: 2 }
    }
}

impl SameWords {
    pub const LETTERS: RangeInclusive<usize> = 1..=20;
}

/// Where else the chosen text stands, as Code::Blocks marks it. Empty when it is no word or a part
/// of one, or too short.
pub fn same_words(text: &str, chosen: Range<usize>, how: SameWords) -> Vec<Range<usize>> {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let Some(word) = text.get(chosen.clone()) else { return Vec::new() };
    if text.len() > SAME_WORDS_UP_TO
        || word.is_empty()
        || word.chars().take(how.letters).count() < how.letters
        || !word.chars().all(part)
        || how.whole_word && !is_whole(text, &chosen)
    {
        return Vec::new();
    }
    let how = How { match_case: how.match_case, whole_word: how.whole_word };
    let mut all = find_all(text, word, how);
    all.retain(|range| *range != chosen);
    all
}

/// Where Ctrl with an arrow goes from `at`, when it stops at the parts of `soLuong` and `so_luong`
/// too.
pub fn camel_step(text: &str, at: usize, forward: bool) -> usize {
    #[derive(Clone, Copy, PartialEq)]
    enum Sort {
        Space,
        Line,
        Sign,
        Low,
        Up,
        Digit,
    }
    let sort = |c: char| match c {
        '\n' => Sort::Line,
        c if c.is_whitespace() => Sort::Space,
        c if c.is_numeric() => Sort::Digit,
        c if c.is_uppercase() => Sort::Up,
        c if c.is_alphabetic() => Sort::Low,
        _ => Sort::Sign,
    };
    // Whether a part starts between these two, `next` being what follows them.
    let starts = |before: char, after: char, next: Option<char>| {
        let (before, after) = (sort(before), sort(after));
        match (before, after) {
            (_, Sort::Space) => false,
            (_, Sort::Line) | (Sort::Line, _) => true,
            (Sort::Up, Sort::Low) => false,
            // `Tree` of `RBTree`.
            (Sort::Up, Sort::Up) => next.is_some_and(|c| sort(c) == Sort::Low),
            _ => before != after,
        }
    };
    let is_start = |at: usize| {
        let mut after = text[at..].chars();
        match (text[..at].chars().next_back(), after.next()) {
            (Some(before), Some(first)) => starts(before, first, after.next()),
            _ => true,
        }
    };
    let mut at = at;
    loop {
        let letter =
            if forward { text[at..].chars().next() } else { text[..at].chars().next_back() };
        let Some(letter) = letter else { return at };
        at = if forward { at + letter.len_utf8() } else { at - letter.len_utf8() };
        if is_start(at) {
            return at;
        }
    }
}

#[cfg(test)]
// Lists with one range in them are meant.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    const ANY: How = How { match_case: false, whole_word: false };
    const CASE: How = How { match_case: true, whole_word: false };

    #[test]
    fn marks_the_same_word_but_not_a_part_of_another() {
        let text = "sum = sum + summary; // Sum";
        let how = SameWords::default();
        assert_eq!(same_words(text, 0..3, how), vec![6..9]);
        assert_eq!(same_words(text, 0..2, how), Vec::new());
        assert_eq!(same_words(text, 3..5, how), Vec::new());
        let loose = SameWords { match_case: false, whole_word: false, letters: 3 };
        assert_eq!(same_words(text, 0..3, loose), vec![6..9, 12..15, 24..27]);
        assert_eq!(same_words(text, 0..2, loose), Vec::new());
    }

    #[test]
    fn stops_at_the_parts_of_a_name() {
        let text = "soLuong RBTree[x1] =  tổng_dài;\n  a";
        let mut stops = vec![0];
        while *stops.last().unwrap() < text.len() {
            stops.push(camel_step(text, *stops.last().unwrap(), true));
        }
        let parts: Vec<_> = stops.windows(2).map(|w| &text[w[0]..w[1]]).collect();
        let wanted = [
            "so", "Luong ", "RB", "Tree", "[", "x", "1", "] ", "=  ", "tổng", "_", "dài", ";",
            "\n  ", "a",
        ];
        assert_eq!(parts, wanted);
        let mut back = vec![text.len()];
        while *back.last().unwrap() > 0 {
            back.push(camel_step(text, *back.last().unwrap(), false));
        }
        back.reverse();
        assert_eq!(back, stops);
    }

    #[test]
    fn finds() {
        assert_eq!(find_all("aXax", "ax", ANY), [0..2, 2..4]);
        assert_eq!(find_all("aXax", "ax", CASE), [2..4]);
        assert_eq!(find_all("Tiếng VIỆT", "việt", ANY).len(), 1);
        assert_eq!(find_all("aaa", "aa", ANY), [0..2]);
        assert_eq!(find_all("ab", "abc", ANY), []);
        assert_eq!(find_all("a", "", ANY), []);
        assert_eq!(find_all("a\nb", "a\nb", ANY), [0..3]);
    }

    #[test]
    fn finds_only_whole_words() {
        let word = |match_case| How { match_case, whole_word: true };
        assert_eq!(find_all("n nn N _n n1 (n)", "n", word(true)), [0..1, 14..15]);
        assert_eq!(find_all("n nn N", "n", word(false)), [0..1, 5..6]);
        assert_eq!(find_all("a->b", "->", word(true)), [1..3]);
        assert_eq!(find_all("việt việ", "việ", word(true)).len(), 1);
    }

    #[test]
    fn finds_in_files() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let long = format!("{}Đáp án{}", "é".repeat(500), "x".repeat(500));
        let files = [
            file("a.cpp", "\u{feff}int dem;\r\n    DEM++; dem--;\r\n".as_bytes()),
            file("b.cpp", b"on the disk"),
            file("no.exe", b"dem\0"),
            file("latin", b"dem \xff"),
            file("large", "dem\n".repeat(1 << 20).as_bytes()),
            file("long", long.as_bytes()),
            folder.path().join("gone"),
        ];
        let texts = HashMap::from([(files[1].clone(), "a\ndem".to_string())]);
        let find = |wanted, how| in_files(&files, &texts, wanted, how, || true);
        let hits = find("dem", ANY);
        let seen: Vec<_> = hits.iter().map(|h| (h.line, h.column, h.text.as_str())).collect();
        assert_eq!(seen, [(0, 4, "int dem;"), (1, 4, "DEM++; dem--;"), (1, 0, "dem")]);
        assert_eq!(find("DEM", CASE).len(), 1);
        let hits = find("đáp án", ANY);
        assert_eq!((hits.len(), hits[0].column), (1, 1000));
        assert!(hits[0].text.contains("Đáp án") && hits[0].text.len() <= 200);
        assert_eq!(in_files(&files, &texts, "dem", ANY, || false), []);
        assert_eq!(find("", ANY), []);
    }

    #[test]
    fn goes_around() {
        let all = [2..4, 8..10];
        assert_eq!((next(&all, 0), next(&all, 3), next(&all, 9)), (Some(0), Some(1), Some(0)));
        assert_eq!(
            (previous(&all, 3), previous(&all, 8), previous(&all, 99)),
            (Some(1), Some(0), Some(1))
        );
        assert_eq!(next(&[], 0), None);
        assert_eq!(previous(&[], 0), None);
    }
}
