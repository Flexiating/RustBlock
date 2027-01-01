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
use rustblock_core::editing::{Editing, LineEnds, Spaces};
use rustblock_core::search::SameWords;
use rustblock_core::settings::{
    CompilerSettings, Environment, FLAGS, FlagKind, Logging, Optimisation, Settings, Standard,
    UiLanguage, has_flag,
};
use rustblock_core::toolchain::{Compiler, Family};

use super::drop_down::{Item, Owner, opens};
use super::shortcuts_page::shortcuts_page;
use super::snippets_page::{self, What};
use super::status_bar::language_name;
use super::widgets::{
    Name, box_look, choices, field, icon, over_window, pane_tab, pane_tabs, small_button,
    text_button, tick_row,
};
use super::{LOGO_SMALL, icons};
use crate::app::{App, Section};
use crate::editor::{CODE_FONT, font_names, small_editor};
use crate::jobs::compiler_name;
use crate::texts::{self, Text, fill};

/// The tabs of the compiler's page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Flags,
    Other,
    Defines,
    Linker,
    Search,
    Toolchain,
    More,
}

/// The tabs of the editor's page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    General,
    Margins,
    Completion,
    Code,
    Abbreviations,
    Shortcuts,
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
                .width(900.0)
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
            ((false, false), Rc::new(move || app.t(texts::DARK)) as Name),
            ((true, false), Rc::new(move || app.t(texts::LIGHT))),
            ((true, true), Rc::new(move || app.t(texts::CLASSIC))),
        ],
        move || app.draft.with(|s| (s.light, s.light && s.classic)),
        move |(light, classic)| {
            app.draft.update(|s| {
                s.light = light;
                s.classic = classic;
            });
        },
    );
    let language = choices(
        app,
        [UiLanguage::Vietnamese, UiLanguage::English]
            .map(|v| (v, Rc::new(move || language_name(v)) as Name))
            .into(),
        move || app.draft.with(|s| s.language),
        move |v| app.draft.update(|s| s.language = v),
    );
    let log_size = stepper(
        app,
        |s| s.environment.log_font_size.to_string(),
        |s, by| {
            let (least, most) = Environment::LOG_FONT_SIZE.into_inner();
            let size = &mut s.environment.log_font_size;
            *size = size.saturating_add_signed(by).clamp(least, most);
        },
    );
    let icon_size = choices(
        app,
        Environment::ICON_SIZES
            .into_iter()
            .zip([texts::ICONS_SMALL, texts::ICONS_NORMAL, texts::ICONS_LARGE])
            .map(|(size, text)| (size, Rc::new(move || app.t(text)) as Name))
            .collect(),
        move || app.draft.with(|s| s.environment.icon_size),
        move |size| app.draft.update(|s| s.environment.icon_size = size),
    );
    let look = Stack::vertical().children((
        row(app, texts::SET_LANGUAGE, language),
        row(app, texts::SET_THEME, light),
        row(app, texts::V_LOG_SIZE, log_size),
        row(app, texts::V_ICON_SIZE, icon_size),
    ));
    let start = Stack::vertical().children((help(
        app,
        (texts::V_REOPEN, texts::H_REOPEN),
        |s| s.environment.reopen,
        |s, on| s.environment.reopen = on,
    ),));
    let autosave = Stack::horizontal()
        .children((
            Label::new(move || app.t(texts::V_AUTOSAVE)).style(|s| s.width(NAME)),
            stepper(
                app,
                move |s| match s.environment.autosave_minutes {
                    0 => app.t(texts::OFF).into(),
                    minutes => minutes.to_string(),
                },
                |s, by| {
                    let (least, most) = Environment::AUTOSAVE.into_inner();
                    let minutes = &mut s.environment.autosave_minutes;
                    *minutes = minutes.saturating_add_signed(by as i32).clamp(least, most);
                },
            ),
        ))
        .style(|s| s.items_center().height(28.0));
    let files = Stack::vertical().children((
        help(
            app,
            (texts::V_WATCH, texts::H_WATCH),
            |s| s.environment.watch_files,
            |s, on| s.environment.watch_files = on,
        ),
        autosave,
    ));
    let logs = Stack::vertical().children((
        help(
            app,
            (texts::V_LOGS, texts::H_LOGS),
            |s| s.environment.show_logs,
            |s, on| s.environment.show_logs = on,
        ),
        help(
            app,
            (texts::V_FOCUS, texts::H_FOCUS),
            |s| s.environment.focus_error,
            |s, on| s.environment.focus_error = on,
        ),
        help(
            app,
            (texts::V_CONSOLE, texts::H_CONSOLE),
            |s| s.environment.console_window,
            |s, on| s.environment.console_window = on,
        ),
    ));
    page((
        group(app, texts::G_LOOK, look),
        group(app, texts::G_START, start),
        group(app, texts::G_FILES, files),
        group(app, texts::G_LOGS, logs),
    ))
}

