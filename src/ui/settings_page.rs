//! The settings. Everything takes effect at once, and the compile command shows what it does.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use floem::FileDialog;
use floem::prelude::*;
use floem::style::{CursorStyle, TextOverflow};
use floem::text::{OverflowWrap, WordBreak};
use rustblock_core::Language;
use rustblock_core::compile::{self, System};
use rustblock_core::settings::{CompilerSettings, Optimisation, Settings, Standard, UiLanguage};
use rustblock_core::toolchain::{Compiler, Family};

use super::icons;
use super::status_bar::language_name;
use super::widgets::{
    Name, box_look, choices, field, over_window, small_button, text_button, tick_box,
};
use crate::app::App;
use crate::editor::CODE_FONT;
use crate::texts::{self, Text};

pub fn settings_page(app: App) -> impl IntoView {
    let compiler = move |change: Box<dyn Fn(&mut CompilerSettings)>| {
        app.change_settings(|s| change(&mut s.compiler))
    };

    let standard = choices(
        app,
        Standard::ALL.map(|v| (v, Rc::new(move || v.name()) as Name)).into(),
        move || app.settings.with(|s| s.compiler.standard),
        move |v| compiler(Box::new(move |c| c.standard = v)),
    );
    let optimisation = choices(
        app,
        Optimisation::ALL.map(|v| (v, Rc::new(move || v.flag()) as Name)).into(),
        move || app.settings.with(|s| s.compiler.optimisation),
        move |v| compiler(Box::new(move |c| c.optimisation = v)),
    );
    let warnings = Stack::horizontal()
        .children((
            tick_box(
                app,
                || "-Wall",
                move || app.settings.with(|s| s.compiler.wall),
                move |v| {
                    compiler(Box::new(move |c| c.wall = v));
                },
            ),
            tick_box(
                app,
                || "-Wextra",
                move || app.settings.with(|s| s.compiler.wextra),
                move |v| {
                    compiler(Box::new(move |c| c.wextra = v));
                },
            ),
            tick_box(
                app,
                || "-Wshadow",
                move || app.settings.with(|s| s.compiler.wshadow),
                move |v| {
                    compiler(Box::new(move |c| c.wshadow = v));
                },
            ),
        ))
        .style(|s| s.gap(16.0));

    // The fields follow the settings when they are put back to the defaults.
    let stack = RwSignal::new(String::new());
    let extra = RwSignal::new(String::new());
    Effect::new(move |_| {
        let (mb, options) = app.settings.with(|s| (s.compiler.stack_mb, s.compiler.extra.clone()));
        if stack.get_untracked().trim().parse() != Ok(mb) {
            stack.set(mb.to_string());
        }
        if extra.get_untracked() != options {
            extra.set(options);
        }
    });
    Effect::new(move |_| {
        if let Ok(mb) = stack.get().trim().parse::<u32>()
            && CompilerSettings::STACK_MB.contains(&mb)
        {
            compiler(Box::new(move |c| c.stack_mb = mb));
        }
    });
    Effect::new(move |_| {
        let options = extra.get();
        compiler(Box::new(move |c| c.extra.clone_from(&options)));
    });

    let limit = RwSignal::new(String::new());
    Effect::new(move |_| {
        let ms = app.settings.with(|s| s.time_limit_ms);
        if seconds(&limit.get_untracked()) != Some(ms) {
            limit.set((f64::from(ms) / 1000.0).to_string());
        }
    });
    Effect::new(move |_| {
        if let Some(ms) = seconds(&limit.get()) {
            app.change_settings(|s| s.time_limit_ms = ms);
        }
    });

    let restore = text_button(app, texts::SET_DEFAULTS, false, move || {
        // Which compiler it is belongs to the computer, not to the options.
        compiler(Box::new(|c| {
            *c = CompilerSettings { compiler: c.compiler.take(), ..CompilerSettings::default() }
        }));
        app.change_settings(|s| s.time_limit_ms = Settings::default().time_limit_ms);
    });
    let section = move |text: Text| {
        Label::new(move || app.t(text)).style(|s| s.font_size(15.0).flex_grow(1.0))
    };
    let cpp = Stack::vertical().children((
        Stack::horizontal()
            .children((section(texts::SET_CPP), restore))
            .style(|s| s.width_full().items_center()),
        row(app, texts::SET_STANDARD, standard),
        row(app, texts::SET_OPTIMISATION, optimisation),
        row(app, texts::SET_WARNINGS, warnings),
        row(app, texts::SET_STACK, field(app, TextInput::new(stack)).style(|s| s.width(80.0))),
        row(app, texts::SET_LIMIT, field(app, TextInput::new(limit)).style(|s| s.width(80.0))),
        row(
            app,
            texts::SET_EXTRA,
            field(app, TextInput::new(extra).placeholder("-DLOCAL")).style(|s| s.width(320.0)),
        ),
        row(app, texts::SET_COMPILER, compiler_list(app)),
        row(app, texts::SET_COMMAND, command(app)),
    ));

    let light = choices(
        app,
        vec![
            (false, Rc::new(move || app.t(texts::DARK)) as Name),
            (true, Rc::new(move || app.t(texts::LIGHT))),
        ],
        move || app.settings.with(|s| s.light),
        move |v| app.change_settings(|s| s.light = v),
    );
    let language = choices(
        app,
        [UiLanguage::Vietnamese, UiLanguage::English]
            .map(|v| (v, Rc::new(move || language_name(v)) as Name))
            .into(),
        move || app.settings.with(|s| s.language),
        move |v| app.change_settings(|s| s.language = v),
    );
    let font_size = Stack::horizontal()
        .children((
            small_button(app, icons::MINUS, texts::ZOOM_OUT, move || app.zoom(-1)),
            Label::new(move || app.settings.with(|s| s.font_size))
                .style(|s| s.width(24.0).justify_center()),
            small_button(app, icons::PLUS, texts::ZOOM_IN, move || app.zoom(1)),
        ))
        .style(|s| s.items_center().gap(4.0));
    let look = Stack::vertical().children((
        section(texts::SET_LOOK).style(|s| s.height(28.0).items_center().flex_grow(0.0)),
        row(app, texts::SET_LANGUAGE, language),
        row(app, texts::SET_THEME, light),
        row(app, texts::SET_FONT_SIZE, font_size),
    ));

    let title = Stack::horizontal()
        .children((
            Label::new(move || app.t(texts::SETTINGS)).style(|s| s.font_size(20.0).flex_grow(1.0)),
            small_button(app, icons::CLOSE, texts::CLOSE, move || app.close_overlay()),
        ))
        .style(|s| s.width_full().items_center());
    let group = |s: floem::style::Style| s.width_full().gap(8.0);
    let body = Stack::vertical()
        .children((cpp.style(group), look.style(group)))
        .style(|s| s.width_full().gap(32.0).padding_right(12.0));
    let content = Stack::vertical()
        .children((
            title,
            Scroll::new(body).style(|s| s.width_full().min_height(0.0).flex_shrink(1.0)),
        ))
        .style(move |s| {
            box_look(s, app.colours())
                .width(680.0)
                .max_height(90.pct())
                .padding(24.0)
                .gap(24.0)
                .keyboard_navigable()
        });
    let id = content.id();
    Timer::next_frame(move || id.request_focus());
    over_window(app, content, false)
}

