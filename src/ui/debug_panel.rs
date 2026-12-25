//! The Debugger log: what the program does, and the functions that called each other.

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::debug::Pause;

use super::panel::LINE;
use crate::app::App;
use crate::editor::CODE_FONT;
use crate::texts;

pub fn debug_panel(app: App) -> impl IntoView {
    let note = Label::new(move || app.t(texts::PROJECT_NOTE)).style(move |s| {
        s.width_full()
            .flex_shrink(0.0)
            .padding_horiz(12.0)
            .padding_top(8.0)
            .color(app.colours().warning)
            .text_wrap()
            .apply_if(!app.debug.note.get(), |s| s.hide())
    });
    let nothing = Label::new(move || {
        app.t(if app.is_debugging() { texts::DEBUG_RUNNING } else { texts::DEBUG_HINT })
    })
    .style(move |s| {
        s.padding(12.0)
            .color(app.colours().muted)
            .apply_if(app.debug.pause.with(Option::is_some), |s| s.hide())
    });
    Stack::vertical().children((note, nothing, calls(app))).style(|s| s.size_full())
}

fn calls(app: App) -> impl IntoView {
    let frames = move || {
        app.debug.pause.with(|pause| {
            pause.as_ref().map_or(Vec::new(), |pause| {
                let named = pause.frames.iter().enumerate();
                named.map(|(i, frame)| (i, call(pause, i), frame.line)).collect()
            })
        })
    };
    let list = VirtualStack::full(
        move || frames().into_iter().collect::<floem::imbl::Vector<_>>(),
        Clone::clone,
        move |(i, call, line)| call_view(app, i, call, line),
    )
    .item_size_fixed(|| LINE)
    .style(|s| s.flex_col().width_full());
    let list =
        Scroll::new(list).style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    let heads = columns(
        Label::new(move || app.t(texts::COL_NUMBER)),
        Label::new(move || app.t(texts::COL_FUNCTION)),
        Label::new(move || app.t(texts::COL_LINE)),
    )
    .style(move |s| s.color(app.colours().muted));
    Stack::vertical().children((heads, list)).style(move |s| {
        s.width_full()
            .flex_grow(1.0)
            .flex_basis(0.0)
            .min_height(0.0)
            .padding_top(8.0)
            .apply_if(app.debug.pause.with(Option::is_none), |s| s.hide())
    })
}

/// What was called, with what the function was given where that is known.
fn call(pause: &Pause, index: usize) -> String {
    let name = &pause.frames[index].function;
    if name.contains('(') || pause.frames[index].line == 0 {
        return name.clone();
    }
    let given = if index == pause.frame { pause.arguments.as_slice() } else { &[] };
    let given: Vec<_> = given.iter().map(|v| format!("{}={}", v.name, v.value)).collect();
    let unknown = index != pause.frame && name != "main";
    format!("{name}({})", if unknown { "…".into() } else { given.join(", ") })
}

fn columns(number: Label, function: Label, line: Label) -> Stack {
    Stack::horizontal()
        .children((
            number.style(|s| s.width(50.0).flex_shrink(0.0)),
            function.style(|s| {
                s.width(360.0).flex_shrink(1.0).min_width(0.0).padding_right(12.0).text_ellipsis()
            }),
            line.style(|s| s.width(90.0).flex_shrink(0.0)),
        ))
        .style(|s| {
            s.width_full()
                .height(LINE)
                .flex_shrink(0.0)
                .items_center()
                .padding_horiz(12.0)
                .font_family(CODE_FONT.to_string())
        })
}

fn call_view(app: App, index: usize, call: String, line: usize) -> impl IntoView {
    // Functions of the system have no line to show.
    let own = line > 0;
    let line = if own { line.to_string() } else { String::new() };
    columns(Label::new(index), Label::new(call), Label::new(line))
        .style(move |s| {
            let c = app.colours();
            let now = app.debug.pause.with(|p| p.as_ref().is_some_and(|p| p.frame == index));
            s.color(if own { c.foreground } else { c.muted })
                .apply_if(own, |s| s.cursor(CursorStyle::Pointer).hover(|s| s.background(c.hover)))
                .apply_if(now, |s| s.background(c.chosen))
        })
        .on_click(move |_| {
            if own {
                app.show_frame(index);
            }
        })
}

#[cfg(test)]
mod tests {
    use rustblock_core::debug::Frame;
    use rustblock_core::debug::values::Variable;

    use super::*;

    #[test]
    fn a_call_shows_what_is_known_of_what_it_was_given() {
        let frame = |function: &str, line| Frame { function: function.into(), line };
        let pause = Pause {
            frames: vec![frame("bfs", 15), frame("dfs", 20), frame("main", 25), frame("_start", 0)],
            arguments: vec![Variable::leaf("s", "1"), Variable::leaf("t", "2")],
            ..Pause::default()
        };
        let calls: Vec<_> = (0..4).map(|i| call(&pause, i)).collect();
        assert_eq!(calls, ["bfs(s=1, t=2)", "dfs(…)", "main()", "_start"]);
    }
}