fn editor(app: App, now: RwSignal<Part>) -> impl IntoView {
    let titles = [
        (Part::General, texts::GENERAL_SETTINGS),
        (Part::Margins, texts::MARGINS),
        (Part::Completion, texts::CODE_COMPLETION),
        (Part::Code, texts::DEFAULT_CODE),
        (Part::Abbreviations, texts::ABBREVIATIONS),
        (Part::Shortcuts, texts::SHORTCUTS),
    ];
    let titles = titles.map(|(part, text)| {
        let is_it = move || now.get() == part;
        pane_tab(app, move || app.t(text).into(), is_it, move || now.set(part))
    });
    let shown = Stack::new()
        .children(move || {
            vec![match now.get() {
                Part::General => general(app).into_any(),
                Part::Margins => margins(app).into_any(),
                Part::Completion => completion(app).into_any(),
                Part::Code => snippets_page::snippets_page(app, What::Templates).into_any(),
                Part::Abbreviations => {
                    snippets_page::snippets_page(app, What::Abbreviations).into_any()
                }
                Part::Shortcuts => shortcuts_page(app).into_any(),
            }]
        })
        .style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    Stack::vertical()
        .children((pane_tabs(app, Stack::horizontal().children(titles)), shown))
        .style(|s| s.size_full())
}

fn general(app: App) -> impl IntoView {
    let size = stepper(
        app,
        |s| s.font_size.to_string(),
        |s, by| {
            let (least, most) = Settings::FONT_SIZE.into_inner();
            s.font_size = s.font_size.saturating_add_signed(by).clamp(least, most);
        },
    );
    let name = RwSignal::new(app.draft.with_untracked(|s| s.editing.font.clone()));
    Effect::new(move |_| {
        let new = name.get();
        if app.draft.with_untracked(|s| s.editing.font != new) {
            app.draft.update(|s| s.editing.font = new);
        }
    });
    let name = field(app, TextInput::new(name).placeholder(app.t(texts::SET_FONT_EXAMPLE)))
        .style(|s| s.width_full());
    let example = Label::new("for (int i = 1; i <= n; i++) cin >> a[i];").style(move |s| {
        code_box(s, app)
            .font_family(app.draft.with(|s| font_names(&s.editing.font)))
            .font_size(app.draft.with(|s| s.font_size) as f32)
            .height(56.0)
            .items_center()
            .text_clip()
    });
    let font = Stack::vertical()
        .children((row(app, texts::SET_FONT, name), row(app, texts::SET_FONT_SIZE, size), example))
        .style(|s| s.padding_vert(4.0).gap(4.0));
    let tab_size = stepper(
        app,
        |s| s.editing.tab_size.to_string(),
        |s, by| {
            let (least, most) = Editing::TAB_SIZE.into_inner();
            let size = &mut s.editing.tab_size;
            *size = size.saturating_add_signed(by).clamp(least, most);
        },
    );
    let tabs = Stack::vertical().children((
        line(app, texts::E_TAB_SIZE, tab_size),
        help(
            app,
            (texts::E_USE_TAB, texts::H_USE_TAB),
            |s| s.editing.use_tabs,
            |s, on| s.editing.use_tabs = on,
        ),
        help(
            app,
            (texts::E_DETECT, texts::H_DETECT),
            |s| s.editing.detect_indent,
            |s, on| s.editing.detect_indent = on,
        ),
    ));
    let mode = choices(
        app,
        [
            (LineEnds::System, texts::EOL_SYSTEM),
            (LineEnds::CrLf, texts::EOL_CRLF),
            (LineEnds::Lf, texts::EOL_LF),
        ]
        .map(|(value, text)| (value, Rc::new(move || app.t(text)) as Name))
        .into(),
        move || app.draft.with(|s| s.editing.line_ends),
        move |value| app.draft.update(|s| s.editing.line_ends = value),
    );
    let ends = Stack::vertical().children((
        help(
            app,
            (texts::E_STRIP, texts::H_STRIP),
            |s| s.editing.strip_trailing,
            |s, on| s.editing.strip_trailing = on,
        ),
        help(
            app,
            (texts::E_FINAL, texts::H_FINAL),
            |s| s.editing.final_newline,
            |s, on| s.editing.final_newline = on,
        ),
        line(app, texts::E_EOL_MODE, mode),
    ));
    let spaces = choices(
        app,
        [
            (Spaces::Hidden, texts::SPACES_NO),
            (Spaces::Ends, texts::SPACES_ENDS),
            (Spaces::Always, texts::SPACES_ALWAYS),
        ]
        .map(|(value, text)| (value, Rc::new(move || app.t(text)) as Name))
        .into(),
        move || app.draft.with(|s| s.editing.spaces),
        move |value| app.draft.update(|s| s.editing.spaces = value),
    );
    let other = Stack::vertical().children((
        help(
            app,
            (texts::E_WRAP, texts::H_WRAP),
            |s| s.editing.word_wrap,
            |s, on| s.editing.word_wrap = on,
        ),
        help(
            app,
            (texts::E_HOME, texts::H_HOME),
            |s| s.editing.simple_home,
            |s, on| s.editing.simple_home = on,
        ),
        help(
            app,
            (texts::E_CAMEL, texts::H_CAMEL),
            |s| s.editing.camel_case,
            |s, on| s.editing.camel_case = on,
        ),
        help(
            app,
            (texts::E_PAST_END, texts::H_PAST_END),
            |s| s.editing.scroll_past_end,
            |s, on| s.editing.scroll_past_end = on,
        ),
        line(app, texts::E_SPACES, spaces),
    ));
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
        help(
            app,
            (texts::E_GUIDES, texts::H_GUIDES),
            |s| s.editing.guides,
            |s, on| s.editing.guides = on,
        ),
    ));
    page((
        group(app, texts::G_FONT, font),
        group(app, texts::G_TAB, tabs),
        group(app, texts::INDENT_OPTIONS, indent),
        group(app, texts::G_EOL, ends),
        group(app, texts::G_OTHER, other),
    ))
}

