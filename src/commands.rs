//! What can be done, with the one table of names and keys that the menus, tooltips and key handler
//! share.

use floem::menu::{Accelerator, Menu, Submenu};
use floem::prelude::{Code, Key, Modifiers, NamedKey, SignalGet};

use crate::app::App;
use crate::texts::{self, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewFile,
    OpenFile,
    OpenFolder,
    Save,
    SaveAs,
    SaveAll,
    CloseTab,
    NextTab,
    PreviousTab,
    QuickOpen,
    GoToLine,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Find,
    Replace,
    FindInFiles,
    FindNext,
    FindPrevious,
    Comment,
    CommentLines,
    Uncomment,
    Duplicate,
    /// Builds first, if needed.
    Run,
    /// Runs what was built last, whatever the code is now.
    RunLast,
    Build,
    Rebuild,
    Test,
    Tests,
    Debug,
    RunToCursor,
    StepOver,
    StepInto,
    StepOut,
    Breakpoint,
    Watches,
    Stop,
    Sidebar,
    Panel,
    Theme,
    Compiler,
    Environment,
    EditorSettings,
    DebuggerSettings,
    ZoomIn,
    ZoomOut,
    About,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    None,
    /// As it is without Shift.
    Letter(char),
    /// The field that has the keyboard does this itself, so the key is only shown.
    Own(char),
    Named(NamedKey),
}

struct Entry {
    command: Command,
    /// The word on a menu.
    name: Text,
    /// Explains the command.
    text: Text,
    /// Cmd on Mac, Ctrl elsewhere.
    main: bool,
    shift: bool,
    press: Press,
}

const MAC: bool = cfg!(target_os = "macos");

/// `main`, `shift`, then the key.
const fn entry(
    command: Command,
    name: Text,
    text: Text,
    main: bool,
    shift: bool,
    press: Press,
) -> Entry {
    Entry { command, name, text, main, shift, press }
}

use Press::{Letter, Named, Own};

