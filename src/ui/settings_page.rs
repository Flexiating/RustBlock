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
use rustblock_core::complete::Completion;
use rustblock_core::settings::{CompilerSettings, Optimisation, Settings, Standard, UiLanguage};
use rustblock_core::toolchain::{Compiler, Family};

use super::drop_down::{Item, Owner, opens};
use super::snippets_page::{self, What};
use super::status_bar::language_name;
use super::widgets::{
    Name, box_look, choices, field, icon, over_window, pane_tab, pane_tabs, small_button,
    text_button, tick_row,
};
use super::{LOGO_SMALL, icons};
use crate::app::{App, Section};
use crate::editor::CODE_FONT;
use crate::jobs::compiler_name;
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

/// The tabs of the editor's page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    General,
    Completion,
    Code,
    Abbreviations,
}

pub fn settings_page(app: App, first: Section) -> impl IntoView {
    let tab = if first == Section::Toolchain { Tab::Toolchain } else { Tab::Flags };
    let tab = RwSignal::new(tab);
    let now = RwSignal::new(match first {
        Section::Toolchain => Section::Compiler,
        Section::Templates => Section::Editor,
        _ => first,
    });
    // In the order and the look of Code::Blocks.
    let sections = [
        (Section::Compiler, texts::S_COMPILER, icons::SETTINGS),
        (Section::Editor, texts::S_EDITOR, icons::CODE),
        (Section::Debugger, texts::S_DEBUGGER, icons::BUG),
        (Section::Tests, texts::TESTS, icons::TESTS),
        (Section::Environment, texts::S_ENVIRONMENT, icons::MONITOR),
    ];
    let part = RwSignal::new(if first == Section::Templates { Part::Code } else { Part::General });
    let list = sections.map(|(section, text, svg)| {
        let on = move || now.get() == section;
        let mark = icon(svg, 26.0).style(move |s| {
            let c = app.colours();
            s.color(if on() { c.primary } else { c.muted })
        });
        Stack::vertical()
            .children((mark, Label::new(move || app.t(text))))
            .style(move |s| {
                let c = app.colours();
                s.width_full()
                    .items_center()
                    .gap(6.0)
                    .padding_vert(12.0)
                    .cursor(CursorStyle::Pointer)
                    .hover(|s| s.background(c.hover))
                    .apply_if(on(), |s| s.background(c.chosen))
            })
            .on_click(move |_| now.set(section))
    });
    let list =
        Scroll::new(Stack::vertical().children(list).style(|s| s.width_full())).style(move |s| {
            let c = app.colours();
            s.width(116.0)
                .height_full()
                .flex_shrink(0.0)
                .background(c.background)
                .border_right(1.0)
                .border_color(c.border)
        });
    let page = Stack::new()
        .children(move || {
            vec![match now.get() {
                Section::Environment => environment(app).into_any(),
                Section::Editor | Section::Templates => editor(app, part).into_any(),
                Section::Compiler | Section::Toolchain => compiler(app, tab).into_any(),
                Section::Debugger => debugger(app).into_any(),
                Section::Tests => tests(app).into_any(),
            }]
        })
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    let name = move || {
        app.t(match now.get() {
            Section::Compiler | Section::Toolchain => texts::T_COMPILER,
            Section::Editor | Section::Templates => texts::T_EDITOR,
            Section::Debugger => texts::T_DEBUGGER,
            Section::Tests => texts::TESTS,
            Section::Environment => texts::T_ENVIRONMENT,
        })
    };
    let title = Stack::horizontal()
        .children((
            Svg::new(LOGO_SMALL)
                .style(move |s| s.size(16.0, 15.0).flex_shrink(0.0).color(app.colours().logo)),
            Label::new(name).style(|s| s.flex_grow(1.0)),
            small_button(app, icons::CLOSE, texts::CLOSE, move || app.close_overlay()),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(34.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(8.0)
                .padding_left(12.0)
                .padding_right(6.0)
                .background(c.bar)
                .border_bottom(1.0)
                .border_color(c.border)
        });
    let wide = |s: Style| s.height(30.0).min_width(84.0);
    let buttons = Stack::horizontal()
        .children((
            text_button(app, texts::OK, true, move || app.accept_settings()).style(wide),
            text_button(app, texts::S_CANCEL, false, move || app.close_overlay()).style(wide),
        ))
        .style(move |s| {
            s.width_full()
                .height(50.0)
                .flex_shrink(0.0)
                .items_center()
                .justify_end()
                .gap(8.0)
                .padding_horiz(16.0)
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
                .background(app.colours().sidebar)
                .border_radius(6.0)
                .width(820.0)
                .max_width(96.pct())
                .height(704.0)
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

fn editor(app: App, now: RwSignal<Part>) -> impl IntoView {
    let titles = [
        (Part::General, texts::GENERAL_SETTINGS),
        (Part::Completion, texts::CODE_COMPLETION),
        (Part::Code, texts::DEFAULT_CODE),
        (Part::Abbreviations, texts::ABBREVIATIONS),
    ];
    let titles = titles.map(|(part, text)| {
        let is_it = move || now.get() == part;
        pane_tab(app, move || app.t(text).into(), is_it, move || now.set(part))
    });
    let shown = Stack::new()
        .children(move || {
            vec![match now.get() {
                Part::General => general(app).into_any(),
                Part::Completion => completion(app).into_any(),
                Part::Code => snippets_page::snippets_page(app, What::Templates).into_any(),
                Part::Abbreviations => {
                    snippets_page::snippets_page(app, What::Abbreviations).into_any()
                }
            }]
        })
        .style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    Stack::vertical()
        .children((pane_tabs(app, Stack::horizontal().children(titles)), shown))
        .style(|s| s.size_full())
}

fn general(app: App) -> impl IntoView {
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
    let indent = Stack::vertical().children((
        help(
            app,
            (texts::E_AUTO_INDENT, texts::H_AUTO_INDENT),
            |s| s.typing.auto_indent,
            |s, on| s.typing.auto_indent = on,
        ),
        help(
            app,
            (texts::E_SMART_INDENT, texts::H_SMART_INDENT),
            |s| s.typing.smart_indent,
            |s, on| s.typing.smart_indent = on,
        ),
        help(
            app,
            (texts::E_BRACE, texts::H_BRACE),
            |s| s.typing.brace_completion,
            |s, on| s.typing.brace_completion = on,
        ),
        help(
            app,
            (texts::E_BACKSPACE, texts::H_BACKSPACE),
            |s| s.typing.backspace_unindents,
            |s, on| s.typing.backspace_unindents = on,
        ),
        help(
            app,
            (texts::E_SELECTION, texts::H_SELECTION),
            |s| s.typing.selection_completion,
            |s, on| s.typing.selection_completion = on,
        ),
    ));
    page((row(app, texts::SET_FONT_SIZE, size), example, group(app, texts::INDENT_OPTIONS, indent)))
}

fn completion(app: App) -> impl IntoView {
    let letters = move |by: isize| {
        app.draft.update(|s| {
            let (least, most) = Completion::LETTERS.into_inner();
            let letters = &mut s.completion.letters;
            *letters = letters.saturating_add_signed(by).clamp(least, most);
        });
    };
    let letters = Stack::horizontal()
        .children((
            Label::new(move || app.t(texts::E_LETTERS)).style(|s| s.width(290.0)),
            small_button(app, icons::MINUS, texts::LESS, move || letters(-1)),
            Label::new(move || app.draft.with(|s| s.completion.letters))
                .style(|s| s.width(24.0).justify_center()),
            small_button(app, icons::PLUS, texts::MORE, move || letters(1)),
        ))
        .style(|s| s.items_center().gap(4.0).height(28.0));
    page((Stack::vertical().children((
        help(
            app,
            (texts::E_COMPLETION, texts::H_COMPLETION),
            |s| s.completion.on,
            |s, on| s.completion.on = on,
        ),
        help(
            app,
            (texts::E_CASE, texts::H_CASE),
            |s| s.completion.case_sensitive,
            |s, on| s.completion.case_sensitive = on,
        ),
        letters,
    )),))
}

/// One of the things that the editor does by itself: its name in Code::Blocks, and what it means.
fn help(
    app: App,
    (name, meaning): (Text, Text),
    on: impl Fn(&Settings) -> bool + Copy + 'static,
    change: impl Fn(&mut Settings, bool) + 'static,
) -> impl IntoView {
    let meaning = Label::new(move || app.t(meaning)).style(move |s| s.color(app.colours().muted));
    let text = Stack::horizontal()
        .children((Label::new(move || app.t(name)).style(|s| s.width(190.0)), meaning))
        .style(|s| s.items_center().gap(8.0));
    let on = move || app.draft.with(on);
    tick_row(app, text, on, move |on| app.draft.update(|s| change(s, on)))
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
    // The first of the outer tabs has tabs of its own.
    let has_flags = move || matches!(now.get(), Tab::Flags | Tab::Other | Tab::Defines);
    let flag_tab = pane_tab(
        app,
        move || app.t(texts::T_COMPILER).into(),
        has_flags,
        move || {
            if !Effect::untrack(has_flags) {
                now.set(Tab::Flags);
            }
        },
    );
    let outer = pane_tabs(
        app,
        Stack::horizontal().children((
            flag_tab,
            title(Tab::Linker, texts::LINKER),
            title(Tab::Toolchain, texts::TOOLCHAIN),
        )),
    );
    let inner = Stack::new()
        .children(pane_tabs(
            app,
            Stack::horizontal().children((
                title(Tab::Flags, texts::FLAGS),
                title(Tab::Other, texts::OTHER_OPTIONS),
                title(Tab::Defines, texts::DEFINES),
            )),
        ))
        .style(move |s| {
            s.width_full()
                .flex_shrink(0.0)
                .padding_horiz(8.0)
                .padding_top(8.0)
                .apply_if(!has_flags(), |s| s.hide())
        });
    let content = Stack::new()
        .children(move || {
            vec![match now.get() {
                Tab::Flags => flags(app).into_any(),
                Tab::Other => page((
                    options(app, "-march=native", |s| &s.extra, |s| &mut s.extra),
                    hint(app, texts::SET_OTHER_HINT),
                ))
                .into_any(),
                Tab::Defines => page((
                    options(app, "LOCAL DEBUG=1", |s| &s.defines, |s| &mut s.defines),
                    hint(app, texts::SET_DEFINES_HINT),
                ))
                .into_any(),
                Tab::Linker => linker(app).into_any(),
                Tab::Toolchain => page((compiler_list(app),)).into_any(),
            }]
        })
        .style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    let tabs = Stack::vertical().children((outer, inner, content)).style(move |s| {
        let c = app.colours();
        s.width_full()
            .flex_grow(1.0)
            .flex_basis(0.0)
            .min_height(0.0)
            .background(c.background)
            .border(1.0)
            .border_color(c.border)
    });
    let selected = Stack::horizontal()
        .children((
            Label::new(move || app.t(texts::SELECTED_COMPILER)).style(|s| s.flex_shrink(0.0)),
            selected_compiler(app),
            text_button(app, texts::SET_DEFAULTS, false, move || restore(app)),
        ))
        .style(|s| s.width_full().flex_shrink(0.0).items_center().gap(8.0));
    Stack::vertical()
        .children((
            Label::new(move || app.t(texts::GLOBAL_COMPILER)).style(|s| s.font_size(16.0)),
            selected,
            tabs,
            command(app),
        ))
        .style(|s| s.size_full().padding_vert(14.0).padding_horiz(16.0).gap(10.0))
}

/// The compiler in one line, which opens the others.
fn selected_compiler(app: App) -> impl IntoView {
    const WIDTH: f64 = 300.0;
    let name = Label::new(move || match app.draft.with(|s| s.compiler.compiler.clone()) {
        Some(path) => shortened(&path),
        None => {
            let version = app.tools.get().unwrap_or_default().compilers.into_iter().next();
            automatic(app, version)
        }
    });
    let view = Stack::horizontal()
        .children((
            name.style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).text_ellipsis()),
            icon(icons::CHEVRON_DOWN, 14.0).style(move |s| s.color(app.colours().muted)),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width(WIDTH)
                .height(28.0)
                .min_width(0.0)
                .items_center()
                .gap(8.0)
                .padding_horiz(8.0)
                .background(c.background)
                .border(1.0)
                .border_radius(6.0)
                .border_color(c.border)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.border_color(c.muted))
        });
    opens(app, view, Owner::Compiler, WIDTH, move || {
        let compilers = app.tools.get().unwrap_or_default().compilers;
        let chosen = app.draft.with(|s| s.compiler.compiler.clone());
        let first = automatic(app, compilers.first().cloned());
        let mut items = vec![Item::choice(first, chosen.is_none(), move || {
            app.draft.update(|s| s.compiler.compiler = None);
        })];
        items.extend(compilers.into_iter().map(|compiler| {
            let path = compiler.path;
            Item::choice(shortened(&path), chosen.as_ref() == Some(&path), move || {
                app.draft.update(|s| s.compiler.compiler = Some(path.clone()));
            })
        }));
        items
    })
}

fn automatic(app: App, compiler: Option<Compiler>) -> String {
    let name = app.t(texts::SET_COMPILER_DEFAULT);
    match compiler {
        Some(compiler) => {
            format!(
                "{} {} ({})",
                compiler_name(compiler.family),
                compiler.major,
                name.to_lowercase()
            )
        }
        None => name.into(),
    }
}

fn flags(app: App) -> impl IntoView {
    let standard = |v: Standard| {
        // Another choice takes this one back, so a click on it does nothing.
        tick(
            app,
            move || fill(app.t(texts::F_FOLLOW), &[v.name()]),
            v.flag(),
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
        let name = move || app.t(text).into();
        tick(app, name, v.flag(), move |s| s.optimisation == v, move |s, _| s.optimisation = v)
    };
    let warnings = Stack::vertical().children((
        tick(app, move || app.t(texts::F_WALL).into(), "-Wall", |s| s.wall, |s, on| s.wall = on),
        tick(
            app,
            move || app.t(texts::F_WEXTRA).into(),
            "-Wextra",
            |s| s.wextra,
            |s, on| s.wextra = on,
        ),
        tick(
            app,
            move || app.t(texts::F_WSHADOW).into(),
            "-Wshadow",
            |s| s.wshadow,
            |s, on| s.wshadow = on,
        ),
    ));
    let all = Stack::vertical().children((
        group(app, texts::F_GENERAL, Stack::vertical().children(Standard::ALL.map(standard))),
        group(app, texts::F_WARNINGS, warnings),
        group(
            app,
            texts::F_OPTIMISATION,
            Stack::vertical().children(Optimisation::ALL.map(optimisation)),
        ),
    ));
    Scroll::new(all.style(|s| s.width_full().padding_horiz(8.0))).style(|s| s.size_full())
}

/// Options under a name that folds them.
fn group(app: App, text: Text, content: Stack) -> impl IntoView {
    let open = RwSignal::new(true);
    let arrow = move |svg, when_open: bool| {
        icon(svg, 13.0).style(move |s| {
            s.color(app.colours().muted).apply_if(open.get() != when_open, |s| s.hide())
        })
    };
    let head = Stack::horizontal()
        .children((
            arrow(icons::CHEVRON_RIGHT, false),
            arrow(icons::CHEVRON_DOWN, true),
            Label::new(move || app.t(text)),
        ))
        .style(move |s| {
            s.width_full()
                .height(26.0)
                .items_center()
                .gap(6.0)
                .padding_horiz(8.0)
                .background(app.colours().bar)
                .cursor(CursorStyle::Pointer)
        })
        .on_click(move |_| open.update(|open| *open = !*open));
    let content = content
        .style(move |s| s.width_full().padding_left(24.0).apply_if(!open.get(), |s| s.hide()));
    Stack::vertical().children((head, content)).style(|s| s.width_full())
}

fn tick(
    app: App,
    text: impl Fn() -> String + 'static,
    flag: &'static str,
    on: impl Fn(&CompilerSettings) -> bool + Copy + 'static,
    change: impl Fn(&mut CompilerSettings, bool) + 'static,
) -> impl IntoView {
    let on = move || app.draft.with(|s| on(&s.compiler));
    let flag = Label::new(format!("[{flag}]"))
        .style(move |s| s.font_family(CODE_FONT.to_string()).color(app.colours().muted));
    let text =
        Stack::horizontal().children((Label::new(text), flag)).style(|s| s.items_center().gap(8.0));
    tick_row(app, text, on, move |on| app.draft.update(|s| change(&mut s.compiler, on)))
        .style(|s| s.height(25.0))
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

pub fn row(app: App, text: Text, value: impl IntoView + 'static) -> impl IntoView {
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

pub fn code_box(s: Style, app: App) -> Style {
    let c = app.colours();
    s.width_full()
        .font_family(CODE_FONT.to_string())
        .padding_vert(8.0)
        .padding_horiz(10.0)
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
    let title = Label::new(move || app.t(texts::SET_COMMAND))
        .style(move |s| s.flex_shrink(0.0).line_height(1.5).color(app.colours().muted));
    let text = Label::new(text).style(|s| {
        s.flex_grow(1.0)
            .flex_basis(0.0)
            .min_width(0.0)
            .line_height(1.5)
            .text_overflow(TextOverflow::Wrap {
                // A path can be longer than the line.
                overflow_wrap: OverflowWrap::Anywhere,
                word_break: WordBreak::Normal,
            })
            .selectable(true)
    });
    Stack::horizontal()
        .children((title, text))
        .style(move |s| code_box(s, app).flex_shrink(0.0).gap(8.0))
}
