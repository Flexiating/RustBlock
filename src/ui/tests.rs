//! Uses the whole window the way a person does, without a screen.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use floem::headless::HeadlessHarness;
use floem::prelude::*;
use floem::reactive::{DiagnosticHook, DiagnosticKind, on_diagnostic};
use rustblock_core::files::Folders;
use rustblock_core::run::Ending;
use rustblock_core::samples::Verdict;
use rustblock_core::session::Store;
use tempfile::TempDir;

use super::drop_down::Owner;
use super::{menu_bar, window_view};
use crate::app::{App, Overlay, Panel, Section};
use crate::commands::Command;
use crate::jobs::Status;
use crate::samples::State;
use crate::tab::Tab;

pub(super) const MAIN: Modifiers =
    if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };

/// Where the toolbar begins, under the menu bar.
pub(super) const TOP: f64 = if menu_bar::HERE { menu_bar::HEIGHT } else { 0.0 };

pub(super) struct Page {
    pub(super) window: HeadlessHarness,
    pub(super) app: App,
    pub(super) home: TempDir,
    endless: std::rc::Rc<std::cell::Cell<bool>>,
    _hook: DiagnosticHook,
}

impl Page {
    pub(super) fn new() -> Self {
        Self::at(tempfile::tempdir().unwrap())
    }

    pub(super) fn at(home: TempDir) -> Self {
        let store = Store::open(&home.path().join("data")).ok();
        Self::from(home, store)
    }

    pub(super) fn from(home: TempDir, store: Option<Store>) -> Self {
        let folders = Folders { data: home.path().join("data"), cache: home.path().join("cache") };
        let app = std::rc::Rc::new(std::cell::Cell::new(None));
        let keep = app.clone();
        let mut window = HeadlessHarness::open(
            move |window| {
                let app = App::new(folders, store);
                keep.set(Some(app));
                window_view(app, window)
            },
            (1200.0, 760.0),
        );
        // Floem frees an editor's signals a moment before what reads them, and reports that. Only
        // its report of effects that run without end matters here.
        window.ignore_diagnostics();
        let endless = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = endless.clone();
        let hook =
            on_diagnostic(move |d| seen.set(seen.get() || d.kind == DiagnosticKind::RunLimit));
        let mut page = Self { window, app: app.get().unwrap(), home, endless, _hook: hook };
        page.wait(|app| app.tools.with_untracked(Option::is_some));
        // A test has no terminal program to open, and reads what the panel shows.
        page.app.settings.update(|s| s.environment.console_window = false);
        page
    }

    /// A file with this text, open.
    pub(super) fn with(name: &str, text: &str) -> (Self, Tab) {
        let mut page = Self::new();
        let tab = page.open(name, text);
        (page, tab)
    }

    pub(super) fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.home.path().join("bài tập").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    pub(super) fn open(&mut self, name: &str, text: &str) -> Tab {
        let path = self.file(name, text);
        let tab = self.app.open(&path).unwrap();
        self.step();
        tab
    }

    /// Lets the window work through what is waiting.
    pub(super) fn step(&mut self) {
        for _ in 0..3 {
            self.window.advance_clock(Duration::from_millis(20));
            self.window.rebuild();
        }
        assert!(!self.endless.get(), "an effect sets off itself");
    }

    #[track_caller]
    pub(super) fn wait(&mut self, done: impl Fn(App) -> bool) {
        let start = Instant::now();
        while !done(self.app) {
            assert!(start.elapsed() < Duration::from_secs(60), "it did not happen");
            std::thread::sleep(Duration::from_millis(5));
            self.step();
        }
    }

    pub(super) fn key(&mut self, key: NamedKey, modifiers: Modifiers) {
        self.window.key_press(Key::Named(key), Code::Unidentified, modifiers);
        self.step();
    }

    pub(super) fn command(&mut self, letter: &str) {
        self.window.key_press(Key::Character(letter.into()), Code::Unidentified, MAIN);
        self.step();
    }

    pub(super) fn write(&mut self, text: &str) {
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                self.key(NamedKey::Enter, Modifiers::empty());
            }
            // One at a time, like a keyboard.
            for letter in line.chars() {
                self.window.type_text(&letter.to_string());
            }
        }
        self.step();
    }

    pub(super) fn output(&self) -> String {
        self.app.jobs.output.get_untracked().text().to_string()
    }

    pub(super) fn overlay(&self) -> Option<Overlay> {
        self.app.overlay.get_untracked()
    }
}

pub(super) fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn types_with_indentation_and_saves() {
    let (mut page, tab) = Page::with("a.cpp", "");
    page.write("int main() {\nreturn 0;\n}");
    assert_eq!(tab.text().to_string(), "int main() {\n    return 0;\n}");
    assert!(tab.dirty.get_untracked());
    page.command("s");
    let path = tab.path.get_untracked().unwrap();
    assert_eq!(read(&path), "int main() {\n    return 0;\n}\n");
    assert!(!tab.dirty.get_untracked());

    page.command("z");
    assert!(tab.dirty.get_untracked());
}

#[test]
fn closes_what_is_opened_and_takes_it_back_in_one_step() {
    let (mut page, tab) = Page::with("a.cpp", "");
    let text = |tab: &Tab| tab.text().to_string();
    page.write("struct abc{");
    assert_eq!(text(&tab), "struct abc{};");
    page.write("\nint x;");
    assert_eq!(text(&tab), "struct abc{\n    int x;\n};");
    // Typing over the closing one, and the whole pair back with one undo.
    tab.select(tab.text().len()..tab.text().len());
    page.write("\ncout << \"a\";");
    assert!(text(&tab).ends_with("};\ncout << \"a\";"));
    page.write("(");
    assert!(text(&tab).ends_with(";()"));
    page.command("z");
    assert!(text(&tab).ends_with(";"));
    page.write("[");
    page.key(NamedKey::Backspace, Modifiers::empty());
    assert!(text(&tab).ends_with("\"a\";"));

    page.app.settings.update(|s| s.typing.brace_completion = false);
    page.write("(");
    assert!(text(&tab).ends_with(";("));
    page.app.settings.update(|s| s.typing.selection_completion = true);
    tab.select(0..6);
    page.write("(");
    assert!(text(&tab).starts_with("(struct) abc"));
    assert_eq!(tab.selection(), 1..7);
}

#[test]
fn names_that_fit_are_put_in() {
    let start = "struct Edge { int to; };\nint answer; void solve(int n) {}\n";
    let (mut page, tab) = Page::with("a.cpp", start);
    let end = |tab: &Tab| tab.text().to_string()[start.len()..].to_string();
    let none = Modifiers::empty();
    tab.select(start.len()..start.len());
    page.write("an");
    page.key(NamedKey::Tab, none);
    assert_eq!(end(&tab), "answer");
    // One undo takes the name away again, and a whole name leaves Enter alone.
    page.command("z");
    assert_eq!(end(&tab), "an");
    page.write("swer");
    page.key(NamedKey::Enter, none);
    assert_eq!(end(&tab), "answer\n");

    // A function with its brackets, and the cursor between them.
    page.write("sol");
    page.key(NamedKey::Enter, none);
    page.write("1);");
    assert_eq!(end(&tab), "answer\nsolve(1);");
    page.key(NamedKey::Enter, none);

    // Members, the second name, and Escape.
    page.write("Edge e; e.");
    page.key(NamedKey::Enter, none);
    assert!(end(&tab).ends_with("e.to"));
    page.write("; // an");
    page.key(NamedKey::Enter, none);
    assert!(end(&tab).ends_with("// an\n"));
    page.write("an");
    page.key(NamedKey::ArrowDown, none);
    page.key(NamedKey::ArrowUp, none);
    page.key(NamedKey::Escape, none);
    page.write("s");
    page.key(NamedKey::Enter, none);
    assert!(end(&tab).ends_with("\nans\n"));

    // Asked for with one letter.
    page.write("a");
    page.app.run(Command::Complete);
    page.step();
    page.key(NamedKey::Enter, none);
    assert!(end(&tab).ends_with("\nanswer") || end(&tab).ends_with("\nans"), "{}", end(&tab));
}

#[test]
fn a_program_asks_and_gets_an_answer() {
    let code = "#include <bits/stdc++.h>\nint main() { int n; std::cout << \"Nhập n: \" << std::flush; std::cin >> n; std::cout << n * 2 << '\\n'; }";
    let (mut page, tab) = Page::with("hỏi.cpp", code);
    page.key(NamedKey::F9, Modifiers::empty());
    page.wait(|app| app.jobs.output.get_untracked().text().to_string().contains("Nhập n: "));
    // The keyboard is already in the output.
    page.write("21\n");
    page.wait(|app| !app.jobs.is_busy());
    assert!(page.output().contains("42"), "{}", page.output());
    // What is typed too much does not change the code, but after a pause the keyboard is back.
    page.write("7\n");
    assert_eq!(tab.text().to_string(), code);
    std::thread::sleep(Duration::from_millis(1100));
    for _ in 0..80 {
        page.step();
    }
    page.write("x");
    assert_eq!(tab.text().len(), code.len() + 1);
    assert!(matches!(page.app.jobs.status.get_untracked(), Status::Ended(Ending::Finished(0), _)));
}

