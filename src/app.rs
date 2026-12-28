//! The state of the window, and what the commands do to it.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use std::time::Instant;

use floem::FileDialog;
use floem::prelude::*;
use floem::reactive::ChannelSignal;
use floem::views::editor::command::Command as EditorCommand;
use floem::views::editor::core::command::{EditCommand, MultiSelectionCommand};
use rustblock_core::debug::Go;
use rustblock_core::files::{self, Entry, Folders, Loaded, OpenError, SaveError};
use rustblock_core::remember::Window;
use rustblock_core::search::Hit;
use rustblock_core::session::{self, Session, Store};
use rustblock_core::settings::Settings;
use rustblock_core::snippets::{self, FileKind, Snippet};
use rustblock_core::toolchain::{self, Compiler, Python};
use rustblock_core::{Language, compile, edit, quick_open, samples};

use crate::changes::Changes;
use crate::commands::{Command, Keys, assign, give_back};
use crate::debug::Debug;
use crate::find::{Find, Search};
use crate::graph::GraphTab;
use crate::jobs::{JobMessage, Jobs, What};
use crate::tab::{Content, Tab, TabData, TabId};
use crate::texts::{self, Text, fill};
use crate::theme::{CLASSIC, DARK, LIGHT, Palette};
use crate::typist::{self, Blanks};
use crate::ui::Menus;

/// Unsaved text is written to the recovery file this long after an edit, so a crash loses no more.
const RECOVERY_DELAY: Duration = Duration::from_secs(3);

/// The panes are kept this long after a change, so that dragging one does not write all the time.
const WINDOW_DELAY: Duration = Duration::from_secs(1);
const WINDOW_FILE: &str = "window.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    BuildLog,
    Messages,
    Program,
    Search,
    Debugger,
}

/// What lies over the window.
#[derive(Clone)]
pub enum Overlay {
    QuickOpen,
    /// Its field for the number of a line.
    GoToLine,
    FindInFiles,
    NewFile,
    Blanks(Blanks),
    Settings(Section),
    Dialog(Dialog),
}

/// A page of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Compiler,
    /// The part of the compiler's page where one is chosen.
    Toolchain,
    Editor,
    /// The part of the editor's page with the templates.
    Templates,
    Debugger,
    Tests,
    Environment,
}

#[derive(Clone)]
pub struct Dialog {
    pub title: String,
    pub body: String,
    /// The first is what Enter does. All of them close the dialog.
    pub choices: Vec<(Text, Rc<dyn Fn()>)>,
}

/// One row of the file list.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    pub entry: Entry,
    pub depth: usize,
    pub open: bool,
}

/// The languages' tools on this computer. `None` until they have been looked for.
#[derive(Clone, Default)]
pub struct Tools {
    pub compilers: Vec<Compiler>,
    /// The one the settings ask for.
    pub compiler: Option<Compiler>,
    pub python: Option<Python>,
}

/// What other threads send to the window.
#[derive(Clone)]
pub enum Message {
    /// Files that were opened from outside while RustBlock was open.
    Opened(Vec<PathBuf>),
    /// The files of the last session can be read now.
    Reachable,
    /// What a search in files found, with its number.
    Found(u64, Vec<Hit>),
    Rows(u64, Vec<Row>),
    Files(PathBuf, Vec<PathBuf>),
    Tools(Tools),
    Job(u64, JobMessage),
    /// Whether a picture of the graph was written.
    GraphSaved(bool),
}

struct Inner {
    folders: Folders,
    recovery: Option<Sender<Request>>,
    sender: Sender<Message>,
    next_tab: Cell<TabId>,
    rows_wanted: Cell<u64>,
    recovery_waits: Cell<bool>,
    window_waits: Cell<bool>,
    receiver: RefCell<Option<std::sync::mpsc::Receiver<Message>>>,
    /// The last session, while its files keep us waiting, and what was opened from outside since.
    waiting: RefCell<Option<Session>>,
    opened_early: RefCell<Vec<PathBuf>>,
}

/// A session to write, and whom to tell when that is done.
struct Request(Session, Option<Sender<bool>>);

#[derive(Clone, Copy)]
pub struct App {
    pub settings: RwSignal<Settings>,
    pub tabs: RwSignal<Vec<Tab>>,
    pub active: RwSignal<Option<TabId>>,
    pub folder: RwSignal<Option<PathBuf>>,
    pub open_folders: RwSignal<HashSet<PathBuf>>,
    pub rows: RwSignal<Vec<Row>>,
    /// Every file in the folder, for opening one by its name.
    pub all_files: RwSignal<Vec<PathBuf>>,
    pub sidebar: RwSignal<bool>,
    pub sidebar_width: RwSignal<f64>,
    /// The logs at the bottom, and which one is in front.
    pub logs: RwSignal<bool>,
    pub panel: RwSignal<Panel>,
    pub panel_height: RwSignal<f64>,
    /// The files that were open lately, the last one first.
    pub recent: RwSignal<Vec<PathBuf>>,
    pub overlay: RwSignal<Option<Overlay>>,
    /// The width of the window.
    pub window_width: RwSignal<f64>,
    pub menus: Menus,
    /// What quick open starts with.
    pub quick_open_text: RwSignal<String>,
    /// A short message in the status bar.
    pub notice: RwSignal<Option<Text>>,
    /// When building or running was last asked for.
    launched: RwSignal<Option<(Command, Option<TabId>, Instant)>>,
    pub tools: RwSignal<Option<Tools>>,
    pub find: Find,
    pub search: Search,
    /// The settings as the open dialog has them.
    pub draft: RwSignal<Settings>,
    /// The next keys are for this command, and what became of the last ones.
    pub shortcut_for: RwSignal<Option<Command>>,
    pub shortcut_note: RwSignal<String>,
    pub jobs: Jobs,
    pub debug: Debug,
    /// The tests on the right.
    pub tests: RwSignal<bool>,
    pub tests_width: RwSignal<f64>,
    /// The watches take the place of the tests while debugging.
    pub watches_width: RwSignal<f64>,
    /// The graph editor.
    pub graph: GraphTab,
    /// How often files were opened from outside: each time the window comes to the front.
    pub opened_outside: RwSignal<usize>,
    inner: RwSignal<Rc<Inner>>,
}

