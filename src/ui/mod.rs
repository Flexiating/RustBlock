//! What the window shows. Colours come from `theme`, texts from `texts`.

mod debug_panel;
mod dialog;
pub mod drop_down;
mod find_bar;
mod find_in_files;
mod graph_canvas;
mod graph_inspector;
mod graph_page;
mod graph_player;
mod graph_side;
mod graph_tools;
mod menu_bar;
mod new_file;
mod panel;
mod quick_open;
mod settings_page;
mod shortcuts_page;
mod sidebar;
mod snippets_page;
mod start_page;
mod status_bar;
mod tab_bar;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_editing;
#[cfg(test)]
mod tests_graph;
#[cfg(test)]
mod tests_graph_canvas;
#[cfg(test)]
mod tests_graph_player;
#[cfg(test)]
mod tests_graph_side;
mod tests_pane;
mod toolbar;
mod watches;
mod widgets;

use std::time::Duration;

use floem::event::EventPropagation;
use floem::kurbo::{Rect, Size};
use floem::prelude::*;
use floem::window::Theme;

use crate::app::{App, Overlay};
use crate::commands;
use crate::editor::code_editor;
use crate::texts;
use crate::title_bar;

pub use drop_down::Menus;

/// In the title of the window, after the name of the file.
const NAME: &str = "RustBlock - Minhfxb CP";

const LOGO: &str = include_str!("../../assets/logo.svg");
const LOGO_SMALL: &str = include_str!("../../assets/logo-small.svg");

macro_rules! icons {
    ($($name:ident: $file:literal;)*) => {
        $(pub const $name: &str = include_str!(concat!("../../assets/icons/", $file, ".svg"));)*
    };
}

/// Lucide icons, see `assets/icons/LICENSE.txt`.
mod icons {
    icons! {
        SEARCH: "search";
        SETTINGS: "settings";
        PLAY: "play";
        CLOSE: "x";
        FOLDER: "folder";
        FOLDER_OPEN: "folder-open";
        FILE_CODE: "file-code";
        FILE_TEXT: "file-text";
        FILE_PLUS: "file-plus";
        CHEVRON_RIGHT: "chevron-right";
        CHEVRON_DOWN: "chevron-down";
        SUN: "sun";
        MOON: "moon";
        ERROR: "circle-alert";
        WARNING: "triangle-alert";
        COPY: "copy";
        UP: "arrow-up";
        DOWN: "arrow-down";
        CHECK: "check";
        PLUS: "plus";
        MINUS: "minus";
        TESTS: "list-checks";
        TRASH: "trash-2";
        BUG: "bug";
        RUN_TO_CURSOR: "text-cursor-input";
        STOP_DEBUGGER: "square";
        CODE: "code";
        MONITOR: "monitor";
        STEP_OVER: "redo-dot";
        STEP_INTO: "arrow-down-to-dot";
        STEP_OUT: "arrow-up-from-dot";
        SAVE: "save";
        SAVE_ALL: "save-all";
        UNDO: "undo-2";
        REDO: "redo-2";
        CUT: "scissors";
        PASTE: "clipboard";
        REPLACE: "replace";
        REFRESH: "refresh-cw";
        ABORT: "circle-x";
        BUG_PLAY: "bug-play";
        MORE: "chevrons-right";
        GRAPH: "waypoints";
        MOVE: "hand";
        ADD_NODE: "circle-plus";
        CONNECT: "spline";
        PALETTE: "palette";
        ERASE: "eraser";
        NONE: "ban";
        FIT: "maximize";
        STEP_BACK: "skip-back";
        STEP_ON: "skip-forward";
        PAUSE: "pause";
        REVERSE: "arrow-left-right";
    }
}