#[test]
fn stops_an_endless_program_and_stays_usable() {
    let (mut page, tab) =
        Page::with("a.cpp", "#include <cstdio>\nint main() { for (;;) puts(\"again\"); }");
    page.key(NamedKey::F9, Modifiers::empty());
    page.wait(|app| app.jobs.output.get_untracked().text().len() > 1000);
    page.app.run(Command::Stop);
    page.wait(|app| !app.jobs.is_busy());
    assert!(matches!(page.app.jobs.status.get_untracked(), Status::Ended(Ending::Stopped, _)));
    tab.focus();
    page.step();
    page.write("x");
    assert!(tab.text().to_string().contains('x'));
}

#[test]
fn an_error_leads_to_its_line() {
    let (mut page, tab) = Page::with("a.cpp", "int main() {\n    return y;\n}\n");
    page.key(NamedKey::F9, Modifiers::empty());
    page.wait(|app| !app.jobs.is_busy());
    assert_eq!(page.app.panel.get_untracked(), Panel::Messages);
    assert_eq!(page.app.jobs.problems.with_untracked(Vec::len), 1);
    page.app.go_to_problem(0);
    page.step();
    assert_eq!(tab.offset(), "int main() {\n    return ".len());
}

#[test]
fn runs_python_and_shows_its_error() {
    let (mut page, _) = Page::with("a.py", "print('chào')\nprint(1 // 0)\n");
    page.key(NamedKey::F9, Modifiers::empty());
    page.wait(|app| !app.jobs.is_busy());
    assert!(page.output().contains("chào"));
    let line = page.app.jobs.problems.with_untracked(|all| all.first().map(|p| p.diagnostic.line));
    assert_eq!(line, Some(2));
}

#[test]
fn finds_and_replaces() {
    let (mut page, tab) = Page::with("a.cpp", "int a, ab, b;\n");
    page.command("f");
    page.write("a");
    assert_eq!(page.app.find.matches.with_untracked(Vec::len), 2);
    assert_eq!(tab.selection(), 4..5);
    page.key(NamedKey::Enter, Modifiers::empty());
    assert_eq!(tab.selection(), 7..8);
    page.app.find.with.set("x".into());
    page.app.find.replace_all(page.app);
    page.step();
    assert_eq!(tab.text().to_string(), "int x, xb, b;\n");
    page.key(NamedKey::Escape, Modifiers::empty());
    assert!(!page.app.find.open.get_untracked());
    // The keyboard is back in the code.
    page.write("y");
    assert!(tab.text().to_string().contains('y'));
}

#[test]
fn opens_a_file_by_name_and_goes_to_a_line() {
    let mut page = Page::new();
    page.file("một.cpp", "1\n2\n3\n");
    let two = page.file("sâu/hai.cpp", "");
    let folder = page.home.path().join("bài tập");
    page.app.open_folder(folder);
    page.wait(|app| app.rows.with_untracked(Vec::len) == 2);
    page.command("p");
    page.wait(|app| app.all_files.with_untracked(Vec::len) == 2);
    page.write("hai");
    page.key(NamedKey::Enter, Modifiers::empty());
    assert!(page.overlay().is_none());
    assert_eq!(page.app.active_tab().unwrap().path.get_untracked(), Some(two));

    page.command("p");
    page.write("mot");
    page.key(NamedKey::Escape, Modifiers::empty());
    assert!(page.overlay().is_none());
    let tab = page.app.open(&page.home.path().join("bài tập/một.cpp")).unwrap();
    page.step();
    page.command("p");
    page.write(":3");
    page.key(NamedKey::Enter, Modifiers::empty());
    assert_eq!(tab.offset(), 4);
    page.command("g");
    page.write("2");
    page.key(NamedKey::Enter, Modifiers::empty());
    assert_eq!(tab.offset(), 2);
}

#[test]
fn asks_before_it_closes_unsaved_work() {
    let (mut page, tab) = Page::with("a.cpp", "");
    page.write("x");
    page.command("w");
    assert!(matches!(page.overlay(), Some(Overlay::Dialog(_))));
    page.key(NamedKey::Escape, Modifiers::empty());
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 1);
    page.command("w");
    // Enter takes the first choice: save.
    page.key(NamedKey::Enter, Modifiers::empty());
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 0);
    assert_eq!(read(&tab.path.get_untracked().unwrap()), "x\n");
}

#[test]
fn does_not_write_over_a_change_from_another_program() {
    let (mut page, tab) = Page::with("a.cpp", "one");
    page.write("x");
    let path = tab.path.get_untracked().unwrap();
    std::fs::write(&path, "from another program").unwrap();
    page.command("s");
    assert!(matches!(page.overlay(), Some(Overlay::Dialog(_))));
    assert_eq!(read(&path), "from another program");
}

#[test]
fn unsaved_work_is_back_after_a_restart() {
    let (mut page, _) = Page::with("a.cpp", "saved");
    page.write("un");
    page.app.run(Command::NewFile);
    page.step();
    page.write("never saved");
    assert!(page.app.may_leave());
    let Page { window, home, .. } = page;
    drop(window);

    // A program that another test starts can hold the lock of the closed window for a moment.
    let store = (0..200).find_map(|_| {
        std::thread::sleep(Duration::from_millis(10));
        Store::open(&home.path().join("data")).ok().filter(|store| !store.load().tabs.is_empty())
    });
    let mut page = Page::from(home, store);
    // The keyboard is in the code at once.
    page.write("!");
    let texts: Vec<_> =
        page.app.tabs.with_untracked(|all| all.iter().map(|t| t.text().to_string()).collect());
    assert_eq!(texts, ["unsaved", "never saved!"]);
    assert_eq!(page.app.active_tab().unwrap().text().to_string(), "never saved!");
}

#[test]
fn settings_open_change_and_close() {
    let mut page = Page::new();
    let sections = [
        (Command::Compiler, Section::Compiler),
        (Command::EditorSettings, Section::Editor),
        (Command::DebuggerSettings, Section::Debugger),
        (Command::Environment, Section::Environment),
    ];
    for (command, section) in sections {
        page.app.run(command);
        page.step();
        assert!(matches!(page.overlay(), Some(Overlay::Settings(now)) if now == section));
        page.key(NamedKey::Escape, Modifiers::empty());
        assert!(page.overlay().is_none());
    }
    // Escape drops what was changed, also the size of the text.
    let before = page.app.settings.get_untracked();
    page.command(",");
    page.app.draft.update(|s| {
        s.compiler.wextra = true;
        s.font_size = 20;
    });
    page.step();
    assert_eq!(page.app.settings.get_untracked(), before);
    page.key(NamedKey::Escape, Modifiers::empty());
    assert_eq!(page.app.settings.get_untracked(), before);
    // It starts again from what counts, and Enter accepts.
    page.command(",");
    assert_eq!(page.app.draft.get_untracked(), before);
    page.app.draft.update(|s| s.light = true);
    page.step();
    page.key(NamedKey::Enter, Modifiers::empty());
    assert!(page.overlay().is_none());
    assert!(page.app.settings.with_untracked(|s| s.light && !s.compiler.wextra));
    let kept = std::fs::metadata(page.home.path().join("data/settings.json")).is_ok();
    assert!(kept);
}

#[test]
fn without_a_place_for_recovery_it_asks_before_closing() {
    let home = tempfile::tempdir().unwrap();
    // A file where the folder should be.
    std::fs::write(home.path().join("data"), "").unwrap();
    let mut page = Page::at(home);
    assert!(page.app.may_leave());
    page.app.run(Command::NewFile);
    page.step();
    page.write("x");
    assert!(!page.app.may_leave());
    assert!(matches!(page.overlay(), Some(Overlay::Dialog(_))));
}

#[test]
fn the_file_list_follows_the_pointer() {
    let mut page = Page::new();
    let edge = page.app.sidebar_width.get_untracked() - 2.0;
    page.window.pointer_down(edge, 400.0);
    for x in [10.0, 30.0, 60.0] {
        page.window.pointer_move(edge + x, 400.0);
    }
    page.step();
    page.window.pointer_move(edge + 80.0, 400.0);
    page.window.pointer_up(edge + 80.0, 400.0);
    page.step();
    assert_eq!(page.app.sidebar_width.get_untracked(), 280.0);
}

#[test]
fn one_can_read_while_a_program_prints() {
    let (mut page, _) = Page::with(
        "a.cpp",
        "#include <cstdio>\nint main() { for (long i = 0;; i++) printf(\"%ld\\n\", i); }",
    );
    let top = |page: &Page| {
        page.app.jobs.output_editor.get_untracked().unwrap().viewport.get_untracked().y0
    };
    page.key(NamedKey::F9, Modifiers::empty());
    page.wait(|app| app.jobs.output_cut.get_untracked());
    page.step();
    let end = top(&page);
    assert!(end > 1000.0);

    page.window.scroll_up(600.0, 650.0, 400.0);
    page.step();
    let (reading, text) = (top(&page), page.output());
    assert!(reading < end - 300.0, "{reading} {end}");
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(10));
        page.step();
    }
    assert_eq!(top(&page), reading);
    assert!(page.output() == text);

    page.window.scroll_down(600.0, 650.0, 900.0);
    page.step();
    page.wait(|app| app.jobs.follow.get_untracked());
    let before = page.output();
    page.wait(move |app| app.jobs.output.get_untracked().text().to_string() != before);
    page.app.run(Command::Stop);
    page.wait(|app| !app.jobs.is_busy());
}