fn completion(app: App) -> impl IntoView {
    let letters = stepper(
        app,
        |s| s.completion.letters.to_string(),
        |s, by| {
            let (least, most) = Completion::LETTERS.into_inner();
            let letters = &mut s.completion.letters;
            *letters = letters.saturating_add_signed(by).clamp(least, most);
        },
    );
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
        help(
            app,
            (texts::E_SINGLE, texts::H_SINGLE),
            |s| s.completion.single,
            |s, on| s.completion.single = on,
        ),
        line(app, texts::E_LETTERS, letters),
    )),))
}

fn margins(app: App) -> impl IntoView {
    let left = Stack::vertical().children((
        help(
            app,
            (texts::E_NUMBERS, texts::H_NUMBERS),
            |s| s.editing.line_numbers,
            |s, on| s.editing.line_numbers = on,
        ),
        help(
            app,
            (texts::E_CLICK, texts::H_CLICK),
            |s| s.editing.click_breakpoints,
            |s, on| s.editing.click_breakpoints = on,
        ),
        help(
            app,
            (texts::E_CHANGE_BAR, texts::H_CHANGE_BAR),
            |s| s.editing.change_bar,
            |s, on| s.editing.change_bar = on,
        ),
    ));
    let column = checked(
        app,
        |s| s.editing.right_margin_column.to_string(),
        |text| {
            let column = text.trim().parse().ok()?;
            Editing::COLUMN.contains(&column).then_some(column)
        },
        |s, column| s.editing.right_margin_column = column,
        Editing::COLUMN.into_inner(),
    );
    let right = Stack::vertical().children((
        help(
            app,
            (texts::E_MARGIN, texts::H_MARGIN),
            |s| s.editing.right_margin,
            |s, on| s.editing.right_margin = on,
        ),
        help(
            app,
            (texts::E_BEYOND, texts::H_BEYOND),
            |s| s.editing.beyond_margin,
            |s, on| s.editing.beyond_margin = on,
        ),
        row(app, texts::E_COLUMN, column),
    ));
    let period = stepper(
        app,
        |s| s.editing.caret_period.to_string(),
        |s, by| {
            let (least, most) = Editing::CARET_PERIOD.into_inner();
            let period = &mut s.editing.caret_period;
            *period = period.saturating_add_signed(by as i64 * 50).clamp(least, most);
        },
    );
    let width = stepper(
        app,
        |s| s.editing.caret_width.to_string(),
        |s, by| {
            let (least, most) = Editing::CARET_WIDTH.into_inner();
            let width = &mut s.editing.caret_width;
            *width = width.saturating_add_signed(by).clamp(least, most);
        },
    );
    let buffer = stepper(
        app,
        |s| s.editing.caret_buffer.to_string(),
        |s, by| {
            let (least, most) = Editing::CARET_BUFFER.into_inner();
            let lines = &mut s.editing.caret_buffer;
            *lines = lines.saturating_add_signed(by).clamp(least, most);
        },
    );
    let style = choices(
        app,
        [(false, texts::CARET_LINE), (true, texts::CARET_BLOCK)]
            .map(|(value, text)| (value, Rc::new(move || app.t(text)) as Name))
            .into(),
        move || app.draft.with(|s| s.editing.caret_block),
        move |value| app.draft.update(|s| s.editing.caret_block = value),
    );
    let letters = stepper(
        app,
        |s| s.editing.same_words.letters.to_string(),
        |s, by| {
            let (least, most) = SameWords::LETTERS.into_inner();
            let letters = &mut s.editing.same_words.letters;
            *letters = letters.saturating_add_signed(by).clamp(least, most);
        },
    );
    let same = Stack::vertical().children((
        help(
            app,
            (texts::E_SAME_WORD, texts::H_SAME_WORD),
            |s| s.editing.highlight_word,
            |s, on| s.editing.highlight_word = on,
        ),
        help(
            app,
            (texts::E_CASE, texts::H_SAME_CASE),
            |s| s.editing.same_words.match_case,
            |s, on| s.editing.same_words.match_case = on,
        ),
        help(
            app,
            (texts::E_WHOLE, texts::H_WHOLE),
            |s| s.editing.same_words.whole_word,
            |s, on| s.editing.same_words.whole_word = on,
        ),
        line(app, texts::E_SAME_LETTERS, letters),
    ));
    let caret = Stack::vertical().children((
        help(
            app,
            (texts::E_GLIDE, texts::H_GLIDE),
            |s| s.editing.caret_glides,
            |s, on| s.editing.caret_glides = on,
        ),
        help(
            app,
            (texts::E_CARET_LINE, texts::H_CARET_LINE),
            |s| s.editing.caret_line,
            |s, on| s.editing.caret_line = on,
        ),
        help(
            app,
            (texts::E_BRACES, texts::H_BRACES),
            |s| s.editing.highlight_braces,
            |s, on| s.editing.highlight_braces = on,
        ),
        help(
            app,
            (texts::E_BLINK, texts::H_BLINK),
            |s| s.editing.caret_blinks,
            |s, on| s.editing.caret_blinks = on,
        ),
        line(app, texts::E_CARET_STYLE, style),
        line(app, texts::E_PERIOD, period),
        line(app, texts::E_CARET_WIDTH, width),
        line(app, texts::E_CARET_BUFFER, buffer),
    ));
    page((
        group(app, texts::G_LEFT, left),
        group(app, texts::G_RIGHT, right),
        group(app, texts::G_CARET, caret),
        group(app, texts::G_SAME, same),
    ))
}

