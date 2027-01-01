//! The pages of the editor's settings that hold code: what new files start with, the student's
//! templates, and the abbreviations.

use std::rc::Rc;

use floem::prelude::*;
use floem::style::{CursorStyle, Style};
use rustblock_core::settings::Settings;
use rustblock_core::snippets::{FileKind, Snippet};

use super::settings_page::row;
use super::widgets::{Name, choices, field, text_button};
use crate::app::App;
use crate::commands::{Command, kind_name, new_name, template_name};
use crate::editor::{indent, small_editor};
use crate::texts::{self, Text, fill};
use rustblock_core::edit::INDENT;
use rustblock_core::editing::Indent;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum What {
    Templates,
    Abbreviations,
}

/// Whose code is in the editor.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    Default(FileKind),
    Own(usize),
    Nothing,
}

const ROW: f64 = 26.0;

impl What {
    fn all(self, settings: &Settings) -> &Vec<Snippet> {
        match self {
            Self::Templates => &settings.templates,
            Self::Abbreviations => &settings.abbreviations,
        }
    }

    fn all_mut(self, settings: &mut Settings) -> &mut Vec<Snippet> {
        match self {
            Self::Templates => &mut settings.templates,
            Self::Abbreviations => &mut settings.abbreviations,
        }
    }

    fn kinds(self) -> Vec<FileKind> {
        match self {
            Self::Templates => FileKind::ALL.into(),
            // One works in every file of its language.
            Self::Abbreviations => vec![FileKind::Cpp, FileKind::Python],
        }
    }

    fn first(self, settings: &Settings) -> Shown {
        match self {
            Self::Templates => Shown::Default(FileKind::Cpp),
            Self::Abbreviations if settings.abbreviations.is_empty() => Shown::Nothing,
            Self::Abbreviations => Shown::Own(0),
        }
    }
}

pub fn snippets_page(app: App, what: What) -> impl IntoView {
    // Set again after deleting, so that the editor shows what is now in that place.
    let shown = RwSignal::new(app.draft.with_untracked(|s| what.first(s)));
    let add = move || {
        let mut at = 0;
        app.draft.update(|s| {
            let all = what.all_mut(s);
            at = all.len();
            all.push(Snippet::default());
        });
        shown.set(Shown::Own(at));
    };
    let delete = move || {
        let Shown::Own(at) = shown.get_untracked() else { return };
        let mut left = 0;
        app.draft.update(|s| {
            let all = what.all_mut(s);
            all.remove(at);
            left = all.len();
        });
        shown.set(match left {
            0 => app.draft.with_untracked(|s| what.first(s)),
            _ => Shown::Own(at.min(left - 1)),
        });
    };
    let wide = |s: Style| s.flex_grow(1.0).flex_basis(0.0).height(28.0);
    let delete = text_button(app, texts::DELETE, false, delete)
        .style(wide)
        .style(move |s| s.apply_if(!matches!(shown.get(), Shown::Own(_)), |s| s.hide()));
    let buttons = Stack::horizontal()
        .children((text_button(app, texts::ADD, false, add).style(wide), delete))
        .style(|s| s.width_full().gap(8.0));
    let left = Stack::vertical()
        .children((list(app, what, shown), buttons))
        .style(|s| s.width(188.0).height_full().flex_shrink(0.0).gap(8.0));
    let right = Stack::new()
        .children(move || vec![details(app, what, shown.get()).into_any()])
        .style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0).height_full());
    Stack::horizontal().children((left, right)).style(|s| s.size_full().padding(12.0).gap(16.0))
}