/// A page whose Output panel is laid out, with no program.
fn with_output() -> Page {
    let (mut page, _) = Page::with("a.cpp", "");
    page.app.show_panel(Panel::Program);
    page.wait(|app| {
        let editor = app.jobs.output_editor.get_untracked();
        editor.is_some_and(|editor| editor.viewport.get_untracked().height() > 0.0)
    });
    page
}

#[test]
fn an_answer_below_the_view_scrolls_into_it() {
    let mut page = with_output();
    let jobs = page.app.jobs;
    let mut text = String::new();
    for i in 0..40 {
        // What a person types ends its line only with the answer.
        for part in [format!("b{i}"), format!("\ngot b{i}\n")] {
            text += &part;
            jobs.show_output(&text);
            page.step();
            page.step();
            let editor = jobs.output_editor.get_untracked().unwrap();
            let end = (editor.last_vline().get() + 1) as f64 * f64::from(editor.line_height(0));
            let shown = editor.viewport.get_untracked().y1;
            assert!(shown >= end - 1.0, "after {part:?}: {shown} of {end}");
        }
    }
}

#[test]
fn new_output_leaves_a_reader_in_place() {
    let mut page = with_output();
    let jobs = page.app.jobs;
    let mut text: String = (0..200).map(|i| format!("{i}\n")).collect();
    jobs.show_output(&text);
    page.step();
    page.step();
    page.window.scroll_up(600.0, 650.0, 400.0);
    for _ in 0..10 {
        page.step();
    }
    let top = || jobs.output_editor.get_untracked().unwrap().viewport.get_untracked().y0;
    let reading = top();
    assert!(!jobs.follow.get_untracked() && reading > 1000.0, "{reading}");
    // The end of a program shows its last output, wherever the person reads. The cursor is at 0.
    text += "the end\n";
    jobs.show_output(&text);
    for _ in 0..10 {
        page.step();
        assert_eq!(top(), reading);
    }
}

#[test]
fn as_many_lines_as_before_are_drawn_again() {
    let mut page = with_output();
    let jobs = page.app.jobs;
    // A long output loses its first lines, so other text comes to the same places.
    let text = |from: usize| -> String { (from..from + 200).map(|i| format!("{i}\n")).collect() };
    jobs.show_output(&text(1000));
    for _ in 0..100 {
        page.step();
    }
    for i in 0..5 {
        page.window.clear_paint_request();
        jobs.show_output(&text(1200 + i));
        page.window.process_update_no_paint();
        assert!(page.window.paint_requested(), "{i}");
        page.step();
    }
}

#[test]
fn a_selection_in_the_output_survives_new_output() {
    use floem::views::editor::core::selection::Selection;
    let mut page = with_output();
    let jobs = page.app.jobs;
    jobs.show_output("một\nhai\nba\n");
    page.step();
    let editor = jobs.output_editor.get_untracked().unwrap();
    let select = |from, to| {
        editor.cursor.update(|c| {
            c.set_insert(Selection::region(
                from,
                to,
                floem::views::editor::core::cursor::CursorAffinity::Backward,
            ))
        })
    };
    let selected = || editor.cursor.with_untracked(|c| c.get_selection());
    select(0, 5);
    jobs.show_output("một\nhai\nba\nbốn\n");
    page.step();
    assert_eq!(selected(), Some((0, 5)));
    // A new run starts with less text than the cursor was in.
    select(8, 12);
    jobs.show_output("a");
    page.step();
    assert!(selected().is_none_or(|(a, b)| a.max(b) <= 1), "{:?}", selected());
}

const DOUBLES: &str = "#include <bits/stdc++.h>\nusing namespace std;\nint main() {\n    int n;\n    cin >> n;\n    int twice = n * 2;\n    cout << twice << '\\n';\n}\n";

