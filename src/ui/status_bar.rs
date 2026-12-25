//! The thin bar at the bottom.

use floem::prelude::*;
use floem::style::CursorStyle;
use floem::views::editor::core::cursor::Cursor;
use rustblock_core::Language;
use rustblock_core::settings::UiLanguage;

use super::icons;
use super::widgets::{hint, icon};
use crate::app::App;
use crate::commands::Command;
use crate::texts::{self, fill};

pub fn status_bar(app: App) -> impl IntoView {
    let part = move |view: Stack| {
        view.style(move |s| {
            s.height_full()
                .items_center()
                .padding_horiz(8.0)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.background(app.colours().hover).color(app.colours().foreground))
        })
    };
    let compiler = part(Stack::new().children(Label::new(move || compile_text(app))))
        .style(move |s| s.apply_if(compile_text(app).is_empty(), |s| s.hide()))
        .on_click(move |_| app.run(Command::Settings));
    let notice = Label::new(move || app.notice.get().map_or("", |text| app.t(text)));
    let place = Label::new(move || place_text(app));
    let theme = part(Stack::new().children((
        icon(icons::SUN, 14.0).style(move |s| {
            s.color(app.colours().muted).apply_if(app.settings.with(|s| s.light), |s| s.hide())
        }),
        icon(icons::MOON, 14.0).style(move |s| {
            s.color(app.colours().muted).apply_if(!app.settings.with(|s| s.light), |s| s.hide())
        }),
    )))
    .on_click(move |_| app.change_settings(|s| s.light = !s.light));
    // Each language is named in itself.
    let language = part(
        Stack::new().children(Label::new(move || language_name(app.settings.with(|s| s.language)))),
    )
    .on_click(move |_| {
        app.change_settings(|s| {
            s.language = match s.language {
                UiLanguage::Vietnamese => UiLanguage::English,
                UiLanguage::English => UiLanguage::Vietnamese,
            }
        });
    });
    Stack::horizontal()
        .children((
            compiler,
            notice,
            Empty::new().style(|s| s.flex_grow(1.0)),
            place,
            hint(app, theme, move || {
                app.t(if app.settings.with(|s| s.light) { texts::DARK } else { texts::LIGHT })
            }),
            hint(app, language, move || app.t(texts::SET_LANGUAGE)),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(24.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(8.0)
                .padding_horiz(8.0)
                .font_size(12.0)
                .color(c.muted)
                .background(c.sidebar)
                .border_top(1.0)
                .border_color(c.border)
        })
}

pub fn language_name(language: UiLanguage) -> &'static str {
    match language {
        UiLanguage::Vietnamese => "Tiếng Việt",
        UiLanguage::English => "English",
    }
}

fn compile_text(app: App) -> String {
    let Some(tab) = app.follow_active_tab() else { return String::new() };
    tab.path.track();
    match tab.language() {
        Language::Cpp => {
            let compiler = app.tools.with(|tools| {
                let compiler = tools.as_ref()?.compiler.as_ref()?;
                let family = match compiler.family {
                    rustblock_core::toolchain::Family::Gcc => "GCC",
                    rustblock_core::toolchain::Family::Clang => "Clang",
                };
                Some(format!("  {family} {}", compiler.major))
            });
            let command = app.settings.with(|s| {
                format!("{}  {}", s.compiler.standard.name(), s.compiler.optimisation.flag())
            });
            command + &compiler.unwrap_or_default()
        }
        Language::Python => "Python 3".into(),
        Language::Other => String::new(),
    }
}

fn place_text(app: App) -> String {
    let Some(tab) = app.follow_active_tab() else { return String::new() };
    tab.edits.track();
    let Some(editor) = tab.editor.get() else { return String::new() };
    let text = tab.text();
    let offset = editor.cursor.with(Cursor::offset).min(text.len());
    let line = text.line_of_offset(offset);
    // In letters, not bytes.
    let column = text.slice_to_cow(text.offset_of_line(line)..offset).chars().count();
    fill(app.t(texts::POSITION), &[&(line + 1).to_string(), &(column + 1).to_string()])
}
