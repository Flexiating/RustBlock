//! RustBlock: a small desktop editor for writing and running C++ and Python.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod commands;
mod editor;
mod find;
mod jobs;
mod output;
mod tab;
mod texts;
mod theme;
mod ui;

use std::path::PathBuf;

use floem::kurbo::Size;
use floem::prelude::*;
use floem::text::{FONT_CONTEXT, GenericFamily};
use floem::window::WindowConfig;
use rustblock_core::files::Folders;
use rustblock_core::session::Store;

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
    load_fonts();
    let folders = Folders::system();
    let store = Store::open(&folders.data).ok();
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    Application::new()
        .open_window(
            move |window| {
                let app = app::App::new(folders, store);
                for path in &files {
                    app.open(path);
                }
                ui::window_view(app, window)
            },
            WindowConfig::default().size(Size::new(1200.0, 760.0)).title("RustBlock"),
        )
        .run();
}
