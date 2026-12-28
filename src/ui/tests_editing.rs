//! What the settings of version 1.0.1 change in the code, used the way a person does.

use std::time::Duration;

use floem::prelude::*;

use super::tests::{MAIN, Page};
use crate::app::{App, Section};
use crate::commands::Command;
use crate::tab::Tab;

fn changes(tab: &Tab) -> Vec<(usize, usize, bool)> {
    let text = tab.text();
    tab.changes.with_untracked(|changes| changes.lines(&text).collect())
}

#[test]
fn changed_lines_are_marked_until_they_are_saved() {
    let (mut page, tab) = Page::with("a.cpp", "int a;\nint b;\nint c;\n");
    assert_eq!(changes(&tab), []);
    tab.select(13..13);
    page.write("x");
    assert_eq!(changes(&tab), [(1, 1, false)]);
    // Taken back, it is as it was.
    page.command("z");
    assert_eq!(changes(&tab), []);
    page.write("y\nz");
    assert_eq!(changes(&tab), [(1, 2, false)]);
    page.command("s");
    assert_eq!(changes(&tab), [(1, 2, true)]);
    // What another program wrote is not the student's change.
    let path = tab.path.get_untracked().unwrap();
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(&path, "int d;\n").unwrap();
    page.app.look_at_disk();
    assert_eq!(tab.text().to_string(), "int d;\n");
    assert_eq!(changes(&tab), []);
}

#[test]
fn goes_through_the_parts_of_a_name() {
    if cfg!(target_os = "macos") {
        return;
    }
    let (mut page, tab) = Page::with("a.cpp", "int soLuongMax;\n");
    page.app.change_settings(|s| s.editing.camel_case = true);
    tab.select(4..4);
    page.key(NamedKey::ArrowRight, MAIN);
    assert_eq!(tab.offset(), 6);
    page.key(NamedKey::ArrowRight, MAIN | Modifiers::SHIFT);
    assert_eq!(tab.selection(), 6..11);
    page.key(NamedKey::ArrowLeft, MAIN);
    page.key(NamedKey::ArrowLeft, MAIN);
    assert_eq!(tab.selection(), 4..4);
}

#[test]
fn a_key_is_changed_in_the_settings() {
    let (mut page, tab) = Page::with("a.cpp", "a\n");
    page.app.open_settings(Section::Editor);
    page.step();
    page.app.shortcut_for.set(Some(Command::Duplicate));
    page.step();
    // One that types stays with the text, and it goes on waiting.
    page.window.key_press(Key::Character("k".into()), Code::Unidentified, Modifiers::empty());
    page.step();
    assert!(page.app.shortcut_for.get_untracked().is_some());
    assert!(page.app.shortcut_note.with_untracked(|note| !note.is_empty()));
    page.command("k");
    assert_eq!(page.app.shortcut_for.get_untracked(), None);
    assert!(page.overlay().is_some());
    // Escape leaves the key alone, and the settings open.
    page.app.shortcut_for.set(Some(Command::Save));
    page.key(NamedKey::Escape, Modifiers::empty());
    assert!(page.overlay().is_some());
    assert_eq!(page.app.draft.with_untracked(|s| s.shortcuts.len()), 1);
    page.app.accept_settings();
    page.step();
    tab.focus();
    page.step();
    page.command("k");
    assert_eq!(tab.text().to_string(), "a\na\n");
    page.command("d");
    assert_eq!(tab.text().to_string(), "a\na\n");
}

#[test]
fn the_value_shows_under_the_pointer() {
    let code = "#include <vector>\nint dem = 7;\nint main() {\n    std::vector<int> a = {4, 5};\n    int i = 1;\n    a[i] += dem;\n    return 0;\n}\n";
    let (mut page, tab) = Page::with("a.cpp", code);
    let at = |text: &str| code.find(text).unwrap();
    tab.select(at("a[i]")..at("a[i]"));
    page.key(NamedKey::F4, Modifiers::empty());
    page.wait(|app| app.debug.pause.with_untracked(Option::is_some));
    page.step();
    let ed = tab.editor.get_untracked().unwrap();
    let place = ed.editor_view_id.get_untracked().unwrap().visual_rect();
    let rest_on = |page: &mut Page, offset: usize| {
        let (above, below) = ed
            .points_of_offset(offset, floem::views::editor::core::cursor::CursorAffinity::Forward);
        page.window.pointer_move(place.x0 + above.x + 2.0, place.y0 + (above.y + below.y) / 2.0);
        page.window.advance_clock(Duration::from_millis(400));
        page.step();
    };
    let shown =
        |app: App| app.debug.hover.get_untracked().and_then(|h| h.value).map(|v| (v.name, v.value));
    rest_on(&mut page, at("dem;"));
    assert_eq!(shown(page.app), Some(("dem".into(), "7".into())));
    rest_on(&mut page, at("a[i]"));
    assert_eq!(shown(page.app), Some(("a".into(), "{4, 5}".into())));
    // What is chosen is worked out by the debugger.
    tab.select(at("a[i]")..at("a[i]") + 4);
    rest_on(&mut page, at("return"));
    assert_eq!(shown(page.app), None);
    rest_on(&mut page, at("a[i]") + 1);
    page.wait(|app| shown(app).is_some());
    assert_eq!(shown(page.app), Some(("a[i]".into(), "5".into())));
    page.app.run(Command::StopDebugger);
    page.wait(|app| !app.jobs.is_busy());
    assert_eq!(shown(page.app), None);
}

#[test]
fn a_wrapped_line_stays_clear_of_the_scroll_bar() {
    let (mut page, tab) = Page::with("a.cpp", &format!("{}\n", "abcde ".repeat(60)));
    let ed = tab.editor.get_untracked().unwrap();
    let space = 0.6 * page.app.settings.with_untracked(|s| s.font_size) as f64;
    let mut widest: f64 = 0.0;
    // One of these widths has a word that ends right at the edge.
    for tests in 260..310 {
        page.app.tests_width.set(f64::from(tests));
        page.step();
        let room = ed.viewport.get_untracked().width();
        let text = ed.text_layout(0).text.size().width;
        // The space after the last word may be under the bar, but not outside the view.
        assert!(text <= room, "{text} {room}");
        assert!(text - space <= room - 10.0, "{text} {room}");
        widest = widest.max(text / room);
    }
    assert!(widest > 0.95, "{widest}");
}

#[test]
fn the_old_keys_of_windows_cut_copy_and_paste() {
    if cfg!(target_os = "macos") {
        return;
    }
    let (mut page, tab) = Page::with("a.cpp", "one two\n");
    tab.select(0..3);
    page.key(NamedKey::Insert, MAIN);
    tab.select(7..7);
    page.key(NamedKey::Insert, Modifiers::SHIFT);
    assert_eq!(tab.text().to_string(), "one twoone\n");
    tab.select(0..4);
    page.key(NamedKey::Delete, Modifiers::SHIFT);
    assert_eq!(tab.text().to_string(), "twoone\n");
    page.key(NamedKey::Insert, Modifiers::SHIFT);
    assert_eq!(tab.text().to_string(), "one twoone\n");
}