fn verdicts(tab: &Tab) -> Vec<Option<Verdict>> {
    let all = tab.tests.list.get_untracked();
    all.iter()
        .map(|test| match test.state.get_untracked() {
            State::Done(outcome) => Some(outcome.verdict.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn writes_tests_and_runs_them_all() {
    let (mut page, tab) = Page::with("đôi.cpp", DOUBLES);
    // Without tests, the keys show where to add one.
    let all = MAIN | Modifiers::SHIFT;
    page.window.key_press(Key::Character("T".into()), Code::Unidentified, all);
    page.step();
    assert!(page.app.tests.get_untracked() && !page.app.jobs.is_busy());
    for (input, answer) in [("21", "42"), ("5", "11")] {
        page.app.add_test(&tab);
        page.step();
        // The keyboard is in the new input at once.
        page.write(input);
        let test = tab.tests.opened().unwrap();
        assert_eq!(test.input.get_untracked(), input);
        test.answer.set(answer.into());
        page.app.tests_changed(&tab);
    }
    assert_eq!(tab.text().to_string(), DOUBLES);
    tab.tests.open.set(None);
    page.app.run(Command::Test);
    page.wait(|app| !app.jobs.is_busy());
    assert_eq!(page.app.jobs.status.get_untracked(), Status::Tested(1, 2));
    let seen = verdicts(&tab);
    assert_eq!(seen[0], Some(Verdict::Passed));
    assert!(matches!(seen[1], Some(Verdict::Wrong(_))), "{seen:?}");
    // The wrong one is shown.
    let second = tab.tests.list.with_untracked(|all| all[1]);
    assert_eq!(tab.tests.open.get_untracked(), Some(second.id));
    page.step();

    // They are still there after closing the file.
    let path = tab.path.get_untracked().unwrap();
    page.app.close(tab.id);
    page.step();
    let tab = page.app.open(&path).unwrap();
    page.step();
    let samples = tab.tests.snapshot(Some(&path));
    assert_eq!(samples.tests.len(), 2);
    assert_eq!(samples.tests[1].answer, "11");
}

#[test]
fn a_changed_test_forgets_its_result_and_an_error_stops_all() {
    let (mut page, tab) = Page::with("a.cpp", DOUBLES);
    page.app.add_test(&tab);
    page.step();
    page.write("1");
    page.app.run(Command::Test);
    page.wait(|app| !app.jobs.is_busy());
    assert_eq!(verdicts(&tab), [Some(Verdict::Ran)]);
    page.key(NamedKey::Tab, Modifiers::empty());
    page.write("2");
    assert_eq!(verdicts(&tab), [None]);
    let sample = tab.tests.opened().unwrap().sample();
    assert_eq!((sample.input.as_str(), sample.answer.as_str()), ("1", "2"));

    tab.select(0..0);
    tab.focus();
    page.step();
    page.write("!");
    page.app.run(Command::Test);
    page.wait(|app| !app.jobs.is_busy());
    assert_eq!(page.app.panel.get_untracked(), Panel::Messages);
    assert_eq!(tab.tests.list.with_untracked(|all| all[0].state.get_untracked()), State::New);
}

#[test]
fn tests_of_a_new_file_are_back_after_a_restart() {
    let mut page = Page::new();
    page.app.run(Command::NewFile);
    page.step();
    let tab = page.app.active_tab().unwrap();
    page.app.run(Command::Tests);
    page.app.add_test(&tab);
    page.step();
    page.write("7");
    let kept = tab.tests.snapshot(None);
    assert_eq!(kept.tests[0].input, "7");
    assert!(page.app.may_leave());
    let Page { window, home, .. } = page;
    drop(window);
    let store = (0..200).find_map(|_| {
        std::thread::sleep(Duration::from_millis(10));
        Store::open(&home.path().join("data")).ok().filter(|store| !store.load().tabs.is_empty())
    });
    let page = Page::from(home, store);
    assert_eq!(page.app.active_tab().unwrap().tests.snapshot(None), kept);
}

#[test]
fn debugs_from_a_breakpoint_line_by_line() {
    let (mut page, tab) = Page::with("a.cpp", DOUBLES);
    tab.select(DOUBLES.find("int twice").unwrap()..DOUBLES.find("int twice").unwrap());
    page.key(NamedKey::F5, Modifiers::empty());
    // The breakpoint stays with its line.
    tab.select(0..0);
    page.key(NamedKey::Enter, Modifiers::empty());
    assert_eq!(crate::debug::lines(&tab).into_iter().collect::<Vec<_>>(), [7]);

    page.key(NamedKey::F8, Modifiers::empty());
    page.wait(|app| app.is_debugging());
    page.write("21\n");
    page.wait(|app| app.debug.pause.with_untracked(Option::is_some));
    assert_eq!(page.app.panel.get_untracked(), Panel::Debugger);
    let pause = page.app.debug.pause.get_untracked().unwrap();
    assert_eq!((pause.frames[0].line, pause.locals[0].value.as_str()), (7, "21"));
    let now = tab.marks.borrow().now.unwrap();
    assert_eq!(tab.text().to_string()[now..].lines().next(), Some("    int twice = n * 2;"));

    page.key(NamedKey::F7, Modifiers::empty());
    page.wait(|app| {
        app.debug.pause.with_untracked(|p| p.as_ref().is_some_and(|p| p.frames[0].line == 8))
    });
    let pause = page.app.debug.pause.get_untracked().unwrap();
    assert!(pause.locals.iter().any(|v| v.name == "twice" && v.value == "42"));
    page.key(NamedKey::F8, Modifiers::empty());
    page.wait(|app| !app.jobs.is_busy());
    assert!(page.output().contains("42"), "{}", page.output());
    assert_eq!(page.app.panel.get_untracked(), Panel::Program);
    assert_eq!(tab.marks.borrow().now, None);
}

#[test]
fn debugs_with_the_open_test_and_stops() {
    let (mut page, tab) = Page::with("a.cpp", DOUBLES);
    page.app.run(Command::Tests);
    page.app.add_test(&tab);
    page.step();
    page.write("4");
    // Without a breakpoint it stops at the start.
    page.key(NamedKey::F8, Modifiers::empty());
    let paused = |app: App| app.debug.pause.with_untracked(Option::is_some);
    page.wait(paused);
    for line in [5, 6, 7] {
        page.key(NamedKey::F7, Modifiers::empty());
        page.wait(move |app| {
            app.debug.pause.with_untracked(|p| p.as_ref().is_some_and(|p| p.frames[0].line >= line))
        });
    }
    let pause = page.app.debug.pause.get_untracked().unwrap();
    assert!(pause.locals.iter().any(|v| v.name == "twice" && v.value == "8"), "{pause:?}");
    page.app.run(Command::Stop);
    page.wait(|app| !app.jobs.is_busy());
    assert!(!paused(page.app));
}

#[test]
fn python_is_not_debugged() {
    let (mut page, _) = Page::with("a.py", "print(1)\n");
    page.key(NamedKey::F8, Modifiers::empty());
    assert!(matches!(page.overlay(), Some(Overlay::Dialog(_))));
}

#[test]
fn builds_rebuilds_and_runs_the_last_program() {
    let (mut page, tab) = Page::with("a.cpp", "#include <cstdio>\nint main() { puts(\"one\"); }\n");
    let log = |page: &Page| -> Vec<String> {
        page.app.jobs.build_log.with_untracked(|all| all.iter().map(|l| l.text.clone()).collect())
    };
    // Not built yet: it asks, and Enter builds and runs.
    page.key(NamedKey::F10, MAIN);
    page.wait(|app| app.overlay.with_untracked(Option::is_some));
    page.key(NamedKey::Enter, Modifiers::empty());
    page.wait(|app| matches!(app.jobs.status.get_untracked(), Status::Ended(..)));
    assert!(page.output().starts_with("one"), "{}", page.output());

    page.key(NamedKey::F9, MAIN);
    page.wait(|app| !app.jobs.is_busy());
    assert_eq!(page.app.panel.get_untracked(), Panel::BuildLog);
    assert!(log(&page).contains(&"Target is up to date.".to_string()));
    page.key(NamedKey::F11, MAIN);
    page.wait(|app| !app.jobs.is_busy());
    let all = log(&page);
    assert!(all[0].contains("Build file: a.cpp") && all[1].contains("-O2"), "{all:?}");
    assert!(all.last().unwrap().starts_with("0 error(s), 0 warning(s)"), "{all:?}");

    // What was typed since is neither built nor saved.
    let path = tab.path.get_untracked().unwrap();
    tab.focus();
    page.step();
    page.write("wrong");
    page.key(NamedKey::F10, MAIN);
    page.wait(|app| matches!(app.jobs.status.get_untracked(), Status::Ended(..)));
    assert!(page.output().starts_with("one"), "{}", page.output());
    assert!(tab.dirty.get_untracked() && !read(&path).contains("wrong"));
}

#[test]
fn a_program_says_how_it_ended() {
    let (mut page, _) =
        Page::with("a.cpp", "#include <cstdio>\nint main() { printf(\"hi\"); return 3; }");
    page.key(NamedKey::F9, Modifiers::empty());
    page.wait(|app| !app.jobs.is_busy());
    let output = page.output();
    assert!(output.starts_with("hi\n\nProcess returned 3 (0x3)   execution time : "), "{output}");
    assert_eq!(page.app.panel.get_untracked(), Panel::Program);
}

#[test]
fn comments_and_duplicates_lines() {
    let (mut page, tab) = Page::with("a.cpp", "a;\n  b;\n");
    let shift = MAIN | Modifiers::SHIFT;
    let mut press = |letter: &str, held| {
        page.window.key_press(Key::Character(letter.into()), Code::Unidentified, held);
        page.step();
    };
    tab.select(0..6);
    press("C", shift);
    assert_eq!(tab.text().to_string(), "//a;\n//  b;\n");
    press("X", shift);
    assert_eq!(tab.text().to_string(), "a;\n  b;\n");
    tab.select(4..4);
    press("d", MAIN);
    assert_eq!(tab.text().to_string(), "a;\n  b;\n  b;\n");
    assert_eq!(tab.selection(), 4..4);
    tab.select(0..1);
    press("d", MAIN);
    assert_eq!(tab.text().to_string(), "aa;\n  b;\n  b;\n");
    page.app.run(Command::Undo);
    page.step();
    assert_eq!(tab.text().to_string(), "a;\n  b;\n  b;\n");
    page.app.run(Command::Redo);
    page.step();
    assert_eq!(tab.text().to_string(), "aa;\n  b;\n  b;\n");
}

#[test]
fn saves_every_file() {
    let (mut page, one) = Page::with("a.cpp", "");
    page.write("1");
    let two = page.open("b.cpp", "");
    page.write("2");
    page.window.key_press(Key::Character("S".into()), Code::Unidentified, MAIN | Modifiers::SHIFT);
    page.step();
    for (tab, text) in [(one, "1\n"), (two, "2\n")] {
        assert!(!tab.dirty.get_untracked());
        assert_eq!(read(&tab.path.get_untracked().unwrap()), text);
    }
}

#[cfg(unix)]
#[test]
fn the_end_of_the_input_still_reaches_a_program() {
    let code = "#include <cstdio>\nint main() { while (getchar() != EOF); puts(\"end\"); }";
    let (mut page, tab) = Page::with("a.cpp", code);
    page.key(NamedKey::F9, Modifiers::empty());
    page.wait(|app| app.jobs.running().is_some());
    page.step();
    page.window.key_press(Key::Character("d".into()), Code::Unidentified, Modifiers::CONTROL);
    page.wait(|app| !app.jobs.is_busy());
    assert!(page.output().contains("end"), "{}", page.output());
    assert_eq!(tab.text().to_string(), code);
}

#[test]
fn keys_in_the_find_field_leave_the_code_alone() {
    let (mut page, tab) = Page::with("a.cpp", "a b");
    page.write("x");
    page.command("f");
    page.write("find");
    page.command("a");
    page.command("x");
    page.command("z");
    assert_eq!(tab.text().to_string(), "xa b");
    page.write("b");
    assert!(page.app.find.wanted.get_untracked().ends_with('b'));
}

#[test]
fn panes_and_recent_files_are_back_after_a_restart() {
    let mut page = Page::new();
    let a = page.file("a.cpp", "");
    let b = page.file("b.cpp", "");
    page.app.open(&a);
    page.app.open(&b);
    page.app.open(&a);
    page.key(NamedKey::F2, Modifiers::SHIFT);
    page.key(NamedKey::F2, Modifiers::empty());
    assert!(!page.app.logs.get_untracked() && !page.app.sidebar.get_untracked());
    page.app.tests_width.set(300.0);
    page.step();
    assert!(page.app.may_leave());
    let Page { window, home, .. } = page;
    drop(window);
    let page = Page::at(home);
    assert_eq!(page.app.recent.get_untracked(), [a, b]);
    assert!(!page.app.logs.get_untracked() && !page.app.sidebar.get_untracked());
    assert_eq!(page.app.tests_width.get_untracked(), 300.0);
}

#[test]
fn two_windows_share_the_recent_files() {
    let first = Page::new();
    let (a, b) = (first.file("a.cpp", ""), first.file("b.cpp", ""));
    let Page { window, app, home, endless, _hook } = first;
    let folder = home.path().to_path_buf();
    let store = Store::open(&folder.join("data")).ok();
    app.open(&a);
    let _keep = (window, endless, _hook);
    let second = Page::from(home, store);
    second.app.open(&b);
    app.open(&second.file("c.cpp", ""));
    let names: Vec<_> = app
        .recent
        .get_untracked()
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["c.cpp", "b.cpp", "a.cpp"]);
}

#[test]
fn the_toolbar_stays_in_the_window() {
    let (mut page, _) = Page::with("a.cpp", "");
    for width in [1366.0, 1200.0, 720.0] {
        page.window.set_size(width, 700.0);
        page.step();
        let light = page.app.settings.with_untracked(|s| s.light);
        page.window.click(width - 20.0, TOP + 19.0);
        page.step();
        assert_ne!(page.app.settings.with_untracked(|s| s.light), light, "{width}");
    }
    // The first button opens a menu, and its first row is a C++ file.
    page.window.click(20.0, TOP + 19.0);
    page.step();
    page.key(NamedKey::ArrowDown, Modifiers::empty());
    page.key(NamedKey::Enter, Modifiers::empty());
    page.step();
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 2);
}

#[test]
fn the_open_files_are_in_the_management() {
    let (mut page, one) = Page::with("a.cpp", "");
    let two = page.open("b.cpp", "");
    let (tabs, first) = (TOP + 38.0 + 26.0 + 14.0, TOP + 38.0 + 26.0 + 28.0 + 14.0);
    page.window.click(90.0, tabs);
    page.step();
    page.window.click(60.0, first);
    page.step();
    assert_eq!(page.app.active.get_untracked(), Some(one.id));
    page.window.click(60.0, first + 24.0);
    page.step();
    assert_eq!(page.app.active.get_untracked(), Some(two.id));
}

#[test]
fn a_recent_file_that_is_gone_leaves_the_list() {
    let mut page = Page::new();
    let (a, b) = (page.file("a.cpp", ""), page.file("b.cpp", ""));
    for path in [&a, &b] {
        let tab = page.app.open(path).unwrap();
        page.app.close(tab.id);
        page.step();
    }
    std::fs::remove_file(&b).unwrap();
    page.app.open_recent(&b);
    page.step();
    assert!(matches!(page.overlay(), Some(Overlay::Dialog(_))));
    assert_eq!(page.app.recent.get_untracked(), std::slice::from_ref(&a));
    page.key(NamedKey::Escape, Modifiers::empty());
    page.app.open_recent(&a);
    page.step();
    assert_eq!(page.app.active_tab().unwrap().path.get_untracked(), Some(a));
}

#[test]
fn about_says_whose_it_is() {
    use rustblock_core::settings::UiLanguage;
    let mut page = Page::new();
    for language in [UiLanguage::Vietnamese, UiLanguage::English] {
        page.app.change_settings(|s| s.language = language);
        page.app.run(Command::About);
        page.step();
        let Some(Overlay::Dialog(about)) = page.overlay() else { panic!("no dialog") };
        assert!(about.body.contains("Minhfxb CP") && about.body.contains("Code::Blocks"));
        assert!(about.body.contains(env!("CARGO_PKG_VERSION")));
        page.app.close_overlay();
        page.step();
    }
}

#[test]
fn watches_and_runs_to_the_cursor() {
    let (mut page, tab) = Page::with("a.cpp", DOUBLES);
    page.app.run(Command::Tests);
    page.app.add_watch(" n + 1 ");
    page.app.add_watch("n + 1");
    page.app.add_watch("");
    let line = DOUBLES.find("int twice").unwrap();
    tab.select(line..line);
    page.key(NamedKey::F4, Modifiers::empty());
    page.wait(|app| app.is_debugging());
    page.write("21\n");
    let paused = |app: App| app.debug.pause.get_untracked();
    page.wait(|app| paused(app).is_some());
    let pause = paused(page.app).unwrap();
    // Neither at the start, although there is no breakpoint, nor does one stay behind.
    assert_eq!(pause.frames[0].line, 6);
    assert!(tab.breakpoint_lines(&tab.text()).is_empty());
    assert!(page.app.shows_watches());
    let watched = |app: App| -> Vec<(String, String)> {
        let pause = paused(app).unwrap();
        pause.watches.iter().map(|w| (w.name.clone(), w.value.clone())).collect()
    };
    assert_eq!(watched(page.app), [("n + 1".into(), "22".into())]);
    page.app.add_watch("nothing");
    page.wait(|app| watched(app).len() == 2);
    assert!(watched(page.app)[1].1.starts_with('<'));
    page.app.remove_watch("n + 1");
    page.wait(|app| watched(app).len() == 1);
    page.key(NamedKey::F8, Modifiers::empty());
    page.wait(|app| !app.jobs.is_busy());
    assert!(page.output().contains("42"), "{}", page.output());
    assert!(!page.app.shows_watches());
    // Once is enough.
    assert!(page.app.debug.note.get_untracked());
    page.app.tell_about_projects();
    assert!(!page.app.debug.note.get_untracked());
}

#[test]
fn finds_in_all_files() {
    let (mut page, tab) = Page::with("a.cpp", "int dem;\n");
    page.file("b/c.cpp", "// đếm\nint x; // dem\n");
    let command = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };
    tab.select(4..7);
    page.window.key_press(
        Key::Character("F".into()),
        Code::Unidentified,
        command | Modifiers::SHIFT,
    );
    page.step();
    assert!(matches!(page.overlay(), Some(Overlay::FindInFiles)));
    // What was selected is looked for, and the keyboard is in the field.
    page.key(NamedKey::Enter, Modifiers::empty());
    assert!(page.overlay().is_none());
    let hits = |app: App| app.search.hits.get_untracked();
    page.wait(|app| hits(app).is_some());
    assert_eq!(page.app.panel.get_untracked(), Panel::Search);
    let found = hits(page.app).unwrap();
    let seen: Vec<_> = found.iter().map(|hit| (hit.line, hit.column)).collect();
    assert_eq!(seen, [(0, 4), (1, 10)]);
    // The file is changed before the line is opened.
    std::fs::write(&found[1].path, "ế\nxxxxxxxxếếế\n").unwrap();
    page.app.search.open(page.app, &found[1]);
    page.step();
    let tab = page.app.active_tab().unwrap();
    assert_eq!(tab.path.get_untracked().as_ref(), Some(&found[1].path));
    assert_eq!(tab.text().line_of_offset(tab.offset()), 1);
}

#[test]
fn an_unfinished_number_keeps_the_old_one() {
    let mut page = Page::new();
    page.app.open_settings(Section::Tests);
    page.step();
    let limit = |page: &Page| page.app.draft.with_untracked(|s| s.time_limit_ms);
    assert_eq!(limit(&page), 1000);
    let clear = |page: &mut Page| {
        page.key(NamedKey::End, Modifiers::empty());
        for _ in 0..3 {
            page.key(NamedKey::Backspace, Modifiers::empty());
        }
    };
    // In the only field, which is in the first row of the page.
    page.window.click(520.0, 90.0);
    clear(&mut page);
    page.write("2,5");
    assert_eq!(limit(&page), 2500);
    clear(&mut page);
    page.write("0");
    assert_eq!(limit(&page), 1000);
    clear(&mut page);
    page.write("x");
    assert_eq!(limit(&page), 1000);
    // The default is written into the field, also after a number that was no number.
    clear(&mut page);
    page.write("3");
    assert_eq!(limit(&page), 3000);
    page.app.draft.update(|s| s.time_limit_ms = 1000);
    page.step();
    page.write("0");
    assert_eq!(limit(&page), 10_000);
    // A click beside the dialog drops it all.
    page.window.click(20.0, 700.0);
    page.step();
    assert!(page.overlay().is_none());
    assert_eq!(page.app.settings.with_untracked(|s| s.time_limit_ms), 1000);
}

#[test]
#[cfg_attr(target_os = "macos", ignore = "the menus are at the top of the screen")]
fn the_menus_of_the_window_work_with_the_pointer_and_the_keys() {
    let (mut page, tab) = Page::with("bai1.cpp", "int main() {}");
    let open = |page: &Page| Effect::untrack(|| page.app.menus.owner());

    // File, New, C/C++ source.
    page.window.click(24.0, 13.0);
    page.step();
    assert_eq!(open(&page), Some(Owner::Bar(0)));
    page.window.pointer_move(60.0, 26.0 + 4.0 + 13.0);
    page.step();
    page.window.click(360.0, 26.0 + 4.0 + 13.0);
    page.step();
    assert_eq!(open(&page), None);
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 2);
    page.app.activate(tab.id);
    page.step();

    // The code has the keyboard again.
    page.window.click(24.0, 13.0);
    page.window.click(700.0, 300.0);
    page.step();
    page.write("x");
    assert_eq!(tab.text().to_string(), "xint main() {}");
    page.app.run(Command::Undo);
    page.step();

    // Unless the command gives it to something else: Search, Find.
    page.window.click(162.0, 13.0);
    page.window.click(200.0, 26.0 + 4.0 + 13.0);
    page.step();
    page.write("main");
    assert_eq!(page.app.find.wanted.get_untracked(), "main");
    page.key(NamedKey::Escape, Modifiers::empty());

    // With one open, pointing at the next opens that. A click beside it closes it.
    page.window.click(24.0, 13.0);
    page.window.pointer_move(60.0, 13.0);
    page.step();
    assert_eq!(open(&page), Some(Owner::Bar(1)));
    page.window.click(700.0, 300.0);
    page.step();
    assert_eq!(open(&page), None);

    // Alt with a letter opens it and types nothing. The arrows go to the next menu and its rows.
    let letter = |page: &mut Page, letter: &str, held| {
        page.window.key_press(Key::Character(letter.into()), Code::Unidentified, held);
        page.step();
    };
    let none = Modifiers::empty();
    letter(&mut page, "v", Modifiers::ALT);
    assert_eq!(open(&page), Some(Owner::Bar(2)));
    page.key(NamedKey::ArrowRight, none);
    assert_eq!(open(&page), Some(Owner::Bar(3)));
    page.key(NamedKey::Escape, none);
    assert_eq!(open(&page), None);
    letter(&mut page, "v", Modifiers::ALT);
    page.key(NamedKey::ArrowDown, none);
    page.key(NamedKey::Enter, none);
    assert!(!page.app.logs.get_untracked());
    assert_eq!(tab.text().to_string(), "int main() {}");

    // R is Search, S the settings. Then a letter goes to the row that starts with it.
    letter(&mut page, "s", Modifiers::ALT);
    letter(&mut page, "d", none);
    assert_eq!(open(&page), Some(Owner::Bar(7)), "a letter alone does nothing");
    page.key(NamedKey::Enter, none);
    assert!(matches!(page.app.overlay.get_untracked(), Some(Overlay::Settings(Section::Debugger))));
    letter(&mut page, "r", Modifiers::ALT);
    assert_eq!(open(&page), None, "not over a dialog");
    page.key(NamedKey::Escape, none);

    // F10 closes what it opened.
    page.key(NamedKey::F10, none);
    assert_eq!(open(&page), Some(Owner::Bar(0)));
    page.key(NamedKey::F10, none);
    assert_eq!(open(&page), None);

    // Another command closes the menu and still works.
    letter(&mut page, "f", Modifiers::ALT);
    page.command("n");
    assert_eq!(open(&page), None);
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 3);
}