/// How long the window waits for the files of the last session before it opens without them.
const LOOKING: Duration = Duration::from_millis(400);

/// Reads a little of each file of the session on another thread, and tells when that is done. macOS
/// holds the first look into Documents until the student has answered its question, and a network
/// folder can take long too: the window must not wait for either.
fn look_at(session: &Session, sender: Sender<Message>) -> std::sync::mpsc::Receiver<()> {
    let (done, reachable) = channel();
    let folder = session.folder.clone();
    let files: Vec<_> = session.tabs.iter().filter_map(|tab| tab.path.clone()).collect();
    std::thread::spawn(move || {
        if let Some(folder) = folder {
            let _ = std::fs::read_dir(folder);
        }
        for file in files {
            let _ = std::fs::File::open(file);
        }
        let _ = done.send(());
        let _ = sender.send(Message::Reachable);
    });
    reachable
}

impl App {
    /// `store` is `None` when unsaved work can't be kept, for example on a full disk.
    pub fn new(folders: Folders, store: Option<Store>) -> Self {
        let settings = Settings::load(&folders.data.join("settings.json"));
        let window = Window::load(&folders.data.join(WINDOW_FILE));
        let (sender, receiver) = channel();
        let session = store.as_ref().map(Store::load).unwrap_or_default();
        if let Some(store) = &store {
            let sender = sender.clone();
            store.watch_handed(move |files| sender.send(Message::Opened(files)).is_ok());
        }
        #[cfg(target_os = "macos")]
        crate::mac_open::send_to(sender.clone());
        let reachable = look_at(&session, sender.clone());
        let inner = Inner {
            folders,
            recovery: store.map(write_sessions),
            sender,
            next_tab: Cell::new(1),
            rows_wanted: Cell::new(0),
            recovery_waits: Cell::new(false),
            window_waits: Cell::new(false),
            receiver: RefCell::new(Some(receiver)),
            waiting: RefCell::new(None),
            opened_early: RefCell::new(Vec::new()),
        };
        let app = Self {
            settings: RwSignal::new(settings),
            tabs: RwSignal::new(Vec::new()),
            active: RwSignal::new(None),
            folder: RwSignal::new(None),
            open_folders: RwSignal::new(HashSet::new()),
            rows: RwSignal::new(Vec::new()),
            all_files: RwSignal::new(Vec::new()),
            sidebar: RwSignal::new(window.management),
            sidebar_width: RwSignal::new(window.management_width),
            logs: RwSignal::new(window.logs),
            panel: RwSignal::new(Panel::BuildLog),
            panel_height: RwSignal::new(window.logs_height),
            recent: RwSignal::new(window.recent),
            overlay: RwSignal::new(None),
            window_width: RwSignal::new(0.0),
            menus: Menus::new(),
            quick_open_text: RwSignal::new(String::new()),
            notice: RwSignal::new(None),
            launched: RwSignal::new(None),
            tools: RwSignal::new(None),
            find: Find::new(),
            search: Search::new(),
            draft: RwSignal::new(Settings::default()),
            shortcut_for: RwSignal::new(None),
            shortcut_note: RwSignal::new(String::new()),
            jobs: Jobs::new(),
            debug: Debug::new(),
            tests: RwSignal::new(window.tests),
            tests_width: RwSignal::new(window.tests_width),
            watches_width: RwSignal::new(window.watches_width),
            graph: GraphTab::new(),
            opened_outside: RwSignal::new(0),
            inner: RwSignal::new(Rc::new(inner)),
        };
        if reachable.recv_timeout(LOOKING).is_ok() {
            app.restore(session);
        } else {
            app.inner().waiting.replace(Some(session));
        }
        app
    }

    /// Starts what needs a window: messages from other threads, and looking for the compiler.
    pub fn start(self) {
        if let Some(receiver) = self.inner().receiver.take() {
            let messages = ChannelSignal::new(receiver);
            Effect::new(move |_| {
                if let Some(message) = messages.get() {
                    self.receive(message);
                }
            });
        }
        self.find_tools();
        let cache = self.folders().cache;
        std::thread::spawn(move || {
            compile::forget_old_builds(&cache);
            samples::forget_old_folders(&cache);
        });
        self.autosave();
        self.find.start(self);
        // A new folder, or one that was opened in the list.
        Effect::new(move |_| {
            self.folder.track();
            self.open_folders.track();
            self.refresh_rows();
        });
        Effect::new(move |before: Option<()>| {
            for open in [self.sidebar, self.logs, self.tests] {
                open.track();
            }
            let widths = [self.sidebar_width, self.tests_width, self.watches_width];
            for size in widths.into_iter().chain([self.panel_height]) {
                size.track();
            }
            if before.is_some() && !self.inner().window_waits.replace(true) {
                Timer::after(WINDOW_DELAY, move || self.keep_window());
            }
        });
    }

    /// Saves the files that have a name, now and then. It asks nothing: what cannot be saved waits
    /// for the student.
    fn autosave(self) {
        let timer = RwSignal::new(None::<Timer>);
        Effect::new(move |_| {
            let minutes = self.settings.with(|s| s.environment.autosave_minutes);
            if let Some(timer) = timer.get_untracked() {
                timer.cancel();
            }
            timer.set((minutes > 0).then(|| self.autosave_after(minutes, timer)));
        });
    }

    fn autosave_after(self, minutes: u32, timer: RwSignal<Option<Timer>>) -> Timer {
        Timer::after(Duration::from_secs(60 * u64::from(minutes)), move || {
            self.save_quietly();
            timer.set(Some(self.autosave_after(minutes, timer)));
        })
    }

    pub fn save_quietly(self) {
        for tab in self.tabs.get_untracked() {
            let Some(path) = tab.path.get_untracked().filter(|_| tab.dirty.get_untracked()) else {
                continue;
            };
            let (text, format) = (tab.text(), tab.format.get_untracked());
            if let Ok(stamp) = files::save(&path, &text.to_string(), format, tab.stamp.get()) {
                tab.was_saved(text, Some(stamp));
            }
        }
        self.keep_unsaved();
    }

