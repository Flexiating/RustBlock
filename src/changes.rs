//! The lines that were changed since the file was opened, for the bar at the left of the code.

use std::ops::Range;

use floem::views::editor::core::buffer::rope_text::RopeText;
use floem::views::editor::core::xi_rope::{Rope, RopeDelta, Transformer};

/// A part of the text that was changed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Change {
    range: Range<usize>,
    saved: bool,
}

/// In the order of the text. Neighbours of one sort are one, so that a long paste is not a long
/// list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes(Vec<Change>);

impl Changes {
    /// `text` is what `delta` led to.
    pub fn edited(&mut self, delta: &RopeDelta, text: &Rope) {
        let mut moved = Transformer::new(delta);
        for change in &mut self.0 {
            change.range.start = moved.transform(change.range.start, false);
            change.range.end = moved.transform(change.range.end, true).max(change.range.start);
        }
        let inserted = delta.iter_inserts().map(|r| r.new_offset..r.new_offset + r.len);
        let deleted = delta.iter_deletions().map(|r| r.new_offset..r.new_offset);
        for range in inserted.chain(deleted) {
            self.add(whole_lines(&range, text));
        }
    }

    fn add(&mut self, new: Range<usize>) {
        let mut all = Vec::with_capacity(self.0.len() + 2);
        let mut range = new;
        for change in self.0.drain(..) {
            let old = change.range;
            let touches = old.start <= range.end && range.start <= old.end;
            if !touches {
                all.push(Change { range: old, ..change });
            } else if !change.saved {
                range = range.start.min(old.start)..range.end.max(old.end);
            } else {
                // What was saved goes on around what is new.
                if old.start < range.start {
                    all.push(Change { range: old.start..range.start - 1, saved: true });
                }
                if old.end > range.end {
                    all.push(Change { range: range.end + 1..old.end, saved: true });
                }
            }
        }
        all.push(Change { range, saved: false });
        all.sort_by_key(|change| change.range.start);
        self.0 = all;
    }

    pub fn saved(&mut self) {
        self.0.iter_mut().for_each(|change| change.saved = true);
    }

    /// The text is again what was saved.
    pub fn taken_back(&mut self) {
        self.0.retain(|change| change.saved);
    }

    /// The first and the last line of each, and whether it was saved.
    pub fn lines<'a>(&'a self, text: &'a Rope) -> impl Iterator<Item = (usize, usize, bool)> + 'a {
        let line = |at: usize| text.line_of_offset(at.min(text.len()));
        self.0
            .iter()
            .map(move |change| (line(change.range.start), line(change.range.end), change.saved))
    }
}

/// From the start of its first line to the end of its last, without the line break.
fn whole_lines(range: &Range<usize>, text: &Rope) -> Range<usize> {
    // Undo can take several steps, and this is one of them while `text` is after the last.
    let range = range.start.min(text.len())..range.end.min(text.len());
    let first = text.line_of_offset(range.start);
    let mut last = text.line_of_offset(range.end);
    // Whole lines that were put in, and not the line after them.
    if last > first
        && range.start == text.offset_of_line(first)
        && range.end == text.offset_of_line(last)
    {
        last -= 1;
    }
    text.offset_of_line(first)..text.line_end_offset(last, true)
}

#[cfg(test)]
mod tests {
    use floem::views::editor::core::xi_rope::Interval;

    use super::*;

    struct Page(Rope, Changes);

    impl Page {
        fn edit(&mut self, range: Range<usize>, new: &str) {
            let interval = Interval::new(range.start, range.end);
            let delta = RopeDelta::simple_edit(interval, new.into(), self.0.len());
            self.0 = delta.apply(&self.0);
            self.1.edited(&delta, &self.0);
        }

        fn lines(&self) -> Vec<(usize, usize, bool)> {
            self.1.lines(&self.0).collect()
        }
    }

    #[test]
    fn follows_the_lines() {
        let mut page = Page(Rope::from("a\nb\nc\nd\n"), Changes::default());
        page.edit(2..3, "bb");
        assert_eq!(page.lines(), [(1, 1, false)]);
        // Two whole lines before it.
        page.edit(0..0, "x\ny\n");
        assert_eq!(page.lines(), [(0, 1, false), (3, 3, false)]);
        page.1.saved();
        assert_eq!(page.lines(), [(0, 1, true), (3, 3, true)]);
        page.edit(0..0, "z");
        assert_eq!(page.lines(), [(0, 0, false), (1, 1, true), (3, 3, true)]);
        page.1.taken_back();
        assert_eq!(page.lines(), [(1, 1, true), (3, 3, true)]);
        // All of it.
        page.edit(0..page.0.len(), "");
        assert_eq!(page.lines().last(), Some(&(0, 0, false)));
    }

    #[test]
    fn stays_in_order_and_inside_the_text() {
        let mut random = 7_u64;
        let mut below = |n: usize| {
            random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888);
            (random >> 33) as usize % n
        };
        let mut page = Page(Rope::from("ab\ncd\n\nef\ngh"), Changes::default());
        for i in 0..5000 {
            let (a, b) = (below(page.0.len() + 1), below(page.0.len() + 1));
            let new = ["", "x", "\n", "p\nq\n", "\nr"][below(5)];
            page.edit(a.min(b)..a.max(b).min(a.min(b) + 6), new);
            if i % 17 == 0 {
                page.1.saved();
            }
            for pair in page.1.0.windows(2) {
                assert!(pair[0].range.start <= pair[1].range.start, "{:?}", page.1);
            }
            for change in &page.1.0 {
                assert!(change.range.start <= change.range.end, "{:?}", page.1);
                assert!(change.range.end <= page.0.len(), "{:?} {}", page.1, page.0.len());
            }
            assert!(page.1.0.len() <= 2 * page.0.line_of_offset(page.0.len()) + 3);
        }
    }
}