#[test]
#[cfg_attr(target_os = "macos", ignore = "the menus are at the top of the screen")]
fn a_recent_file_opens_from_the_menu_beside() {
    let (mut page, tab) = Page::with("bai1.cpp", "int main() {}");
    let path = tab.path.get_untracked();
    page.app.run(Command::CloseTab);
    page.step();
    assert!(page.app.tabs.with_untracked(Vec::is_empty));
    page.key(NamedKey::F10, Modifiers::empty());
    // From the first row up to Quit, then up to the recent files, past what does nothing now.
    for key in [NamedKey::ArrowUp, NamedKey::ArrowUp, NamedKey::ArrowRight, NamedKey::Enter] {
        page.key(key, Modifiers::empty());
    }
    assert_eq!(page.app.active_tab().unwrap().path.get_untracked(), path);
}

#[test]
fn the_compiler_is_chosen_with_the_keys_over_the_settings() {
    let mut page = Page::new();
    page.wait(|app| {
        app.tools.with_untracked(|t| t.as_ref().is_some_and(|t| !t.compilers.is_empty()))
    });
    page.app.open_settings(Section::Compiler);
    page.step();
    let chosen =
        |page: &Page| page.app.draft.with_untracked(|s| s.compiler.compiler.clone()).is_some();
    let open = |page: &Page| Effect::untrack(|| page.app.menus.owner());
    let none = Modifiers::empty();
    page.window.click(500.0, 120.0);
    page.step();
    assert_eq!(open(&page), Some(Owner::Compiler));
    page.key(NamedKey::Escape, none);
    assert_eq!(open(&page), None);
    assert!(page.overlay().is_some(), "Escape closes only the list");
    page.window.click(500.0, 120.0);
    page.step();
    for key in [NamedKey::ArrowDown, NamedKey::ArrowDown, NamedKey::Enter] {
        page.key(key, none);
    }
    assert_eq!(open(&page), None);
    assert!(chosen(&page));
    assert!(page.overlay().is_some());
    page.key(NamedKey::Escape, none);
    assert!(page.overlay().is_none());
}