    /// Keeps the panes for the next start.
    fn keep_window(self) {
        self.inner().window_waits.set(false);
        self.change_window(|window| {
            window.management = self.sidebar.get_untracked();
            window.management_width = self.sidebar_width.get_untracked();
            window.logs = self.logs.get_untracked();
            window.logs_height = self.panel_height.get_untracked();
            window.tests = self.tests.get_untracked();
            window.tests_width = self.tests_width.get_untracked();
            window.watches_width = self.watches_width.get_untracked();
        });
    }

    /// Reads the file first, because another RustBlock may have changed it.
    fn change_window(self, change: impl FnOnce(&mut Window)) -> Window {
        let path = self.folders().data.join(WINDOW_FILE);
        let mut window = Window::load(&path);
        change(&mut window);
        // Not being able to keep this is no reason to stop someone's work.
        let _ = window.save(&path);
        window
    }

    /// Once, because in the contest room only a file in a project can be debugged.
    pub fn tell_about_projects(self) {
        let told = Window::load(&self.folders().data.join(WINDOW_FILE)).told_project;
        self.debug.note.set(!told);
        if !told {
            self.change_window(|window| window.told_project = true);
        }
    }

    fn remember_file(self, path: &Path) {
        if self.recent.with_untracked(|recent| recent.first().is_none_or(|first| first != path)) {
            self.recent.set(self.change_window(|window| window.opened(path.into())).recent);
        }
    }

    /// Opens a file of the list of recent ones, or takes it from the list when it is gone.
    pub fn open_recent(self, path: &Path) {
        if self.overlay.with_untracked(Option::is_some) {
            return;
        }
        if path.exists() {
            self.open(path);
            return;
        }
        self.recent
            .set(self.change_window(|window| window.recent.retain(|old| old != path)).recent);
        let folder = path.parent().unwrap_or(path).display().to_string();
        self.say(
            fill(self.t(texts::OPEN_FAILED), &[&shown_name(path)]),
            fill(self.t(texts::RECENT_GONE), &[&folder]),
        );
    }

    pub fn show_panel(self, panel: Panel) {
        self.panel.set(panel);
        Effect::untrack(|| self.logs_now()).set(true);
    }

    fn inner(self) -> Rc<Inner> {
        self.inner.get_untracked()
    }

    pub fn folders(self) -> Folders {
        self.inner().folders.clone()
    }

    pub fn sender(self) -> Sender<Message> {
        self.inner().sender.clone()
    }

    fn receive(self, message: Message) {
        match message {
            Message::Rows(number, rows) => {
                if number == self.inner().rows_wanted.get()
                    && self.rows.with_untracked(|old| *old != rows)
                {
                    self.rows.set(rows);
                }
            }
            Message::Files(folder, all) => {
                if self.folder.get_untracked().as_ref() == Some(&folder) {
                    self.all_files.set(all);
                }
            }
            Message::Opened(files) => {
                self.open_from_outside(files);
                self.opened_outside.update(|times| *times += 1);
            }
            Message::Reachable => {
                let session = self.inner().waiting.take();
                if let Some(session) = session {
                    Effect::untrack(|| self.restore(session));
                    self.focus_editor();
                    let files = self.inner().opened_early.take();
                    self.open_from_outside(files);
                    self.keep_unsaved();
                }
            }
            Message::Found(number, hits) => self.search.found(number, hits),
            Message::Tools(tools) => self.tools.set(Some(tools)),
            Message::Job(id, message) => self.job_message(id, message),
            Message::GraphSaved(saved) => self.graph_saved(saved),
        }
    }

    // Looks

