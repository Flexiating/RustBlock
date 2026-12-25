//! The bar with a button for each thing one does all the time, in the order of Code::Blocks.

use floem::menu::Menu;
use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::Language;
use rustblock_core::settings::{Optimisation, Standard};

use super::icons;
use super::widgets::{hint, icon};
use crate::app::App;
use crate::commands::Command;
use crate::theme::Palette;

const BUTTON: f64 = 28.0;
const GAP: f64 = 1.0;
const LINE: f64 = 9.0;
const CHOICE: f64 = 120.0;
const PADDING: f64 = 6.0;

#[derive(Clone, Copy)]
enum Colour {
    Plain,
    Yellow,
    Green,
    Blue,
    Red,
}

#[derive(Clone, Copy)]
enum Tool {
    Button(&'static str, Command, Colour),
    /// A line between two groups.
    Line,
    /// The version of C++ and the optimisation.
    Choice,
}

use Colour::{Blue, Green, Plain, Red, Yellow};
use Tool::{Button, Choice, Line};

const TOOLS: &[Tool] = &[
    Button(icons::FILE_PLUS, Command::NewFile, Blue),
    Button(icons::FOLDER_OPEN, Command::OpenFile, Yellow),
    Button(icons::SAVE, Command::Save, Blue),
    Button(icons::SAVE_ALL, Command::SaveAll, Blue),
    Line,
    Button(icons::UNDO, Command::Undo, Blue),
    Button(icons::REDO, Command::Redo, Blue),
    Line,
    Button(icons::CUT, Command::Cut, Plain),
    Button(icons::COPY, Command::Copy, Plain),
    Button(icons::PASTE, Command::Paste, Plain),
    Line,
    Button(icons::SEARCH, Command::Find, Plain),
    Button(icons::REPLACE, Command::Replace, Plain),
    Line,
    Button(icons::SETTINGS, Command::Build, Yellow),
    Button(icons::PLAY, Command::RunLast, Green),
    Button(icons::SETTINGS, Command::Run, Yellow),
    Button(icons::REFRESH, Command::Rebuild, Blue),
    Button(icons::ABORT, Command::Stop, Red),
    Choice,
    Line,
    Button(icons::BUG_PLAY, Command::Debug, Red),
    Button(icons::RUN_TO_CURSOR, Command::RunToCursor, Blue),
    Button(icons::STEP_OVER, Command::StepOver, Blue),
    Button(icons::STEP_INTO, Command::StepInto, Blue),
    Button(icons::STEP_OUT, Command::StepOut, Blue),
    Line,
    Button(icons::TESTS, Command::Tests, Green),
];

impl Tool {
    fn width(self) -> f64 {
        GAP + match self {
            Button(..) => BUTTON,
            Line => LINE,
            Choice => CHOICE,
        }
    }
}

/// How many of `widths` fit into `room`, when the others need something that is `more` wide.
fn fit(widths: &[f64], room: f64, more: f64) -> usize {
    if widths.iter().sum::<f64>() <= room {
        return widths.len();
    }
    let ends = widths.iter().scan(0.0, |end, width| {
        *end += width;
        Some(*end)
    });
    ends.take_while(|end| end + more <= room).count()
}

/// How many tools a bar shows that is `width` wide.
fn shown(width: f64) -> usize {
    let widths: Vec<f64> = TOOLS.iter().map(|tool| tool.width()).collect();
    // The theme is always at the right end.
    fit(&widths, width - 2.0 * PADDING - BUTTON - GAP, BUTTON + GAP)
}

/// The commands for which there is no room.
fn rest(shown: usize) -> impl Iterator<Item = Command> {
    TOOLS[shown..].iter().filter_map(|tool| match tool {
        Button(_, command, _) => Some(*command),
        Line => None,
        Choice => Some(Command::Compiler),
    })
}

pub fn toolbar(app: App) -> impl IntoView {
    let count = RwSignal::new(TOOLS.len());
    let tools = TOOLS.iter().enumerate().map(move |(i, tool)| {
        let view = match *tool {
            Button(svg, command, colour) => button(app, svg, command, colour).into_any(),
            Line => Empty::new()
                .style(move |s| {
                    s.width(1.0)
                        .height(20.0)
                        .flex_shrink(0.0)
                        .margin_horiz((LINE - 1.0) / 2.0)
                        .background(app.colours().border)
                })
                .into_any(),
            Choice => choice(app).into_any(),
        };
        Stack::new()
            .children(view)
            .style(move |s| s.flex_shrink(0.0).apply_if(i >= count.get(), |s| s.hide()))
            .into_any()
    });
    let more = square(app, icons::MORE, move |c| c.foreground, || true)
        .popout_menu(move || {
            rest(count.get_untracked()).fold(Menu::new(), |menu, command| {
                menu.item(app.t(command.name()), |item| item.action(move || app.run(command)))
            })
        })
        .style(move |s| s.apply_if(count.get() == TOOLS.len(), |s| s.hide()));
    let theme = hint(
        app,
        Stack::new()
            .children(move || {
                let light = app.settings.with(|s| s.light);
                let svg = if light { icons::MOON } else { icons::SUN };
                vec![square(app, svg, |c| c.foreground, || true).into_any()]
            })
            .on_click(move |_| app.run(Command::Theme)),
        move || app.t(Command::Theme.text()),
    );
    Stack::horizontal()
        .children((
            Stack::horizontal()
                .children(tools.collect::<Vec<_>>())
                .style(|s| s.gap(GAP).items_center().flex_shrink(0.0)),
            more,
            Empty::new().style(|s| s.flex_grow(1.0)),
            theme,
        ))
        .style(move |s| {
            let c = app.colours();
            s.width_full()
                .height(38.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(GAP)
                .padding_horiz(PADDING)
                .background(c.bar)
                .border_bottom(1.0)
                .border_color(c.border)
        })
        .on_event_cont(listener::LayoutChanged, move |_, layout| {
            let now = shown(layout.new_box.width());
            if now != count.get_untracked() {
                count.set(now);
            }
        })
}

/// Whether the command does something now. Read in a view, it follows that.
fn can(app: App, command: Command) -> bool {
    let language = || {
        let tab = app.follow_active_tab()?;
        tab.path.track();
        Some(tab.language())
    };
    match command {
        Command::NewFile | Command::OpenFile => true,
        Command::Build | Command::Rebuild | Command::Debug | Command::RunToCursor => {
            language() == Some(Language::Cpp)
        }
        Command::Run | Command::RunLast => language().is_some_and(|l| l != Language::Other),
        Command::Stop => app.jobs.is_busy(),
        Command::StepOver | Command::StepInto | Command::StepOut => {
            app.debug.pause.with(Option::is_some)
        }
        Command::SaveAll => app.tabs.with(|tabs| tabs.iter().any(|tab| tab.dirty.get())),
        Command::Save => app
            .follow_active_tab()
            .is_some_and(|tab| tab.path.with(Option::is_none) || tab.dirty.get()),
        _ => app.active.get().is_some(),
    }
}

fn colour(c: &Palette, colour: Colour) -> Color {
    match colour {
        Plain => c.foreground,
        Yellow => c.tool_yellow,
        Green => c.tool_green,
        Blue => c.tool_blue,
        Red => c.tool_red,
    }
}

fn button(app: App, svg: &'static str, command: Command, tint: Colour) -> impl IntoView {
    let can = move || can(app, command);
    let view = if command == Command::Run {
        // Building and running, both on one button.
        let part = move |svg, tint| {
            icon(svg, 13.0).style(move |s| s.color(shade(colour(app.colours(), tint), can())))
        };
        let both = Stack::horizontal().children((part(svg, tint), part(icons::PLAY, Green)));
        frame(app, both, can)
    } else {
        square(app, svg, move |c| colour(c, tint), can)
    };
    let on = move || match command {
        Command::Run => can() && !app.jobs.is_busy(),
        Command::Debug => app.is_debugging(),
        Command::Tests => app.tests.get() && app.active.get().is_some(),
        _ => false,
    };
    let view = view
        .style(move |s| {
            let c = app.colours();
            s.apply_if(on(), |s| s.background(c.chosen).border_color(c.border))
        })
        .on_click(move |_| {
            if Effect::untrack(can) {
                app.run(command);
            }
        });
    hint(app, view, move || about(app, command))
}

/// Its name, what it does, and its key.
fn about(app: App, command: Command) -> String {
    let (name, text) = (app.t(command.name()).trim_end_matches('.'), app.t(command.text()));
    let what = if name == text { name.to_string() } else { format!("{name}: {text}") };
    format!("{what}  {}", command.keys()).trim_end().to_string()
}

fn shade(colour: Color, can: bool) -> Color {
    if can { colour } else { colour.multiply_alpha(0.4) }
}

fn square(
    app: App,
    svg: &'static str,
    colour: impl Fn(&Palette) -> Color + 'static,
    can: impl Fn() -> bool + Copy + 'static,
) -> Stack {
    let svg = icon(svg, 16.0).style(move |s| s.color(shade(colour(app.colours()), can())));
    frame(app, svg, can)
}

fn frame(app: App, child: impl IntoView + 'static, can: impl Fn() -> bool + 'static) -> Stack {
    Stack::new().children(child).style(move |s| {
        s.size(BUTTON, BUTTON)
            .flex_shrink(0.0)
            .items_center()
            .justify_center()
            .border(1.0)
            .border_color(Color::TRANSPARENT)
            .border_radius(6.0)
            .apply_if(can(), |s| {
                s.cursor(CursorStyle::Pointer).hover(|s| s.background(app.colours().hover))
            })
    })
}

/// The two settings that change most, without opening the settings.
fn choice(app: App) -> impl IntoView {
    let text = Label::new(move || {
        app.settings
            .with(|s| format!("{}, {}", s.compiler.standard.name(), s.compiler.optimisation.flag()))
    });
    let view = Stack::horizontal()
        .children((
            text.style(|s| s.flex_grow(1.0)),
            icon(icons::CHEVRON_DOWN, 14.0).style(move |s| s.color(app.colours().muted)),
        ))
        .style(move |s| {
            let c = app.colours();
            s.width(CHOICE)
                .height(26.0)
                .items_center()
                .gap(4.0)
                .padding_horiz(8.0)
                .border(1.0)
                .border_radius(6.0)
                .border_color(c.border)
                .background(c.background)
                .cursor(CursorStyle::Pointer)
                .hover(|s| s.border_color(c.muted))
        })
        .popout_menu(move || choice_menu(app));
    hint(app, view, move || app.t(Command::Compiler.text()))
}

fn choice_menu(app: App) -> Menu {
    let now = app.settings.with_untracked(|s| s.compiler.clone());
    let versions = Standard::ALL.into_iter().fold(Menu::new(), |menu, standard| {
        menu.item(standard.name(), |item| {
            item.checked(now.standard == standard).action(move || {
                app.change_settings(|s| s.compiler.standard = standard);
            })
        })
    });
    Optimisation::ALL.into_iter().fold(versions.separator(), |menu, level| {
        menu.item(level.flag(), |item| {
            item.checked(now.optimisation == level).action(move || {
                app.change_settings(|s| s.compiler.optimisation = level);
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_not_fit_leaves_room_for_the_menu() {
        let widths = [10.0; 5];
        assert_eq!(fit(&widths, 50.0, 8.0), 5);
        assert_eq!(fit(&widths, 49.0, 8.0), 4);
        assert_eq!(fit(&widths, 47.0, 8.0), 3);
        assert_eq!(fit(&widths, 5.0, 8.0), 0);
    }

    #[test]
    fn all_is_visible_on_a_small_laptop() {
        assert_eq!(shown(1366.0), TOOLS.len());
        // Also with what is still to come: stopping, and the graph editor.
        let all: f64 = TOOLS.iter().map(|tool| tool.width()).sum();
        assert!(all + 2.0 * (BUTTON + GAP) + 2.0 * BUTTON < 1366.0);
    }

    #[test]
    fn every_command_stays_in_reach_of_a_narrow_window() {
        for width in [720.0, 400.0, 100.0] {
            let count = shown(width);
            let used: f64 = TOOLS[..count].iter().map(|tool| tool.width()).sum();
            assert!(used + 2.0 * (BUTTON + GAP) + 2.0 * PADDING <= width || count == 0);
            assert!(rest(count).any(|command| command == Command::Tests), "{width}");
        }
    }
}