#[test]
fn a_test_keeps_what_is_pasted_into_it() {
    let (mut page, tab) = Page::with("a.cpp", "");
    page.app.add_test(&tab);
    page.step();
    floem::Clipboard::set_contents("3 1\n4".into()).unwrap();
    page.command("v");
    assert_eq!(tab.tests.opened().unwrap().input.get_untracked(), "3 1\n4");
}

#[test]
fn a_new_file_has_a_kind_and_starts_with_its_code() {
    let mut page = Page::new();
    page.app.change_settings(|s| s.default_code.python = "print()\n".into());
    page.app.run(Command::NewPython);
    page.step();
    let tab = page.app.active_tab().unwrap();
    assert_eq!(tab.text().to_string(), "print()\n");
    assert_eq!(tab.language(), rustblock_core::Language::Python);
    // Nobody is asked about code that was not touched.
    assert!(!tab.dirty.get_untracked());
    page.app.run(Command::CloseTab);
    page.step();
    assert!(page.app.active_tab().is_none());

    // From the dialog, where the first template is chosen. The cursor is where the code goes.
    page.app.run(Command::NewTemplate);
    page.step();
    page.key(NamedKey::ArrowDown, Modifiers::empty());
    page.key(NamedKey::ArrowUp, Modifiers::empty());
    page.key(NamedKey::Enter, Modifiers::empty());
    page.step();
    let tab = page.app.active_tab().unwrap();
    page.write("x");
    assert!(tab.text().to_string().contains("cin.tie(nullptr);\n    x\n    return 0;"));
}

#[test]
fn a_template_that_was_not_touched_is_back_after_a_restart() {
    let mut page = Page::new();
    let template = page.app.settings.with_untracked(|s| s.templates.last().unwrap().clone());
    page.app.new_from(&template);
    page.step();
    assert!(page.app.may_leave());
    let Page { window, home, .. } = page;
    drop(window);
    let store = (0..200).find_map(|_| {
        std::thread::sleep(Duration::from_millis(10));
        Store::open(&home.path().join("data")).ok().filter(|store| !store.load().tabs.is_empty())
    });
    let page = Page::from(home, store);
    let tab = page.app.active_tab().unwrap();
    assert_eq!(tab.text().to_string(), template.text);
    assert_eq!(tab.language(), rustblock_core::Language::Python);
}

#[test]
fn an_abbreviation_becomes_its_code() {
    let (mut page, tab) = Page::with("a.cpp", "  ");
    tab.select(2..2);
    page.write("forb");
    page.command("j");
    page.write("i");
    assert_eq!(tab.text().to_string(), "  for (i; ; )\n  {\n      \n  }");
    tab.replace_all_text("class");
    tab.select(5..5);
    page.command("j");
    assert!(matches!(page.overlay(), Some(Overlay::Blanks(_))));
    // Without a name, it goes on asking.
    page.key(NamedKey::Enter, Modifiers::empty());
    assert!(page.overlay().is_some());
    page.write("Tree");
    page.key(NamedKey::Enter, Modifiers::empty());
    assert!(page.overlay().is_none());
    assert!(tab.text().to_string().starts_with("class Tree\n{\npublic:\n    Tree();"));
    // Any other word stays.
    tab.replace_all_text("other");
    tab.select(5..5);
    page.command("j");
    assert_eq!(tab.text().to_string(), "other");
}

#[test]
fn templates_are_kept_in_the_settings() {
    let mut page = Page::new();
    page.app.open_settings(Section::Templates);
    page.step();
    // The first default code is in the editor: the lower part of the dialog, right of the list.
    page.window.click(700.0, 500.0);
    page.step();
    page.write("int x;");
    assert_eq!(page.app.draft.with_untracked(|s| s.default_code.cpp.clone()), "int x;");
    page.app.accept_settings();
    page.step();
    page.app.run(Command::NewFile);
    page.step();
    assert_eq!(page.app.active_tab().unwrap().text().to_string(), "int x;");
}

#[test]
fn tab_in_the_default_code_goes_in_and_back_out() {
    let mut page = Page::new();
    page.app.open_settings(Section::Templates);
    page.step();
    page.window.click(700.0, 500.0);
    page.step();
    let code = |page: &Page| page.app.draft.with_untracked(|s| s.default_code.cpp.clone());
    let (none, back) = (Modifiers::empty(), Modifiers::SHIFT);
    page.write("a;");
    page.key(NamedKey::Home, none);
    page.key(NamedKey::Tab, none);
    page.key(NamedKey::Tab, none);
    assert_eq!(code(&page), "        a;");
    page.key(NamedKey::Tab, back);
    assert_eq!(code(&page), "    a;");
    page.key(NamedKey::Tab, back);
    page.key(NamedKey::Tab, back);
    assert_eq!(code(&page), "a;");
    // What is selected moves, and is not replaced.
    page.key(NamedKey::End, back);
    page.key(NamedKey::Tab, none);
    assert_eq!(code(&page), "    a;");
    page.key(NamedKey::Tab, back);
    assert_eq!(code(&page), "a;");
}