/// `1.5` or `1,5` seconds in milliseconds, if a test may take that long.
fn seconds(text: &str) -> Option<u32> {
    let ms = (text.trim().replace(',', ".").parse::<f64>().ok()? * 1000.0).round() as u32;
    Settings::TIME_LIMIT_MS.contains(&ms).then_some(ms)
}

fn row(app: App, text: Text, value: impl IntoView + 'static) -> impl IntoView {
    let name = Label::new(move || app.t(text)).style(move |s| {
        s.width(152.0).flex_shrink(0.0).height(32.0).items_center().color(app.colours().muted)
    });
    let value = Stack::new()
        .children(value)
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).min_height(32.0).items_center());
    Stack::horizontal().children((name, value)).style(|s| s.width_full().items_start().gap(16.0))
}

/// A long path without its middle. The drive and the last folders tell compilers apart.
fn shortened(path: &Path) -> String {
    const START: usize = 12;
    const END: usize = 30;
    let text = path.display().to_string();
    let count = text.chars().count();
    if count <= START + END {
        return text;
    }
    let start: String = text.chars().take(START).collect();
    let end: String = text.chars().skip(count - END).collect();
    format!("{start}…{end}")
}

/// The compilers on this computer, the automatic choice first.
fn compiler_list(app: App) -> impl IntoView {
    let option = move |path: Option<PathBuf>, name: String, more: String| {
        let value = path.clone();
        let on = move || app.settings.with(|s| s.compiler.compiler == path);
        Stack::horizontal()
            .children((
                Label::new(name).style(|s| s.flex_shrink(0.0)),
                Label::new(more).style(move |s| {
                    s.color(app.colours().muted)
                        .font_size(12.0)
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .min_width(0.0)
                        .text_ellipsis()
                }),
            ))
            .style(move |s| {
                let c = app.colours();
                s.width_full()
                    .height(32.0)
                    .items_center()
                    .gap(8.0)
                    .padding_horiz(8.0)
                    .border_radius(6.0)
                    .cursor(CursorStyle::Pointer)
                    .hover(|s| s.background(c.hover))
                    .apply_if(on(), |s| s.background(c.chosen).color(c.primary))
            })
            .on_click(move |_| app.change_settings(|s| s.compiler.compiler.clone_from(&value)))
    };
    let options = Stack::vertical().children(move || {
        let tools = app.tools.get().unwrap_or_default();
        let chosen = app.settings.with(|s| s.compiler.compiler.clone());
        let automatic = tools.compilers.first().map(|c| c.version.clone()).unwrap_or_default();
        let mut all = vec![option(None, app.t(texts::SET_COMPILER_DEFAULT).into(), automatic)];
        let known = tools.compilers.iter().any(|c| Some(&c.path) == chosen.as_ref());
        for compiler in tools.compilers {
            all.push(option(
                Some(compiler.path.clone()),
                shortened(&compiler.path),
                compiler.version,
            ));
        }
        if let Some(path) = chosen.filter(|_| !known) {
            let found = tools.compiler.filter(|c| c.path == path);
            let more = found.map_or_else(|| app.t(texts::NO_COMPILER_TITLE).into(), |c| c.version);
            all.push(option(Some(path.clone()), shortened(&path), more));
        }
        all
    });
    let browse = text_button(app, texts::SET_COMPILER_OTHER, false, move || {
        FileDialog::new().title(app.t(texts::SET_COMPILER)).open(move |chosen| {
            if let Some(path) = chosen.and_then(|file| file.paths().first().cloned()) {
                app.change_settings(|s| s.compiler.compiler = Some(path));
            }
        });
    });
    Stack::vertical()
        .children((options.style(|s| s.width_full()), browse))
        .style(|s| s.width_full().gap(4.0).items_start())
}

