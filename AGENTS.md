# RustBlock: agent guide

A small desktop editor for writing, running and debugging C++, with basic Python support, on Windows and Mac. It does the everyday job of Code::Blocks in the layout of Code::Blocks, is made for slow computers, and looks like part of the site [Minhfxb CP](https://github.com/Flexiating/Minhfxb-CP).

**State:** all four steps of the plan in [docs/design.md](docs/design.md) are built: files, tabs, colouring, find and replace, compiling and running C++ and Python, compiler settings, sample tests, debugging C++, and the installers. It was tried on an ordinary Windows 10 laptop (AMD); a try on a real slow computer is still missing. The window is being rebuilt to feel like Code::Blocks: step 1 of [that design](docs/superpowers/specs/2026-12-25-codeblocks-ui-design.md) and step 2, the settings dialog, Watches and finding in files, are built, and so is step 3, the graph editor. Together they are version 0.2.0. Version 0.3.0 adds smoother drawing, brackets that close, suggestions, templates, more settings and the console window of F9. Version 1.0.0 adds wrapped lines, the gliding caret, names of libraries after `#include`, bookmarks, more keys and settings of Code::Blocks, and opening files in the window that is there. Version 1.0.1 repairs a crash of Backspace after a letter with an accent and a debugger that hung on vectors in vectors, takes less memory on Windows, and adds own keys, values under the pointer, the bar beside changed lines and more settings of the editor. Version 1.0.2 repairs Tab, which deleted chosen code, and Shift+Tab, which took a line back to the margin.

Stack: Rust, with the UI toolkit [Floem](https://github.com/lapce/floem). Step 1 measured it and kept it ([docs/step-1-results.md](docs/step-1-results.md)).

## Read the guide for your task
| Task | Read |
|---|---|
| What to build, what is left out, the plan, keys, settings | [docs/design.md](docs/design.md) |
| Windows, panels, colours, fonts, texts, anything that uses Floem | [.claude/skills/floem-ui/SKILL.md](.claude/skills/floem-ui/SKILL.md) |
| Designing or restyling a screen | [.claude/skills/unslop/SKILL.md](.claude/skills/unslop/SKILL.md), together with `floem-ui`, which wins where they differ |
| A bug, crash, freeze or failing test in RustBlock | [.claude/skills/debugging/SKILL.md](.claude/skills/debugging/SKILL.md), with `engineering:debug` when it is installed |
| The graph editor | [docs/design.md](docs/design.md), "Graph editor", and `src/lib/graph/` and `src/components/graph/` of the site, which it has to match |
| Compiling, running, stopping, sample tests, `.INP`/`.OUT`, compiler settings, debugging | [.claude/skills/compile-and-run/SKILL.md](.claude/skills/compile-and-run/SKILL.md) |
| The installers, the app icon, the included C++ compiler, a new version | [docs/packaging.md](docs/packaging.md) |
| A new dependency, or a change to startup, typing, drawing or background work | [.claude/skills/performance-check/SKILL.md](.claude/skills/performance-check/SKILL.md) |

## Rules for every task
1. **Light first.** The target is 4 GB of memory, two cores and no separate graphics card. No web view, no Electron. Say in the pull request why each new dependency is needed.
2. **Never block the UI thread.** Compiling, running, testing, debugging and reading large files happen on other threads.
3. **Never lose or overwrite the user's code.** Save by writing a temporary file and renaming it. Tests run in a temporary folder.
4. **Stay within the design.** No connection to the site, plugins, Git, remote work or AI features in the first version. Ask the owner before adding something the design leaves out.
5. **Windows and Mac both count.** Keep code for one system in its own module, and say which systems you tested on.
6. **No hardcoded UI text.** Every text exists in Vietnamese (the default) and English. Terms of Code::Blocks are English in both, so that they match the contest room.
7. **Licences.** Lapce's code is Apache 2.0: keep its notices and credit it. Never copy code from Zed's editor, which is GPL. The `unslop` skill is CC BY 4.0: keep its credit and licence file. RustBlock itself is under GPL 3: whoever gets an installer must be able to get this source, and new code and packages must fit that licence.
8. **Nothing invented.** Report only measurements and test results you really got.
9. No secrets in the repo.

## Where things are
```
core/           everything without a window, and most of the tests: highlight, typing (what the
                editor adds by itself), complete (names that fit, listed in names), headers (what `#include` offers), compile, toolchain,
                run (pseudo-terminal), console (the window of F9), terminal, diagnostics, files, settings, search, hover (what is under the pointer),
                editing (how a file is shown and tidied), snippets (default code, templates, abbreviations),
                samples (sample tests), session (unsaved work, files handed to an open window), build_log (the wording of Code::Blocks), remember (panes and
                recent files), debug/ (GDB, LLDB, and the values of variables), graph/ (the graph editor of
                the site: site.json holds what the site's own code gives, and the tests compare)
core/assets/    our own bits/stdc++.h, for Apple's compiler, what debug builds start with, and the commands of
                Windows that `system` understands on a Mac
src/app.rs      the state of the window and what commands do
src/jobs.rs     compiling, running, testing and debugging, one job at a time
src/samples.rs  the tests of an open file; src/debug.rs what the window does while debugging
src/graph.rs    the state of the graph editor: history, layout, player, links, pictures
src/caret.rs    draws the caret of the editor; src/changes.rs knows the lines that were changed
src/editor.rs   the code editor; output.rs is the log that the program prints to
src/typist.rs   what happens while code is typed: brackets that close, the list of names, abbreviations
src/commands.rs every command, its key and the menus; src/texts.rs every text; src/theme.rs every colour
src/title_bar.rs the colour of the title bar on Windows; src/mac_open.rs files opened from Finder
src/ui/         the views (menu_bar and drop_down for the menus, toolbar, sidebar for Management, panel for Logs & others, watches, find_in_files, settings_page with snippets_page and shortcuts_page, new_file, start_page, and graph_page with the other graph_ files), and tests.rs and the tests_graph files, which use the whole window without a screen
assets/         fonts, icons, logo and app icon, with their licences
packaging/      the installers, and the C++ compiler that comes with the Windows one
build.rs        the icon and version of the Windows program
vendor/         changed copies of four small Floem crates (keys, drawing with the processor, drawing with the graphics chip, what both share), see the README
docs/           the design, and measurements
```
Set `RUSTBLOCK_HOME` to an empty folder to run without your own settings and open files.

## Before pushing
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
If you change behaviour, update the matching guide in the same commit.