#[test]
fn tab_moves_lines_by_one_step() {
    let (mut page, tab) = Page::with("a.cpp", "\t\t\ta;\nb;\n");
    let (none, back) = (Modifiers::empty(), Modifiers::SHIFT);
    tab.select(5..5);
    page.key(NamedKey::Tab, back);
    assert_eq!(tab.text().to_string(), "\t\ta;\nb;\n");
    assert_eq!(tab.selection(), 4..4);
    // Chosen code goes in, and stays chosen.
    tab.replace_all_text("a;\nb;\nc;\n");
    tab.select(1..5);
    page.key(NamedKey::Tab, none);
    assert_eq!(tab.text().to_string(), "    a;\n    b;\nc;\n");
    assert_eq!(tab.selection(), 5..13);
    page.key(NamedKey::Tab, none);
    page.key(NamedKey::Tab, back);
    assert_eq!(tab.text().to_string(), "    a;\n    b;\nc;\n");
    page.command("z");
    assert_eq!(tab.text().to_string(), "        a;\n        b;\nc;\n");
    // As the settings say.
    page.app.change_settings(|s| s.editing.tab_size = 2);
    tab.replace_all_text("a;");
    tab.select(0..0);
    page.key(NamedKey::Tab, none);
    assert_eq!(tab.text().to_string(), "  a;");
    page.app.change_settings(|s| s.editing.use_tabs = true);
    tab.replace_all_text("a;");
    tab.select(0..0);
    page.key(NamedKey::Tab, none);
    assert_eq!(tab.text().to_string(), "\ta;");
}

#[test]
fn saving_tidies_the_file_and_leaves_the_cursor() {
    let (mut page, tab) = Page::with("a.cpp", "int a;  \nint b;");
    tab.select(15..15);
    page.command("s");
    let path = tab.path.get_untracked().unwrap();
    assert_eq!(read(&path), "int a;\nint b;\n");
    page.write("x");
    assert_eq!(tab.text().to_string(), "int a;\nint b;x\n");
    // Switched off, nothing is touched.
    page.app.change_settings(|s| {
        s.editing.strip_trailing = false;
        s.editing.final_newline = false;
    });
    tab.replace_all_text("a  \nb");
    page.command("s");
    assert_eq!(read(&path), "a  \nb");
}

#[test]
fn autosave_never_goes_over_another_change() {
    let (mut page, tab) = Page::with("a.cpp", "a");
    page.app.run(Command::NewFile);
    page.step();
    page.write("no name");
    page.app.activate(tab.id);
    page.step();
    page.write("x");
    page.app.save_quietly();
    let path = tab.path.get_untracked().unwrap();
    assert_eq!(read(&path), "xa");
    assert!(!tab.dirty.get_untracked());
    page.write("y");
    std::fs::write(&path, "from another program").unwrap();
    page.app.save_quietly();
    assert_eq!(read(&path), "from another program");
    assert!(tab.dirty.get_untracked());
    assert!(page.overlay().is_none());
}

#[test]
fn indents_as_the_settings_say() {
    let (mut page, tab) = Page::with("a.cpp", "");
    page.app.change_settings(|s| s.editing.tab_size = 2);
    page.step();
    page.write("{x");
    assert_eq!(tab.text().to_string(), "{\n  x\n}");
    tab.replace_all_text("");
    page.app.change_settings(|s| s.editing.use_tabs = true);
    page.step();
    page.key(NamedKey::Tab, Modifiers::empty());
    page.write("x");
    assert_eq!(tab.text().to_string(), "\tx");
}

#[test]
fn a_click_beside_a_wrapped_line_finds_it() {
    let long = "x ".repeat(400);
    let (mut page, tab) = Page::with("a.cpp", &format!("{long}\nint b;\n"));
    page.app.change_settings(|s| s.editing.word_wrap = true);
    page.step();
    let ed = tab.editor.get_untracked().unwrap();
    let row = ed.vline_of_line(1).get();
    assert!(row > 2, "{row}");
    let place = ed.editor_view_id.get_untracked().unwrap().visual_rect();
    let height = f64::from(ed.line_height(0));
    page.window.click(place.x0 - 20.0, place.y0 + (row as f64 + 0.5) * height);
    page.step();
    let text = tab.text();
    assert_eq!(Effect::untrack(|| tab.breakpoint_lines(&text)), [1]);
}

#[test]
fn a_library_is_put_in_after_include() {
    let (mut page, tab) = Page::with("a.cpp", "");
    let none = Modifiers::empty();
    page.write("#include <vec");
    page.key(NamedKey::Enter, none);
    assert_eq!(tab.text().to_string(), "#include <vector>");
    page.key(NamedKey::Enter, none);
    page.write("#include <bits/s");
    page.key(NamedKey::Tab, none);
    assert_eq!(tab.text().to_string(), "#include <vector>\n#include <bits/stdc++.h>");
    // Also for a name that is written out, and before a bracket that is there.
    page.key(NamedKey::Enter, none);
    page.write("#include <map");
    page.key(NamedKey::Enter, none);
    assert!(tab.text().to_string().ends_with("\n#include <map>"));
    page.key(NamedKey::Enter, none);
    page.write("#include <>");
    page.key(NamedKey::ArrowLeft, none);
    page.write("queu");
    page.key(NamedKey::Enter, none);
    assert!(tab.text().to_string().ends_with("\n#include <queue>"));
    // Not where it is only smaller than something.
    page.key(NamedKey::Enter, none);
    page.write("a <q");
    page.key(NamedKey::Enter, none);
    assert!(tab.text().to_string().ends_with("\na <q\n"));
}

#[test]
fn a_long_line_goes_on_in_the_next_row() {
    let (mut page, tab) = Page::with("a.cpp", "");
    let ed = tab.editor.get_untracked().unwrap();
    page.write(&format!("//{}", " x".repeat(200)));
    assert!(ed.last_vline().get() > 1);
    // The cursor stays in view, without going to the right.
    assert_eq!(ed.viewport.get_untracked().x0, 0.0);
    // Also a name that has no space to break at.
    page.write(&"y".repeat(400));
    assert!(ed.last_vline().get() > 4);
    page.app.change_settings(|s| s.editing.word_wrap = false);
    page.step();
    assert_eq!(ed.last_vline().get(), 0);
}

#[test]
fn the_only_name_is_put_in_at_once() {
    let (mut page, tab) = Page::with("a.cpp", "int distance_to_end;\n");
    page.app.change_settings(|s| s.completion.single = true);
    tab.select(21..21);
    page.write("distance_");
    page.app.run(Command::Complete);
    page.step();
    assert!(tab.text().to_string().ends_with("\ndistance_to_end"));
}

#[test]
fn the_keys_for_whole_lines_and_letters() {
    let (mut page, tab) = Page::with("a.cpp", "one\ntwo\nthree\nfour");
    let shift = |page: &mut Page, letter: &str| {
        page.window.key_press(
            Key::Character(letter.into()),
            Code::Unidentified,
            MAIN | Modifiers::SHIFT,
        );
        page.step();
    };
    let text = |tab: &Tab| tab.text().to_string();
    tab.select(5..5);
    shift(&mut page, "L");
    assert_eq!((text(&tab).as_str(), tab.offset()), ("one\nthree\nfour", 4));
    // The end of a selection at the start of a line is not in that line.
    tab.select(0..4);
    page.app.run(Command::CommentLines);
    assert_eq!(text(&tab), "//one\nthree\nfour");
    page.command("z");
    tab.select(13..13);
    page.command("l");
    assert_eq!(text(&tab), "one\nthree");
    tab.select(0..3);
    shift(&mut page, "U");
    assert_eq!((text(&tab).as_str(), tab.selection()), ("ONE\nthree", 0..3));
    page.command("u");
    assert_eq!(text(&tab), "one\nthree");
}

#[test]
fn goes_to_braces_bookmarks_and_words() {
    let (mut page, tab) = Page::with("a.cpp", "int main() {\n    int  b;\n}\nint c;\n");
    tab.select(11..11);
    page.app.run(Command::Brace);
    assert_eq!(tab.offset(), 25);
    page.app.run(Command::Brace);
    assert_eq!(tab.offset(), 11);

    page.app.run(Command::Bookmark);
    tab.select(28..28);
    page.command("b");
    page.key(NamedKey::PageDown, Modifiers::ALT);
    assert_eq!(tab.offset(), 0);
    page.key(NamedKey::PageUp, Modifiers::ALT);
    assert_eq!(tab.offset(), 27);
    // It moves with its line, and the same key takes it away.
    tab.replace([(0..0, "\n".to_string())]);
    let text = tab.text();
    assert_eq!(Effect::untrack(|| tab.bookmark_lines(&text)), [1, 4]);
    page.command("b");
    let text = tab.text();
    assert_eq!(Effect::untrack(|| tab.bookmark_lines(&text)), [1]);

    if !cfg!(target_os = "macos") {
        tab.select(18..18);
        page.key(NamedKey::ArrowRight, MAIN);
        assert_eq!(&tab.text().to_string()[tab.offset()..tab.offset() + 2], "b;");
    }
}

#[test]
fn goes_from_one_error_to_the_next() {
    let (mut page, tab) = Page::with("a.cpp", "int main() {\n    a;\n    b;\n}\n");
    page.app.run(Command::Build);
    page.wait(|app| app.jobs.status.get_untracked() == Status::BuildFailed);
    page.step();
    let line = |tab: &Tab| tab.text().line_of_offset(tab.offset());
    assert_eq!(line(&tab), 1);
    page.key(NamedKey::F2, Modifiers::ALT);
    assert_eq!(line(&tab), 2);
    page.key(NamedKey::F2, Modifiers::ALT);
    assert_eq!(line(&tab), 1);
    page.key(NamedKey::F1, Modifiers::ALT);
    assert_eq!(line(&tab), 2);
}

