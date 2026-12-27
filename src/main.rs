//! RustBlock: a small desktop editor for writing and running C++ and Python.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod caret;
mod commands;
mod debug;
mod editor;
mod find;
mod graph;
mod jobs;
#[cfg(target_os = "macos")]
mod mac_open;
mod output;
mod samples;
mod tab;
mod texts;
mod theme;
mod title_bar;
mod typist;
mod ui;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use floem::AppEvent;
use floem::kurbo::Size;
use floem::prelude::*;
use floem::text::{FONT_CONTEXT, GenericFamily};
use floem::window::{Icon, RgbaIcon, WindowConfig};
use rustblock_core::files::Folders;
use rustblock_core::session::{self, Store};
use rustblock_core::{console, process};

/// Ships the fonts, so that every computer shows the same letters.
fn load_fonts() {
    let mut fonts = FONT_CONTEXT.lock();
    let sans = include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf").to_vec();
    let mono = include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf").to_vec();
    let families = fonts.collection.register_fonts(sans.into(), None);
    fonts.collection.set_generic_families(
        GenericFamily::SystemUi,
        families.into_iter().map(|(family, _)| family),
    );
    fonts.collection.register_fonts(mono.into(), None);
}

fn main() {
    process::quiet_crashes();
    // The window that F9 opens for the program is RustBlock too.
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().is_some_and(|first| first == console::FLAG) {
        std::process::exit(console::run(arguments.collect()));
    }
    let folders = Folders::system();
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if !files.is_empty() && session::hand_over(&folders.data, &files) {
        return;
    }
    let store = Store::open(&folders.data).ok();
    load_fonts();
    let shown = Rc::new(Cell::new(None));
    let last = shown.clone();
    let application = Application::new();
    #[cfg(target_os = "macos")]
    mac_open::listen();
    application
        .open_window(
            move |window| {
                let app = app::App::new(folders, store);
                for path in &files {
                    app.open(path);
                }
                shown.set(Some(app));
                ui::window_view(app, window)
            },
            WindowConfig::default()
                .size(Size::new(1200.0, 760.0))
                .min_size(Size::new(720.0, 480.0))
                .title("RustBlock")
                .window_icon(window_icon()),
        )
        .on_event(move |event| {
            // Quitting from the Dock or at shutdown does not ask the window.
            if matches!(event, AppEvent::WillTerminate) {
                last.get().map(app::App::may_leave);
            }
        })
        .run();
}

/// For the corner of the window and the taskbar. A Mac takes the icon of the app instead.
fn window_icon() -> Icon {
    let pixels = include_bytes!("../assets/app-icon/window.rgba");
    RgbaIcon::new(pixels.to_vec(), 64, 64).expect("64 by 64 pixels").into()
}