    /// A text in the chosen language. Read in a view, it follows the setting.
    pub fn t(self, text: Text) -> &'static str {
        text.get(self.settings.with(|s| s.language))
    }

    pub fn colours(self) -> &'static Palette {
        match self.settings.with(|s| (s.light, s.classic)) {
            (false, _) => &DARK,
            (true, false) => &LIGHT,
            (true, true) => &CLASSIC,
        }
    }

    /// Opens the settings with a copy, which counts once it is accepted.
    pub fn open_settings(self, section: Section) {
        self.draft.set(self.settings.get_untracked());
        self.shortcut_for.set(None);
        self.shortcut_note.set(String::new());
        self.overlay.set(Some(Overlay::Settings(section)));
    }

    /// Takes the keys that a command waits for in the settings. `false` when none does.
    pub fn take_shortcut(self, key: &Key, held: Modifiers) -> bool {
        let Some(command) = self.shortcut_for.get_untracked() else { return false };
        if matches!(
            key,
            Key::Named(
                NamedKey::Control
                    | NamedKey::Shift
                    | NamedKey::Alt
                    | NamedKey::AltGraph
                    | NamedKey::Meta
            )
        ) {
            return true;
        }
        let mut note = String::new();
        if *key != Key::Named(NamedKey::Escape) {
            let Some(keys) = Keys::of(key, held) else {
                self.shortcut_note.set(self.t(texts::KEYS_REFUSED).into());
                return true;
            };
            let mut had = None;
            self.draft.update(|s| had = assign(&mut s.shortcuts, command, keys));
            if let Some(other) = had {
                note = self.taken_from(other, &keys.show());
            }
        }
        self.shortcut_for.set(None);
        self.shortcut_note.set(note);
        true
    }

    fn taken_from(self, command: Command, keys: &str) -> String {
        let name = self.t(command.name()).trim_end_matches('.');
        fill(self.t(texts::KEYS_TAKEN), &[keys, name])
    }

    pub fn give_back_shortcut(self, command: Command) {
        let mut had = None;
        self.draft.update(|s| had = give_back(&mut s.shortcuts, command));
        let keys = self.draft.with_untracked(|s| command.keys_in(&s.shortcuts));
        self.shortcut_for.set(None);
        self.shortcut_note.set(had.map(|had| self.taken_from(had, &keys)).unwrap_or_default());
    }

    pub fn accept_settings(self) {
        let new = self.draft.get_untracked();
        self.change_settings(|s| *s = new);
        self.close_overlay();
    }

    pub fn change_settings(self, change: impl FnOnce(&mut Settings)) {
        let old = self.settings.get_untracked();
        let mut new = old.clone();
        change(&mut new);
        if new == old {
            return;
        }
        let other_compiler = new.compiler.compiler != old.compiler.compiler;
        // Not being able to keep a setting is no reason to stop someone's work.
        let _ = new.save(&self.folders().data.join("settings.json"));
        self.settings.set(new);
        if other_compiler {
            self.find_tools();
        }
    }

    pub fn find_tools(self) {
        let sender = self.sender();
        let chosen = self.settings.with_untracked(|s| s.compiler.compiler.clone());
        std::thread::spawn(move || {
            let compilers: Vec<_> = toolchain::compilers().collect();
            let compiler = match &chosen {
                Some(path) => toolchain::compiler(Some(path)),
                None => compilers.first().cloned(),
            };
            let _ = sender.send(Message::Tools(Tools {
                compilers,
                compiler,
                python: toolchain::python(),
            }));
        });
    }

    // Tabs

    pub fn tab(self, id: TabId) -> Option<Tab> {
        self.tabs.with_untracked(|tabs| tabs.iter().find(|tab| tab.id == id).cloned())
    }

    pub fn active_tab(self) -> Option<Tab> {
        self.active.get_untracked().and_then(|id| self.tab(id))
    }

    /// Like [`Self::active_tab`], for a view or effect that follows it.
    pub fn follow_active_tab(self) -> Option<Tab> {
        let id = self.active.get()?;
        self.tabs.with(|tabs| tabs.iter().find(|tab| tab.id == id).cloned())
    }

    /// The file name to show. Read in a view, it follows the file and the language.
    pub fn name(self, tab: &Tab) -> String {
        tab.path
            .get()
            .and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
            .unwrap_or_else(|| fill(self.t(texts::UNTITLED), &[&tab.number.to_string()]))
    }

    fn add_tab(self, path: Option<PathBuf>, content: Content) -> Tab {
        let inner = self.inner();
        let id = inner.next_tab.replace(inner.next_tab.get() + 1);
        let number = self.tabs.with_untracked(|tabs| {
            (1..).find(|n| {
                tabs.iter().all(|tab| tab.path.with_untracked(Option::is_some) || tab.number != *n)
            })
        });
        let tab = TabData::new(id, number.unwrap_or(1), path, content, move || self.keep_unsaved());
        self.tabs.update(|tabs| tabs.push(tab.clone()));
        tab
    }

    pub fn activate(self, id: TabId) {
        if self.active.get_untracked() != Some(id) {
            self.active.set(Some(id));
        }
        self.focus_editor();
    }

    /// Gives the keyboard to the open file or the graph, once its view is there.
    pub fn focus_editor(self) {
        Timer::next_frame(move || {
            if self.overlay.with_untracked(Option::is_some) {
                return;
            }
            if let Some(tab) = self.active_tab() {
                tab.focus();
            } else if let Some(canvas) = self.graph.canvas.get_untracked()
                && Effect::untrack(|| self.graph_in_front())
            {
                canvas.request_focus();
            }
        });
    }

    /// A new file with the default code of its kind.
    fn new_file(self, kind: FileKind) {
        let text = self.settings.with_untracked(|s| s.default_code.of(kind).clone());
        self.new_with(kind, text);
    }

    /// A new file that starts with `text`, for which nobody is asked before it closes.
    pub fn new_with(self, kind: FileKind, text: String) {
        let at = snippets::first_place(&text);
        let tab = self.add_tab(None, Content::New(kind, text));
        tab.start.set(at);
        let crlf = self.settings.with_untracked(|s| s.editing.line_ends.is_crlf());
        tab.format.update(|format| format.crlf = crlf);
        self.activate(tab.id);
    }

    pub fn new_from(self, template: &Snippet) {
        self.new_with(template.kind, template.text.clone());
    }

    /// After the last session, so that a file in it is not opened twice.
    pub fn open_from_outside(self, files: Vec<PathBuf>) {
        let inner = self.inner();
        if inner.waiting.borrow().is_some() {
            inner.opened_early.borrow_mut().extend(files);
            return;
        }
        for file in &files {
            self.open(file);
        }
    }

    /// Opens a file, or shows its tab. Says why if it can't.
    pub fn open(self, path: &Path) -> Option<Tab> {
        if path.is_dir() {
            self.open_folder(path.to_path_buf());
            return None;
        }
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let same = self.tabs.with_untracked(|tabs| {
            let is_it = |tab: &&Tab| {
                tab.path.with_untracked(|p| p.as_ref().is_some_and(|p| files::is_same(p, &path)))
            };
            tabs.iter().find(is_it).cloned()
        });
        if let Some(tab) = same {
            self.remember_file(&path);
            self.activate(tab.id);
            return Some(tab);
        }
        match files::open(&path) {
            Ok(file) => {
                if self.folder.with_untracked(Option::is_none) {
                    self.folder.set(path.parent().map(Path::to_path_buf));
                }
                self.remember_file(&path);
                let tab = self.add_tab(Some(path), Content::File(file));
                self.mark_problems(&tab);
                self.activate(tab.id);
                self.keep_unsaved();
                Some(tab)
            }
            Err(error) => {
                let body = match error {
                    OpenError::TooLarge => self.t(texts::TOO_LARGE).to_string(),
                    OpenError::NotText => self.t(texts::NOT_TEXT).to_string(),
                    OpenError::Io(error) => error.to_string(),
                };
                self.say(fill(self.t(texts::OPEN_FAILED), &[&shown_name(&path)]), body);
                None
            }
        }
    }

    pub fn open_folder(self, path: PathBuf) {
        let path = std::path::absolute(&path).unwrap_or(path);
        self.open_folders.set(HashSet::new());
        self.all_files.set(Vec::new());
        self.folder.set(Some(path));
        self.sidebar.set(true);
        self.keep_unsaved();
    }

    /// Reads the file list again, on another thread.
    pub fn refresh_rows(self) {
        let Some(root) = self.folder.get_untracked() else {
            self.rows.set(Vec::new());
            return;
        };
        let inner = self.inner();
        let number = inner.rows_wanted.get() + 1;
        inner.rows_wanted.set(number);
        let open = self.open_folders.get_untracked();
        let sender = self.sender();
        std::thread::spawn(move || {
            let mut rows = Vec::new();
            add_rows(&root, 0, &open, &mut rows);
            let _ = sender.send(Message::Rows(number, rows));
        });
    }

    pub fn dialog_folder(self, dialog: FileDialog) -> FileDialog {
        match self.folder.get_untracked().filter(|folder| folder.is_dir()) {
            Some(folder) => dialog.force_starting_directory(folder),
            None => dialog,
        }
    }

    /// Saves `tab`, then does `then`. Asks for a name or about a conflict first, if needed.
    pub fn save(self, tab: &Tab, then: impl Fn() + 'static) {
        match tab.path.get_untracked() {
            Some(path) => self.save_to(tab, path, true, Rc::new(then)),
            None => self.save_as(tab, then),
        }
    }

    pub fn save_as(self, tab: &Tab, then: impl Fn() + 'static) {
        let name = match tab.path.get_untracked() {
            Some(path) => shown_name(&path),
            None => format!("bai{}.{}", tab.number, tab.kind.extension()),
        };
        let dialog = FileDialog::new().title(self.t(texts::SAVE_AS)).default_name(name);
        let (tab, then) = (tab.clone(), Rc::new(then));
        self.dialog_folder(dialog).save(move |chosen| {
            if let Some(path) = chosen.and_then(|file| file.paths().first().cloned()) {
                // The dialog has already asked about a file that is there.
                self.save_to(&tab, path, false, then);
            }
        });
    }

    /// Saves one file after the other, because each may ask something. Cancelling ends it.
    fn save_all(self) {
        let next = self
            .tabs
            .with_untracked(|tabs| tabs.iter().find(|tab| tab.dirty.get_untracked()).cloned());
        if let Some(tab) = next {
            self.save(&tab, move || self.save_all());
        }
    }

    /// What the editor's settings change in a file when it is saved.
    fn tidy(self, tab: &Tab) {
        let text = tab.text().to_string();
        let edits = self.settings.with_untracked(|s| s.editing.before_saving(&text, tab.offset()));
        let caret = tab.editor.get_untracked().and_then(|ed| typist::one_caret(&ed));
        tab.replace(edits);
        let now = tab.text().len();
        // The new last line comes after the cursor, not before it.
        if caret == Some(text.len()) && !text.ends_with('\n') && tab.offset() == now && now > 0 {
            let at = now - usize::from(tab.text().byte_at(now - 1) == b'\n');
            tab.select(at..at);
        }
    }

    fn save_to(self, tab: &Tab, path: PathBuf, check: bool, then: Rc<dyn Fn()>) {
        // Two tabs of one file would write over each other.
        let taken = self.tabs.with_untracked(|tabs| {
            tabs.iter().any(|other| {
                let same =
                    |p: &Option<PathBuf>| p.as_ref().is_some_and(|p| files::is_same(p, &path));
                other.id != tab.id && other.path.with_untracked(same)
            })
        });
        if taken {
            self.say(
                fill(self.t(texts::SAVE_FAILED), &[&shown_name(&path)]),
                self.t(texts::OPEN_ELSEWHERE).into(),
            );
            return;
        }
        self.tidy(tab);
        let text = tab.text();
        let known = tab.stamp.get().filter(|_| check);
        match files::save(&path, &text.to_string(), tab.format.get_untracked(), known) {
            Ok(stamp) => {
                tab.was_saved(text, Some(stamp));
                if tab.path.get_untracked().as_ref() != Some(&path) {
                    if self.folder.with_untracked(Option::is_none) {
                        self.folder.set(path.parent().map(Path::to_path_buf));
                    }
                    tab.tests.renamed(tab.path.get_untracked().as_deref(), &path);
                    self.remember_file(&path);
                    tab.path.set(Some(path));
                    self.refresh_rows();
                }
                self.save_tests(tab);
                self.keep_unsaved();
                then();
            }
            Err(SaveError::ChangedOnDisk) => {
                let name = shown_name(&path);
                let (mine, theirs) = (tab.clone(), tab.clone());
                let place = path.clone();
                self.ask(Dialog {
                    title: fill(self.t(texts::CHANGED_TITLE), &[&name]),
                    body: self.t(texts::CHANGED_BODY).into(),
                    choices: vec![
                        (
                            texts::OVERWRITE,
                            Rc::new(move || self.save_to(&mine, path.clone(), false, then.clone())),
                        ),
                        (texts::RELOAD, Rc::new(move || self.reload(&theirs, &place))),
                        (texts::CANCEL, Rc::new(|| {})),
                    ],
                });
            }
            Err(SaveError::Io(error)) => {
                self.say(
                    fill(self.t(texts::SAVE_FAILED), &[&shown_name(&path)]),
                    error.to_string(),
                );
            }
        }
    }

    #[cfg(test)]
    pub fn save_for_test(self, tab: &Tab, path: PathBuf) {
        self.save_to(tab, path, false, Rc::new(|| {}));
    }

    /// Takes the text on the disk. The old text can still be had back with undo.
    fn reload(self, tab: &Tab, path: &Path) {
        if let Ok(file) = files::open(path) {
            tab.take_over(&file.text);
            tab.format.set(file.format);
            tab.was_saved(tab.text(), Some(file.stamp));
            tab.changes.set(Changes::default());
        }
    }

    /// Another program may have changed the files while the window was away.
    pub fn look_at_disk(self) {
        if !self.settings.with_untracked(|s| s.environment.watch_files) {
            return;
        }
        for tab in self.tabs.get_untracked() {
            let Some(path) = tab.path.get_untracked() else { continue };
            let now = files::Stamp::of(&path).ok();
            // Unsaved text is never replaced. Saving it asks.
            if now.is_some() && now != tab.stamp.get() && !tab.dirty.get_untracked() {
                self.reload(&tab, &path);
            }
        }
        self.refresh_rows();
    }

    pub fn close(self, id: TabId) {
        self.close_then(id, || {});
    }

    /// One file after the other, because each may ask something. Cancelling ends it.
    fn close_all(self) {
        if let Some(id) = self.tabs.with_untracked(|tabs| tabs.first().map(|tab| tab.id)) {
            self.close_then(id, move || self.close_all());
        }
    }

    fn close_then(self, id: TabId, then: impl Fn() + 'static) {
        let Some(tab) = self.tab(id) else { return };
        let gone = Rc::new(move || {
            self.remove(id);
            then();
        });
        if !tab.dirty.get_untracked() {
            gone();
            return;
        }
        self.activate(id);
        self.ask(Dialog {
            title: fill(self.t(texts::UNSAVED_TITLE), &[&self.name(&tab)]),
            body: self.t(texts::UNSAVED_BODY).into(),
            choices: vec![
                (texts::SAVE, {
                    let gone = gone.clone();
                    Rc::new(move || {
                        let gone = gone.clone();
                        self.save(&tab, move || gone());
                    })
                }),
                (texts::DONT_SAVE, gone),
                (texts::CANCEL, Rc::new(|| {})),
            ],
        });
    }

    fn remove(self, id: TabId) {
        let Some(at) = self.tabs.with_untracked(|tabs| tabs.iter().position(|tab| tab.id == id))
        else {
            return;
        };
        let next = self.tabs.with_untracked(|tabs| {
            let next = if at + 1 < tabs.len() { Some(at + 1) } else { at.checked_sub(1) };
            next.map(|i| tabs[i].id)
        });
        if self.active.get_untracked() == Some(id) {
            self.active.set(next);
            self.focus_editor();
        }
        if let Some(tab) = self.tabs.try_update(|tabs| tabs.remove(at)) {
            self.save_tests(&tab);
            tab.end();
        }
        self.keep_unsaved();
    }

    fn step_tab(self, forward: bool) {
        let ids =
            self.tabs.with_untracked(|tabs| tabs.iter().map(|tab| tab.id).collect::<Vec<_>>());
        // The graph editor is the last tab.
        let graph = self.graph.open.get_untracked().then_some(None);
        let all: Vec<_> = ids.into_iter().map(Some).chain(graph).collect();
        let now = self.active.get_untracked();
        if let Some(at) = all.iter().position(|tab| *tab == now) {
            let step = if forward { 1 } else { all.len() - 1 };
            match all[(at + step) % all.len()] {
                Some(id) => self.activate(id),
                None => self.show_graph(),
            }
        }
    }

    /// Shows a place in the open file. Both count from 0, the column in bytes.
    pub fn go_to(self, tab: &Tab, line: usize, column: usize) {
        let range = TabData::line_range(&tab.text(), line);
        let at = (range.start + column).min(range.end);
        tab.select(at..at);
        self.activate(tab.id);
    }

    // Recovery

    fn snapshot(self) -> Session {
        let tabs = self.tabs.get_untracked();
        let front = self.active.get_untracked().or(self.graph.behind.get_untracked());
        let active = tabs.iter().position(|tab| Some(tab.id) == front);
        let mut session = Session {
            folder: self.folder.get_untracked(),
            active: active.unwrap_or(0),
            tabs: tabs
                .iter()
                .map(|tab| session::Tab {
                    path: tab.path.get_untracked(),
                    kind: tab.kind,
                    // The text of a template is nowhere else.
                    unsaved: (tab.dirty.get_untracked()
                        || tab.path.with_untracked(Option::is_none) && !tab.text().is_empty())
                    .then(|| tab.text().to_string()),
                    format: tab.format.get_untracked(),
                    stamp: tab.stamp.get(),
                    cursor: tab.offset(),
                    // Of a file with a name, they are beside it.
                    tests: tab
                        .path
                        .with_untracked(Option::is_none)
                        .then(|| tab.tests.snapshot(None)),
                })
                .collect(),
        };
        // What waits to be opened again must not be lost by writing over it.
        if let Some(waiting) = self.inner().waiting.borrow().clone() {
            if session.tabs.is_empty() {
                session.active = waiting.active;
            }
            session.folder = session.folder.or(waiting.folder);
            session.tabs.extend(waiting.tabs);
        }
        session
    }

    /// Writes the recovery file soon.
    pub fn keep_unsaved(self) {
        if !self.inner().recovery_waits.replace(true) {
            Timer::after(RECOVERY_DELAY, move || {
                let inner = self.inner();
                inner.recovery_waits.set(false);
                if let Some(recovery) = &inner.recovery {
                    let _ = recovery.send(Request(self.snapshot(), None));
                }
            });
        }
    }

    /// Writes the recovery file now, because the window closes. Says whether that worked.
    fn keep_unsaved_now(self) -> bool {
        let Some(recovery) = &self.inner().recovery else { return false };
        let (sender, done) = channel();
        recovery.send(Request(self.snapshot(), Some(sender))).is_ok()
            && done.recv_timeout(Duration::from_secs(10)).unwrap_or(false)
    }

    fn restore(self, session: Session) {
        if self.folder.with_untracked(Option::is_none) {
            self.folder.set(session.folder.filter(|folder| folder.is_dir()));
        }
        let reopen = self.settings.with_untracked(|s| s.environment.reopen);
        let mut ids = Vec::new();
        for old in session.tabs {
            // Opened by hand while the session was waiting.
            let open = self.tabs.with_untracked(|tabs| {
                let path = old.path.as_ref();
                let same = tabs.iter().find(|t| t.path.with_untracked(|p| p.as_ref() == path));
                same.filter(|_| path.is_some() && old.unsaved.is_none()).map(|tab| tab.id)
            });
            if open.is_some() {
                ids.push(open);
                continue;
            }
            let file = old.path.as_deref().map(files::open).and_then(Result::ok);
            let content = |file: Option<Loaded>| {
                file.map_or(Content::New(old.kind, String::new()), Content::File)
            };
            let tab = match old.unsaved {
                Some(text) => {
                    let on_disk = file.as_ref().map(|file| file.stamp);
                    let tab = self.add_tab(old.path, content(file));
                    tab.replace_all_text(&text);
                    tab.format.set(old.format);
                    // Text that was typed into another version of the file must not go over it
                    // without asking.
                    tab.stamp.set(old.stamp.or(on_disk));
                    self.notice.set(Some(texts::RECOVERED));
                    tab
                }
                None if old.path.is_some() && (file.is_none() || !reopen) => {
                    ids.push(None);
                    continue;
                }
                None => self.add_tab(old.path, content(file)),
            };
            tab.start.set(old.cursor.min(tab.text().len()));
            if let Some(tests) = &old.tests {
                tab.tests.fill(tests, None);
            }
            ids.push(Some(tab.id));
        }
        let active =
            ids.get(session.active).copied().flatten().or_else(|| ids.into_iter().flatten().next());
        if self.active.get_untracked().is_none() {
            self.active.set(active);
        }
    }

    // Things over the window

    pub fn ask(self, dialog: Dialog) {
        self.overlay.set(Some(Overlay::Dialog(dialog)));
    }

    /// Tells the person something that they can only read.
    pub fn say(self, title: String, body: String) {
        self.ask(Dialog { title, body, choices: vec![(texts::CLOSE, Rc::new(|| {}))] });
    }

    pub fn close_overlay(self) {
        self.overlay.set(None);
        self.focus_editor();
    }

    fn quick_open(self) {
        self.quick_open_text.set(String::new());
        self.overlay.set(Some(Overlay::QuickOpen));
        if let Some(root) = self.folder.get_untracked() {
            let sender = self.sender();
            std::thread::spawn(move || {
                let all = quick_open::walk(&root);
                let _ = sender.send(Message::Files(root, all));
            });
        }
    }

    /// A key that is held down, or stuck, sends one press after the other. Without this, F9 would
    /// open one window after the other. For another file it is a new press.
    fn held_down(self, command: Command) -> bool {
        const LONGER_THAN_THE_FIRST_REPEAT: Duration = Duration::from_millis(700);
        let now = Instant::now();
        let before = self.launched.get_untracked();
        let file = self.active.get_untracked();
        self.launched.set(Some((command, file, now)));
        before.is_some_and(|(last, of, at)| {
            (last, of) == (command, file) && now - at < LONGER_THAN_THE_FIRST_REPEAT
        })
    }

    pub fn run(self, command: Command) {
        // Under a dialog, commands would act on what can't be seen.
        if self.overlay.with_untracked(Option::is_some) && command != Command::Quit {
            return;
        }
        let tab = self.active_tab();
        let graph = Effect::untrack(|| self.graph_in_front());
        let edit = |command| {
            if let Some(tab) = &tab {
                crate::editor::edit_command(tab, &command);
            }
        };
        match command {
            Command::NewFile => self.new_file(FileKind::Cpp),
            Command::NewHeader => self.new_file(FileKind::Header),
            Command::NewPython => self.new_file(FileKind::Python),
            Command::NewEmpty => self.new_with(FileKind::Cpp, String::new()),
            Command::NewTemplate => self.overlay.set(Some(Overlay::NewFile)),
            Command::Abbreviation => tab.iter().for_each(|tab| typist::abbreviate(self, tab)),
            Command::OpenFile => {
                let dialog = FileDialog::new().title(self.t(texts::OPEN_FILE)).multi_selection();
                self.dialog_folder(dialog).open(move |chosen| {
                    for path in chosen.iter().flat_map(|file| file.paths()) {
                        self.open(path);
                    }
                });
            }
            Command::OpenFolder => {
                let dialog =
                    FileDialog::new().title(self.t(texts::OPEN_FOLDER)).select_directories();
                self.dialog_folder(dialog).open(move |chosen| {
                    if let Some(path) = chosen.and_then(|file| file.paths().first().cloned()) {
                        self.open_folder(path);
                    }
                });
            }
            Command::Save => tab.iter().for_each(|tab| self.save(tab, || {})),
            Command::SaveAll => self.save_all(),
            Command::SaveAs => tab.iter().for_each(|tab| self.save_as(tab, || {})),
            Command::CloseTab => match &tab {
                Some(tab) => self.close(tab.id),
                None => self.close_graph(),
            },
            Command::CloseAll => self.close_all(),
            Command::NextTab => self.step_tab(true),
            Command::PreviousTab => self.step_tab(false),
            Command::QuickOpen => self.quick_open(),
            Command::GoToLine => {
                self.quick_open_text.set(String::new());
                self.overlay.set(Some(Overlay::GoToLine));
            }
            Command::Brace => tab.iter().for_each(crate::editor::go_to_brace),
            Command::Bookmark => {
                if let Some(tab) = &tab {
                    tab.toggle_bookmark(tab.text().line_of_offset(tab.offset()));
                }
            }
            Command::NextBookmark => tab.iter().for_each(|tab| tab.step_bookmark(true)),
            Command::PreviousBookmark => tab.iter().for_each(|tab| tab.step_bookmark(false)),
            Command::NextError => self.step_error(true),
            Command::PreviousError => self.step_error(false),
            Command::Find => self.find.show(self, false),
            Command::Replace => self.find.show(self, true),
            Command::FindInFiles => self.search.show(self),
            Command::FindNext => self.find.step(self, true),
            Command::FindPrevious => self.find.step(self, false),
            Command::Undo if graph => self.graph.undo(),
            Command::Redo if graph => self.graph.redo(),
            Command::Undo => edit(EditorCommand::Edit(EditCommand::Undo)),
            Command::Redo => edit(EditorCommand::Edit(EditCommand::Redo)),
            Command::Cut => edit(EditorCommand::Edit(EditCommand::ClipboardCut)),
            Command::Copy => edit(EditorCommand::Edit(EditCommand::ClipboardCopy)),
            Command::Paste => edit(EditorCommand::Edit(EditCommand::ClipboardPaste)),
            Command::SelectAll => {
                edit(EditorCommand::MultiSelection(MultiSelectionCommand::SelectAll));
            }
            Command::Comment => tab.iter().for_each(|tab| change_lines(tab, edit::toggle_comment)),
            Command::CommentLines => tab.iter().for_each(|tab| change_lines(tab, edit::comment)),
            Command::Uncomment => tab.iter().for_each(|tab| change_lines(tab, edit::uncomment)),
            Command::Duplicate => tab.iter().for_each(duplicate),
            Command::CutLine => tab.iter().for_each(|tab| delete_lines(tab, true)),
            Command::DeleteLine => tab.iter().for_each(|tab| delete_lines(tab, false)),
            Command::Uppercase => tab.iter().for_each(|tab| change_case(tab, str::to_uppercase)),
            Command::Lowercase => tab.iter().for_each(|tab| change_case(tab, str::to_lowercase)),
            Command::Complete => tab.iter().for_each(|tab| tab.asked.update(|n| *n += 1)),
            Command::Run | Command::RunLast | Command::Build | Command::Rebuild
                if self.held_down(command) => {}
            Command::Run => self.launch(What::Run),
            Command::RunLast => self.launch(What::RunLast),
            Command::Build => self.launch(What::Build),
            Command::Rebuild => self.launch(What::Rebuild),
            Command::Test => self.launch(What::Test(None)),
            Command::Tests => self.tests.update(|open| *open = !*open),
            Command::Debug => self.debug(Go::Continue),
            Command::RunToCursor => tab.iter().for_each(|tab| self.run_to_cursor(tab)),
            Command::Watches => self.debug.watching.update(|on| *on = !*on),
            Command::StepOver => self.debug(Go::Next),
            Command::StepInto => self.debug(Go::Into),
            Command::StepOut => self.debug(Go::Out),
            Command::Breakpoint => {
                if let Some(tab) = &tab {
                    self.toggle_breakpoint(tab, tab.text().line_of_offset(tab.offset()));
                }
            }
            Command::Stop | Command::StopDebugger => self.stop(),
            Command::Sidebar => self.sidebar.update(|open| *open = !*open),
            Command::GraphEditor => self.show_graph(),
            Command::Panel => {
                Effect::untrack(|| self.logs_now()).update(|open| *open = !*open);
                self.focus_editor();
            }
            Command::Theme => self.change_settings(|s| s.light = !s.light),
            Command::Compiler => self.open_settings(Section::Compiler),
            Command::Environment => self.open_settings(Section::Environment),
            Command::EditorSettings => self.open_settings(Section::Editor),
            Command::DebuggerSettings => self.open_settings(Section::Debugger),
            Command::ZoomIn => self.zoom(1),
            Command::ZoomOut => self.zoom(-1),
            Command::About => self.say(
                self.t(texts::ABOUT).into(),
                fill(self.t(texts::ABOUT_BODY), &[env!("CARGO_PKG_VERSION")]),
            ),
            Command::Quit => {
                if self.may_leave() {
                    Application::quit();
                }
            }
        }
    }

    /// What has to happen before the window goes. Unsaved work is there again at the next start; if
    /// it could not be kept, this asks and the window has to stay.
    pub fn may_leave(self) -> bool {
        let unsaved = self
            .tabs
            .with_untracked(|tabs| tabs.iter().find(|t| t.dirty.get_untracked()).map(|t| t.id));
        if !self.keep_unsaved_now()
            && let Some(id) = unsaved
        {
            self.overlay.set(None);
            self.close(id);
            return false;
        }
        self.tabs.with_untracked(|tabs| tabs.iter().for_each(|tab| self.save_tests(tab)));
        if self.inner().window_waits.get() {
            self.keep_window();
        }
        self.keep_graph();
        self.stop();
        true
    }

    pub fn zoom(self, step: isize) {
        self.change_settings(|s| {
            let size = s.font_size.saturating_add_signed(step);
            s.font_size = size.clamp(*Settings::FONT_SIZE.start(), *Settings::FONT_SIZE.end());
        });
    }
}

