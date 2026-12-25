//! The settings, in the order of Code::Blocks. What is changed here is a copy until OK.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use floem::FileDialog;
use floem::prelude::*;
use floem::style::{CursorStyle, Style, TextOverflow};
use floem::text::{OverflowWrap, WordBreak};
use floem::view::IntoChildren;
use rustblock_core::Language;
use rustblock_core::compile::{self, System};
use rustblock_core::settings::{CompilerSettings, Optimisation, Settings, Standard, UiLanguage};
use rustblock_core::toolchain::{Compiler, Family};

use super::icons;
use super::status_bar::language_name;
use super::widgets::{
    Name, box_look, choices, field, over_window, pane_tab, pane_tabs, small_button, text_button,
    tick_box,
};
use crate::app::{App, Section};
use crate::editor::CODE_FONT;
use crate::texts::{self, Text, fill};

/// The tabs of the compiler's page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Flags,
    Other,
    Defines,
    Linker,
    Toolchain,
}

pub fn settings_page(app: App, first: Section) -> impl IntoView {
    let tab = if first == Section::Toolchain { Tab::Toolchain } else { Tab::Flags };
    let tab = RwSignal::new(tab);
    let now = RwSignal::new(if first == Section::Toolchain { Section::Compiler } else { first });
    let sections = [
        (Section::Environment, texts::S_ENVIRONMENT),
        (Section::Editor, texts::S_EDITOR),
        (Section::Compiler, texts::S_COMPILER),
        (Section::Debugger, texts::S_DEBUGGER),
        (Section::Tests, texts::TESTS),
    ];
    let list = sections.map(|(section, text)| {
        Label::new(move || app.t(text))
            .style(move |s| {
                let c = app.colours();
                s.width_full()
                    .height(32.0)
                    .items_center()
                    .padding_horiz(12.0)
                    .border_radius(6.0)
                    .cursor(CursorStyle::Pointer)
                    .hover(|s| s.background(c.hover))
                    .apply_if(now.get() == section, |s| s.background(c.chosen).color(c.primary))
            })
            .on_click(move |_| now.set(section))
    });
    let list = Stack::vertical().children(list).style(move |s| {
        s.width(160.0)
            .height_full()
            .flex_shrink(0.0)
            .gap(2.0)
            .padding(8.0)
            .border_right(1.0)
            .border_color(app.colours().border)
    });
    let page = Stack::new()
        .children(move || {
            vec![match now.get() {
                Section::Environment => environment(app).into_any(),
                Section::Editor => editor(app).into_any(),
                Section::Compiler | Section::Toolchain => compiler(app, tab).into_any(),
                Section::Debugger => debugger(app).into_any(),
                Section::Tests => tests(app).into_any(),
            }]
        })
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let title = Stack::horizontal()
        .children((
            Label::new(move || app.t(texts::SETTINGS)).style(|s| s.font_size(16.0).flex_grow(1.0)),
            small_button(app, icons::CLOSE, texts::CLOSE, move || app.close_overlay()),
        ))
        .style(move |s| {
            s.width_full()
                .flex_shrink(0.0)
                .items_center()
                .padding_horiz(20.0)
                .height(48.0)
                .border_bottom(1.0)
                .border_color(app.colours().border)
        });
    let buttons = Stack::horizontal()
        .children((
            text_button(app, texts::SET_DEFAULTS, false, move || restore(app))
                .style(move |s| s.apply_if(now.get() != Section::Compiler, |s| s.hide())),
            Empty::new().style(|s| s.flex_grow(1.0)),
            text_button(app, texts::OK, true, move || app.accept_settings()),
            text_button(app, texts::CANCEL, false, move || app.close_overlay()),
        ))
        .style(move |s| {
            s.width_full()
                .flex_shrink(0.0)
                .items_center()
                .gap(8.0)
                .padding_horiz(20.0)
                .height(56.0)
                .border_top(1.0)
                .border_color(app.colours().border)
        });
    let middle = Stack::horizontal()
        .children((list, page))
        .style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    let content = Stack::vertical()
        .children((title, middle, buttons))
        .style(move |s| {
            box_look(s, app.colours())
                .width(760.0)
                .max_width(96.pct())
                .height(560.0)
                .max_height(96.pct())
                .keyboard_navigable()
        })
        .on_event_stop(listener::KeyDown, move |cx, press| {
            // A button that has the keyboard takes Enter itself.
            if cx.phase.is_target() && press.key == Key::Named(NamedKey::Enter) {
                app.accept_settings();
            }
        });
    let id = content.id();
    Timer::next_frame(move || id.request_focus());
    over_window(app, content, false)
}