/// The width of the names of the options.
const NAME: f64 = 214.0;

/// A choice that is no tick, in line with those that are.
fn line(app: App, name: Text, value: impl IntoView + 'static) -> impl IntoView {
    Stack::horizontal()
        .children((Label::new(move || app.t(name)).style(|s| s.width(NAME)), value))
        .style(|s| s.items_center().gap(8.0).min_height(32.0))
}

/// A number with a button on each side.
fn stepper(
    app: App,
    show: impl Fn(&Settings) -> String + 'static,
    change: impl Fn(&mut Settings, isize) + Copy + 'static,
) -> impl IntoView {
    let step = move |by| app.draft.update(|s| change(s, by));
    Stack::horizontal()
        .children((
            small_button(app, icons::MINUS, texts::LESS, move || step(-1)),
            Label::new(move || app.draft.with(&show)).style(|s| s.min_width(24.0).justify_center()),
            small_button(app, icons::PLUS, texts::MORE, move || step(1)),
        ))
        .style(|s| s.items_center().gap(4.0))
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
        .children((
            Label::new(move || app.t(name)).style(|s| s.width(190.0).flex_shrink(0.0)),
            meaning,
        ))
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
    let program = Stack::vertical()
        .children((row(app, texts::S_DEBUGGER, list), hint(app, texts::SET_DEBUGGER_HINT)))
        .style(|s| s.padding_vert(4.0).padding_right(8.0).gap(4.0));
    let watches = Stack::vertical().children((
        help(
            app,
            (texts::D_ARGUMENTS, texts::H_ARGUMENTS),
            |s| s.debugging.watch_arguments,
            |s, on| s.debugging.watch_arguments = on,
        ),
        help(
            app,
            (texts::D_LOCALS, texts::H_LOCALS),
            |s| s.debugging.watch_locals,
            |s, on| s.debugging.watch_locals = on,
        ),
        help(
            app,
            (texts::D_CATCH, texts::H_CATCH),
            |s| s.debugging.catch_exceptions,
            |s, on| s.debugging.catch_exceptions = on,
        ),
        help(
            app,
            (texts::D_EVALUATE, texts::H_EVALUATE),
            |s| s.debugging.evaluate,
            |s, on| s.debugging.evaluate = on,
        ),
    ));
    let commands = small_editor(
        app,
        &app.draft.with_untracked(|s| s.debugging.commands.clone()),
        |ed, held| {
            if !held.contains(Modifiers::SHIFT) {
                ed.doc().receive_char(ed, " ");
            }
        },
        move |new| app.draft.update(|s| s.debugging.commands = new),
    );
    let commands = Stack::new().children(commands).style(move |s| {
        code_box(s, app)
            .height(88.0)
            .padding(4.0)
            .focus_within(|s| s.border_color(app.colours().primary))
    });
    let commands = Stack::vertical()
        .children((commands, hint(app, texts::COMMANDS_HINT)))
        .style(|s| s.padding_vert(8.0).padding_right(8.0).gap(6.0));
    page((
        group(app, texts::G_PROGRAM, program),
        group(app, texts::G_OTHER, watches),
        group(app, texts::D_COMMANDS, commands),
    ))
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
            title(Tab::Search, texts::SEARCH_DIRECTORIES),
            title(Tab::Toolchain, texts::TOOLCHAIN),
            title(Tab::More, texts::OTHER_SETTINGS),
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
                    options(app, "-march=native", |s| &s.compiler.extra, |s| &mut s.compiler.extra),
                    hint(app, texts::SET_OTHER_HINT),
                ))
                .into_any(),
                Tab::Defines => page((
                    options(
                        app,
                        "LOCAL DEBUG=1",
                        |s| &s.compiler.defines,
                        |s| &mut s.compiler.defines,
                    ),
                    hint(app, texts::SET_DEFINES_HINT),
                ))
                .into_any(),
                Tab::Linker => linker(app).into_any(),
                Tab::Search => search_directories(app).into_any(),
                Tab::Toolchain => page((compiler_list(app),)).into_any(),
                Tab::More => other_settings(app).into_any(),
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
            Optimisation::Os => texts::F_OS,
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
    let more = move |kind: FlagKind| {
        let of_kind =
            FLAGS.iter().filter(move |(flag, of)| *of == kind && has_flag(System::CURRENT, flag));
        let ticks = of_kind.map(|(flag, _)| {
            let flag = *flag;
            let name = move || app.t(flag_text(flag)).into();
            tick(app, name, flag, move |s| s.has(flag), move |s, on| s.set(flag, on)).into_any()
        });
        Stack::vertical().children(ticks.collect::<Vec<_>>())
    };
    let all = Stack::vertical().children((
        group(app, texts::F_GENERAL, Stack::vertical().children(Standard::ALL.map(standard))),
        group(
            app,
            texts::F_WARNINGS,
            Stack::vertical().children((warnings, more(FlagKind::Warning))),
        ),
        group(
            app,
            texts::F_OPTIMISATION,
            Stack::vertical().children((
                Stack::vertical().children(Optimisation::ALL.map(optimisation)),
                more(FlagKind::Optimisation),
            )),
        ),
        group(app, texts::F_GENERATION, more(FlagKind::Generation)),
    ));
    Scroll::new(all.style(|s| s.width_full().padding_horiz(8.0))).style(|s| s.size_full())
}