/// The first entry of a command is the one that is shown.
const TABLE: &[Entry] = &[
    entry(Command::NewFile, texts::M_NEW, texts::NEW_FILE, true, false, Letter('n')),
    entry(Command::OpenFile, texts::M_OPEN, texts::OPEN_FILE, true, false, Letter('o')),
    entry(Command::OpenFolder, texts::M_OPEN_FOLDER, texts::OPEN_FOLDER, true, true, Letter('o')),
    entry(Command::Save, texts::M_SAVE, texts::SAVE_FILE, true, false, Letter('s')),
    entry(Command::SaveAs, texts::M_SAVE_AS, texts::SAVE_AS, false, false, Press::None),
    entry(Command::SaveAll, texts::M_SAVE_ALL, texts::SAVE_ALL, true, true, Letter('s')),
    entry(Command::CloseTab, texts::M_CLOSE, texts::CLOSE_TAB, true, false, Letter('w')),
    entry(Command::QuickOpen, texts::QUICK_OPEN, texts::QUICK_OPEN, true, false, Letter('p')),
    entry(Command::GoToLine, texts::M_GO_TO_LINE, texts::GO_TO_LINE, true, false, Letter('g')),
    entry(Command::Undo, texts::M_UNDO, texts::UNDO, true, false, Own('z')),
    entry(Command::Redo, texts::M_REDO, texts::REDO, true, MAC, Own(if MAC { 'z' } else { 'y' })),
    entry(Command::Cut, texts::M_CUT, texts::CUT, true, false, Own('x')),
    entry(Command::Copy, texts::M_COPY, texts::COPY, true, false, Own('c')),
    entry(Command::Paste, texts::M_PASTE, texts::PASTE, true, false, Own('v')),
    entry(Command::SelectAll, texts::M_SELECT_ALL, texts::SELECT_ALL, true, false, Own('a')),
    entry(Command::Find, texts::M_FIND, texts::FIND, true, false, Letter('f')),
    entry(Command::Replace, texts::M_REPLACE, texts::REPLACE, true, false, Letter('r')),
    entry(
        Command::FindInFiles,
        texts::M_FIND_IN_FILES,
        texts::FIND_IN_FILES,
        true,
        true,
        Letter('f'),
    ),
    entry(
        Command::FindNext,
        texts::M_FIND_NEXT,
        texts::FIND_NEXT,
        false,
        false,
        Named(NamedKey::F3),
    ),
    entry(
        Command::FindPrevious,
        texts::M_FIND_PREVIOUS,
        texts::FIND_PREVIOUS,
        false,
        true,
        Named(NamedKey::F3),
    ),
    entry(Command::CommentLines, texts::M_COMMENT, texts::COMMENT, true, true, Letter('c')),
    entry(Command::Uncomment, texts::M_UNCOMMENT, texts::UNCOMMENT, true, true, Letter('x')),
    entry(
        Command::Comment,
        texts::M_TOGGLE_COMMENT,
        texts::TOGGLE_COMMENT,
        true,
        false,
        Letter('/'),
    ),
    entry(Command::Duplicate, texts::M_DUPLICATE, texts::DUPLICATE, true, false, Letter('d')),
    entry(Command::Run, texts::M_BUILD_RUN, texts::BUILD_RUN, false, false, Named(NamedKey::F9)),
    entry(Command::RunLast, texts::M_RUN, texts::RUN_LAST, true, false, Named(NamedKey::F10)),
    entry(Command::Build, texts::M_BUILD, texts::BUILD, true, false, Named(NamedKey::F9)),
    entry(Command::Rebuild, texts::M_REBUILD, texts::REBUILD, true, false, Named(NamedKey::F11)),
    entry(Command::Test, texts::TEST_ALL, texts::TEST_ALL, true, true, Letter('t')),
    entry(Command::Tests, texts::TESTS, texts::TESTS, true, false, Letter('t')),
    entry(Command::Debug, texts::M_DEBUG, texts::DEBUG_GO, false, false, Named(NamedKey::F8)),
    entry(
        Command::RunToCursor,
        texts::M_RUN_TO_CURSOR,
        texts::RUN_TO_CURSOR,
        false,
        false,
        Named(NamedKey::F4),
    ),
    entry(
        Command::StepOver,
        texts::M_STEP_OVER,
        texts::STEP_OVER,
        false,
        false,
        Named(NamedKey::F7),
    ),
    entry(
        Command::StepInto,
        texts::M_STEP_INTO,
        texts::STEP_INTO,
        false,
        true,
        Named(NamedKey::F7),
    ),
    entry(Command::StepOut, texts::M_STEP_OUT, texts::STEP_OUT, true, true, Named(NamedKey::F7)),
    entry(
        Command::Breakpoint,
        texts::M_BREAKPOINT,
        texts::BREAKPOINT,
        false,
        false,
        Named(NamedKey::F5),
    ),
    entry(Command::Watches, texts::WATCHES, texts::SHOW_WATCHES, false, false, Press::None),
    entry(Command::Stop, texts::M_ABORT, texts::STOP, false, true, Named(NamedKey::F8)),
    // The key of RustBlock 0.1.0. On Mac, Shift+F9 also switches on Apple's drawing statistics.
    entry(
        Command::Stop,
        texts::M_ABORT,
        texts::STOP,
        MAC,
        !MAC,
        if MAC { Letter('.') } else { Named(NamedKey::F9) },
    ),
    entry(Command::Sidebar, texts::M_MANAGEMENT, texts::SIDEBAR, false, true, Named(NamedKey::F2)),
    entry(Command::Panel, texts::M_LOGS, texts::PANEL, false, false, Named(NamedKey::F2)),
    entry(Command::Theme, texts::THEME, texts::THEME, false, false, Press::None),
    entry(Command::Compiler, texts::M_COMPILER, texts::SET_CPP, true, false, Letter(',')),
    entry(Command::Environment, texts::M_ENVIRONMENT, texts::SET_LOOK, false, false, Press::None),
    entry(Command::EditorSettings, texts::M_EDITOR, texts::SET_EDITOR, false, false, Press::None),
    entry(
        Command::DebuggerSettings,
        texts::M_DEBUGGER,
        texts::SET_DEBUGGER,
        false,
        false,
        Press::None,
    ),
    entry(Command::ZoomIn, texts::ZOOM_IN, texts::ZOOM_IN, true, false, Letter('=')),
    entry(Command::ZoomOut, texts::ZOOM_OUT, texts::ZOOM_OUT, true, false, Letter('-')),
    entry(Command::About, texts::ABOUT, texts::ABOUT, false, false, Press::None),
    entry(Command::Quit, texts::M_QUIT, texts::QUIT, true, false, Letter('q')),
];

