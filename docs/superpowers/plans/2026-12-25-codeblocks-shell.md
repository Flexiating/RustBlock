# Code::Blocks-style shell Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give RustBlock the menu, toolbar, panes, status bar, start page and keys of Code::Blocks, in Minhfxb colours, without changing how it compiles, runs, tests and debugs.

**Architecture:** One table in `src/commands.rs` stays the source of names and keys for the menu, the toolbar and the key handler. The core crate gains what has no window: the build log's wording, rebuilding, comment edits, and what the window remembers. The views in `src/ui/` are rearranged; the rail goes.

**Tech Stack:** Rust 2024, Floem 0.3 at the locked rev, native menus through Floem, Lucide icons. No new dependency.

**Spec:** [docs/superpowers/specs/2026-12-25-codeblocks-ui-design.md](../specs/2026-12-25-codeblocks-ui-design.md), step 1 (Khung mới)

## Global Constraints

- Terms from Code::Blocks are English in both languages; hints, messages and RustBlock's own parts exist in vi and en.
- The name, logo and icons of Code::Blocks are not used. Orange only marks the active tab and the main button of a pane.
- At 1366×768 every toolbar button is visible; narrower, the last ones go into a menu.
- Never block the UI thread; never lose the user's text; settings and sessions of 0.1.0 still load.
- Start and typing not clearly slower than 0.1.0 on the same machine with a 5,000-line file; memory under 150 MB.
- Colours only from `theme.rs`, texts only from `texts.rs`.
- Not in this step: Run to cursor, Search results, Watches, the new Settings dialog (step 2), Graph editor (step 3). Their buttons and tabs appear with them, because a button that does nothing misleads.

## Review Focus

1. Copy, paste and undo while typing in the find field or to a running program: they act there, not on the code (Task 2).
2. Ctrl+F10 after editing without building: the last program runs, and the unsaved text stays unsaved (Task 1).
3. Save all with a file that has no name: it asks for a name, and cancelling keeps the text (Task 2; the dialog itself is native and tried by hand).
4. A damaged, or older, file of remembered panes: RustBlock starts with the defaults (Task 1).
5. The window shrinks below the toolbar while it is open: every command stays reachable (Task 3).

---

### Task 1: What has no window

**Files:** Create `core/src/build_log.rs`, `core/src/remember.rs`; modify `core/src/compile.rs`, `core/src/edit.rs`, `core/src/lib.rs`. Tests in each module.

