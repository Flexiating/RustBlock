//! Menus in the colours of the window. The native ones of Windows stay white on a dark window.

use std::rc::Rc;

use floem::kurbo::{Point, Rect, Size};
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
const BORDER: f64 = 1.0;
/// Between a menu and the ends of the window.
const EDGE: f64 = 6.0;
/// Between a menu and what opens it.
const GAP: f64 = 2.0;
/// A menu that is higher scrolls. No menu with a fixed number of rows is.
const HIGHEST: f64 = 20.0 * ROW;
/// Room for a path.
const SUBMENU: f64 = 440.0;

/// Whose menu is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// One of the menu bar, by its number.
    Bar(usize),
    /// The button for a new file.
    New,
    /// The version of C++ and the optimisation.
    Choice,
    /// What does not fit on the toolbar.
    More,
    /// The compiler, in the settings.
    Compiler,
    /// What a right click on the code offers.
    Code,
    /// The other two files of a stress test.
    Generator,
    Brute,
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

    /// A row that only says something.
    pub fn disabled(name: impl Into<String>) -> Self {
        Self::Row(Row {
            name: name.into(),
            keys: String::new(),
            can: false,
            ticked: false,
            action: Rc::new(|| ()),
        })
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

/// Of the rows, without what is around them.
fn rows_height(items: &[Item]) -> f64 {
    items.iter().map(Item::height).sum()
}

/// Of a menu that shows all its rows.
fn full_height(items: &[Item]) -> f64 {
    rows_height(items) + 2.0 * (PADDING + BORDER)
}

/// The top and the height of a menu that wants to be `wanted` high. It goes down from `below`, or
/// up from `above` when it does not fit there and has more room above.
fn place(wanted: f64, above: f64, below: f64, window: f64) -> (f64, f64) {
    let wanted = wanted.min(HIGHEST);
    let (up, down) = ((above - EDGE).max(0.0), (window - EDGE - below).max(0.0));
    if wanted <= down || down >= up {
        (below, wanted.min(down))
    } else {
        let height = wanted.min(up);
        (above - height, height)
    }
}

/// The same for the menu beside, which begins at `top` and moves up as far as it has to.
fn place_beside(wanted: f64, top: f64, window: f64) -> (f64, f64) {
    let height = wanted.min(HIGHEST).min((window - 2.0 * EDGE).max(0.0));
    (top.min(window - EDGE - height).max(0.0), height)
}

#[derive(Clone)]
struct Open {
    owner: Owner,
    items: Rc<[Item]>,
    corner: Point,
    width: f64,
    height: f64,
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
    /// The row to which the keyboard went last, and whether it is in the menu beside. The menu
    /// scrolls to it, and not to a row that the pointer is on.
    reached: RwSignal<Option<(bool, usize)>>,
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
            reached: RwSignal::new(None),
            words: RwSignal::new(Vec::new()),
            window: RwSignal::new(None),
        }
    }

    pub fn owner(self) -> Option<Owner> {
        self.open.with(|open| open.as_ref().map(|open| open.owner))
    }

    /// Opens a menu down from `corner`.
    pub fn show(self, owner: Owner, items: Vec<Item>, from: ViewId, corner: Point, width: f64) {
        self.show_at(owner, items, from, corner, 0.0, width);
    }

    /// `above`: where the menu ends when it opens upward.
    pub fn show_at(
        self,
        owner: Owner,
        items: Vec<Item>,
        from: ViewId,
        corner: Point,
        above: f64,
        width: f64,
    ) {
        let window = self.window_size().height;
        let (top, height) = place(full_height(&items), above, corner.y, window);
        let corner = Point::new(corner.x, top);
        self.row.set(None);
        self.beside.set(None);
        self.reached.set(None);
        self.open.set(Some(Open { owner, items: items.into(), corner, width, height, from }));
    }

    fn window_size(self) -> Size {
        self.window.get_untracked().map_or(Size::ZERO, |window| window.visual_rect().size())
    }

    /// The keyboard goes to a row.
    fn reach(self, now: RwSignal<Option<usize>>, at: usize) {
        now.set(Some(at));
        self.reached.set(Some((now == self.beside, at)));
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
                self.reach(now, next);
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
                self.reach(self.beside, 0);
            }
            Key::Named(NamedKey::ArrowLeft) => menu_bar::turn(app, false),
            Key::Named(NamedKey::ArrowRight) => menu_bar::turn(app, true),
            Key::Named(NamedKey::Enter) => {
                let mut chosen = None;
                self.with_rows(|items, now| {
                    chosen = now.get_untracked().and_then(|at| items.get(at).cloned());
                });
                if let Some(item) = chosen {
                    if matches!(item, Item::Row(_)) {
                        self.leave(app);
                    }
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
                self.reach(now, next);
            }
        });
    }
}