/// These are Ctrl on Mac too, where Cmd+Tab changes the app.
const TABS: [(Command, bool); 2] = [(Command::NextTab, false), (Command::PreviousTab, true)];

pub fn find(key: &Key, held: Modifiers) -> Option<Command> {
    let held = held & (Modifiers::CONTROL | Modifiers::META | Modifiers::SHIFT | Modifiers::ALT);
    if *key == Key::Named(NamedKey::Tab) && held.contains(Modifiers::CONTROL) {
        let shift = held.contains(Modifiers::SHIFT);
        return TABS.iter().find(|(_, back)| *back == shift).map(|(command, _)| *command);
    }
    TABLE.iter().find(|entry| entry.modifiers() == held && entry.is_key(key)).map(|e| e.command)
}

/// Alt with a letter, which opens a menu on Windows. AltGr, which types letters, is Ctrl and Alt.
pub fn opens_menu(key: &Key, held: Modifiers) -> bool {
    let held = held & (Modifiers::CONTROL | Modifiers::META | Modifiers::ALT);
    held == Modifiers::ALT && matches!(key, Key::Character(_))
}

impl Entry {
    fn modifiers(&self) -> Modifiers {
        let mut all = Modifiers::empty();
        all.set(if MAC { Modifiers::META } else { Modifiers::CONTROL }, self.main);
        all.set(Modifiers::SHIFT, self.shift);
        all
    }

    fn is_key(&self, key: &Key) -> bool {
        match (self.press, key) {
            (Letter(wanted), Key::Character(typed)) => typed.to_lowercase().chars().eq([wanted]),
            (Named(wanted), Key::Named(pressed)) => wanted == *pressed,
            _ => false,
        }
    }

    /// Its key on a menu. A menu on Mac takes the key before the window hears it, so there the keys
    /// that belong to a field stay away.
    fn accelerator(&self) -> Option<Accelerator> {
        let code = match self.press {
            Press::None => return None,
            Own(_) if MAC => return None,
            Letter('/') => Code::Slash,
            Letter(',') => Code::Comma,
            Letter('.') => Code::Period,
            Letter('=') => Code::Equal,
            Letter('-') => Code::Minus,
            Letter(letter) | Own(letter) => {
                format!("Key{}", letter.to_ascii_uppercase()).parse().unwrap_or(Code::Unidentified)
            }
            Named(NamedKey::F2) => Code::F2,
            Named(NamedKey::F3) => Code::F3,
            Named(NamedKey::F4) => Code::F4,
            Named(NamedKey::F5) => Code::F5,
            Named(NamedKey::F7) => Code::F7,
            Named(NamedKey::F8) => Code::F8,
            Named(NamedKey::F9) => Code::F9,
            Named(NamedKey::F10) => Code::F10,
            Named(NamedKey::F11) => Code::F11,
            Named(_) => Code::Unidentified,
        };
        Some(Accelerator::new(Some(self.modifiers()), code))
    }
}

