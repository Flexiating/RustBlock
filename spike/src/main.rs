//! Throwaway test window for step 1 of docs/design.md. Not the start of the real app.
//!
//! `rustblock-spike [file.cpp]` opens a window to type in. With `--bench` it measures itself and quits.

mod bench;
mod highlight;

use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::Instant;

use floem::kurbo::Size;
use floem::prelude::*;
use floem::text::{
    Attrs, AttrsList, FONT_CONTEXT, FamilyOwned, FontWeight, FontWidth, GenericFamily,
};
use floem::views::editor::EditorStyle;
use floem::views::editor::core::buffer::rope_text::RopeText;
use floem::views::editor::id::EditorId;
use floem::views::editor::text::{Document, SimpleStylingBuilder, Styling, WrapMethod};
use floem::window::WindowConfig;
use highlight::Kind;

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
const BACKGROUND: Color = rgb(0x141415);
const FOREGROUND: Color = rgb(0xededed);
const SURFACE_2: Color = rgb(0x232325);
const SIDEBAR: Color = rgb(0x0f0f10);
const BORDER: Color = rgb(0x29292c);
const MUTED: Color = rgb(0x9b9ba1);
const PRIMARY: Color = rgb(0xff751f);
const ON_PRIMARY: Color = rgb(0x1a0d04);

struct Cpp {
    base: Rc<dyn Styling>,
    doc: Rc<dyn Document>,
}

impl Styling for Cpp {
    fn id(&self) -> u64 {
        self.base.id()
    }
    fn font_size(&self, id: EditorId, line: usize) -> usize {
        self.base.font_size(id, line)
    }
    fn line_height(&self, id: EditorId, line: usize) -> f32 {
        self.base.line_height(id, line)
    }
    fn font_family(&self, id: EditorId, line: usize) -> Cow<'_, [FamilyOwned]> {
        self.base.font_family(id, line)
    }
    fn weight(&self, id: EditorId, line: usize) -> FontWeight {
        self.base.weight(id, line)
    }
    fn font_width(&self, id: EditorId, line: usize) -> FontWidth {
        self.base.font_width(id, line)
    }
    fn tab_width(&self, id: EditorId, line: usize) -> usize {
        self.base.tab_width(id, line)
    }
    fn apply_attr_styles(
        &self,
        _id: EditorId,
        _style: &EditorStyle,
        line: usize,
        default: Attrs,
        attrs: &mut AttrsList,
    ) {
        attrs.clear_spans();
        let text = self.doc.rope_text().line_content(line).to_string();
        for (range, kind) in highlight::spans(&text) {
            let color = match kind {
                Kind::Keyword => rgb(0xff9d5c),
                Kind::Text => rgb(0x4cc38a),
                Kind::Number => rgb(0x6ea8fe),
                Kind::Comment => rgb(0x85858b),
                Kind::Directive => rgb(0xab8cf5),
            };
            attrs.add_span(range, default.clone().color(color));
        }
    }
}

fn load_fonts() {
    let fonts = &mut FONT_CONTEXT.lock().collection;
    let sans = include_bytes!("../fonts/IBMPlexSans-Regular.ttf").to_vec();
    let mono = include_bytes!("../fonts/IBMPlexMono-Regular.ttf").to_vec();
    let families = fonts.register_fonts(sans.into(), None);
    fonts.set_generic_families(
        GenericFamily::SystemUi,
        families.into_iter().map(|(family, _)| family),
    );
    fonts.register_fonts(mono.into(), None);
}

/// A C++ program of 5,000 lines, always the same.
fn sample() -> String {
    let mut out = String::from("#include <bits/stdc++.h>\nusing namespace std;\n");
    let mut n = 0;
    while out.lines().count() < 4990 {
        n += 1;
        out.push_str(&format!(
            "\n// Bài {n}: tính tổng các phần tử lớn hơn {n}\nlong long solve{n}(const vector<int>& a) {{\n    long long sum = 0;\n    for (int i = 0; i < (int)a.size(); i++) {{\n        if (a[i] > {n}) sum += a[i];\n    }}\n    return sum;\n}}\n"
        ));
    }
    while out.lines().count() < 5000 {
        out.push_str("// hết\n");
    }
    out
}

