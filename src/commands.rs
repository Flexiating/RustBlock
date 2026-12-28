//! What can be done, with the one table of names and keys that the menus, tooltips and key handler
//! share.

use std::cell::RefCell;
use std::collections::BTreeMap;

use floem::menu::{Accelerator, Menu, Submenu};
use floem::prelude::{Code, Key, Modifiers, NamedKey, SignalGet, SignalTrack, SignalWith};
use rustblock_core::Language;
use rustblock_core::snippets::{FileKind, Snippet};

use crate::app::App;
use crate::texts::{self, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewFile,
    NewHeader,
    NewPython,
    NewEmpty,
    NewTemplate,
    OpenFile,
    OpenFolder,
    Save,
    SaveAs,
    SaveAll,
    CloseTab,
    CloseAll,
    NextTab,
    PreviousTab,
    QuickOpen,
    GoToLine,
    Brace,
    Bookmark,
    NextBookmark,
    PreviousBookmark,
    NextError,
    PreviousError,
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
    CutLine,
    DeleteLine,
    Uppercase,
    Lowercase,
    Abbreviation,
    /// Shows the names that fit the word at the cursor.
    Complete,
    /// Builds first, if needed.
    Run,
    /// Runs what was built last, whatever the code is now.
    RunLast,
    Build,
    Rebuild,
    Test,
    Tests,
    GraphEditor,
    Debug,
    RunToCursor,
    StepOver,
    StepInto,
    StepOut,
    Breakpoint,
    Watches,
    Stop,
    /// The same as `Stop`, under the name that it has while debugging.
    StopDebugger,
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
    keys: Keys,
}

/// Keys that are pressed together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    /// Cmd on Mac, Ctrl elsewhere.
    main: bool,
    shift: bool,
    alt: bool,
    press: Press,
}

thread_local! {
    /// The commands whose keys the student changed. `None` for one without a key.
    static OWN: RefCell<Vec<(Command, Option<Keys>)>> = const { RefCell::new(Vec::new()) };
}

/// Takes the keys from the settings. What can't be read, as from another version, is left out.
pub fn use_shortcuts(shortcuts: &BTreeMap<String, String>) {
    let own = shortcuts.iter().filter_map(|(name, keys)| {
        let command = Command::all().find(|command| command.id() == *name)?;
        if keys.is_empty() {
            return Some((command, None));
        }
        Keys::read(keys).map(|keys| (command, Some(keys)))
    });
    let own = own.collect();
    OWN.set(own);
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
    Entry { command, name, text, keys: Keys { main, shift, alt: false, press } }
}

const fn with_alt(command: Command, name: Text, text: Text, key: NamedKey) -> Entry {
    let keys = Keys { main: false, shift: false, alt: true, press: Named(key) };
    Entry { command, name, text, keys }
}

use Press::{Letter, Named, Own};