/// Which compiler it is belongs to the computer, not to the options.
fn restore(app: App) {
    app.draft.update(|s| {
        s.compiler =
            CompilerSettings { compiler: s.compiler.compiler.take(), ..CompilerSettings::default() }
    });
}

fn environment(app: App) -> impl IntoView {
    let light = choices(
        app,
        vec![
            (false, Rc::new(move || app.t(texts::DARK)) as Name),
            (true, Rc::new(move || app.t(texts::LIGHT))),
        ],
        move || app.draft.with(|s| s.light),
        move |v| app.draft.update(|s| s.light = v),
    );
    let language = choices(
        app,
        [UiLanguage::Vietnamese, UiLanguage::English]
            .map(|v| (v, Rc::new(move || language_name(v)) as Name))
            .into(),
        move || app.draft.with(|s| s.language),
        move |v| app.draft.update(|s| s.language = v),
    );
    page((row(app, texts::SET_LANGUAGE, language), row(app, texts::SET_THEME, light)))
}

fn editor(app: App) -> impl IntoView {
    let change = move |by: isize| {
        app.draft.update(|s| {
            let (least, most) = Settings::FONT_SIZE.into_inner();
            s.font_size = s.font_size.saturating_add_signed(by).clamp(least, most);
        });
    };
    let size = Stack::horizontal()
        .children((
            small_button(app, icons::MINUS, texts::ZOOM_OUT, move || change(-1)),
            Label::new(move || app.draft.with(|s| s.font_size))
                .style(|s| s.width(24.0).justify_center()),
            small_button(app, icons::PLUS, texts::ZOOM_IN, move || change(1)),
        ))
        .style(|s| s.items_center().gap(4.0));
    let example = Label::new("for (int i = 1; i <= n; i++) cin >> a[i];").style(move |s| {
        code_box(s, app)
            .font_size(app.draft.with(|s| s.font_size) as f32)
            .height(64.0)
            .items_center()
            .text_clip()
    });
    page((row(app, texts::SET_FONT_SIZE, size), example))
}

fn tests(app: App) -> impl IntoView {
    let (least, most) = Settings::TIME_LIMIT_MS.into_inner();
    let range = (f64::from(least) / 1000.0, f64::from(most) / 1000.0);
    let limit = checked(
        app,
        move |s| (f64::from(s.time_limit_ms) / 1000.0).to_string(),
        seconds,
        move |s, ms| s.time_limit_ms = ms,
        range,
    );
    page((row(app, texts::SET_LIMIT, limit),))
}

fn debugger(app: App) -> impl IntoView {
    let options = Stack::vertical().children(move || {
        let chosen = app.draft.with(|s| s.debugger.clone());
        let mut all = vec![option(
            app,
            app.t(texts::SET_COMPILER_DEFAULT).into(),
            String::new(),
            chosen.is_none(),
            move || app.draft.update(|s| s.debugger = None),
        )];
        if let Some(path) = chosen {
            let more = if path.is_file() { "" } else { app.t(texts::NO_DEBUGGER_TITLE) };
            all.push(option(app, shortened(&path), more.into(), true, || {}));
        }
        all
    });
    let list = with_browse(app, options, texts::SET_DEBUGGER, move |path| {
        app.draft.update(|s| s.debugger = Some(path));
    });
    page((row(app, texts::S_DEBUGGER, list), hint(app, texts::SET_DEBUGGER_HINT)))
}

