//! The caret of the code: how it looks, how it moves and when it blinks. Floem's own can't glide.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use floem::ViewId;
use floem::kurbo::{Point, Rect, Size};
use floem::prelude::*;
use floem::views::editor::Editor;
use floem::views::editor::view::cursor_caret;

use crate::app::App;

/// The caret stops blinking this long after it last moved. Without a graphics card, every blink
/// draws the whole window again.
const BLINK: Duration = Duration::from_secs(5);

/// How long it takes to its next place. Shorter than the pause between two letters, or it would
/// never arrive, and it ends, because each step may draw the whole window.
const GLIDE: Duration = Duration::from_millis(90);

/// It jumps when the next place is more lines away than this.
const NEAR: f64 = 3.0;

/// Stops the blinking of `ed`'s cursor when nothing was typed for a while.
pub fn calm_cursor(ed: &Editor, blinks: impl Fn() -> bool + 'static) {
    let info = ed.cursor_info.clone();
    let cursor = ed.cursor;
    let focused = ed.editor_view_focused;
    Effect::new(move |waiting: Option<Timer>| {
        cursor.track();
        focused.track();
        if let Some(waiting) = waiting {
            waiting.cancel();
        }
        let info = info.clone();
        let after = if blinks() { BLINK } else { Duration::from_millis(1) };
        Timer::after(after, move || {
            info.blink_timer.set(None);
            info.hidden.set(false);
        })
    });
}

/// Where the caret was when it set off, where it goes, and since when. In the text, not the window,
/// so that scrolling moves it with the text at once.
#[derive(Clone, Copy)]
struct Way {
    from: Point,
    to: Point,
    start: Instant,
}

impl Way {
    fn at(&self, now: Instant) -> Point {
        let part = now.saturating_duration_since(self.start).as_secs_f64() / GLIDE.as_secs_f64();
        // Fast at first, so that it feels as quick as one that jumps.
        let left = (1.0 - part.min(1.0)).powi(3);
        self.to + (self.from - self.to) * left
    }

    fn on(self, to: Point, now: Instant, glides: bool, line: f64) -> Self {
        if self.to == to && glides {
            return self;
        }
        let from = self.at(now);
        let near = (from.y - to.y).abs() <= NEAR * line;
        Self { from: if glides && near { from } else { to }, to, start: now }
    }
}

/// Lies over the text and draws only the caret.
pub fn caret(app: App, ed: &Editor) -> impl IntoView + use<> {
    let ed = ed.clone();
    let focused = RwSignal::new(false);
    let (gained, lost) = (ed.editor_view_focused, ed.editor_view_focus_lost);
    Effect::new(move |before: Option<()>| {
        gained.track();
        if before.is_some() {
            focused.set(true);
        }
    });
    Effect::new(move |before: Option<()>| {
        lost.track();
        if before.is_some() {
            focused.set(false);
        }
    });

    let glides = Memo::new(move |_| app.settings.with(|s| s.editing.caret_glides));
    // The next picture is asked for while it is under way, and not one more.
    let frame = RwSignal::new(0_u32);
    let until: Rc<Cell<Option<Instant>>> = Rc::default();
    let canvas_id: Rc<Cell<Option<ViewId>>> = Rc::default();
    let (cursor, revision) = (ed.cursor, ed.doc().cache_rev());
    let (effect_id, effect_until) = (canvas_id.clone(), until.clone());
    Effect::new(move |_| {
        cursor.track();
        revision.track();
        let Some(id) = effect_id.get().filter(|_| glides.get()) else { return };
        // The step after the last, which draws it at its place.
        let end = id.now() + GLIDE + Duration::from_millis(20);
        if effect_until.replace(Some(end)).is_none() {
            next(id, frame, effect_until.clone());
        }
    });

    let way: Cell<Option<Way>> = Cell::new(None);
    let paint_id = canvas_id.clone();
    let canvas = Canvas::new(move |cx, size| {
        frame.track();
        cursor.track();
        revision.track();
        let hidden = ed.cursor_info.hidden.get();
        let (viewport, lines) = (ed.viewport.get(), ed.screen_lines.get());
        if !focused.get() || hidden {
            return;
        }
        let now = paint_id.get().map_or_else(Instant::now, |id| id.now());
        let (line_width, block) =
            app.settings.with(|s| (s.editing.caret_width as f64, s.editing.caret_block));
        // The letter under a block has to be seen.
        let colour = app.colours().primary.multiply_alpha(if block { 0.5 } else { 1.0 });
        cx.clip(&Rect::from_origin_size(Point::ZERO, size));
        let regions: Vec<_> = cursor.with_untracked(|cursor| cursor.regions_iter().collect());
        for (_, end, affinity) in &regions {
            let place = cursor_caret(&ed, *end, block, *affinity);
            let width = if block { place.width.max(line_width) } else { line_width };
            let height = f64::from(ed.line_height(place.rvline.line));
            let Some(line) = lines.info(place.rvline) else {
                way.set(None);
                continue;
            };
            let to = Point::new(place.x, line.vline_y);
            let glides = glides.get() && regions.len() == 1;
            let now_way = way
                .get()
                .map_or(Way { from: to, to, start: now }, |way| way.on(to, now, glides, height));
            way.set(Some(now_way));
            let at = now_way.at(now) - viewport.origin().to_vec2();
            // At the end of a line that goes on in the next row it would be just out of view.
            let edge = size.width - width;
            let x = if at.x <= size.width { at.x.min(edge) } else { at.x };
            cx.fill(&Rect::from_origin_size((x, at.y), Size::new(width, height)), colour, 0.0);
        }
        cx.clear_clip();
    });
    canvas_id.set(Some(canvas.id()));
    canvas.style(|s| s.absolute().inset(0.0).size_full().pointer_events_none())
}

fn next(id: ViewId, frame: RwSignal<u32>, until: Rc<Cell<Option<Instant>>>) {
    Timer::next_frame(move || {
        // The editor may be closed.
        if frame.try_update(|n| *n = n.wrapping_add(1)).is_none() {
            return;
        }
        if until.get().is_some_and(|end| id.now() < end) {
            next(id, frame, until);
        } else {
            until.set(None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glides_to_a_near_place_and_jumps_to_a_far_one() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let here = Point::new(100.0, 40.0);
        let still = Way { from: here, to: here, start };
        let near = still.on(Point::new(110.0, 40.0), at(0), true, 20.0);
        assert_eq!(near.at(at(0)), here);
        let middle = near.at(at(30));
        assert!(middle.x > 105.0 && middle.x < 110.0, "{middle}");
        assert_eq!(near.at(at(90)), Point::new(110.0, 40.0));
        // The next letter sets it off again from where it is.
        let again = near.on(Point::new(120.0, 40.0), at(30), true, 20.0);
        assert_eq!(again.at(at(30)), middle);
        let far = near.on(Point::new(0.0, 400.0), at(30), true, 20.0);
        assert_eq!(far.at(at(30)), Point::new(0.0, 400.0));
        let off = still.on(Point::new(110.0, 40.0), at(0), false, 20.0);
        assert_eq!(off.at(at(0)), Point::new(110.0, 40.0));
    }
}
