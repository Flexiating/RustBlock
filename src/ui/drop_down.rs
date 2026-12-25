//! Menus in the colours of the window. The native ones of Windows stay white on a dark window.

use std::rc::Rc;

use floem::kurbo::Point;
use floem::prelude::*;
use floem::style::{CursorStyle, Style};
use floem::view::ViewId;

use super::icons;
use super::menu_bar;
use super::widgets::icon;
use crate::app::App;
use crate::commands::{self, Command};

const ROW: f64 = 26.0;
const LINE: f64 = 9.0;
const PADDING: f64 = 4.0;
/// Between a menu and the right end of the window.
const EDGE: f64 = 6.0;
/// Between a menu and what opened it.
const GAP: f64 = 2.0;
/// Room for a path.
const SUBMENU: f64 = 440.0;

/// Whose menu is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// One of the menu bar, by its number.
    Bar(usize),
    /// The version of C++ and the optimisation.
    Choice,
    /// What does not fit on the toolbar.
    More,
    /// The compiler, in the settings.
    Compiler,
    /// Those of the graph editor.
    GraphLayout,
    GraphAlgorithm,
    GraphStart,
    GraphSpeed,
    GraphTests,
    GraphShare,
}

#[derive(Clone)]
pub enum Item {
    /// A line between two parts.
    Line,
    Row(Row),
    /// With a menu of its own.
    More(String, Rc<[Item]>),
}

#[derive(Clone)]
pub struct Row {
    name: String,
    keys: String,
    can: bool,
    ticked: bool,
    action: Rc<dyn Fn()>,
}

impl Item {
    pub fn command(app: App, command: Command) -> Self {
        Self::Row(Row {
            name: app.t(command.name()).into(),
            keys: command.keys(),
            can: commands::can(app, command),
            ticked: false,
            action: Rc::new(move || app.run(command)),
        })
    }

    pub fn choice(name: impl Into<String>, ticked: bool, action: impl Fn() + 'static) -> Self {
        let (name, action) = (name.into(), Rc::new(action));
        Self::Row(Row { name, keys: String::new(), can: true, ticked, action })
    }

    fn can(&self) -> bool {
        match self {
            Self::Line => false,
            Self::Row(row) => row.can,
            Self::More(..) => true,
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Line => "",
            Self::Row(Row { name, .. }) | Self::More(name, _) => name,
        }
    }

    fn height(&self) -> f64 {
        if matches!(self, Self::Line) { LINE } else { ROW }
    }
}

#[derive(Clone)]
struct Open {
    owner: Owner,
    items: Rc<[Item]>,
    corner: Point,
    width: f64,
    /// More rows than fit here are scrolled.
    tallest: f64,
    /// What opened it. In a dialog, that gets the keyboard back.
    from: ViewId,
}

/// The menu that is open.
#[derive(Clone, Copy)]
pub struct Menus {
    open: RwSignal<Option<Open>>,
    row: RwSignal<Option<usize>>,
    /// The row in the menu beside, while that has the keyboard.
    beside: RwSignal<Option<usize>>,
    /// The words of the menu bar, under which its menus open.
    pub words: RwSignal<Vec<ViewId>>,
    /// Everything in the window.
    pub window: RwSignal<Option<ViewId>>,
}

impl Menus {
    pub fn new() -> Self {
        Self {
            open: RwSignal::new(None),
            row: RwSignal::new(None),
            beside: RwSignal::new(None),
            words: RwSignal::new(Vec::new()),
            window: RwSignal::new(None),
        }
    }

    pub fn owner(self) -> Option<Owner> {
        self.open.with(|open| open.as_ref().map(|open| open.owner))
    }

    pub fn show(self, owner: Owner, items: Vec<Item>, from: ViewId, corner: Point, width: f64) {
        self.show_within(owner, items, from, corner, (width, f64::INFINITY));
    }

    fn show_within(
        self,
        owner: Owner,
        items: Vec<Item>,
        from: ViewId,
        corner: Point,
        (width, tallest): (f64, f64),
    ) {
        self.row.set(None);
        self.beside.set(None);
        self.open.set(Some(Open { owner, items: items.into(), corner, width, tallest, from }));
    }

    pub fn close(self) {
        if self.open.with_untracked(Option::is_some) {
            self.open.set(None);
        }
    }

    /// Closes it after a click, which took the keyboard from what had it.
    fn leave(self, app: App) {
        if let Some(from) = self.open.with_untracked(|open| open.as_ref().map(|o| o.from)) {
            from.request_focus();
            app.focus_editor();
        }
        self.close();
    }

    fn choose(self, item: &Item) {
        if let Item::Row(row) = item
            && row.can
        {
            self.close();
            (row.action)();
        }
    }

    pub fn first(self) {
        self.step(true);
    }

