//! What can be done, with the one table of names and keys that the menus, tooltips and key handler
//! share.

use floem::menu::{Accelerator, Menu};
use floem::prelude::{Code, Key, Modifiers, NamedKey};

use crate::app::App;
use crate::texts::{self, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewFile,
    OpenFile,
    OpenFolder,
    Save,
    SaveAs,
    CloseTab,
    NextTab,
    PreviousTab,
    QuickOpen,
    GoToLine,
    Find,
    Replace,
    FindNext,
    FindPrevious,
    Comment,
    Run,
    Build,
    Test,
    Tests,
    Debug,
    StepOver,
    StepInto,
    StepOut,
    Breakpoint,
    Stop,
    Sidebar,
    Panel,
    Settings,
    ZoomIn,
    ZoomOut,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    /// As it is without Shift.
    Letter(char),
    Named(NamedKey),
}

struct Entry {
    command: Command,
    text: Text,
    /// Cmd on Mac, Ctrl elsewhere.
    main: bool,
    shift: bool,
    alt: bool,
    press: Press,
}

const MAC: bool = cfg!(target_os = "macos");

/// `main`, `shift`, then the key.
const fn entry(command: Command, text: Text, main: bool, shift: bool, press: Press) -> Entry {
    Entry { command, text, main, shift, alt: false, press }
}

use Press::{Letter, Named};

const TABLE: &[Entry] = &[
    entry(Command::NewFile, texts::NEW_FILE, true, false, Letter('n')),
    entry(Command::OpenFile, texts::OPEN_FILE, true, false, Letter('o')),
    entry(Command::OpenFolder, texts::OPEN_FOLDER, true, true, Letter('o')),
    entry(Command::Save, texts::SAVE, true, false, Letter('s')),
    entry(Command::SaveAs, texts::SAVE_AS, true, true, Letter('s')),
    entry(Command::CloseTab, texts::CLOSE_TAB, true, false, Letter('w')),
    entry(Command::QuickOpen, texts::QUICK_OPEN, true, false, Letter('p')),
    entry(Command::GoToLine, texts::GO_TO_LINE, true, false, Letter('g')),
    entry(Command::Find, texts::FIND, true, false, Letter('f')),
    // Cmd+H hides the app on Mac.
    Entry {
        command: Command::Replace,
        text: texts::REPLACE,
        main: true,
        shift: false,
        alt: MAC,
        press: Letter(if MAC { 'f' } else { 'h' }),
    },
    entry(Command::FindNext, texts::FIND_NEXT, false, false, Named(NamedKey::F3)),
    entry(Command::FindPrevious, texts::FIND_PREVIOUS, false, true, Named(NamedKey::F3)),
    entry(Command::Comment, texts::COMMENT, true, false, Letter('/')),
    entry(Command::Run, texts::RUN, false, false, Named(NamedKey::F9)),
    entry(Command::Build, texts::BUILD, true, false, Named(NamedKey::F9)),
    entry(Command::Test, texts::TEST_ALL, true, true, Letter('t')),
    entry(Command::Tests, texts::TESTS, true, false, Letter('t')),
    entry(Command::Debug, texts::DEBUG_GO, false, false, Named(NamedKey::F8)),
    entry(Command::StepOver, texts::STEP_OVER, false, false, Named(NamedKey::F7)),
    entry(Command::StepInto, texts::STEP_INTO, false, true, Named(NamedKey::F7)),
    entry(Command::StepOut, texts::STEP_OUT, true, false, Named(NamedKey::F7)),
    entry(Command::Breakpoint, texts::BREAKPOINT, false, false, Named(NamedKey::F5)),
    // Shift+F9 also switches on Apple's drawing statistics. Cmd+. stops things on Mac.
    entry(
        Command::Stop,
        texts::STOP,
        MAC,
        !MAC,
        if MAC { Letter('.') } else { Named(NamedKey::F9) },
    ),
    entry(Command::Sidebar, texts::SIDEBAR, true, false, Letter('b')),
    entry(Command::Panel, texts::PANEL, true, false, Letter('j')),
    entry(Command::Settings, texts::SETTINGS, true, false, Letter(',')),
    entry(Command::ZoomIn, texts::ZOOM_IN, true, false, Letter('=')),
    entry(Command::ZoomOut, texts::ZOOM_OUT, true, false, Letter('-')),
    entry(Command::Quit, texts::QUIT, true, false, Letter('q')),
];

/// These are Ctrl on Mac too, where Cmd+Tab changes the app.
const TABS: [(Command, Text, bool); 2] =
    [(Command::NextTab, texts::NEXT_TAB, false), (Command::PreviousTab, texts::PREVIOUS_TAB, true)];

pub fn find(key: &Key, held: Modifiers) -> Option<Command> {
    let held = held & (Modifiers::CONTROL | Modifiers::META | Modifiers::SHIFT | Modifiers::ALT);
    if *key == Key::Named(NamedKey::Tab) && held.contains(Modifiers::CONTROL) {
        let shift = held.contains(Modifiers::SHIFT);
        return TABS.iter().find(|(.., back)| *back == shift).map(|(command, ..)| *command);
    }
    TABLE.iter().find(|entry| entry.modifiers() == held && entry.is_key(key)).map(|e| e.command)
}