fn write_sessions(store: Store) -> Sender<Request> {
    let (sender, requests) = channel::<Request>();
    std::thread::spawn(move || {
        for Request(session, done) in requests {
            let kept = store.save(&session).is_ok();
            if let Some(done) = done {
                let _ = done.send(kept);
            }
        }
    });
    sender
}

fn add_rows(folder: &Path, depth: usize, open: &HashSet<PathBuf>, rows: &mut Vec<Row>) {
    for entry in files::list(folder).unwrap_or_default() {
        let path = entry.path.clone();
        let is_open = entry.folder && open.contains(&path);
        rows.push(Row { entry, depth, open: is_open });
        if is_open {
            add_rows(&path, depth + 1, open, rows);
        }
    }
}

fn shown_name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

type Edits = Vec<(std::ops::Range<usize>, String)>;

/// Changes the lines that are selected, with one of the comment functions of `edit`.
fn change_lines(tab: &Tab, change: fn(&str, &str) -> Edits) {
    if tab.language() == Language::Other {
        return;
    }
    let text = tab.text();
    let selection = tab.selection();
    let all = text.to_string();
    let lines = edit::whole_lines(&all, selection);
    let start = lines.start;
    let block = all[lines].trim_end_matches('\n');
    let edits = change(block, edit::comment_marker(tab.language()));
    tab.replace(
        edits.into_iter().map(|(range, new)| (range.start + start..range.end + start, new)),
    );
}