/// Opens a menu under `view`, inside the window. A second click closes it.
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
        let corner = Point::new(left, place.y1 + GAP);
        app.menus.show_at(owner, Effect::untrack(&items), id, corner, place.y0 - GAP, width);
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
            .on_event_stop(listener::PointerDown, move |_, _| menus.leave(app))
            // Its place was for the size from before.
            .on_event_cont(listener::WindowResized, move |_, _| menus.close());
        let corner = open.corner;
        let seen = RwSignal::new(0.0);
        let main = list(app, open.items.clone(), corner, (open.width, open.height), false)
            .on_scroll(move |part| seen.set(part.y0));
        let beside = Stack::new().children(move || {
            let row = menus.row.get();
            match row.and_then(|at| open.items.get(at)) {
                Some(Item::More(_, items)) => {
                    let above = rows_height(&open.items[..row.unwrap_or(0)]);
                    let top = corner.y + above - seen.get_untracked();
                    let window = menus.window_size();
                    let (top, height) = place_beside(full_height(items), top, window.height);
                    let left = (corner.x + open.width - 2.0).min(window.width - SUBMENU - EDGE);
                    let corner = Point::new(left.max(0.0), top);
                    vec![list(app, items.clone(), corner, (SUBMENU, height), true)]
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
    (width, height): (f64, f64),
    beside: bool,
) -> Scroll {
    let rows = items.iter().cloned().enumerate().map(|(at, item)| row(app, at, item, beside));
    let rows = Stack::vertical()
        .children(rows.collect::<Vec<_>>())
        .style(|s| s.width_full().padding(PADDING));
    // At first what is chosen can be seen.
    let ticked = items.iter().position(|item| matches!(item, Item::Row(row) if row.ticked));
    let to = move || {
        let reached = app.menus.reached.get();
        let Some(at) = reached.filter(|(there, _)| *there == beside).map(|(_, at)| at).or(ticked)
        else {
            return Rect::ZERO;
        };
        let top = PADDING + rows_height(&items[..at]);
        Rect::new(0.0, top - PADDING, 0.0, top + items[at].height() + PADDING)
    };
    Scroll::new(rows).ensure_visible(to).style(move |s| {
        let c = app.colours();
        s.fixed()
            // Before what lies around it.
            .z_index(2)
            .inset_left(corner.x)
            .inset_top(corner.y)
            .width(width)
            .height(height)
            .background(c.bar)
            .border(BORDER)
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
    Stack::horizontal()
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
        })
        .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_opens_where_it_has_room_and_stays_in_the_window() {
        // As before, when there is room.
        assert_eq!(place(100.0, 38.0, 68.0, 700.0), (68.0, 100.0));
        // At the bottom of the window.
        assert_eq!(place(100.0, 600.0, 630.0, 700.0), (500.0, 100.0));
        // Neither has room enough: the larger one, and it scrolls.
        assert_eq!(place(500.0, 200.0, 230.0, 400.0), (6.0, 194.0));
        assert_eq!(place(500.0, 100.0, 130.0, 400.0), (130.0, 264.0));
        // Two hundred rows.
        assert_eq!(place(5210.0, 38.0, 68.0, 2000.0), (68.0, HIGHEST));
        // A window with no room at all.
        assert_eq!(place(100.0, 2.0, 30.0, 20.0), (30.0, 0.0));
    }

    #[test]
    fn the_menu_beside_moves_up_to_fit() {
        assert_eq!(place_beside(100.0, 50.0, 700.0), (50.0, 100.0));
        assert_eq!(place_beside(100.0, 650.0, 700.0), (594.0, 100.0));
        assert_eq!(place_beside(900.0, 50.0, 400.0), (6.0, 388.0));
    }
}
