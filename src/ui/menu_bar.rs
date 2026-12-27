//! The menus in the window, on every system but Mac.

use floem::kurbo::Point;
use floem::prelude::*;
use floem::style::CursorStyle;

use super::drop_down::{Item, Owner};
use crate::app::App;
use crate::commands::{self, Command, Group};
use crate::texts;

pub const HEIGHT: f64 = 27.0;
const WIDTH: f64 = 290.0;

/// Whether the menus are in the window. A Mac has them at the top of the screen.
pub const HERE: bool = !cfg!(target_os = "macos");

pub fn menu_bar(app: App) -> impl IntoView {
    let buttons = commands::groups().into_iter().enumerate().map(|(at, group)| {
        let button = Label::new(move || app.t(group.title));
        app.menus.words.update(|words| words.push(button.view_id()));
        let open = move || app.menus.owner() == Some(Owner::Bar(at));
        button
            .style(move |s| {
                let c = app.colours();
                s.height(24.0)
                    .items_center()
                    .padding_horiz(9.0)
                    .border_radius(4.0)
                    .cursor(CursorStyle::Default)
                    .hover(|s| s.background(c.chosen))
                    .apply_if(open(), |s| s.background(c.chosen))
            })
            .on_event_stop(listener::PointerDown, move |_, _| {
                if Effect::untrack(open) { app.menus.close() } else { show(app, at) }
            })
            .on_event_cont(listener::PointerEnter, move |_, _| {
                let other = Effect::untrack(|| app.menus.owner());
                if matches!(other, Some(Owner::Bar(now)) if now != at) {
                    show(app, at);
                }
            })
    });
    Stack::horizontal()
        .children(buttons.collect::<Vec<_>>())
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(HEIGHT)
                .flex_shrink(0.0)
                .items_center()
                .padding_horiz(4.0)
                .background(c.bar)
                .border_bottom(1.0)
                .border_color(c.border)
                .apply_if(!HERE, |s| s.hide())
        })
        .on_event_cont(listener::PointerDown, move |_, _| app.menus.close())
}

fn show(app: App, at: usize) {
    let groups = commands::groups();
    let Some(group) = groups.get(at) else { return };
    let word = app.menus.words.with_untracked(|words| words.get(at).copied());
    let Some(word) = word else { return };
    let left = word.visual_rect().x0;
    let items = Effect::untrack(|| items(app, group));
    // Without code, nothing may have the keyboard, which the arrows need.
    if app.active.get_untracked().is_none()
        && let Some(window) = app.menus.window.get_untracked()
    {
        window.request_focus();
    }
    app.menus.show(Owner::Bar(at), items, word, Point::new(left, HEIGHT - 1.0), WIDTH);
}

fn items(app: App, group: &Group) -> Vec<Item> {
    let mut items = Vec::new();
    for (i, part) in group.parts.iter().enumerate() {
        if i > 0 {
            items.push(Item::Line);
        }
        items.extend(part.iter().map(|command| match command {
            Command::NewFile => Item::More(app.t(texts::M_NEW).into(), new_menu(app).into()),
            _ => Item::command(app, *command),
        }));
        let recent = app.recent.get();
        if part.contains(&Command::OpenFile) && !recent.is_empty() {
            let files = recent.into_iter().map(|path| {
                let name = path.to_string_lossy().into_owned();
                Item::choice(name, false, move || app.open_recent(&path))
            });
            items.push(Item::More(app.t(texts::M_RECENT).into(), files.collect()));
        }
    }
    items
}

/// What a new file can be, and the student's templates.
pub fn new_menu(app: App) -> Vec<Item> {
    let mut items: Vec<Item> =
        commands::NEW.iter().map(|command| Item::command(app, *command)).collect();
    let templates = app.settings.with(|s| s.templates.clone());
    if !templates.is_empty() {
        items.push(Item::Line);
    }
    items.extend(templates.into_iter().map(|template| {
        let name = commands::template_name(app, &template);
        Item::choice(name, false, move || app.new_from(&template))
    }));
    items
}

/// From one menu of the bar to the next.
pub fn turn(app: App, right: bool) {
    let count = commands::groups().len();
    if let Some(Owner::Bar(at)) = Effect::untrack(|| app.menus.owner()) {
        show(app, (at + if right { 1 } else { count - 1 }) % count);
        app.menus.first();
    }
}

/// Alt with a letter, F10, and everything while a menu is open. `true` when the key was for a menu.
pub fn key(app: App, key: &Key, held: Modifiers) -> bool {
    let letter = commands::alt_letter(key, held);
    if HERE && let Some(letter) = letter {
        let at = commands::groups().iter().position(|group| group.letter == letter);
        if let (Some(at), None) = (at, app.overlay.get_untracked()) {
            show(app, at);
            app.menus.first();
        }
        // Else the letter would be typed.
        return true;
    }
    let open = Effect::untrack(|| app.menus.owner()).is_some();
    if open {
        if held.intersects(Modifiers::CONTROL | Modifiers::META) {
            app.menus.close();
            return false;
        }
        app.menus.key(app, key);
    } else if HERE && *key == Key::Named(NamedKey::F10) && held.is_empty() {
        if app.overlay.with_untracked(Option::is_none) {
            show(app, 0);
            app.menus.first();
        }
        return true;
    }
    open
}
