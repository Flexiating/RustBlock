//! The bar with a button for each thing one does all the time, in the order of Code::Blocks.

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::settings::{Optimisation, Standard};

use super::drop_down::{Item, Owner, opens};
use super::icons;
use super::menu_bar::new_menu;
use super::widgets::{hint, icon};
use crate::app::App;
use crate::commands::{Command, can};
use crate::texts;
use crate::theme::Palette;

/// Around the icon of a button.
const AROUND: f64 = 12.0;
const GAP: f64 = 1.0;
const LINE: f64 = 9.0;
const CHOICE: f64 = 120.0;
const PADDING: f64 = 6.0;
/// How wide the menu is with what does not fit.
const MORE: f64 = 290.0;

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
    Button(icons::RUN_TO_CURSOR, Command::RunToCursor, Red),
    Button(icons::STEP_OVER, Command::StepOver, Blue),
    Button(icons::STEP_INTO, Command::StepInto, Blue),
    Button(icons::STEP_OUT, Command::StepOut, Blue),
    Button(icons::STOP_DEBUGGER, Command::StopDebugger, Red),
    Line,
    Button(icons::TESTS, Command::Tests, Green),
    Button(icons::GRAPH, Command::GraphEditor, Blue),
];

impl Tool {
    fn width(self, icon: f64) -> f64 {
        GAP + match self {
            Button(..) => icon + AROUND,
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
fn shown(width: f64, icon: f64) -> usize {
    let widths: Vec<f64> = TOOLS.iter().map(|tool| tool.width(icon)).collect();
    let button = icon + AROUND;
    // The theme is always at the right end.
    fit(&widths, width - 2.0 * PADDING - button - GAP, button + GAP)
}

/// The commands for which there is no room.
fn rest(shown: usize) -> impl Iterator<Item = Command> {
    TOOLS[shown..].iter().filter_map(|tool| match tool {
        Button(_, command, _) => Some(*command),
        Line => None,
        Choice => Some(Command::Compiler),
    })
}

fn icon_size(app: App) -> f64 {
    app.settings.with(|s| s.environment.icon_size) as f64
}

pub fn toolbar(app: App) -> impl IntoView {
    let count = RwSignal::new(TOOLS.len());
    Effect::new(move |_| {
        let now = shown(app.window_width.get(), icon_size(app));
        if app.window_width.get_untracked() > 0.0 && now != count.get_untracked() {
            count.set(now);
        }
    });
    let tools = TOOLS.iter().enumerate().map(move |(i, tool)| {
        let view = match *tool {
            Button(svg, Command::NewFile, tint) => {
                let view = square(app, svg, move |c| colour(c, tint), || true);
                let view = opens(app, view, Owner::New, MORE, move || new_menu(app));
                hint(app, view, move || app.t(texts::NEW_FILE)).into_any()
            }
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
    let more = square(app, icons::MORE, |c| c.foreground, || true);
    let more = opens(app, more, Owner::More, MORE, move || {
        rest(count.get_untracked())
            .map(|command| match command {
                Command::NewFile => Item::More(app.t(texts::M_NEW).into(), new_menu(app).into()),
                _ => Item::command(app, command),
            })
            .collect()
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
                .height(icon_size(app) + AROUND + 10.0)
                .flex_shrink(0.0)
                .items_center()
                .gap(GAP)
                .padding_horiz(PADDING)
                .background(c.bar)
                .border_bottom(1.0)
                .border_color(c.border)
        })
        .on_event_cont(listener::LayoutChanged, move |_, layout| {
            app.window_width.set(layout.new_box.width());
        })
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
            icon(svg, 13.0).style(move |s| {
                let c = app.colours();
                let size = (icon_size(app) * 0.8).round();
                s.size(size, size).color(shade(c, colour(c, tint), can()))
            })
        };
        let both = Stack::horizontal().children((part(svg, tint), part(icons::PLAY, Green)));
        frame(app, both, can)
    } else {
        // Orange, like the mark over its tab.
        let graph = move || command == Command::GraphEditor && app.graph_in_front();
        square(app, svg, move |c| if graph() { c.primary } else { colour(c, tint) }, can)
    };
    let on = move || match command {
        Command::Run => can() && !app.jobs.is_busy(),
        Command::Debug => app.is_debugging(),
        Command::Tests => app.tests.get() && app.active.get().is_some() && !app.shows_watches(),
        Command::GraphEditor => app.graph_in_front(),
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

/// Grey says better than a pale colour that a button does nothing now.
fn shade(c: &Palette, colour: Color, can: bool) -> Color {
    if can { colour } else { c.muted.multiply_alpha(0.5) }
}

fn square(
    app: App,
    svg: &'static str,
    colour: impl Fn(&Palette) -> Color + 'static,
    can: impl Fn() -> bool + Copy + 'static,
) -> Stack {
    let svg = icon(svg, 16.0).style(move |s| {
        let c = app.colours();
        s.size(icon_size(app), icon_size(app)).color(shade(c, colour(c), can()))
    });
    frame(app, svg, can)
}

fn frame(app: App, child: impl IntoView + 'static, can: impl Fn() -> bool + 'static) -> Stack {
    Stack::new().children(child).style(move |s| {
        let size = icon_size(app) + AROUND;
        s.size(size, size)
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
        });
    let view = opens(app, view, Owner::Choice, CHOICE, move || choice_menu(app));
    hint(app, view, move || app.t(Command::Compiler.text()))
}

fn choice_menu(app: App) -> Vec<Item> {
    let now = app.settings.with(|s| s.compiler.clone());
    let versions = Standard::ALL.into_iter().map(|standard| {
        Item::choice(standard.name(), now.standard == standard, move || {
            app.change_settings(|s| s.compiler.standard = standard);
        })
    });
    let levels = Optimisation::ALL.into_iter().map(|level| {
        Item::choice(level.flag(), now.optimisation == level, move || {
            app.change_settings(|s| s.compiler.optimisation = level);
        })
    });
    versions.chain([Item::Line]).chain(levels).collect()
}

/// The middle of a button, from the left.
#[cfg(test)]
pub fn place(command: Command) -> f64 {
    let is_it = |tool: &&Tool| matches!(tool, Button(_, other, _) if *other == command);
    let before = TOOLS.iter().take_while(|tool| !is_it(tool));
    PADDING + before.map(|tool| tool.width(16.0)).sum::<f64>() + (16.0 + AROUND) / 2.0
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
        assert_eq!(shown(1366.0, 16.0), TOOLS.len());
    }

    #[test]
    fn every_command_stays_in_reach_of_a_narrow_window() {
        for width in [720.0, 400.0, 100.0] {
            let count = shown(width, 16.0);
            let used: f64 = TOOLS[..count].iter().map(|tool| tool.width(16.0)).sum();
            assert!(used + 2.0 * (16.0 + AROUND + GAP) + 2.0 * PADDING <= width || count == 0);
            assert!(rest(count).any(|command| command == Command::GraphEditor), "{width}");
        }
    }
}