/// As Code::Blocks calls it.
fn flag_text(flag: &str) -> Text {
    match flag {
        "-Wfatal-errors" => texts::F_WFATAL_ERRORS,
        "-w" => texts::F_W,
        "-pedantic" => texts::F_PEDANTIC,
        "-pedantic-errors" => texts::F_PEDANTIC_ERRORS,
        "-Wmain" => texts::F_WMAIN,
        "-Wzero-as-null-pointer-constant" => texts::F_WZERO_AS_NULL_POINTER_CONSTANT,
        "-Weffc++" => texts::F_WEFFCPP,
        "-Wswitch-default" => texts::F_WSWITCH_DEFAULT,
        "-Wswitch-enum" => texts::F_WSWITCH_ENUM,
        "-Wmissing-declarations" => texts::F_WMISSING_DECLARATIONS,
        "-Wunreachable-code" => texts::F_WUNREACHABLE_CODE,
        "-Winline" => texts::F_WINLINE,
        "-Wfloat-equal" => texts::F_WFLOAT_EQUAL,
        "-Wundef" => texts::F_WUNDEF,
        "-Wcast-align" => texts::F_WCAST_ALIGN,
        "-Wredundant-decls" => texts::F_WREDUNDANT_DECLS,
        "-Winit-self" => texts::F_WINIT_SELF,
        "-Wnon-virtual-dtor" => texts::F_WNON_VIRTUAL_DTOR,
        "-flto" => texts::F_FLTO,
        "-fexpensive-optimizations" => texts::F_FEXPENSIVE_OPTIMIZATIONS,
        "-fomit-frame-pointer" => texts::F_FOMIT_FRAME_POINTER,
        "-g" => texts::F_G,
        "-s" => texts::F_S,
        "-static" => texts::F_STATIC,
        "-static-libgcc" => texts::F_STATIC_LIBGCC,
        "-static-libstdc++" => texts::F_STATIC_LIBSTDCPP,
        _ => unreachable!("a flag without a text"),
    }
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
        row(
            app,
            texts::SET_LINKER,
            options(app, "-static", |s| &s.compiler.linker, |s| &mut s.compiler.linker),
        ),
    ))
}