/// The first entry of a command is the one that is shown.
const TABLE: &[Entry] = &[
    entry(Command::NewFile, texts::M_NEW_CPP, texts::NEW_FILE, true, false, Letter('n')),
    entry(Command::NewHeader, texts::M_NEW_HEADER, texts::NEW_FILE, false, false, Press::None),
    entry(Command::NewPython, texts::M_NEW_PYTHON, texts::NEW_FILE, false, false, Press::None),
    entry(Command::NewEmpty, texts::M_NEW_EMPTY, texts::NEW_FILE, true, true, Letter('n')),
    entry(Command::NewTemplate, texts::M_NEW_TEMPLATE, texts::NEW_FILE, false, false, Press::None),
    entry(Command::OpenFile, texts::M_OPEN, texts::OPEN_FILE, true, false, Letter('o')),
    entry(Command::OpenFolder, texts::M_OPEN_FOLDER, texts::OPEN_FOLDER, true, true, Letter('o')),
    entry(Command::Save, texts::M_SAVE, texts::SAVE_FILE, true, false, Letter('s')),
    entry(Command::SaveAs, texts::M_SAVE_AS, texts::SAVE_AS, false, false, Press::None),
    entry(Command::SaveAll, texts::M_SAVE_ALL, texts::SAVE_ALL, true, true, Letter('s')),
    entry(Command::CloseTab, texts::M_CLOSE, texts::CLOSE_TAB, true, false, Letter('w')),
    entry(Command::CloseAll, texts::M_CLOSE_ALL, texts::CLOSE_ALL, true, true, Letter('w')),
    entry(Command::QuickOpen, texts::QUICK_OPEN, texts::QUICK_OPEN, true, false, Letter('p')),
    entry(Command::GoToLine, texts::M_GO_TO_LINE, texts::GO_TO_LINE, true, false, Letter('g')),
    entry(Command::Brace, texts::M_BRACE, texts::BRACE, true, true, Letter('b')),
    entry(Command::Bookmark, texts::M_BOOKMARK, texts::BOOKMARK, true, false, Letter('b')),
    with_alt(
        Command::NextBookmark,
        texts::M_NEXT_BOOKMARK,
        texts::NEXT_BOOKMARK,
        NamedKey::PageDown,
    ),
    with_alt(
        Command::PreviousBookmark,
        texts::M_PREVIOUS_BOOKMARK,
        texts::PREVIOUS_BOOKMARK,
        NamedKey::PageUp,
    ),
    with_alt(Command::NextError, texts::M_NEXT_ERROR, texts::NEXT_ERROR, NamedKey::F2),
    with_alt(Command::PreviousError, texts::M_PREVIOUS_ERROR, texts::PREVIOUS_ERROR, NamedKey::F1),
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
    entry(Command::CutLine, texts::M_CUT_LINE, texts::CUT_LINE, true, false, Letter('l')),
    entry(Command::DeleteLine, texts::M_DELETE_LINE, texts::DELETE_LINE, true, true, Letter('l')),
    entry(Command::Uppercase, texts::M_UPPERCASE, texts::UPPERCASE, true, true, Letter('u')),
    entry(Command::Lowercase, texts::M_LOWERCASE, texts::LOWERCASE, true, false, Letter('u')),
    entry(
        Command::Abbreviation,
        texts::M_ABBREVIATION,
        texts::ABBREVIATION,
        true,
        false,
        Letter('j'),
    ),
    entry(Command::Complete, texts::M_COMPLETE, texts::COMPLETE, false, false, Press::None),
    entry(Command::Run, texts::M_BUILD_RUN, texts::BUILD_RUN, false, false, Named(NamedKey::F9)),
    entry(Command::RunLast, texts::M_RUN, texts::RUN_LAST, true, false, Named(NamedKey::F10)),
    entry(Command::Build, texts::M_BUILD, texts::BUILD, true, false, Named(NamedKey::F9)),
    entry(Command::Rebuild, texts::M_REBUILD, texts::REBUILD, true, false, Named(NamedKey::F11)),
    entry(Command::Test, texts::TEST_ALL, texts::TEST_ALL, true, true, Letter('t')),
    entry(Command::Tests, texts::TESTS, texts::TESTS, true, false, Letter('t')),
    entry(Command::GraphEditor, texts::GRAPH_EDITOR, texts::OPEN_GRAPH, false, false, Press::None),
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
    entry(
        Command::StopDebugger,
        texts::M_STOP_DEBUGGER,
        texts::STOP,
        false,
        true,
        Named(NamedKey::F8),
    ),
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
    OWN.with_borrow(|own| {
        let chosen = own.iter().find(|(_, keys)| keys.is_some_and(|keys| keys.are(key, held)));
        if let Some((command, _)) = chosen {
            return Some(*command);
        }
        let changed = |command| own.iter().any(|(other, _)| *other == command);
        // Not in the table, because Mac keeps the space with its main key for itself.
        if *key == Key::Character(" ".into()) && held == Modifiers::CONTROL {
            return Some(Command::Complete).filter(|command| !changed(*command));
        }
        let found = TABLE.iter().find(|entry| entry.keys.are(key, held))?;
        Some(found.command).filter(|command| !changed(*command))
    })
}

/// Alt with a letter, which belongs to the menus. AltGr, which types letters, is Ctrl and Alt.
pub fn alt_letter(key: &Key, held: Modifiers) -> Option<char> {
    let held = held & (Modifiers::CONTROL | Modifiers::META | Modifiers::ALT);
    match key {
        Key::Character(typed) if held == Modifiers::ALT => typed.to_lowercase().chars().next(),
        _ => None,
    }
}