/// Puts the selection behind itself, or the line below itself.
fn duplicate(tab: &Tab) {
    let text = tab.text();
    let selection = tab.selection();
    let (at, new) = if selection.is_empty() {
        let line = TabData::line_range(&text, text.line_of_offset(selection.start));
        (line.end, format!("\n{}", text.slice_to_cow(line)))
    } else {
        (selection.end, text.slice_to_cow(selection.clone()).into_owned())
    };
    tab.replace([(at..at, new)]);
    tab.select(selection);
}

/// Takes the lines that are selected away, to the clipboard or for good.
fn delete_lines(tab: &Tab, keep: bool) {
    let text = tab.text().to_string();
    let mut lines = edit::whole_lines(&text, tab.selection());
    if keep {
        let _ = floem::Clipboard::set_contents(text[lines.clone()].to_string());
    }
    // The last line has no line break after it, so the one before it goes.
    if !text[lines.clone()].ends_with('\n') && lines.start > 0 {
        lines.start -= 1;
    }
    let start = lines.start;
    tab.replace([(lines, String::new())]);
    tab.select(start..start);
}

fn change_case(tab: &Tab, change: fn(&str) -> String) {
    let selection = tab.selection();
    let old = tab.text().slice_to_cow(selection.clone()).into_owned();
    let new = change(&old);
    if new != old {
        let end = selection.start + new.len();
        tab.replace([(selection.clone(), new)]);
        tab.select(selection.start..end);
    }
}