    /// To the next row that does something, round the end.
    fn step(self, down: bool) {
        self.with_rows(|items, now| {
            let count = items.len();
            let from = now.get_untracked();
            let order = (1..=count).map(|by| match (from, down) {
                (Some(at), true) => (at + by) % count,
                (Some(at), false) => (at + count - by) % count,
                (None, true) => by - 1,
                (None, false) => count - by,
            });
            if let Some(next) = order.into_iter().find(|at| items[*at].can()) {
                now.set(Some(next));
            }
        });
    }

    /// The rows that have the keyboard, and which of them is chosen.
    fn with_rows(self, run: impl FnOnce(&[Item], RwSignal<Option<usize>>)) {
        let Some(open) = self.open.get_untracked() else { return };
        match self.submenu(&open) {
            Some(items) if self.beside.get_untracked().is_some() => run(&items, self.beside),
            _ => run(&open.items, self.row),
        }
    }

    fn submenu(self, open: &Open) -> Option<Rc<[Item]>> {
        match open.items.get(self.row.get_untracked()?)? {
            Item::More(_, items) => Some(items.clone()),
            _ => None,
        }
    }

    /// What the keyboard does while a menu is open. The window behind gets nothing.
    pub fn key(self, app: App, key: &Key) {
        let Some(open) = self.open.get_untracked() else { return };
        let beside = self.beside.get_untracked().is_some();
        let submenu = self.submenu(&open).is_some();
        match key {
            Key::Named(NamedKey::ArrowLeft | NamedKey::Escape) if beside => self.beside.set(None),
            Key::Named(NamedKey::Escape | NamedKey::F10) => self.close(),
            Key::Named(NamedKey::ArrowDown) => self.step(true),
            Key::Named(NamedKey::ArrowUp) => self.step(false),
            Key::Named(NamedKey::ArrowRight | NamedKey::Enter) if submenu && !beside => {
                self.beside.set(Some(0));
            }
            Key::Named(NamedKey::ArrowLeft) => menu_bar::turn(app, false),
            Key::Named(NamedKey::ArrowRight) => menu_bar::turn(app, true),
            Key::Named(NamedKey::Enter) => {
                let mut chosen = None;
                self.with_rows(|items, now| {
                    chosen = now.get_untracked().and_then(|at| items.get(at).cloned());
                });
                if let Some(item) = chosen {
                    self.choose(&item);
                }
            }
            Key::Character(letter) => self.letter(letter),
            _ => {}
        }
    }

    /// Goes to the next row that starts with the letter. Only Enter does what it says, so that a
    /// letter meant for the code cannot close the program.
    fn letter(self, letter: &str) {
        let letter = letter.to_lowercase();
        self.with_rows(|items, now| {
            let after = now.get_untracked().map_or(0, |at| at + 1);
            let order = (after..items.len()).chain(0..after.min(items.len()));
            let fits = |at: &usize| {
                items[*at].can() && items[*at].name().to_lowercase().starts_with(&letter)
            };
            if let Some(next) = order.into_iter().find(fits) {
                now.set(Some(next));
            }
        });
    }
}

/// Where a menu begins that is `height` high, and how high it may be. It lies under what opened it,
/// from `top` to `bottom`, or over that when there is more room.
fn place(top: f64, bottom: f64, height: f64, window: f64) -> (f64, f64) {
    let (above, below) = (top - GAP - EDGE, window - bottom - GAP - EDGE);
    if height <= below || below >= above {
        (bottom + GAP, below)
    } else {
        (top - GAP - height.min(above), above)
    }
}

/// Opens a menu under or over `view`, inside the window. A second click closes it.
pub fn opens(
    app: App,
    view: Stack,
    owner: Owner,
    width: f64,
    items: impl Fn() -> Vec<Item> + 'static,
) -> Stack {
    let id = view.view_id();
    view.on_event_stop(listener::PointerDown, move |_, _| {
        if Effect::untrack(|| app.menus.owner()) == Some(owner) {
            return app.menus.close();
        }
        let place = id.visual_rect();
        let window = app.window_width.get_untracked();
        let left = place.x0.min(window - width - EDGE).max(0.0);
        let items = Effect::untrack(&items);
        let height = items.iter().map(Item::height).sum::<f64>() + 2.0 * (PADDING + 1.0);
        let window = app.menus.window.get_untracked().map_or(0.0, |all| all.visual_rect().y1);
        let (top, tallest) = self::place(place.y0, place.y1, height, window);
        app.menus.show_within(owner, items, id, Point::new(left, top), (width, tallest));
    })
}

/// A box that shows what is chosen and opens a menu to choose something else.
pub fn choice_box(
    app: App,
    owner: Owner,
    width: f64,
    text: impl Fn() -> String + 'static,
    items: impl Fn() -> Vec<Item> + 'static,
) -> Stack {
    let text =
        Label::new(text).style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis());
    let view = Stack::horizontal()
        .children((
            text,
            icon(icons::CHEVRON_DOWN, 14.0).style(move |s| s.color(app.colours().muted)),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width(width)
                .height(26.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(4.0)
                .padding_horiz(8.0)
                .border(1.0)
                .border_radius(6.0)
                .border_color(c.border)
                .background(c.background)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.border_color(c.muted))
        });
    opens(app, view, owner, width, items)
}

