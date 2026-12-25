//! The Debugger log: what the program does, and the functions that called each other.

use floem::prelude::*;
use floem::style::CursorStyle;
use rustblock_core::debug::Frame;

use super::panel::ROW;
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
        app.debug.pause.with(|pause| pause.as_ref().map_or(Vec::new(), |p| p.frames.clone()))
    };
    let list = VirtualStack::full(
        move || frames().into_iter().enumerate().collect::<floem::imbl::Vector<_>>(),
        |(i, frame)| (*i, frame.function.clone(), frame.line),
        move |(i, frame)| call_view(app, i, frame),
    )
    .item_size_fixed(|| ROW)
    .style(|s| s.flex_col().width_full());
    let list =
        Scroll::new(list).style(|s| s.width_full().flex_grow(1.0).flex_basis(0.0).min_height(0.0));
    let title = Label::new(move || app.t(texts::CALLS)).style(move |s| {
        s.height(ROW).flex_shrink(0.0).items_center().padding_horiz(12.0).color(app.colours().muted)
    });
    Stack::vertical().children((title, list)).style(move |s| {
        s.width_full()
            .flex_grow(1.0)
            .flex_basis(0.0)
            .min_height(0.0)
            .apply_if(app.debug.pause.with(Option::is_none), |s| s.hide())
    })
}

fn call_view(app: App, index: usize, frame: Frame) -> impl IntoView {
    // Functions of the system have no line to show.
    let own = frame.line > 0;
    let line = if own { frame.line.to_string() } else { String::new() };
    Stack::horizontal()
        .children((
            Label::new(frame.function).style(|s| {
                s.flex_grow(1.0)
                    .flex_basis(0.0)
                    .min_width(0.0)
                    .font_family(CODE_FONT.to_string())
                    .text_ellipsis()
            }),
            Label::new(line).style(move |s| s.color(app.colours().muted)),
        ))
        .style(move |s| {
            let c = app.colours();
            let now = app.debug.pause.with(|p| p.as_ref().is_some_and(|p| p.frame == index));
            s.width_full()
                .height(ROW)
                .items_center()
                .gap(8.0)
                .padding_horiz(12.0)
                .color(if own { c.foreground } else { c.muted })
                .apply_if(own, |s| s.cursor(CursorStyle::Pointer).hover(|s| s.background(c.hover)))
                .apply_if(now, |s| s.background(c.chosen))
        })
        .on_click(move |_| {
            if own {
                app.show_frame(index);
            }
        })
}
