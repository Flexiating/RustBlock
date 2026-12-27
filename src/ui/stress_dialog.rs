//! The stress test: which programs, how far it is, and the test on which they differ.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use floem::FileDialog;
use floem::prelude::*;
use floem::style::{CursorStyle, Style};
use rustblock_core::Language;
use rustblock_core::stress::{Finding, TESTS};

use super::drop_down::{Item, Owner, choice_box};
use super::tests_pane::{result_view, text_box, verdict_name};
use super::widgets::{box_look, field, keys_first, over_window, text_button};
use crate::app::App;
use crate::stress::{Partner, State, Stress};
use crate::texts::{self, Text, fill};

const WIDTH: f64 = 560.0;
const NAME: f64 = 136.0;
const CHOICE: f64 = 272.0;
/// More files than this are found with the button for another file.
const LISTED: usize = 16;

pub fn stress_dialog(app: App) -> impl IntoView {
    let stress = app.stress;
    let checked = Label::new(move || stress.checked.with(|path| name(path.as_deref())))
        .style(|s| s.min_width(0.0).text_ellipsis());
    let start = move || {
        if !Effect::untrack(|| stress.is_running()) {
            app.start_stress();
        }
    };
    let count = field(app, TextInput::new(stress.tests)).style(|s| s.width(80.0));
    let count = keys_first(Stack::new().children(count), move |key, _| {
        let enter = *key == Key::Named(NamedKey::Enter);
        if enter {
            start();
        }
        enter
    });
    let range = Label::new(move || {
        let (least, most) = TESTS.into_inner();
        fill(app.t(texts::SET_RANGE), &[&least.to_string(), &most.to_string()])
    })
    .style(move |s| {
        let c = app.colours();
        let good = stress.tests.with(|text| Stress::count(text).is_some());
        s.color(if good { c.muted } else { c.danger })
    });
    let count = Stack::horizontal().children((count, range)).style(|s| s.items_center().gap(12.0));
    let programs = Stack::vertical()
        .children((
            line(app, texts::STRESS_CHECKED, checked),
            line(app, texts::STRESS_GENERATOR, chooser(app, Partner::Generator)),
            line(app, texts::STRESS_BRUTE, chooser(app, Partner::Brute)),
            line(app, texts::STRESS_TESTS, count),
        ))
        .style(|s| s.width_full().gap(8.0));
    let about = Label::new(move || app.t(texts::STRESS_ABOUT))
        .style(move |s| s.width_full().text_wrap().color(app.colours().muted));
    let article = Label::new(move || app.t(texts::STRESS_ARTICLE))
        .style(move |s| {
            let c = app.colours();
            s.color(c.muted).cursor(CursorStyle::Pointer).hover(|s| s.color(c.primary))
        })
        .on_click(move |_| app.open_article());
    let running = Memo::new(move |_| stress.is_running());
    let shown = move |s: Style, when: bool| s.apply_if(running.get() != when, |s| s.hide());
    let buttons = Stack::horizontal()
        .children((
            text_button(app, texts::STRESS_START, true, start).style(move |s| shown(s, false)),
            text_button(app, texts::STOP, true, move || app.stop()).style(move |s| shown(s, true)),
            text_button(app, texts::CLOSE, false, move || app.close_overlay()),
            Empty::new().style(|s| s.flex_grow(1.0)),
            article,
        ))
        .style(|s| s.width_full().items_center().gap(8.0).flex_shrink(0.0));
    let result = Stack::new()
        .children(move || vec![result(app, stress.state.get()).into_any()])
        .style(|s| s.width_full());
    let result = Scroll::new(result).style(move |s| {
        let none = stress.state.with(|state| *state == State::None);
        s.width_full().min_height(0.0).flex_shrink(1.0).apply_if(none, |s| s.hide())
    });
    let content = Stack::vertical()
        .children((
            Label::new(move || app.t(texts::STRESS_TITLE)).style(|s| s.font_size(16.0)),
            about,
            programs,
            buttons,
            result,
        ))
        .style(move |s| {
            box_look(s, app.colours())
                .width(WIDTH)
                .max_width(96.pct())
                .max_height(92.pct())
                .padding(24.0)
                .gap(16.0)
                .keyboard_navigable()
        });
    let id = content.view_id();
    Timer::next_frame(move || id.request_focus());
    let content = content.on_event_stop(listener::KeyDown, move |cx, press| {
        // A button that has the keyboard takes Enter itself.
        if cx.phase.is_target() && press.key == Key::Named(NamedKey::Enter) {
            start();
        }
    });
    over_window(app, content, false)
}

fn line(app: App, name: Text, value: impl IntoView + 'static) -> impl IntoView {
    let name = Label::new(move || app.t(name))
        .style(move |s| s.width(NAME).flex_shrink(0.0).color(app.colours().muted));
    Stack::horizontal()
        .children((name, value))
        .style(|s| s.width_full().height(28.0).items_center().gap(8.0))
}

fn name(path: Option<&Path>) -> String {
    path.and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned()
}

