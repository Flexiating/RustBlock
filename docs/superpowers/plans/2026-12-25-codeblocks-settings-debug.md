# Settings and debugging like Code::Blocks: plan

**Goal:** Step 2 of [the design](../specs/2026-12-25-codeblocks-ui-design.md): the Settings dialog, Watches, running to the cursor, and finding in files.

**Rules:** those of [AGENTS.md](../../../AGENTS.md). Settings of 0.1.0 keep their meaning. Debugging works with GDB and LLDB. No new package.

## Likely to go wrong, so tested

1. Cancel, Escape or a click beside the dialog changes nothing, also not the size of the text.
2. A watch that is wrong, or not known here, says so and does not end debugging.
3. A breakpoint set while the program runs to the cursor stays, and the place of the cursor is no breakpoint afterwards.
4. Finding in files sees unsaved text, and skips files that are large or not text.
5. An unfinished number in a field does not replace the old one.

## Tasks

- [x] **1. Core.** `settings.rs`: `defines`, `linker`, `debugger`. `compile.rs`: `-D` for each define, linker options after the source. `toolchain.rs`: `debugger(compiler, chosen)`. `debug/`: `Go::To(line)`, `Command::Watches`, `Event::Watched`, `Task::{run_to, watches}`, `Pause::{arguments, watches}`. `search.rs`: `in_files`. Tests in each module, the debugger's with GDB and LLDB.
- [x] **2. Settings dialog.** A draft that OK keeps. Sections Compiler (tabs Compiler Flags, Other compiler options, #defines, Linker settings, Toolchain executables), Editor, Debugger, sample tests, Environment. The menu entries open their section.
- [x] **3. Debugging.** Watches at the right while debugging, with a field to add one; the calls stay in the Debugger log; F4, a button and a menu entry; the note about projects, once.
- [x] **4. Find in files.** Ctrl+Shift+F, a dialog, and the Search results log.
- [x] **5. Finish.** Guides, screenshots, measurements, the Windows build, a review of the whole difference.