fn compiler(app: App, now: RwSignal<Tab>) -> impl IntoView {
    let title = move |tab: Tab, text: Text| {
        pane_tab(app, move || app.t(text).into(), move || now.get() == tab, move || now.set(tab))
    };
    let tabs = pane_tabs(
        app,
        Stack::horizontal().children((
            title(Tab::Flags, texts::FLAGS),
            title(Tab::Other, texts::OTHER_OPTIONS),
            title(Tab::Defines, texts::DEFINES),
            title(Tab::Linker, texts::LINKER),
            title(Tab::Toolchain, texts::TOOLCHAIN),
        )),
    );
    let content = Stack::new()
        .children(move || {
            vec![match now.get() {
                Tab::Flags => flags(app).into_any(),
                Tab::Other => page((
                    Label::new(move || app.t(texts::SET_OTHER)),
                    options(app, "-march=native", |s| &s.extra, |s| &mut s.extra),
                    hint(app, texts::SET_OTHER_HINT),
                ))
                .into_any(),
                Tab::Defines => page((
                    Label::new(move || app.t(texts::DEFINES)),
                    options(app, "LOCAL DEBUG=1", |s| &s.defines, |s| &mut s.defines),
                    hint(app, texts::SET_DEFINES_HINT),
                ))
                .into_any(),
                Tab::Linker => linker(app).into_any(),
                Tab::Toolchain => page((compiler_list(app),)).into_any(),
            }]
        })
        .style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    let command = Stack::vertical()
        .children((
            Label::new(move || app.t(texts::SET_COMMAND))
                .style(move |s| s.color(app.colours().muted)),
            command(app),
        ))
        .style(move |s| {
            s.width_full()
                .flex_shrink(0.0)
                .gap(8.0)
                .padding_horiz(20.0)
                .padding_vert(12.0)
                .border_top(1.0)
                .border_color(app.colours().border)
        });
    Stack::vertical().children((tabs, content, command)).style(|s| s.size_full())
}

fn flags(app: App) -> impl IntoView {
    let group = move |text: Text| {
        Label::new(move || app.t(text)).style(move |s| {
            s.height(28.0).items_center().margin_top(4.0).color(app.colours().muted)
        })
    };
    let standard = |v: Standard| {
        // Another choice takes this one back, so a click on it does nothing.
        tick(
            app,
            move || fill(app.t(texts::F_FOLLOW), &[v.name(), v.flag()]),
            move |s| s.standard == v,
            move |s, _| s.standard = v,
        )
    };
    let optimisation = |v: Optimisation| {
        let text = match v {
            Optimisation::O0 => texts::F_O0,
            Optimisation::O1 => texts::F_O1,
            Optimisation::O2 => texts::F_O2,
            Optimisation::O3 => texts::F_O3,
            Optimisation::Ofast => texts::F_OFAST,
        };
        tick(
            app,
            move || app.t(text).into(),
            move |s| s.optimisation == v,
            move |s, _| s.optimisation = v,
        )
    };
    page((
        group(texts::F_STANDARD),
        Stack::vertical().children(Standard::ALL.map(standard)),
        group(texts::F_WARNINGS),
        Stack::vertical().children((
            tick(app, move || app.t(texts::F_WALL).into(), |s| s.wall, |s, on| s.wall = on),
            tick(app, move || app.t(texts::F_WEXTRA).into(), |s| s.wextra, |s, on| s.wextra = on),
            tick(
                app,
                move || app.t(texts::F_WSHADOW).into(),
                |s| s.wshadow,
                |s, on| s.wshadow = on,
            ),
        )),
        group(texts::F_OPTIMISATION),
        Stack::vertical().children(Optimisation::ALL.map(optimisation)),
    ))
    .style(|s| s.padding_vert(0.0))
}

fn tick(
    app: App,
    text: impl Fn() -> String + 'static,
    on: impl Fn(&CompilerSettings) -> bool + Copy + 'static,
    change: impl Fn(&mut CompilerSettings, bool) + 'static,
) -> impl IntoView {
    let on = move || app.draft.with(|s| on(&s.compiler));
    tick_box(app, text, on, move |on| app.draft.update(|s| change(&mut s.compiler, on)))
}