impl Entry {
    fn modifiers(&self) -> Modifiers {
        let mut all = Modifiers::empty();
        all.set(if MAC { Modifiers::META } else { Modifiers::CONTROL }, self.main);
        all.set(Modifiers::SHIFT, self.shift);
        all.set(Modifiers::ALT, self.alt);
        all
    }

    fn is_key(&self, key: &Key) -> bool {
        match (self.press, key) {
            (Letter(wanted), Key::Character(typed)) => typed.to_lowercase().chars().eq([wanted]),
            (Named(wanted), Key::Named(pressed)) => wanted == *pressed,
            _ => false,
        }
    }

    fn accelerator(&self) -> Accelerator {
        let code = match self.press {
            Letter('/') => Code::Slash,
            Letter(',') => Code::Comma,
            Letter('.') => Code::Period,
            Letter('=') => Code::Equal,
            Letter('-') => Code::Minus,
            Letter(letter) => {
                format!("Key{}", letter.to_ascii_uppercase()).parse().unwrap_or(Code::Unidentified)
            }
            Named(NamedKey::F3) => Code::F3,
            Named(NamedKey::F5) => Code::F5,
            Named(NamedKey::F7) => Code::F7,
            Named(NamedKey::F8) => Code::F8,
            Named(NamedKey::F9) => Code::F9,
            Named(_) => Code::Unidentified,
        };
        Accelerator::new(Some(self.modifiers()), code)
    }
}

impl Command {
    fn entry(self) -> Option<&'static Entry> {
        TABLE.iter().find(|entry| entry.command == self)
    }

    pub fn text(self) -> Text {
        self.entry()
            .map(|entry| entry.text)
            .or_else(|| {
                TABS.iter().find(|(command, ..)| *command == self).map(|(_, text, _)| *text)
            })
            .unwrap_or(texts::SETTINGS)
    }

    /// Its key, such as `Ctrl+S` or `⌘S`.
    pub fn keys(self) -> String {
        let Some(entry) = self.entry() else {
            return if self == Self::NextTab { "Ctrl+Tab" } else { "Ctrl+Shift+Tab" }.into();
        };
        let marks = if MAC { ["⌥", "⇧", "⌘"] } else { ["Alt+", "Shift+", "Ctrl+"] };
        let parts = [
            (entry.main && !MAC, marks[2]),
            (entry.alt, marks[0]),
            (entry.shift, marks[1]),
            (entry.main && MAC, marks[2]),
        ];
        let mut shown: String = parts.iter().filter(|(on, _)| *on).map(|(_, mark)| *mark).collect();
        match entry.press {
            Letter(letter) => shown.extend(letter.to_uppercase()),
            Named(key) => shown.push_str(&key.to_string()),
        }
        shown
    }
}

/// The menu bar at the top of the screen on Mac.
pub fn menu_bar(app: App) -> Menu {
    use Command::*;
    let groups: [(Text, &[&[Command]]); 4] = [
        (
            texts::MENU_FILE,
            &[&[NewFile, OpenFile, OpenFolder, QuickOpen], &[Save, SaveAs, CloseTab]],
        ),
        (texts::MENU_EDIT, &[&[Find, Replace, FindNext, FindPrevious], &[Comment, GoToLine]]),
        (texts::MENU_VIEW, &[&[Sidebar, Tests, Panel], &[ZoomIn, ZoomOut]]),
        (
            texts::MENU_RUN,
            &[&[Run, Build, Test, Stop], &[Debug, StepOver, StepInto, StepOut, Breakpoint]],
        ),
    ];
    let app_group: (&str, &[&[Command]]) = ("RustBlock", &[&[Settings], &[Quit]]);
    let all = std::iter::once(app_group).chain(groups.map(|(text, parts)| (app.t(text), parts)));
    all.fold(Menu::new(), |menu, (name, parts)| {
        menu.submenu(name, |mut submenu| {
            for (i, part) in parts.iter().enumerate() {
                if i > 0 {
                    submenu = submenu.separator();
                }
                for &command in *part {
                    submenu = submenu.item(app.t(command.text()), |item| {
                        let item = item.action(move || app.run(command));
                        match command.entry() {
                            Some(entry) => item.accelerator(entry.accelerator()),
                            None => item,
                        }
                    });
                }
            }
            submenu
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_key_does_two_things() {
        for (i, a) in TABLE.iter().enumerate() {
            for b in &TABLE[i + 1..] {
                assert!(
                    a.modifiers() != b.modifiers() || a.press != b.press,
                    "{:?} {:?}",
                    a.command,
                    b.command
                );
            }
            assert_ne!(a.accelerator().key(), Code::Unidentified, "{:?}", a.command);
        }
    }

    #[test]
    fn finds_by_key() {
        let main = if MAC { Modifiers::META } else { Modifiers::CONTROL };
        assert_eq!(
            find(&Key::Character("S".into()), main | Modifiers::SHIFT),
            Some(Command::SaveAs)
        );
        assert_eq!(find(&Key::Character("s".into()), Modifiers::empty()), None);
        assert_eq!(find(&Key::Named(NamedKey::F9), Modifiers::empty()), Some(Command::Run));
        assert_eq!(find(&Key::Named(NamedKey::Tab), Modifiers::CONTROL), Some(Command::NextTab));
        assert_eq!(Command::Run.keys(), "F9");
    }
}
