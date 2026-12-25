//! Finding text in the open file.

use std::ops::Range;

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

#[cfg(test)]
// Lists with one range in them are meant.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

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