#[test]
fn finds_whole_words_and_goes_on_without_the_bar() {
    let (mut page, tab) = Page::with("a.cpp", "nn n\nn nn\n");
    page.command("f");
    page.app.find.wanted.set("n".into());
    page.app.find.whole_word.set(true);
    page.step();
    assert_eq!(page.app.find.matches.get_untracked(), vec![3..4, 5..6]);
    page.app.find.close(page.app);
    page.step();
    tab.select(4..4);
    page.key(NamedKey::F3, Modifiers::empty());
    assert_eq!(tab.selection(), 5..6);
}

#[test]
fn closes_every_file_and_asks_for_those_that_changed() {
    let mut page = Page::new();
    page.open("a.cpp", "a");
    let b = page.open("b.cpp", "b");
    page.open("c.cpp", "c");
    b.replace_all_text("changed");
    page.app.run(Command::CloseAll);
    page.step();
    let Some(Overlay::Dialog(asked)) = page.overlay() else { panic!("it asks") };
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 2);
    page.app.close_overlay();
    asked.choices[1].1();
    page.step();
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 0);
}

#[test]
fn a_file_has_only_one_tab() {
    let mut page = Page::new();
    let a = page.open("a.cpp", "a");
    let b = page.open("b.cpp", "b");
    // The same file by another way.
    let folder = page.home.path().join("bài tập");
    page.app.open(&folder.join("..").join("bài tập").join("a.cpp"));
    assert_eq!(page.app.active.get_untracked(), Some(a.id));
    assert_eq!(page.app.tabs.with_untracked(Vec::len), 2);
    // Saving `b` as `a.cpp` would write over what is in the other tab.
    page.app.save_for_test(&b, folder.join("a.cpp"));
    assert!(matches!(page.overlay(), Some(Overlay::Dialog(_))));
    assert_eq!(std::fs::read_to_string(folder.join("a.cpp")).unwrap(), "a");
}

#[test]
fn a_change_from_outside_leaves_the_cursor_where_it_is() {
    let (mut page, tab) = Page::with("a.cpp", "one\ntwo\nthree\n");
    tab.select(9..9);
    let path = tab.path.get_untracked().unwrap();
    std::fs::write(&path, "one\nzwei\nthree\nvier\n").unwrap();
    page.app.look_at_disk();
    page.step();
    assert_eq!(tab.text().to_string(), "one\nzwei\nthree\nvier\n");
    assert_eq!(tab.offset(), 10);
    assert!(!tab.dirty.get_untracked());
    tab.take_over("ẹ");
    assert_eq!(tab.text().to_string(), "ẹ");
    tab.take_over("ẻ");
    assert_eq!(tab.text().to_string(), "ẻ");
}

#[test]
fn a_notice_goes_away_by_itself() {
    let mut page = Page::new();
    page.window.advance_clock(Duration::from_secs(20));
    page.step();
    page.app.notice.set(Some(crate::texts::TESTS_NOT_SAVED));
    page.step();
    assert!(page.app.notice.get_untracked().is_some());
    page.window.advance_clock(Duration::from_secs(11));
    page.step();
    assert!(page.app.notice.get_untracked().is_none());
}

/// As taught for contests: a generator that runs both solutions from beside itself.
#[test]
fn a_generator_runs_the_programs_of_two_other_files() {
    let solution = |answer: &str, body: &str| {
        format!(
            "#include <bits/stdc++.h>\nusing namespace std;\nint main() {{\n\
             freopen(\"bai.inp\", \"r\", stdin);\n\
             freopen(\"{answer}\", \"w\", stdout);\n\
             int n; cin >> n;\nvector<int> a(n);\nfor (int &x : a) cin >> x;\n{body}}}\n"
        )
    };
    let slow = "long long best = LLONG_MIN;\n\
                for (int i = 0; i < n; i++) for (int j = i; j < n; j++)\n\
                best = max(best, accumulate(&a[i], &a[j] + 1, 0LL));\ncout << best;\n";
    // Wrong when all numbers are negative.
    let wrong = "long long best = 0, sum = 0;\n\
                 for (int x : a) sum = max(0LL, sum + x), best = max(best, sum);\n\
                 cout << best;\n";
    let right = "long long best = LLONG_MIN, sum = 0;\n\
                 for (int x : a) sum = max(sum, 0LL) + x, best = max(best, sum);\n\
                 cout << best;\n";
    let generator = r#"#include <bits/stdc++.h>
using namespace std;
int main() {
    mt19937 rnd(1);
    for (int test = 1; test <= 40; test++) {
        ofstream inp("bai.inp");
        int n = uniform_int_distribution<int>(1, 4)(rnd);
        inp << n << "\n";
        while (n--) inp << uniform_int_distribution<int>(-9, 9)(rnd) << " ";
        inp.close();
        if (system("bai.exe") || system("trau.exe")) { cout << "not run"; return 0; }
        if (system("fc bai.out bai.ans > nul")) { cout << "Test " << test << ": WRONG"; return 0; }
    }
    cout << "all the same";
}
"#;
    let (mut page, _) = Page::with("trau.cpp", &solution("bai.ans", slow));
    let build = |page: &mut Page| {
        page.key(NamedKey::F9, MAIN);
        page.wait(|app| !app.jobs.is_busy());
        assert_ne!(page.app.jobs.status.get_untracked(), Status::BuildFailed);
    };
    build(&mut page);
    let tab = page.open("bai.cpp", &solution("bai.out", wrong));
    build(&mut page);
    let generator = page.open("gen.cpp", generator);
    let says = |page: &mut Page| {
        page.key(NamedKey::F9, Modifiers::empty());
        page.wait(|app| matches!(app.jobs.status.get_untracked(), Status::Ended(..)));
        page.output()
    };
    let found = says(&mut page);
    assert!(found.contains("WRONG"), "{found}");

    page.app.activate(tab.id);
    page.step();
    tab.replace_all_text(&solution("bai.out", right));
    build(&mut page);
    page.app.activate(generator.id);
    page.step();
    let found = says(&mut page);
    assert!(found.starts_with("all the same"), "{found}");
}

#[test]
fn an_error_shows_in_a_file_that_opens_later() {
    let (mut page, _) = Page::with("a.cpp", "#include \"tools.h\"\nint main() {}\n");
    let path = page.file("tools.h", "int broken() { return oops; }\n");
    page.app.run(Command::Build);
    page.wait(|app| app.jobs.status.get_untracked() == Status::BuildFailed);
    let opened = page.app.open(&path).unwrap();
    assert_eq!(opened.marks.borrow().problems.len(), 1);
}

#[test]
fn builds_two_files_right_after_each_other() {
    // The second is no key that is held down, however soon it comes.
    let (mut page, first) = Page::with("one.cpp", "int main() {}\n");
    let second = page.open("two.cpp", "int main() {}\n");
    for tab in [&first, &second] {
        page.app.activate(tab.id);
        page.step();
        page.key(NamedKey::F9, MAIN);
        page.wait(|app| !app.jobs.is_busy());
        let source = tab.path.get_untracked().unwrap();
        assert!(source.with_extension(std::env::consts::EXE_EXTENSION).is_file());
    }
}

/// macOS holds a file in Documents like this until the student has answered its question.
#[cfg(unix)]
#[test]
fn the_window_does_not_wait_for_files_it_can_not_read_yet() {
    use rustblock_core::session::{Session, Tab as Kept};
    let home = tempfile::tempdir().unwrap();
    let held = home.path().join("held.cpp");
    assert!(std::process::Command::new("mkfifo").arg(&held).status().unwrap().success());
    let store = Store::open(&home.path().join("data")).unwrap();
    let kept = |path: Option<&PathBuf>, unsaved: Option<&str>| Kept {
        path: path.cloned(),
        unsaved: unsaved.map(Into::into),
        ..Kept::default()
    };
    let tabs = vec![kept(Some(&held), None), kept(None, Some("not saved"))];
    store.save(&Session { tabs, ..Session::default() }).unwrap();

    let mut page = Page::from(home, Some(store));
    let count = |app: App| app.tabs.with_untracked(Vec::len);
    assert_eq!(count(page.app), 0);
    page.app.run(Command::NewFile);
    page.step();
    page.write("typed meanwhile");
    let outside = page.file("outside.cpp", "outside");
    page.app.open_from_outside(vec![outside, held.clone()]);
    // Closing now writes the session, and what waits is still in it.
    assert!(page.app.may_leave());
    let written = std::fs::read_to_string(page.home.path().join("data/sessions/1.json")).unwrap();
    assert!(written.contains("not saved") && written.contains("held.cpp"));

    let aside = held.with_extension("fifo");
    std::fs::rename(&held, &aside).unwrap();
    std::fs::write(&held, "held").unwrap();
    drop(std::fs::File::options().write(true).open(&aside).unwrap());
    page.wait(|app| count(app) == 4);
    let texts: Vec<_> =
        page.app.tabs.with_untracked(|all| all.iter().map(|t| t.text().to_string()).collect());
    assert!(texts[0].contains("typed meanwhile"));
    assert_eq!(texts[1..], ["held", "not saved", "outside"]);
}