impl Command {
    fn entry(self) -> Option<&'static Entry> {
        TABLE.iter().find(|entry| entry.command == self)
    }

    /// The word on a menu.
    pub fn name(self) -> Text {
        self.entry().map_or(self.tab_text(), |entry| entry.name)
    }

    /// What it does.
    pub fn text(self) -> Text {
        self.entry().map_or(self.tab_text(), |entry| entry.text)
    }

    fn tab_text(self) -> Text {
        if self == Self::NextTab { texts::NEXT_TAB } else { texts::PREVIOUS_TAB }
    }

    /// Its key, such as `Ctrl+S` or `⌘S`. Empty when it has none.
    pub fn keys(self) -> String {
        let Some(entry) = self.entry() else {
            return if self == Self::NextTab { "Ctrl+Tab" } else { "Ctrl+Shift+Tab" }.into();
        };
        let parts = if MAC {
            [(entry.shift, "⇧"), (entry.main, "⌘")]
        } else {
            [(entry.main, "Ctrl+"), (entry.shift, "Shift+")]
        };
        let mut shown: String = parts.iter().filter(|(on, _)| *on).map(|(_, mark)| *mark).collect();
        match entry.press {
            Press::None => {}
            Letter(letter) | Own(letter) => shown.extend(letter.to_uppercase()),
            Named(key) => shown.push_str(&key.to_string()),
        }
        shown
    }
}

/// The menu bar: at the top of the screen on Mac, of the window on Windows. Linux has none.
pub fn menu_bar(app: App) -> Menu {
    use Command::*;
    let quit: &[Command] = if MAC { &[] } else { &[Quit] };
    let about: &[Command] = if MAC { &[] } else { &[About] };
    let groups: [(Text, &[&[Command]]); 9] = [
        (
            texts::MENU_FILE,
            &[
                &[NewFile, OpenFile, OpenFolder, QuickOpen],
                &[Save, SaveAs, SaveAll],
                &[CloseTab],
                quit,
            ],
        ),
        (
            texts::MENU_EDIT,
            &[
                &[Undo, Redo],
                &[Cut, Copy, Paste, SelectAll],
                &[CommentLines, Uncomment, Comment],
                &[Duplicate],
            ],
        ),
        (texts::MENU_VIEW, &[&[Sidebar, Panel, Tests], &[ZoomIn, ZoomOut], &[Theme]]),
        (
            texts::MENU_SEARCH,
            &[&[Find, Replace, FindNext, FindPrevious], &[FindInFiles], &[GoToLine]],
        ),
        (texts::MENU_BUILD, &[&[Build, RunLast, Run, Rebuild], &[Stop]]),
        (
            texts::MENU_DEBUG,
            &[&[Debug, RunToCursor, StepOver, StepInto, StepOut], &[Breakpoint, Watches], &[Stop]],
        ),
        (texts::MENU_TOOLS, &[&[Tests, Test]]),
        (texts::MENU_SETTINGS, &[&[Environment, EditorSettings, Compiler, DebuggerSettings]]),
        (texts::MENU_HELP, &[about]),
    ];
    let app_group: (Text, &[&[Command]]) = (texts::MENU_APP, &[&[About], &[Compiler], &[Quit]]);
    let all = MAC.then_some(app_group).into_iter().chain(groups);
    all.filter(|(_, parts)| parts.iter().any(|part| !part.is_empty())).fold(
        Menu::new(),
        |menu, (title, parts)| {
            // The letter after `&` opens it with Alt on Windows.
            menu.submenu(format!("&{}", app.t(title)), |mut submenu| {
                for (i, part) in parts.iter().filter(|part| !part.is_empty()).enumerate() {
                    if i > 0 {
                        submenu = submenu.separator();
                    }
                    for &command in *part {
                        submenu = add(app, submenu, command, title == texts::MENU_DEBUG);
                    }
                    if title == texts::MENU_FILE && i == 0 {
                        submenu = recent(app, submenu);
                    }
                }
                submenu
            })
        },
    )
}