fn list(app: App, what: What, shown: RwSignal<Shown>) -> impl IntoView {
    let line = move |name: String, one: Shown| {
        Label::new(name)
            .style(move |s| {
                let c = app.colours();
                s.width_full()
                    .height(ROW)
                    .flex_shrink(0.0)
                    .items_center()
                    .padding_horiz(8.0)
                    .border_radius(4.0)
                    .text_ellipsis()
                    .cursor(CursorStyle::Pointer)
                    .hover(|s| s.background(c.hover))
                    .apply_if(shown.get() == one, |s| s.background(c.chosen))
            })
            .on_click(move |_| shown.set(one))
            .into_any()
    };
    let head = move |text: Text| {
        Label::new(move || app.t(text))
            .style(move |s| {
                s.height(ROW)
                    .flex_shrink(0.0)
                    .items_center()
                    .padding_horiz(8.0)
                    .color(app.colours().muted)
            })
            .into_any()
    };
    let names = Memo::new(move |_| {
        app.draft.with(|s| {
            let name = |one: &Snippet| match what {
                What::Abbreviations if one.kind == FileKind::Cpp && !one.name.is_empty() => {
                    one.name.clone()
                }
                What::Abbreviations if one.name.is_empty() => app.t(texts::NO_NAME).into(),
                What::Abbreviations => format!("{} (Python)", one.name),
                What::Templates => template_name(app, one),
            };
            what.all(s).iter().map(name).collect::<Vec<String>>()
        })
    });
    let rows = Stack::vertical()
        .children(move || {
            let mut all = Vec::new();
            if what == What::Templates {
                all.push(head(texts::DEFAULT_CODE));
                for kind in FileKind::ALL {
                    all.push(line(app.t(new_name(kind)).into(), Shown::Default(kind)));
                }
                all.push(head(texts::TEMPLATES));
            }
            let own = names.get().into_iter().enumerate();
            all.extend(own.map(|(at, name)| line(name, Shown::Own(at))));
            all
        })
        .style(|s| s.width_full());
    Scroll::new(rows).style(move |s| {
        let c = app.colours();
        s.width_full()
            .flex_grow(1.0)
            .flex_basis(0.0)
            .min_height(0.0)
            .padding(4.0)
            .border(1.0)
            .border_radius(6.0)
            .border_color(c.border)
            .background(c.background)
    })
}

/// The name, the kind and the code of what was chosen.
fn details(app: App, what: What, shown: Shown) -> impl IntoView {
    let hint = Label::new(move || match (what, shown) {
        (_, Shown::Nothing) => app.t(texts::NONE_YET).into(),
        (_, Shown::Default(_)) => app.t(texts::H_DEFAULT_CODE).into(),
        (What::Templates, _) => app.t(texts::H_TEMPLATE).into(),
        (What::Abbreviations, _) => {
            fill(app.t(texts::H_ABBREVIATION), &[&Command::Abbreviation.keys()])
        }
    })
    .style(move |s| s.color(app.colours().muted).max_width_full().text_wrap());
    let mut parts = vec![hint.into_any()];
    if let Shown::Own(at) = shown {
        let one = app.draft.with_untracked(|s| what.all(s)[at].clone());
        let change = move |change: &dyn Fn(&mut Snippet)| {
            app.draft.update(|s| {
                if let Some(one) = what.all_mut(s).get_mut(at) {
                    change(one);
                }
            });
        };
        let name = RwSignal::new(one.name.clone());
        Effect::new(move |before: Option<()>| {
            let new = name.get();
            if before.is_some() {
                change(&|one| one.name = new.trim().into());
            }
        });
        let input = field(app, TextInput::new(name)).style(|s| s.width_full());
        if one == Snippet::default() {
            let id = input.view_id();
            Timer::next_frame(move || id.request_focus());
        }
        let kinds = what.kinds().into_iter();
        let kinds = choices(
            app,
            kinds.map(|kind| (kind, Rc::new(move || app.t(kind_name(kind))) as Name)).collect(),
            move || app.draft.with(|s| what.all(s).get(at).map_or(FileKind::Cpp, |one| one.kind)),
            move |kind| change(&|one| one.kind = kind),
        );
        let word = if what == What::Templates { texts::S_NAME } else { texts::S_WORD };
        parts.push(row(app, word, input).into_any());
        parts.push(row(app, texts::S_KIND, kinds).into_any());
    }
    if shown != Shown::Nothing {
        parts.push(code(app, what, shown).into_any());
    }
    Stack::vertical().children(parts).style(|s| s.size_full().gap(8.0))
}

fn code(app: App, what: What, shown: Shown) -> impl IntoView {
    let place = move |s: &mut Settings, new: String| match shown {
        Shown::Default(kind) => *s.default_code.of_mut(kind) = new,
        Shown::Own(at) => {
            if let Some(one) = what.all_mut(s).get_mut(at) {
                one.text = new;
            }
        }
        Shown::Nothing => {}
    };
    let start = app.draft.with_untracked(|s| match shown {
        Shown::Default(kind) => s.default_code.of(kind).clone(),
        Shown::Own(at) => what.all(s)[at].text.clone(),
        Shown::Nothing => String::new(),
    });
    let step = Indent { size: INDENT.len(), tabs: false };
    let on_tab = move |ed: &_, held| indent(ed, step, held);
    let editor = small_editor(app, &start, on_tab, move |new| app.draft.update(|s| place(s, new)));
    Stack::new().children(editor).style(move |s| {
        let c = app.colours();
        s.width_full()
            .flex_grow(1.0)
            .flex_basis(0.0)
            .min_height(0.0)
            .padding(4.0)
            .background(c.background)
            .border(1.0)
            .border_radius(6.0)
            .border_color(c.border)
            .focus_within(|s| s.border_color(c.primary))
    })
}