/// Everything in the window.
pub fn window_view(app: App, window: Window) -> impl IntoView {
    app.start();
    // For a file from the last session.
    app.focus_editor();
    Effect::new(move |_| app.settings.with(|s| commands::use_shortcuts(&s.shortcuts)));
    if cfg!(windows) {
        Timer::next_frame(move || fit_screen(window));
    }
    // Each notice goes away by itself.
    Effect::new(move |waiting: Option<Option<Timer>>| {
        if let Some(waiting) = waiting.flatten() {
            waiting.cancel();
        }
        let shown = app.notice.get().is_some();
        shown.then(|| Timer::after(Duration::from_secs(10), move || app.notice.set(None)))
    });
    Effect::new(move |_| {
        if app.opened_outside.get() > 0 {
            if window.is_minimized() {
                window.set_minimized(false);
            }
            window.focus();
        }
    });
    Effect::new(move |_| {
        let light = app.settings.with(|s| s.light);
        window.set_theme(Some(if light { Theme::Light } else { Theme::Dark }));
        // After Windows has changed it for the theme.
        Timer::next_frame(move || title_bar::paint(app.colours()));
    });
    Effect::new(move |_| {
        let graph = app.graph_in_front().then(|| app.t(texts::GRAPH_EDITOR).to_string());
        let name = app.follow_active_tab().map(|tab| app.name(&tab)).or(graph);
        window.set_title(name.map_or_else(|| NAME.into(), |name| format!("{name} - {NAME}")));
    });
    if !menu_bar::HERE {
        // Only for what the menus show, and not for each change of the settings.
        let shown = Memo::new(move |_| {
            (app.settings.with(|s| (s.language, s.shortcuts.clone())), app.recent.get())
        });
        Effect::new(move |_| {
            shown.track();
            window.set_menu(Effect::untrack(|| commands::mac_menus(app)));
        });
    }

    let middle = Stack::vertical()
        .children((tab_bar::tab_bar(app), find_bar::find_bar(app), editors(app), panel::panel(app)))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let main = Stack::horizontal()
        .children((
            sidebar::sidebar(app),
            middle,
            tests_pane::tests_pane(app),
            watches::watches(app),
        ))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_height(0.0).width_full());

    let all = Stack::vertical().children((
        menu_bar::menu_bar(app),
        toolbar::toolbar(app),
        main,
        status_bar::status_bar(app),
        overlay(app),
        drop_down::drop_down(app),
    ));
    app.menus.window.set(Some(all.view_id()));
    widgets::keys_first(all, move |key, held| menu_bar::key(app, key, held))
        .style(move |s| {
            let c = app.colours();
            s.size_full()
                .font_size(13.0)
                .color(c.foreground)
                .background(c.background)
                .selectable(false)
                .keyboard_navigable()
                .focus_visible(|s| s.outline(0.0))
        })
        .on_event(listener::KeyDown, move |cx, press| {
            // Nothing in the window has the keyboard, so nothing was asked before.
            if cx.phase.is_target() && menu_bar::key(app, &press.key, press.modifiers) {
                return EventPropagation::Stop;
            }
            // What the focused view did not use.
            match commands::find(&press.key, press.modifiers) {
                Some(command) => {
                    app.run(command);
                    EventPropagation::Stop
                }
                None => EventPropagation::Continue,
            }
        })
        .on_event_cont(listener::WindowGainedFocus, move |_, _| app.look_at_disk())
        .on_event_cont(listener::WindowLostFocus, move |_, _| app.menus.close())
        .on_event_cont(listener::WindowCloseRequested, move |cx, _| {
            if !app.may_leave() {
                cx.prevent_default();
            }
        })
        .on_event_stop(listener::FileDragDrop, move |_, dropped| {
            for path in dropped.paths.iter() {
                app.open(path);
            }
        })
}

/// Windows can open the window partly under the taskbar, above all on small screens.
fn fit_screen(window: Window) {
    const TASKBAR: f64 = 56.0;
    let (Some(screen), Some(now)) = (window.monitor_bounds(), window.outer_bounds()) else {
        return;
    };
    let room = Rect::new(screen.x0, screen.y0, screen.x1, screen.y1 - TASKBAR);
    if room.width() < 400.0 || room.height() < 300.0 || room.intersect(now) == now {
        return;
    }
    let size = Size::new(now.width().min(room.width()), now.height().min(room.height()));
    let corner = room.center() - size.to_vec2() / 2.0;
    window.set_outer_bounds(Rect::from_origin_size(corner, size));
}

fn editors(app: App) -> impl IntoView {
    let open = Stack::new()
        .keyed_children(move || app.tabs.get(), |tab| tab.id, move |tab| code_editor(app, tab))
        .style(move |s| s.size_full().apply_if(app.active.get().is_none(), |s| s.hide()));
    Stack::new()
        .children((open, graph_page::graph_page(app), start_page::start_page(app)))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_height(0.0).width_full())
}

fn overlay(app: App) -> impl IntoView {
    floem::views::Overlay::new().children(move || {
        let shown = app.overlay.get().map(|over| match over {
            Overlay::QuickOpen => quick_open::quick_open(app, false).into_any(),
            Overlay::GoToLine => quick_open::quick_open(app, true).into_any(),
            Overlay::FindInFiles => find_in_files::find_in_files(app).into_any(),
            Overlay::NewFile => new_file::new_file(app).into_any(),
            Overlay::Blanks(asked) => new_file::blanks(app, asked).into_any(),
            Overlay::Settings(section) => settings_page::settings_page(app, section).into_any(),
            Overlay::Dialog(content) => dialog::dialog(app, content).into_any(),
        });
        shown.into_iter().collect::<Vec<_>>()
    })
}