/// The open menu, over everything else.
pub fn drop_down(app: App) -> impl IntoView {
    let menus = app.menus;
    floem::views::Overlay::new().children(move || {
        let Some(open) = menus.open.get() else { return Vec::new() };
        // The menu bar stays free: with one menu open, pointing at another opens that.
        let top = if matches!(open.owner, Owner::Bar(_)) { menu_bar::HEIGHT } else { 0.0 };
        let around = Empty::new()
            .style(move |s| s.fixed().inset(0.0).inset_top(top))
            .on_event_stop(listener::PointerDown, move |_, _| menus.leave(app));
        let corner = open.corner;
        let main = list(app, open.items.clone(), corner, (open.width, open.tallest), false);
        let beside = Stack::new().children(move || {
            let row = menus.row.get();
            match row.and_then(|at| open.items.get(at)) {
                Some(Item::More(_, items)) => {
                    let above: f64 = open.items[..row.unwrap_or(0)].iter().map(Item::height).sum();
                    let corner = corner + (open.width - 2.0, above);
                    vec![list(app, items.clone(), corner, (SUBMENU, f64::INFINITY), true)]
                }
                _ => Vec::new(),
            }
        });
        vec![around.into_any(), main.into_any(), beside.into_any()]
    })
}

fn list(
    app: App,
    items: Rc<[Item]>,
    corner: Point,
    (width, tallest): (f64, f64),
    beside: bool,
) -> impl IntoView {
    let rows = items.iter().cloned().enumerate().map(|(at, item)| row(app, at, item, beside));
    let rows = Stack::vertical().children(rows.collect::<Vec<_>>());
    Scroll::new(rows.style(|s| s.width_full())).style(move |s| {
        let c = app.colours();
        s.fixed()
            // Before what lies around it.
            .z_index(2)
            .inset_left(corner.x)
            .inset_top(corner.y)
            .width(width)
            .apply_if(tallest.is_finite(), |s| s.max_height(tallest))
            .padding(PADDING)
            .background(c.bar)
            .border(1.0)
            .border_color(c.border)
            .border_radius(6.0)
    })
}

fn row(app: App, at: usize, item: Item, beside: bool) -> Box<dyn View> {
    let menus = app.menus;
    let now = if beside { menus.beside } else { menus.row };
    let can = item.can();
    let (ticked, keys, more) =
        match &item {
            Item::Line => {
                return Stack::new()
                    .children(Empty::new().style(move |s| {
                        s.width_full().height(1.0).background(app.colours().border)
                    }))
                    .style(|s| s.width_full().height(LINE).items_center())
                    .into_any();
            }
            Item::Row(row) => (row.ticked, row.keys.clone(), false),
            Item::More(..) => (false, String::new(), true),
        };
    let left = icon(icons::CHECK, 14.0)
        .style(move |s| s.color(app.colours().primary).apply_if(!ticked, |s| s.hide()));
    let right = icon(icons::CHEVRON_RIGHT, 14.0)
        .style(move |s| s.color(app.colours().muted).apply_if(!more, |s| s.hide()));
    let muted = move |s: Style| s.flex_shrink(0.0).color(app.colours().muted);
    let row = Stack::horizontal()
        .children((
            Stack::new().children(left).style(|s| s.width(14.0).flex_shrink(0.0)),
            Label::new(item.name().to_string())
                .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis()),
            Label::new(keys).style(muted),
            right,
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(ROW)
                .flex_shrink(0.0)
                .items_center()
                .gap(8.0)
                .padding_horiz(8.0)
                .border_radius(4.0)
                .color(if can { c.foreground } else { c.muted.multiply_alpha(0.6) })
                .apply_if(can, |s| s.cursor(CursorStyle::Pointer))
                .apply_if(can && now.get() == Some(at), |s| s.background(c.chosen))
        })
        .on_event_cont(listener::PointerEnter, move |_, _| {
            // The menu beside belongs to the row that it came from.
            if !beside {
                menus.beside.set(None);
            }
            now.set(Some(at));
        })
        .on_event_stop(listener::PointerUp, move |_, _| {
            if matches!(item, Item::Row(_)) && can {
                menus.leave(app);
            }
            menus.choose(&item);
        });
    // The keys can go to a row that is not in view.
    let id = row.view_id();
    Effect::new(move |_| {
        if now.get() == Some(at) {
            id.scroll_to(None);
        }
    });
    row.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_stays_in_the_window() {
        // Under the box, over it, and with more rows than fit on either side.
        assert_eq!(place(100.0, 126.0, 200.0, 800.0), (128.0, 666.0));
        assert_eq!(place(700.0, 726.0, 200.0, 800.0), (498.0, 692.0));
        assert_eq!(place(700.0, 726.0, 5000.0, 800.0), (EDGE, 692.0));
        assert_eq!(place(100.0, 126.0, 5000.0, 800.0), (128.0, 666.0));
    }
}