/// The command for the open file, with the settings as they are now.
fn command(app: App) -> impl IntoView {
    let text = move || {
        let compiler =
            app.tools.get().and_then(|tools| tools.compiler).unwrap_or_else(|| Compiler {
                path: "g++".into(),
                family: if cfg!(target_os = "macos") { Family::Clang } else { Family::Gcc },
                major: 0,
                version: String::new(),
            });
        let source = app.follow_active_tab().and_then(|tab| tab.path.get());
        let source = source.filter(|path| Language::of(path) == Language::Cpp);
        let source = source.as_deref().and_then(Path::file_name).unwrap_or("bai1.cpp".as_ref());
        let output = if cfg!(windows) { "program.exe" } else { "program" };
        let headers = app.folders().cache.join("include");
        let arguments = app.settings.with(|s| {
            compile::arguments(
                &s.compiler,
                &compiler,
                System::CURRENT,
                &headers,
                Path::new(source),
                Path::new(output),
            )
        });
        compile::display(&compiler.path, &arguments)
    };
    Label::new(text).style(move |s| {
        let c = app.colours();
        s.width_full()
            .font_family(CODE_FONT)
            .font_size(12.0)
            .line_height(1.5)
            .text_overflow(TextOverflow::Wrap {
                // A path can be longer than the line.
                overflow_wrap: OverflowWrap::Anywhere,
                word_break: WordBreak::Normal,
            })
            .padding(8.0)
            .border_radius(6.0)
            .background(c.background)
            .border(1.0)
            .border_color(c.border)
            .selectable(true)
    })
}