/// Whether the command does something now. Read in a view, it follows that.
pub fn can(app: App, command: Command) -> bool {
    use Command::*;
    let language = || {
        let tab = app.follow_active_tab()?;
        tab.path.track();
        Some(tab.language())
    };
    match command {
        Build | Rebuild | Debug | RunToCursor | Breakpoint => language() == Some(Language::Cpp),
        Run | RunLast | Test => language().is_some_and(|l| l != Language::Other),
        Stop => app.jobs.is_busy(),
        StopDebugger => app.is_debugging(),
        StepOver | StepInto | StepOut => app.debug.pause.with(Option::is_some),
        NextError | PreviousError => app.jobs.problems.with(|all| !all.is_empty()),
        CloseAll => app.tabs.with(|tabs| !tabs.is_empty()),
        CloseTab => app.active.get().is_some() || app.graph.open.get(),
        NextTab | PreviousTab => {
            let files = app.tabs.with(Vec::len);
            app.active.get().is_some() || (files > 0 && app.graph.open.get())
        }
        Undo if app.graph_in_front() => app.graph.can_undo(),
        Redo if app.graph_in_front() => app.graph.can_redo(),
        Save | SaveAll | SaveAs | GoToLine | Undo | Redo | Cut | Copy | Paste | SelectAll
        | Find | Replace | FindNext | FindPrevious | Comment | CommentLines | Uncomment
        | Duplicate | CutLine | DeleteLine | Uppercase | Lowercase | Brace | Bookmark
        | NextBookmark | PreviousBookmark | Abbreviation | Complete | Tests => {
            app.active.get().is_some()
        }
        NewFile | NewHeader | NewPython | NewEmpty | NewTemplate | OpenFile | OpenFolder
        | QuickOpen | FindInFiles | GraphEditor | Watches | Sidebar | Panel | Theme | Compiler
        | Environment | EditorSettings | DebuggerSettings | ZoomIn | ZoomOut | About | Quit => true,
    }
}

impl Keys {
    fn modifiers(self) -> Modifiers {
        let mut all = Modifiers::empty();
        all.set(if MAC { Modifiers::META } else { Modifiers::CONTROL }, self.main);
        all.set(Modifiers::SHIFT, self.shift);
        all.set(Modifiers::ALT, self.alt);
        all
    }

    fn are(self, key: &Key, held: Modifiers) -> bool {
        self.modifiers() == held
            && match (self.press, key) {
                (Letter(wanted), Key::Character(typed)) => {
                    typed.to_lowercase().chars().eq([wanted])
                }
                (Named(wanted), Key::Named(pressed)) => wanted == *pressed,
                _ => false,
            }
    }

    /// What was pressed, if a command may have it: not what types a letter, edits the text or opens
    /// a menu.
    pub fn of(key: &Key, held: Modifiers) -> Option<Self> {
        let main = held.contains(if MAC { Modifiers::META } else { Modifiers::CONTROL });
        let (shift, alt) = (held.contains(Modifiers::SHIFT), held.contains(Modifiers::ALT));
        let press = match key {
            Key::Character(typed) if main && !alt => {
                let mut letters = typed.to_lowercase().chars().collect::<Vec<_>>().into_iter();
                let letter = letters.next().filter(|c| c.is_ascii_graphic())?;
                if letters.next().is_some() {
                    return None;
                }
                Letter(letter)
            }
            Key::Named(named) if is_function(*named) => Named(*named),
            Key::Named(
                named @ (NamedKey::PageUp
                | NamedKey::PageDown
                | NamedKey::Home
                | NamedKey::End
                | NamedKey::ArrowUp
                | NamedKey::ArrowDown),
            ) if alt && !main => Named(*named),
            _ => return None,
        };
        let keys = Self { main, shift, alt, press };
        // On a menu they would do something else than in the text.
        let taken = !shift && matches!(press, Letter('z' | 'y' | 'x' | 'c' | 'v' | 'a'));
        (!taken && keys.modifiers() == held).then_some(keys)
    }

    /// For the file with the settings: `Main+Shift+F9`, the same on every system.
    pub fn write(self) -> String {
        let marks = [(self.main, "Main+"), (self.shift, "Shift+"), (self.alt, "Alt+")];
        let mut text: String = marks.iter().filter(|(on, _)| *on).map(|(_, mark)| *mark).collect();
        match self.press {
            Press::None => {}
            Letter(letter) | Own(letter) => text.push(letter),
            Named(key) => text.push_str(&key.to_string()),
        }
        text
    }