fn search_directories(app: App) -> impl IntoView {
    let example = if cfg!(windows) { r"C:\include" } else { "/opt/include" };
    page((
        row(
            app,
            texts::T_COMPILER_FOLDERS,
            options(
                app,
                example,
                |s| &s.compiler.include_folders,
                |s| &mut s.compiler.include_folders,
            ),
        ),
        row(
            app,
            texts::T_LINKER_FOLDERS,
            options(
                app,
                if cfg!(windows) { r"C:\lib" } else { "/opt/lib" },
                |s| &s.compiler.library_folders,
                |s| &mut s.compiler.library_folders,
            ),
        ),
        hint(app, texts::FOLDERS_HINT),
    ))
}

fn other_settings(app: App) -> impl IntoView {
    let logging = choices(
        app,
        [
            (Logging::FullCommand, texts::LOG_FULL_COMMAND),
            (Logging::TaskDescription, texts::LOG_TASK),
        ]
        .map(|(value, text)| (value, Rc::new(move || app.t(text)) as Name))
        .into(),
        move || app.draft.with(|s| s.compiler.logging),
        move |value| app.draft.update(|s| s.compiler.logging = value),
    );
    let errors = checked(
        app,
        |s| s.compiler.max_errors.to_string(),
        |text| {
            let count = text.trim().parse().ok()?;
            CompilerSettings::MAX_ERRORS.contains(&count).then_some(count)
        },
        |s, count| s.compiler.max_errors = count,
        CompilerSettings::MAX_ERRORS.into_inner(),
    );
    page((
        row(app, texts::COMPILER_LOGGING, logging),
        row(app, texts::MAX_ERRORS, errors),
        hint(app, texts::MAX_ERRORS_HINT),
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
    get: fn(&Settings) -> &String,
    change: fn(&mut Settings) -> &mut String,
) -> impl IntoView {
    let text = RwSignal::new(app.draft.with_untracked(|s| get(s).clone()));
    Effect::new(move |_| {
        let new = app.draft.with(|s| get(s).clone());
        if text.get_untracked() != new {
            text.set(new);
        }
    });
    Effect::new(move |_| {
        let new = text.get();
        if app.draft.with_untracked(|s| *get(s) != new) {
            app.draft.update(|s| *change(s) = new);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_flag_has_a_text() {
        for (flag, _) in FLAGS {
            assert_ne!(flag_text(flag), texts::F_WALL);
        }
    }
}