fn app_view(
    name: String,
    text: String,
    bench: Option<(
        std::sync::mpsc::Sender<Instant>,
        std::sync::mpsc::Sender<Instant>,
    )>,
) -> impl IntoView {
    let status = RwSignal::new(String::from("Sẵn sàng"));
    let mut editor = TextEditor::new(text);
    if let Some(blink) = std::env::var("SPIKE_BLINK_MS")
        .ok()
        .and_then(|ms| ms.parse::<u64>().ok())
    {
        editor =
            editor.with_editor_mut(|ed| ed.cursor_info.blink_interval = Rc::new(move || blink));
    }
    let doc = editor.doc();
    let base = SimpleStylingBuilder::default()
        .wrap(WrapMethod::None)
        .font_size(14)
        .font_family(vec![
            FamilyOwned::Name("IBM Plex Mono".into()),
            FamilyOwned::Monospace,
        ])
        .build();
    let (first, keys) = bench.unzip();
    let waiting = Rc::new(Cell::new(false));
    let editor = editor
        .styling(Cpp {
            base: Rc::new(base),
            doc: doc.clone(),
        })
        .editor_style(|s| {
            s.dark_theme()
                .wrap_method(WrapMethod::None)
                .cursor_color(PRIMARY)
                .selection_color(rgb(0x3a3a3e))
                .current_line_color(rgb(0x19191b))
                .gutter_current_color(rgb(0x19191b))
                .gutter_dim_color(rgb(0x6a6a70))
                .gutter_accent_color(FOREGROUND)
        })
        .on_update(move |_| {
            let Some(keys) = keys.clone() else { return };
            if waiting.replace(true) {
                return;
            }
            let waiting = waiting.clone();
            bench::after_paint(move || {
                waiting.set(false);
                let _ = keys.send(Instant::now());
            });
        })
        .style(|s| {
            s.flex_grow(1.0)
                .min_width(0.0)
                .height_full()
                .color(FOREGROUND)
                .background(BACKGROUND)
                .class(floem::views::editor::gutter::GutterClass, |s| {
                    s.background(BACKGROUND)
                })
        });
    if let Some(first) = first {
        bench::after_paint(move || {
            let _ = first.send(Instant::now());
        });
    }

    let files = Stack::new()
        .children((
            Label::new("Tệp").style(|s| {
                s.color(MUTED)
                    .font_size(12.0)
                    .padding_horiz(12.0)
                    .height(32.0)
                    .items_center()
            }),
            Label::new(name.clone()).style(|s| {
                s.background(SURFACE_2)
                    .border_radius(6.0)
                    .padding_horiz(8.0)
                    .margin_horiz(8.0)
                    .height(28.0)
                    .items_center()
            }),
        ))
        .style(|s| {
            s.flex_col()
                .width(208.0)
                .height_full()
                .background(SIDEBAR)
                .border_right(1.0)
                .border_color(BORDER)
        });
    let bar = Stack::new()
        .children((
            Label::new(name).style(|s| {
                s.padding_horiz(16.0)
                    .height_full()
                    .items_center()
                    .background(BACKGROUND)
            }),
            Empty::new().style(|s| s.flex_grow(1.0)),
            Button::new()
                .children("Chạy  F9")
                .on_click(move |_| status.set("Bản thử này chưa chạy được code".into()))
                .style(|s| {
                    s.background(PRIMARY)
                        .color(ON_PRIMARY)
                        .border(0.0)
                        .border_radius(6.0)
                        .height(28.0)
                        .padding_horiz(12.0)
                        .hover(|s| s.background(rgb(0xff8a42)))
                        .active(|s| s.background(rgb(0xe8690f)))
                }),
        ))
        .style(|s| {
            s.width_full()
                .height(40.0)
                .items_center()
                .padding_right(8.0)
                .background(SIDEBAR)
                .border_bottom(1.0)
                .border_color(BORDER)
        });
    let bottom = Stack::new()
        .children((Label::new("C++17"), Label::new(move || status.get())))
        .style(|s| {
            s.width_full()
                .height(26.0)
                .items_center()
                .gap(16.0)
                .padding_horiz(12.0)
                .font_size(12.0)
                .color(MUTED)
                .background(SIDEBAR)
                .border_top(1.0)
                .border_color(BORDER)
        });

    Stack::new()
        .children((
            Stack::new()
                .children((
                    files,
                    Stack::new()
                        .children((bar, editor))
                        .style(|s| s.flex_col().flex_grow(1.0).min_width(0.0).height_full()),
                ))
                .style(|s| s.width_full().flex_grow(1.0).min_height(0.0)),
            bottom,
        ))
        .style(|s| {
            s.flex_col()
                .size_full()
                .background(BACKGROUND)
                .color(FOREGROUND)
                .font_size(13.0)
        })
}

fn main() {
    let started = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--write-sample") {
        print!("{}", sample());
        return;
    }
    let measure = args.iter().any(|a| a == "--bench");
    let (name, text) = match args.iter().find(|a| !a.starts_with("--")) {
        Some(path) => {
            let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
            (
                std::path::Path::new(path)
                    .file_name()
                    .map_or(path.clone(), |n| n.to_string_lossy().into_owned()),
                text,
            )
        }
        None => ("bai1.cpp".to_string(), sample()),
    };
    load_fonts();
    let bench = measure.then(|| {
        let (first, first_paint) = channel();
        let (key, key_paint) = channel();
        bench::start(
            started,
            bench::Marks {
                first_paint,
                key_paint,
            },
        );
        (first, key)
    });
    Application::new()
        .open_window(
            move |_| app_view(name, text, bench),
            WindowConfig::default()
                .size(Size::new(1280.0, 800.0))
                .title("RustBlock (bản thử)"),
        )
        .run();
}