**Interfaces (produces):**
- `compile::Built` gains `command: String` (compiler's file name and the real arguments), `status: Option<i32>`, `took: Duration`.
- `compile::forget(source: &Path, cache: &Path)`: the next build compiles again. `compile::last_program(source: &Path, cache: &Path) -> Option<PathBuf>`: the result of the last good build, whatever the code is now.
- `build_log::{Kind::{Plain, Good, Bad}, Line { text: String, kind: Kind }}`, `build_log::lines(built: &Built, name: &str, compiler: &str) -> Vec<Line>`, `build_log::returned(ending: Ending, took: Duration) -> Option<String>` (`None` when stopped).
- `edit::comment(block, marker)`, `edit::uncomment(block, marker)`, same result type as `toggle_comment`.
- `remember::Window { recent: Vec<PathBuf>, management, logs, tests: bool, management_width, logs_height, tests_width: f64 }`, `Window::load(&Path)`, `save(&Path)`, `opened(&mut self, PathBuf)` (newest first, no doubles, 10 at most).

- [ ] **Step 1: Write the failing tests**
  - build log of a good build: lines `-------------- Build file: a.cpp (compiler: GNU GCC Compiler) --------------`, the command, `Process terminated with status 0 (0 minute(s), 1 second(s))`, `0 error(s), 0 warning(s) (0 minute(s), 1 second(s))`, the last two `Good`; a failed one has status 1, `1 error(s)` and `Bad`; a reused one says `Target is up to date.`
  - `returned(Finished(0), 12 ms) == "Process returned 0 (0x0)   execution time : 0.012 s"`; `Crashed(Memory, 0xC0000005)` gives `-1073741819 (0xC0000005)`; `Stopped` gives `None`.
  - after a good build and an edit, `last_program` is still there; after a build with an error it is `None`; after `forget`, `reused` is false.
  - `comment` puts `//` before every line that has text, also one that has it already; `uncomment` removes one marker and leaves lines without.
  - `Window::load` of a missing, broken or partial file gives defaults for what is missing; `opened` keeps 10.
- [ ] **Step 2:** `cargo test -p rustblock-core` fails to compile for the missing names
- [ ] **Step 3: Implement**
- [ ] **Step 4:** `cargo test -p rustblock-core` passes
- [ ] **Step 5: Commit** `Add the build log, rebuilding, comment edits and remembered panes`

### Task 2: Commands, keys, menus and the work behind them

**Files:** Modify `src/commands.rs`, `src/texts.rs`, `src/app.rs`, `src/jobs.rs`, `src/debug.rs`, `src/output.rs`, `src/editor.rs`, `src/tab.rs`, `src/ui/panel.rs`, `src/ui/tests.rs`.

**Interfaces (produces):**
- New commands: `SaveAll, Undo, Redo, Cut, Copy, Paste, SelectAll, CommentLines, Uncomment, Duplicate, RunLast, Rebuild, Theme, About, Environment`; `Run` is Build and run.
- `Command::name() -> Text` is the word on a menu, `Command::text()` the explanation in a hint, `Command::keys()` may be empty.
- `App::logs: RwSignal<bool>`, `App::panel: RwSignal<Panel>`, `enum Panel { BuildLog, Messages, Program, Debugger }`, `App::show_panel(Panel)`, `App::recent: RwSignal<Vec<PathBuf>>`, `Jobs::build_log: RwSignal<Vec<Line>>`, `What::{RunLast, Rebuild}`.

- [ ] **Step 1: Write the failing tests** in `src/ui/tests.rs` and `src/commands.rs`: the key table of the spec (F9 Run, Ctrl+F9 Build, Ctrl+F10 RunLast, Ctrl+F11 Rebuild, Ctrl+Shift+F7 StepOut, Ctrl+R Replace, Ctrl+Shift+C, Ctrl+Shift+X, Ctrl+/, Ctrl+D, Ctrl+Shift+S SaveAll, F2, Shift+F2; Save as and the clipboard have none); `rebuilds_and_runs_the_last_program`; `a_program_says_how_it_ended`; `comments_and_duplicates_lines`; `saves_every_file`; `end_of_input_still_reaches_a_program` (Ctrl+D does not duplicate while a program runs); `recent_files_and_panes_are_remembered`; copy and undo in the find field leave the code alone.
- [ ] **Step 2:** they fail
- [ ] **Step 3: Implement.** Menus File, Edit, View, Search, Build, Debug, Tools, Settings, Help on Windows and Mac. Undo, cut, copy, paste and select all have no entry in the key table, because each focused field handles those keys itself. Ctrl+C, Ctrl+D and Ctrl+Z go to a running program before the table is asked. Build and Rebuild show Build log, errors show Build messages, a started program shows Program.
- [ ] **Step 4:** `cargo test --workspace` passes
- [ ] **Step 5: Commit** `Take over the commands, keys and logs of Code::Blocks`

### Task 3: Toolbar, Management, Logs, tests pane, status bar

**Files:** Create `src/ui/toolbar.rs`; modify `src/theme.rs`, `src/ui/{mod,sidebar,tab_bar,panel,debug_panel,tests_pane,status_bar,widgets}.rs`, `assets/icons/`.

**Interfaces (produces):** `toolbar::fit(widths: &[f64], room: f64, more: f64) -> usize`, how many items fit when the rest needs a menu button `more` wide; `Palette::{bar, tool_yellow, tool_green, tool_blue, tool_red}`; `widgets::pane_head`, `widgets::pane_tab`.

- [ ] **Step 1: Write the failing tests:** `fit` returns all when all fit, else leaves room for the menu; the whole toolbar is at most 1366 wide; `the_toolbar_shrinks_with_the_window` at 700 px still has every command in the bar or its menu; `the_file_list_follows_the_pointer` without the rail; clicking `Open files` lists the tabs.
- [ ] **Step 2:** they fail
- [ ] **Step 3: Implement** after rows `C-toi` and `C-sang` of the mockups: menu bar native, toolbar 38 px with 28 px buttons, Management 200 px, tests 264 px, Logs 172 px, pane heads 26 px, status bar 26 px with path, C/C++, line ends, UTF-8, `Line 15, Col 9` and the globe with Minhfxb CP. The compiler choice is a menu with the five versions and five levels.
- [ ] **Step 4:** `cargo test --workspace` passes; screenshots in both themes at 1366×768 and 1024×600, with and without `FLOEM_FORCE_TINY_SKIA=1`, compared with the mockups
- [ ] **Step 5: Commit** `Lay the window out like Code::Blocks`

### Task 4: Start here and About

**Files:** Create `src/ui/start_page.rs`; modify `src/ui/mod.rs`, `src/app.rs`, `src/texts.rs`.

- [ ] **Step 1: Write the failing tests:** without a file the page is shown, and a click on a recent file opens it; a recent file that is gone is said to be gone and leaves the list; About names Minhfxb CP and says it is not part of the Code::Blocks project, in both languages.
- [ ] **Step 2:** they fail
- [ ] **Step 3: Implement** after `bat-dau` of the mockups, without its Graph editor row
- [ ] **Step 4:** `cargo test --workspace` passes
- [ ] **Step 5: Commit** `Add the start page and About`

### Task 5: Guides, measurements, builds

**Files:** Modify `AGENTS.md`, `docs/design.md`, `.claude/skills/{floem-ui,compile-and-run}/SKILL.md`, `README.md` where outdated; create `docs/redesign-step-1-results.md`.

- [ ] **Step 1:** Update the guides: layout, keys, English terms, file map
- [ ] **Step 2:** Measure 0.1.0 and this branch on this machine the way of the performance-check skill
- [ ] **Step 3:** Build the Windows program and try menu, toolbar and a run on Windows or, failing that, Wine; say which
- [ ] **Step 4:** `cargo fmt --all --check`, clippy with `-D warnings`, `cargo test --workspace`
- [ ] **Step 5: Commit**, push, pull request