/// The file of a partner, and a button that makes one while there is none.
fn chooser(app: App, partner: Partner) -> impl IntoView {
    let chosen = app.stress.of(partner);
    let choose = move |path: PathBuf| {
        chosen.set(Some(path));
        if let State::Missing(_) = app.stress.state.get_untracked() {
            app.stress.state.set(State::None);
        }
        app.keep_partners();
    };
    let owner = match partner {
        Partner::Generator => Owner::Generator,
        Partner::Brute => Owner::Brute,
    };
    let text = move || match chosen.get() {
        Some(path) => name(Some(&path)),
        None => app.t(texts::STRESS_CHOOSE).into(),
    };
    let choice = choice_box(app, owner, CHOICE, text, move || {
        let now = chosen.get_untracked();
        let mut items: Vec<Item> = files(app)
            .into_iter()
            .map(|path| {
                Item::choice(name(Some(&path)), now.as_ref() == Some(&path), move || {
                    choose(path.clone());
                })
            })
            .collect();
        if !items.is_empty() {
            items.push(Item::Line);
        }
        items.push(Item::choice(app.t(texts::STRESS_OTHER), false, move || {
            let dialog = FileDialog::new().title(app.t(texts::STRESS_CHOOSE));
            app.dialog_folder(dialog).open(move |file| {
                if let Some(path) = file.and_then(|file| file.paths().first().cloned()) {
                    choose(path);
                }
            });
        }));
        items
    });
    let new = text_button(app, texts::STRESS_NEW, false, move || app.new_partner(partner))
        .style(move |s| s.apply_if(chosen.with(Option::is_some), |s| s.hide()));
    Stack::horizontal().children((choice, new)).style(|s| s.items_center().gap(8.0))
}

/// The programs beside the one that is checked, and the open ones.
fn files(app: App) -> Vec<PathBuf> {
    let Some(checked) = app.stress.checked.get_untracked() else { return Vec::new() };
    let folder = checked.parent().unwrap_or(Path::new("."));
    let mut all: Vec<PathBuf> =
        std::fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path()).collect();
    all.sort();
    let open = app.tabs.with_untracked(|tabs| {
        tabs.iter().filter_map(|tab| tab.path.get_untracked()).collect::<Vec<_>>()
    });
    // The open ones first, because the list may be cut.
    let mut found: Vec<PathBuf> = Vec::new();
    for path in open.into_iter().chain(all) {
        if path != checked && Language::of(&path) != Language::Other && !found.contains(&path) {
            found.push(path);
        }
    }
    found.truncate(LISTED);
    found
}

fn result(app: App, state: State) -> impl IntoView {
    let says = move |text: String, colour: fn(&crate::theme::Palette) -> Color| {
        Label::new(text)
            .style(move |s| s.width_full().text_wrap().color(colour(app.colours())))
            .into_any()
    };
    let mut parts: Vec<Box<dyn View>> = Vec::new();
    match state {
        State::None => {}
        State::Missing(text) => parts.push(says(app.t(text).into(), |c| c.danger)),
        State::Building => {
            parts.push(says(app.t(texts::STRESS_BUILDING).into(), |c| c.muted));
        }
        State::Testing(test, all) => {
            let text = fill(app.t(texts::STRESSING), &[&test.to_string(), &all.to_string()]);
            parts.push(says(text, |c| c.muted));
        }
        State::Done(found) => match &*found {
            Finding::Stopped => {}
            Finding::AllSame(count) => {
                let text = fill(app.t(texts::STRESS_ALL), &[&count.to_string()]);
                parts.push(says(text, |c| c.success));
            }
            Finding::NotRandom => {
                parts.push(says(app.t(texts::STRESS_NOT_RANDOM).into(), |c| c.danger));
            }
            Finding::Generator { test, outcome } => {
                let verdict = verdict_name(app, &outcome.verdict);
                let text = fill(app.t(texts::STRESS_GENERATOR_BAD), &[&test.to_string(), &verdict]);
                parts.push(says(text, |c| c.danger));
                parts.push(result_view(app, outcome).into_any());
            }
            Finding::Brute { test, input, outcome } => {
                let verdict = verdict_name(app, &outcome.verdict);
                let text = fill(app.t(texts::STRESS_BRUTE_BAD), &[&test.to_string(), &verdict]);
                parts.push(says(text, |c| c.danger));
                parts.push(text_box(app, texts::TEST_INPUT, input, false).into_any());
                parts.push(result_view(app, outcome).into_any());
            }
            Finding::Bad { test, sample, outcome } => {
                let verdict = verdict_name(app, &outcome.verdict);
                let text = fill(app.t(texts::STRESS_BAD), &[&test.to_string(), &verdict]);
                let keep = Rc::new(sample.clone());
                let head = Stack::horizontal()
                    .children((
                        Label::new(text).style(move |s| {
                            s.flex_grow(1.0).font_size(14.0).color(app.colours().danger)
                        }),
                        text_button(app, texts::STRESS_KEEP, false, move || app.keep_found(&keep)),
                    ))
                    .style(|s| s.width_full().items_center().gap(8.0));
                parts.push(head.into_any());
                parts.push(text_box(app, texts::TEST_INPUT, &sample.input, false).into_any());
                parts.push(text_box(app, texts::STRESS_ANSWER, &sample.answer, false).into_any());
                parts.push(result_view(app, outcome).into_any());
            }
        },
    }
    Stack::vertical().children(parts).style(|s| s.width_full().gap(8.0))
}
