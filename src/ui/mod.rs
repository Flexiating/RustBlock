//! What the window shows. Colours come from `theme`, texts from `texts`.

mod debug_panel;
mod dialog;
mod find_bar;
mod panel;
mod quick_open;
mod settings_page;
mod sidebar;
mod status_bar;
mod tab_bar;
#[cfg(test)]
mod tests;
mod tests_pane;
mod widgets;

use std::time::Duration;

use floem::event::EventPropagation;
use floem::kurbo::{Rect, Size};
use floem::prelude::*;
use floem::window::Theme;

use crate::app::{App, Overlay};
use crate::commands::{self, Command};
use crate::editor::code_editor;
use crate::texts;
use widgets::{icon, icon_button, keycap};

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
        FILES: "files";
        SEARCH: "search";
        SETTINGS: "settings";
        PLAY: "play";
        SQUARE: "square";
        CLOSE: "x";
        FOLDER: "folder";
        FOLDER_OPEN: "folder-open";
        FILE_CODE: "file-code";
        FILE: "file";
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
        CONTINUE: "step-forward";
        STEP_OVER: "redo-dot";
        STEP_INTO: "arrow-down-to-dot";
        STEP_OUT: "arrow-up-from-dot";
    }
}

/// Everything in the window.
pub fn window_view(app: App, window: Window) -> impl IntoView {
    app.start();
    // For a file from the last session.
    app.focus_editor();
    if cfg!(windows) {
        Timer::next_frame(move || fit_screen(window));
    }
    Timer::after(Duration::from_secs(10), move || app.notice.set(None));
    Effect::new(move |_| {
        let light = app.settings.with(|s| s.light);
        window.set_theme(Some(if light { Theme::Light } else { Theme::Dark }));
    });
    Effect::new(move |_| {
        let name = app.follow_active_tab().map(|tab| app.name(&tab));
        window.set_title(
            name.map_or_else(|| "RustBlock".into(), |name| format!("{name} - RustBlock")),
        );
    });
    if cfg!(any(windows, target_os = "macos")) {
        Effect::new(move |_| window.set_menu(commands::menu_bar(app)));
    }

    let middle = Stack::vertical()
        .children((tab_bar::tab_bar(app), find_bar::find_bar(app), editors(app), panel::panel(app)))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let main = Stack::horizontal()
        .children((rail(app), sidebar::sidebar(app), middle, tests_pane::tests_pane(app)))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_height(0.0).width_full());

    Stack::vertical()
        .children((main, status_bar::status_bar(app), overlay(app)))
        .style(move |s| {
            let c = app.colours();
            s.size_full()
                .font_size(13.0)
                .color(c.foreground)
                .background(c.background)
                .selectable(false)
        })
        .on_event(listener::KeyDown, move |_, press| {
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

/// The narrow bar on the far left.
fn rail(app: App) -> impl IntoView {
    let logo = Svg::new(LOGO_SMALL)
        .style(move |s| s.size(24.0, 24.0).color(app.colours().logo).margin_vert(8.0));
    Stack::vertical()
        .children((
            logo,
            icon_button(app, icons::FILES, Command::Sidebar, move || app.sidebar.get()),
            icon_button(app, icons::SEARCH, Command::Find, move || app.find.open.get()),
            Empty::new().style(|s| s.flex_grow(1.0)),
            icon_button(app, icons::SETTINGS, Command::Compiler, || false),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width(44.0)
                .flex_shrink(0.0)
                .height_full()
                .items_center()
                .gap(4.0)
                .padding_bottom(8.0)
                .background(c.sidebar)
                .border_right(1.0)
                .border_color(c.border)
        })
}

fn editors(app: App) -> impl IntoView {
    let open = Stack::new()
        .keyed_children(move || app.tabs.get(), |tab| tab.id, move |tab| code_editor(app, tab))
        .style(move |s| s.size_full().apply_if(app.active.get().is_none(), |s| s.hide()));
    Stack::new()
        .children((open, welcome(app)))
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_height(0.0).width_full())
}

/// What there is to do when no file is open.
fn welcome(app: App) -> impl IntoView {
    let action = move |command: Command, svg: &'static str| {
        Stack::horizontal()
            .children((
                icon(svg, 16.0).style(move |s| s.color(app.colours().muted)),
                Label::new(move || app.t(command.text())).style(|s| s.flex_grow(1.0)),
                keycap(app, command),
            ))
            .style(move |s| {
                let c = app.colours();
                s.width(288.0)
                    .height(36.0)
                    .items_center()
                    .gap(12.0)
                    .padding_horiz(12.0)
                    .border_radius(8.0)
                    .cursor(floem::style::CursorStyle::Pointer)
                    .hover(|s| s.background(c.hover))
            })
            .on_click(move |_| app.run(command))
    };
    Stack::vertical()
        .children((
            Svg::new(LOGO).style(move |s| s.size(176.0, 128.0).color(app.colours().logo)),
            Label::new("RustBlock").style(|s| s.font_size(24.0).margin_top(16.0)),
            Label::new(move || app.t(texts::TAGLINE))
                .style(move |s| s.color(app.colours().muted).margin_top(4.0).margin_bottom(24.0)),
            action(Command::NewFile, icons::FILE_PLUS),
            action(Command::OpenFile, icons::FILE_CODE),
            action(Command::OpenFolder, icons::FOLDER_OPEN),
        ))
        .style(move |s| {
            s.size_full()
                .items_center()
                .justify_center()
                .apply_if(app.active.get().is_some(), |s| s.hide())
        })
}

fn overlay(app: App) -> impl IntoView {
    floem::views::Overlay::new().children(move || {
        let shown = app.overlay.get().map(|over| match over {
            Overlay::QuickOpen => quick_open::quick_open(app).into_any(),
            Overlay::Settings => settings_page::settings_page(app).into_any(),
            Overlay::Dialog(content) => dialog::dialog(app, content).into_any(),
        });
        shown.into_iter().collect::<Vec<_>>()
    })
}