/// Puts `command` on a menu. Stopping has another name while debugging.
fn add(app: App, menu: Submenu, command: Command, debugs: bool) -> Submenu {
    let name = match command {
        Command::Stop if debugs => texts::M_STOP_DEBUGGER,
        _ => command.name(),
    };
    menu.item(app.t(name), |item| {
        let item = item.action(move || app.run(command));
        match command.entry().and_then(Entry::accelerator) {
            Some(key) => item.accelerator(key),
            None => item,
        }
    })
}

fn recent(app: App, menu: Submenu) -> Submenu {
    let files = app.recent.get();
    if files.is_empty() {
        return menu;
    }
    menu.submenu(app.t(texts::M_RECENT), |submenu| {
        files.into_iter().fold(submenu, |submenu, path| {
            // An `&` of the path would mark a letter.
            let name = path.to_string_lossy().replace('&', "&&");
            submenu.item(name, |item| item.action(move || app.open_recent(&path)))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_with_a_letter_opens_a_menu() {
        let letter = Key::Character("d".into());
        assert!(opens_menu(&letter, Modifiers::ALT));
        assert!(opens_menu(&letter, Modifiers::ALT | Modifiers::SHIFT));
        assert!(!opens_menu(&letter, Modifiers::empty()));
        assert!(!opens_menu(&letter, Modifiers::CONTROL | Modifiers::ALT));
        assert!(!opens_menu(&Key::Named(NamedKey::ArrowUp), Modifiers::ALT));
    }

    #[test]
    fn no_key_does_two_things() {
        for (i, a) in TABLE.iter().enumerate() {
            for b in &TABLE[i + 1..] {
                assert!(
                    a.press == Press::None || a.modifiers() != b.modifiers() || a.press != b.press,
                    "{:?} {:?}",
                    a.command,
                    b.command
                );
            }
            let shown = a.accelerator().map(|key| key.key());
            assert_ne!(shown, Some(Code::Unidentified), "{:?}", a.command);
        }
    }

    #[test]
    fn the_keys_of_code_blocks() {
        use Command::*;
        let main = if MAC { Modifiers::META } else { Modifiers::CONTROL };
        let shift = Modifiers::SHIFT;
        let none = Modifiers::empty();
        for (key, held, command) in [
            (NamedKey::F9, none, Run),
            (NamedKey::F9, main, Build),
            (NamedKey::F10, main, RunLast),
            (NamedKey::F11, main, Rebuild),
            (NamedKey::F8, none, Debug),
            (NamedKey::F7, none, StepOver),
            (NamedKey::F7, shift, StepInto),
            (NamedKey::F7, main | shift, StepOut),
            (NamedKey::F5, none, Breakpoint),
            (NamedKey::F8, shift, Stop),
            (NamedKey::F2, none, Panel),
            (NamedKey::F2, shift, Sidebar),
            (NamedKey::F3, none, FindNext),
            (NamedKey::Tab, Modifiers::CONTROL, NextTab),
        ] {
            assert_eq!(find(&Key::Named(key), held), Some(command), "{key:?} {held:?}");
        }
        for (key, held, command) in [
            ("r", main, Replace),
            ("C", main | shift, CommentLines),
            ("X", main | shift, Uncomment),
            ("/", main, Comment),
            ("d", main, Duplicate),
            ("S", main | shift, SaveAll),
            ("t", main, Tests),
            ("T", main | shift, Test),
        ] {
            assert_eq!(find(&Key::Character(key.into()), held), Some(command), "{key} {held:?}");
        }
        // The field that has the keyboard does these itself.
        for key in ["z", "y", "x", "c", "v", "a"] {
            assert_eq!(find(&Key::Character(key.into()), main), None, "{key}");
        }
        assert_eq!(find(&Key::Character("s".into()), none), None);
        assert_eq!(Run.keys(), "F9");
        assert_eq!(Copy.keys(), if MAC { "⌘C" } else { "Ctrl+C" });
        assert_eq!(SaveAs.keys(), "");
    }
}