    fn read(text: &str) -> Option<Self> {
        let mut rest = text;
        let mut has = |mark| rest.strip_prefix(mark).inspect(|after| rest = after).is_some();
        let (main, shift, alt) = (has("Main+"), has("Shift+"), has("Alt+"));
        let mut letters = rest.chars();
        let press = match (letters.next()?, letters.next()) {
            (letter, None) => Letter(letter),
            _ => Named(rest.parse().ok()?),
        };
        Some(Self { main, shift, alt, press })
    }

    /// Such as `Ctrl+S` or `⌘S`.
    pub fn show(self) -> String {
        let parts = if MAC {
            [(self.alt, "⌥"), (self.shift, "⇧"), (self.main, "⌘")]
        } else {
            [(self.main, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")]
        };
        let mut shown: String = parts.iter().filter(|(on, _)| *on).map(|(_, mark)| *mark).collect();
        match self.press {
            Press::None => {}
            Letter(letter) | Own(letter) => shown.extend(letter.to_uppercase()),
            Named(key) => shown.push_str(&key.to_string()),
        }
        shown
    }

    /// On a menu. A menu on Mac takes the key before the window hears it, so there the keys that
    /// belong to a field stay away.
    fn accelerator(self) -> Option<Accelerator> {
        let code = match self.press {
            Press::None => return None,
            Own(_) if MAC => return None,
            Letter('/') => Code::Slash,
            Letter(',') => Code::Comma,
            Letter('.') => Code::Period,
            Letter('=') => Code::Equal,
            Letter('-') => Code::Minus,
            Letter(';') => Code::Semicolon,
            Letter('\'') => Code::Quote,
            Letter('[') => Code::BracketLeft,
            Letter(']') => Code::BracketRight,
            Letter('\\') => Code::Backslash,
            Letter('`') => Code::Backquote,
            Letter(letter) | Own(letter) => {
                let kind = if letter.is_ascii_digit() { "Digit" } else { "Key" };
                let name = format!("{kind}{}", letter.to_ascii_uppercase());
                name.parse().unwrap_or(Code::Unidentified)
            }
            Named(key) => key.to_string().parse().unwrap_or(Code::Unidentified),
        };
        Some(Accelerator::new(Some(self.modifiers()), code))
    }
}

fn is_function(key: NamedKey) -> bool {
    let name = key.to_string();
    name.strip_prefix('F').is_some_and(|number| number.parse::<u8>().is_ok())
}

impl Command {
    fn entry(self) -> Option<&'static Entry> {
        TABLE.iter().find(|entry| entry.command == self)
    }

    /// Those with a name on a menu, in that order.
    fn all() -> impl Iterator<Item = Self> {
        TABLE.iter().map(|entry| entry.command)
    }

    /// Those whose keys can be changed.
    pub fn with_shortcuts() -> impl Iterator<Item = Self> {
        TABLE.iter().filter(|e| !matches!(e.keys.press, Own(_))).map(|entry| entry.command)
    }

    /// In the file with the settings.
    pub fn id(self) -> String {
        format!("{self:?}")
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

    /// Its keys, which the student may have changed.
    fn now(self) -> Option<Keys> {
        let own = OWN.with_borrow(|own| own.iter().find(|(other, _)| *other == self).copied());
        match own {
            Some((_, keys)) => keys,
            None => self.entry().map(|entry| entry.keys),
        }
    }

    /// Its key, such as `Ctrl+S` or `⌘S`. Empty when it has none.
    pub fn keys(self) -> String {
        let changed = OWN.with_borrow(|own| own.iter().any(|(other, _)| *other == self));
        if changed { self.now().map(Keys::show).unwrap_or_default() } else { self.first_keys() }
    }

    /// The key that it has when nothing was changed.
    fn first_keys(self) -> String {
        match self {
            Self::NextTab => "Ctrl+Tab".into(),
            Self::PreviousTab => "Ctrl+Shift+Tab".into(),
            Self::Complete => "Ctrl+Space".into(),
            _ => self.entry().map(|entry| entry.keys.show()).unwrap_or_default(),
        }
    }

    /// Its key with these settings, for the page where they are changed.
    pub fn keys_in(self, shortcuts: &BTreeMap<String, String>) -> String {
        match shortcuts.get(&self.id()) {
            Some(keys) => Keys::read(keys).map(Keys::show).unwrap_or_default(),
            None => self.first_keys(),
        }
    }
}

/// Gives `keys` to `command`, and takes them from the one that had them, which is returned.
pub fn assign(
    shortcuts: &mut BTreeMap<String, String>,
    command: Command,
    keys: Keys,
) -> Option<Command> {
    let shown = keys.show();
    let had = take_from_others(shortcuts, command, &shown);
    if command.first_keys() == shown {
        shortcuts.remove(&command.id());
    } else {
        shortcuts.insert(command.id(), keys.write());
    }
    had
}

/// Gives a command the key back that it had at first.
pub fn give_back(shortcuts: &mut BTreeMap<String, String>, command: Command) -> Option<Command> {
    shortcuts.remove(&command.id());
    let keys = command.first_keys();
    if keys.is_empty() { None } else { take_from_others(shortcuts, command, &keys) }
}

fn take_from_others(
    shortcuts: &mut BTreeMap<String, String>,
    command: Command,
    shown: &str,
) -> Option<Command> {
    let had = Command::with_shortcuts()
        .find(|other| *other != command && other.keys_in(shortcuts) == shown)?;
    shortcuts.insert(had.id(), String::new());
    Some(had)
}

/// A menu of the menu bar.
pub struct Group {
    pub title: Text,
    /// Opens it with Alt, except on Mac.
    pub letter: char,
    /// With a line between the parts.
    pub parts: Vec<&'static [Command]>,
}

/// The menus, in the order of Code::Blocks.
pub fn groups() -> Vec<Group> {
    use Command::*;
    // A Mac has these in the menu with the name of the app.
    let quit: &[Command] = if MAC { &[] } else { &[Quit] };
    let about: &[Command] = if MAC { &[] } else { &[About] };
    let all: [(Text, char, &[&'static [Command]]); 9] = [
        (
            texts::MENU_FILE,
            'f',
            &[
                &[NewFile, OpenFile, OpenFolder, QuickOpen],
                &[Save, SaveAs, SaveAll],
                &[CloseTab, CloseAll],
                quit,
            ],
        ),
        (
            texts::MENU_EDIT,
            'e',
            &[
                &[Undo, Redo],
                &[Cut, Copy, Paste, SelectAll],
                &[CommentLines, Uncomment, Comment],
                &[Duplicate, CutLine, DeleteLine, Uppercase, Lowercase],
                &[Bookmark, NextBookmark, PreviousBookmark],
                &[Complete, Abbreviation],
            ],
        ),
        (texts::MENU_VIEW, 'v', &[&[Sidebar, Panel, Tests], &[ZoomIn, ZoomOut], &[Theme]]),
        (
            texts::MENU_SEARCH,
            // As in Code::Blocks, because S opens the settings.
            'r',
            &[&[Find, Replace, FindNext, FindPrevious], &[FindInFiles], &[GoToLine, Brace]],
        ),
        (
            texts::MENU_BUILD,
            'b',
            &[&[Build, RunLast, Run, Rebuild], &[Stop], &[PreviousError, NextError]],
        ),
        (
            texts::MENU_DEBUG,
            'd',
            &[
                &[Debug, RunToCursor, StepOver, StepInto, StepOut],
                &[Breakpoint, Watches],
                &[StopDebugger],
            ],
        ),
        (texts::MENU_TOOLS, 't', &[&[Tests, Test], &[GraphEditor]]),
        (texts::MENU_SETTINGS, 's', &[&[Environment, EditorSettings, Compiler, DebuggerSettings]]),
        (texts::MENU_HELP, 'h', &[about]),
    ];
    let filled = all.into_iter().map(|(title, letter, parts)| Group {
        title,
        letter,
        parts: parts.iter().copied().filter(|part| !part.is_empty()).collect(),
    });
    filled.filter(|group| !group.parts.is_empty()).collect()
}

/// The menu bar of a Mac, at the top of the screen. The other systems have `ui::menu_bar`.
pub fn mac_menus(app: App) -> Menu {
    let own: [&'static [Command]; 3] = [&[Command::About], &[Command::Compiler], &[Command::Quit]];
    let own = Group { title: texts::MENU_APP, letter: 'm', parts: own.to_vec() };
    std::iter::once(own).chain(groups()).fold(Menu::new(), |menu, group| {
        menu.submenu(app.t(group.title), |mut submenu| {
            for (i, part) in group.parts.iter().enumerate() {
                if i > 0 {
                    submenu = submenu.separator();
                }
                submenu = part.iter().fold(submenu, |submenu, command| match command {
                    Command::NewFile => submenu.submenu(app.t(texts::M_NEW), |menu| new(app, menu)),
                    _ => add(app, submenu, *command),
                });
                if group.title == texts::MENU_FILE && i == 0 {
                    submenu = recent(app, submenu);
                }
            }
            submenu
        })
    })
}

fn add(app: App, menu: Submenu, command: Command) -> Submenu {
    menu.item(app.t(command.name()), |item| {
        let item = item.action(move || app.run(command));
        match command.now().and_then(Keys::accelerator) {
            Some(key) => item.accelerator(key),
            None => item,
        }
    })
}

/// What a new file can be. The student's templates follow it.
pub const NEW: [Command; 5] = [
    Command::NewFile,
    Command::NewHeader,
    Command::NewPython,
    Command::NewEmpty,
    Command::NewTemplate,
];

fn new(app: App, menu: Submenu) -> Submenu {
    let menu = NEW.iter().fold(menu, |menu, command| add(app, menu, *command));
    let templates = app.settings.with(|s| s.templates.clone());
    let menu = if templates.is_empty() { menu } else { menu.separator() };
    templates.into_iter().fold(menu, |menu, template| {
        // An `&` of the name would mark a letter.
        let name = template_name(app, &template).replace('&', "&&");
        menu.item(name, |item| item.action(move || app.new_from(&template)))
    })
}

/// With what it is for, because a C++ and a Python template may be called the same.
pub fn template_name(app: App, template: &Snippet) -> String {
    let name = if template.name.trim().is_empty() { app.t(texts::NO_NAME) } else { &template.name };
    format!("{}: {name}", app.t(kind_name(template.kind)))
}

/// As the menu calls a new file of this kind.
pub fn new_name(kind: FileKind) -> Text {
    match kind {
        FileKind::Cpp => texts::M_NEW_CPP,
        FileKind::Header => texts::M_NEW_HEADER,
        FileKind::Python => texts::M_NEW_PYTHON,
    }
}

pub fn kind_name(kind: FileKind) -> Text {
    match kind {
        FileKind::Cpp => texts::KIND_CPP,
        FileKind::Header => texts::KIND_HEADER,
        FileKind::Python => texts::KIND_PYTHON,
    }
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
    use rustblock_core::settings::UiLanguage;

    use super::*;

    #[test]
    fn alt_with_a_letter_is_for_the_menus() {
        let letter = Key::Character("D".into());
        assert_eq!(alt_letter(&letter, Modifiers::ALT), Some('d'));
        assert_eq!(alt_letter(&letter, Modifiers::ALT | Modifiers::SHIFT), Some('d'));
        assert_eq!(alt_letter(&letter, Modifiers::empty()), None);
        assert_eq!(alt_letter(&letter, Modifiers::CONTROL | Modifiers::ALT), None);
        assert_eq!(alt_letter(&Key::Named(NamedKey::ArrowUp), Modifiers::ALT), None);
    }

    #[test]
    fn every_menu_has_a_letter_of_its_own_and_no_empty_part() {
        let groups = groups();
        assert_eq!(groups.len(), if MAC { 8 } else { 9 });
        for (i, group) in groups.iter().enumerate() {
            let title = group.title.get(UiLanguage::English).to_lowercase();
            assert!(title.contains(group.letter), "{title}");
            assert!(groups[..i].iter().all(|other| other.letter != group.letter));
            assert!(group.parts.iter().all(|part| !part.is_empty()));
        }
    }

    #[test]
    fn no_key_does_two_things() {
        for (i, a) in TABLE.iter().enumerate() {
            for b in &TABLE[i + 1..] {
                assert!(
                    a.keys.press == Press::None || a.keys != b.keys,
                    "{:?} {:?}",
                    a.command,
                    b.command
                );
            }
            let shown = a.keys.accelerator().map(|key| key.key());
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
            (NamedKey::F8, shift, StopDebugger),
            (NamedKey::F2, none, Panel),
            (NamedKey::F2, shift, Sidebar),
            (NamedKey::F3, none, FindNext),
            (NamedKey::Tab, Modifiers::CONTROL, NextTab),
            (NamedKey::F2, Modifiers::ALT, NextError),
            (NamedKey::F1, Modifiers::ALT, PreviousError),
            (NamedKey::PageDown, Modifiers::ALT, NextBookmark),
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
            ("l", main, CutLine),
            ("L", main | shift, DeleteLine),
            ("u", main, Lowercase),
            ("U", main | shift, Uppercase),
            ("b", main, Bookmark),
            ("B", main | shift, Brace),
            ("W", main | shift, CloseAll),
        ] {
            assert_eq!(find(&Key::Character(key.into()), held), Some(command), "{key} {held:?}");
        }
        // The field that has the keyboard does these itself.
        for key in ["z", "y", "x", "c", "v", "a"] {
            assert_eq!(find(&Key::Character(key.into()), main), None, "{key}");
        }
        assert_eq!(find(&Key::Character("s".into()), none), None);
        assert_eq!(find(&Key::Character(" ".into()), Modifiers::CONTROL), Some(Complete));
        assert_eq!(Run.keys(), "F9");
        assert_eq!(Copy.keys(), if MAC { "⌘C" } else { "Ctrl+C" });
        assert_eq!(SaveAs.keys(), "");
    }

    #[test]
    fn keys_can_be_changed() {
        use Command::*;
        let main = if MAC { Modifiers::META } else { Modifiers::CONTROL };
        let none = Modifiers::empty();
        let f = |key| Key::Named(key);
        let letter = |c: &str| Key::Character(c.into());
        let mut all = BTreeMap::new();
        // F6 was free, F9 belonged to Run.
        assert_eq!(assign(&mut all, Test, Keys::of(&f(NamedKey::F6), none).unwrap()), None);
        assert_eq!(assign(&mut all, Build, Keys::of(&f(NamedKey::F9), none).unwrap()), Some(Run));
        assert_eq!(Run.keys_in(&all), "");
        assert_eq!(Build.keys_in(&all), "F9");
        use_shortcuts(&all);
        assert_eq!(find(&f(NamedKey::F6), none), Some(Test));
        assert_eq!(find(&f(NamedKey::F9), none), Some(Build));
        assert_eq!(find(&f(NamedKey::F9), main), None);
        assert_eq!((Build.keys().as_str(), Run.keys().as_str()), ("F9", ""));
        // Back to its own.
        let keys = Keys::of(&f(NamedKey::F9), main).unwrap();
        assert_eq!(assign(&mut all, Build, keys), None);
        assert!(!all.contains_key("Build"));
        all.insert("Complete".into(), Keys::of(&letter("I"), main).unwrap().write());
        assign(&mut all, Test, Keys::of(&f(NamedKey::F9), none).unwrap());
        assert_eq!(give_back(&mut all, Run), Some(Test));
        assert_eq!((Run.keys_in(&all).as_str(), Test.keys_in(&all).as_str()), ("F9", ""));
        all.insert("Later".into(), "Main+x".into());
        all.insert("Save".into(), "?!".into());
        use_shortcuts(&all);
        assert_eq!(find(&letter("i"), main), Some(Complete));
        assert_eq!(find(&letter(" "), Modifiers::CONTROL), None);
        assert_eq!(find(&letter("s"), main), Some(Save));
        use_shortcuts(&BTreeMap::new());
        assert_eq!(find(&letter(" "), Modifiers::CONTROL), Some(Complete));
    }

    #[test]
    fn a_command_cannot_take_what_types_or_edits() {
        let main = if MAC { Modifiers::META } else { Modifiers::CONTROL };
        let none = Modifiers::empty();
        for (key, held) in [
            (Key::Character("a".into()), none),
            (Key::Character("c".into()), main),
            // AltGr, and a menu.
            (Key::Character("q".into()), main | Modifiers::ALT),
            (Key::Character("f".into()), Modifiers::ALT),
            (Key::Named(NamedKey::Enter), none),
            (Key::Named(NamedKey::ArrowLeft), main),
            (Key::Named(NamedKey::Tab), none),
            (Key::Named(NamedKey::Control), main),
        ] {
            assert_eq!(Keys::of(&key, held), None, "{key:?} {held:?}");
        }
        for (key, held, text) in [
            (Key::Named(NamedKey::F12), main | Modifiers::SHIFT, "Main+Shift+F12"),
            (Key::Named(NamedKey::ArrowUp), Modifiers::ALT, "Alt+ArrowUp"),
            (Key::Character("+".into()), main | Modifiers::SHIFT, "Main+Shift++"),
            (Key::Character("5".into()), main, "Main+5"),
        ] {
            let keys = Keys::of(&key, held).unwrap();
            assert_eq!(keys.write(), text);
            assert_eq!(Keys::read(text), Some(keys));
        }
    }
}