fn linker(app: App) -> impl IntoView {
    let (least, most) = CompilerSettings::STACK_MB.into_inner();
    let stack = checked(
        app,
        |s| s.compiler.stack_mb.to_string(),
        |text| {
            let mb = text.trim().parse().ok()?;
            CompilerSettings::STACK_MB.contains(&mb).then_some(mb)
        },
        |s, mb| s.compiler.stack_mb = mb,
        (least, most),
    );
    page((
        row(app, texts::SET_STACK, stack),
        row(app, texts::SET_LINKER, options(app, "-static", |s| &s.linker, |s| &mut s.linker)),
    ))
}

/// A page of the dialog, which scrolls when the window is small.
fn page<M>(content: impl IntoChildren<M> + 'static) -> Scroll {
    let content = Stack::vertical()
        .children(content)
        .style(|s| s.width_full().padding_horiz(20.0).padding_vert(12.0).gap(8.0));
    Scroll::new(content).style(|s| s.size_full())
}

fn hint(app: App, text: Text) -> impl IntoView {
    Label::new(move || app.t(text))
        .style(move |s| s.color(app.colours().muted).max_width_full().text_wrap())
}

/// A field for a number. While it is unfinished or out of range, the number from before counts.
fn checked<T: PartialEq + Copy + 'static, N: std::fmt::Display>(
    app: App,
    show: impl Fn(&Settings) -> String + 'static,
    read: impl Fn(&str) -> Option<T> + Copy + 'static,
    change: impl Fn(&mut Settings, T) + Copy + 'static,
    (least, most): (N, N),
) -> impl IntoView {
    let first = app.draft.with_untracked(&show);
    let old = read(&first);
    let text = RwSignal::new(first);
    // Not the last good one: on the way from 128 to nothing, that is 1.
    let value = move |text: &str| read(text).or(old);
    // Follows the settings when they are put back to the defaults.
    Effect::new(move |_| {
        let new = app.draft.with(&show);
        if value(&text.get_untracked()) != read(&new) {
            text.set(new);
        }
    });
    Effect::new(move |before: Option<()>| {
        let value = value(&text.get());
        if let (Some(()), Some(value)) = (before, value) {
            app.draft.update(|s| change(s, value));
        }
    });
    let (least, most) = (least.to_string(), most.to_string());
    Stack::horizontal()
        .children((
            field(app, TextInput::new(text)).style(|s| s.width(80.0)),
            Label::new(move || fill(app.t(texts::SET_RANGE), &[&least, &most])).style(move |s| {
                let c = app.colours();
                let good = text.with(|text| read(text).is_some());
                s.color(if good { c.muted } else { c.danger })
            }),
        ))
        .style(|s| s.items_center().gap(12.0))
}

/// A field for options of the compiler.
fn options(
    app: App,
    example: &'static str,
    get: fn(&CompilerSettings) -> &String,
    change: fn(&mut CompilerSettings) -> &mut String,
) -> impl IntoView {
    let text = RwSignal::new(app.draft.with_untracked(|s| get(&s.compiler).clone()));
    Effect::new(move |_| {
        let new = app.draft.with(|s| get(&s.compiler).clone());
        if text.get_untracked() != new {
            text.set(new);
        }
    });
    Effect::new(move |_| {
        let new = text.get();
        if app.draft.with_untracked(|s| *get(&s.compiler) != new) {
            app.draft.update(|s| *change(&mut s.compiler) = new);
        }
    });
    field(app, TextInput::new(text).placeholder(example))
        .style(|s| s.width_full().font_family(CODE_FONT.to_string()))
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

/// One of the programs to choose from.
fn option(
    app: App,
    name: String,
    more: String,
    on: bool,
    choose: impl Fn() + 'static,
) -> Box<dyn View> {
    let view = Stack::horizontal()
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
                .apply_if(on, |s| s.background(c.chosen).color(c.primary))
        })
        .on_click(move |_| choose());
    view.into_any()
}

