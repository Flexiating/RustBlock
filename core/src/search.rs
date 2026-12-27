//! Finding text in the open file.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

/// More matches than this are not useful, and marking them would slow the window down.
pub const MAX_MATCHES: usize = 10_000;

/// Every place where `wanted` is in `text`, from the start.
pub fn find_all(text: &str, wanted: &str, match_case: bool) -> Vec<Range<usize>> {
    if wanted.is_empty() {
        return Vec::new();
    }
    if match_case {
        return text
            .match_indices(wanted)
            .map(|(at, m)| at..at + m.len())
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
                all.push(at..at + length);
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
    match_case: bool,
    goes_on: impl Fn() -> bool,
) -> Vec<Hit> {
    let mut hits = Vec::new();
    for path in files {
        if !goes_on() || hits.len() >= MAX_HITS {
            break;
        }
        match texts.get(path) {
            Some(text) => in_text(path, text, wanted, match_case, &mut hits),
            None => {
                let small = std::fs::metadata(path).is_ok_and(|m| m.len() <= MAX_FILE);
                let text = small.then(|| std::fs::read(path).ok()).flatten();
                if let Some(text) = text.and_then(|bytes| String::from_utf8(bytes).ok())
                    && !text.contains('\0')
                {
                    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                    in_text(path, text, wanted, match_case, &mut hits);
                }
            }
        }
    }
    hits.truncate(MAX_HITS);
    hits
}

fn in_text(path: &Path, text: &str, wanted: &str, match_case: bool, hits: &mut Vec<Hit>) {
    // Over the whole text first, because most files have no match.
    if find_all(text, wanted, match_case).is_empty() {
        return;
    }
    for (line, text) in text.lines().enumerate() {
        if let Some(first) = find_all(text, wanted, match_case).first() {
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

/// Where else the chosen word stands, as Code::Blocks marks it. Empty when what is chosen is not
/// one whole word of two letters or more.
pub fn same_words(text: &str, chosen: Range<usize>) -> Vec<Range<usize>> {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let whole = |range: &Range<usize>| {
        !text[..range.start].chars().next_back().is_some_and(part)
            && !text[range.end..].chars().next().is_some_and(part)
    };
    let Some(word) = text.get(chosen.clone()) else { return Vec::new() };
    if text.len() > SAME_WORDS_UP_TO
        || word.chars().nth(1).is_none()
        || !word.chars().all(part)
        || !whole(&chosen)
    {
        return Vec::new();
    }
    let all = text.match_indices(word).map(|(at, _)| at..at + word.len());
    all.filter(|range| *range != chosen && whole(range)).collect()
}

#[cfg(test)]
// Lists with one range in them are meant.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    #[test]
    fn marks_the_same_word_but_not_a_part_of_another() {
        let text = "sum = sum + summary; // sum";
        assert_eq!(same_words(text, 0..3), vec![6..9, 24..27]);
        assert_eq!(same_words(text, 0..2), Vec::new());
        assert_eq!(same_words(text, 3..5), Vec::new());
    }

    #[test]
    fn finds() {
        assert_eq!(find_all("aXax", "ax", false), [0..2, 2..4]);
        assert_eq!(find_all("aXax", "ax", true), [2..4]);
        assert_eq!(find_all("Tiếng VIỆT", "việt", false).len(), 1);
        assert_eq!(find_all("aaa", "aa", false), [0..2]);
        assert_eq!(find_all("ab", "abc", false), []);
        assert_eq!(find_all("a", "", false), []);
        assert_eq!(find_all("a\nb", "a\nb", false), [0..3]);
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
        let find = |wanted, case| in_files(&files, &texts, wanted, case, || true);
        let hits = find("dem", false);
        let seen: Vec<_> = hits.iter().map(|h| (h.line, h.column, h.text.as_str())).collect();
        assert_eq!(seen, [(0, 4, "int dem;"), (1, 4, "DEM++; dem--;"), (1, 0, "dem")]);
        assert_eq!(find("DEM", true).len(), 1);
        let hits = find("đáp án", false);
        assert_eq!((hits.len(), hits[0].column), (1, 1000));
        assert!(hits[0].text.contains("Đáp án") && hits[0].text.len() <= 200);
        assert_eq!(in_files(&files, &texts, "dem", false, || false), []);
        assert_eq!(find("", false), []);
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