/// The options, and a button for a program that is not among them.
fn with_browse(
    app: App,
    options: Stack,
    title: Text,
    choose: impl Fn(PathBuf) + Copy + 'static,
) -> impl IntoView {
    let browse = text_button(app, texts::SET_COMPILER_OTHER, false, move || {
        FileDialog::new().title(app.t(title)).open(move |chosen| {
            if let Some(path) = chosen.and_then(|file| file.paths().first().cloned()) {
                choose(path);
            }
        });
    });
    Stack::vertical()
        .children((options.style(|s| s.width_full()), browse))
        .style(|s| s.width_full().gap(4.0).items_start())
}

/// The compilers on this computer, the automatic choice first.
fn compiler_list(app: App) -> impl IntoView {
    let options = Stack::vertical().children(move || {
        let tools = app.tools.get().unwrap_or_default();
        let chosen = app.draft.with(|s| s.compiler.compiler.clone());
        let line = |path: Option<PathBuf>, name: String, more: String| {
            let on = chosen == path;
            option(app, name, more, on, move || {
                app.draft.update(|s| s.compiler.compiler.clone_from(&path));
            })
        };
        let automatic = tools.compilers.first().map(|c| c.version.clone()).unwrap_or_default();
        let mut all = vec![line(None, app.t(texts::SET_COMPILER_DEFAULT).into(), automatic)];
        for compiler in &tools.compilers {
            let name = shortened(&compiler.path);
            all.push(line(Some(compiler.path.clone()), name, compiler.version.clone()));
        }
        let known = tools.compilers.iter().any(|c| Some(&c.path) == chosen.as_ref());
        if let Some(path) = chosen.clone().filter(|_| !known) {
            // It is only tried once the settings are accepted.
            let found = tools.compiler.as_ref().filter(|c| c.path == path);
            let more = found.map(|c| c.version.clone()).unwrap_or_default();
            all.push(line(Some(path.clone()), shortened(&path), more));
        }
        all
    });
    with_browse(app, options, texts::SET_COMPILER, move |path| {
        app.draft.update(|s| s.compiler.compiler = Some(path));
    })
}

fn code_box(s: Style, app: App) -> Style {
    let c = app.colours();
    s.width_full()
        .font_family(CODE_FONT.to_string())
        .padding(8.0)
        .border_radius(6.0)
        .background(c.background)
        .border(1.0)
        .border_color(c.border)
}

/// The compiler that the draft asks for.
fn drafted(app: App) -> Compiler {
    let tools = app.tools.get().unwrap_or_default();
    let chosen = app.draft.with(|s| s.compiler.compiler.clone());
    let family = if cfg!(target_os = "macos") { Family::Clang } else { Family::Gcc };
    let unknown = |path| Compiler { path, family, major: 0, version: String::new() };
    match chosen {
        Some(path) => {
            let mut known = tools.compiler.into_iter().chain(tools.compilers);
            known.find(|c| c.path == path).unwrap_or_else(|| unknown(path))
        }
        None => tools.compilers.into_iter().next().unwrap_or_else(|| unknown("g++".into())),
    }
}

/// The command for the open file, with the settings as they are now.
fn command(app: App) -> impl IntoView {
    let text = move || {
        let compiler = drafted(app);
        let source = app.follow_active_tab().and_then(|tab| tab.path.get());
        let source = source.filter(|path| Language::of(path) == Language::Cpp);
        let source = source.as_deref().and_then(Path::file_name).unwrap_or("bai1.cpp".as_ref());
        let output = if cfg!(windows) { "program.exe" } else { "program" };
        let headers = app.folders().cache.join("include");
        let arguments = app.draft.with(|s| {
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
        code_box(s, app)
            .font_size(12.0)
            .line_height(1.5)
            .text_overflow(TextOverflow::Wrap {
                // A path can be longer than the line.
                overflow_wrap: OverflowWrap::Anywhere,
                word_break: WordBreak::Normal,
            })
            .selectable(true)
    })
}
