---
name: compile-and-run
description: Use when changing how RustBlock compiles, runs, stops, tests or debugs C++ and Python programs, including compiler settings, stack size, sample tests and .INP/.OUT files.
---

# Compile and run

Compiling is in `core/src/compile.rs` and `toolchain.rs`, running in `core/src/run.rs`, `terminal.rs` and `console.rs`, sample tests in `core/src/samples.rs`, debugging in `core/src/debug/`, and what the window does with all of them in `src/jobs.rs` and `src/debug.rs`.

## Compile command
Pass arguments as a list to the process, never as one shell string: paths contain spaces and Vietnamese letters.

| Setting | Argument | Default |
|---|---|---|
| C++ version | `-std=c++11` … `-std=c++23` | `-std=c++17` |
| Optimisation | `-O0`, `-O1`, `-O2`, `-O3`, `-Ofast` | `-O2` |
| Warnings | `-Wall`, `-Wextra`, `-Wshadow` | `-Wall` |
| Stack memory | see below | 128 MB |
| #defines | `-D` before each name | none |
| Other options | split like a command line, quotes respected | none |
| Linker options | the same, after the source file, where libraries belong | none |

- `-O2 -std=c++17` is what the site's judge uses, with GCC 9.2. Keep the defaults equal to it.
- **Debugging is a separate build** with `-O0 -g` in place of the chosen optimisation. Never debug the `-O2` program: steps jump and variables are missing.
- The settings page shows the real command. Build it with the same function that runs it.
- Recompile only when the code, the settings or the compiler changed.

## Stack size
A program that passes the judge must not crash here because of deep recursion.

| System | Argument (128 MB) |
|---|---|
| Windows, MinGW GCC | `-Wl,--stack,134217728` |
| Mac, Apple's compiler | `-Wl,-stack_size,0x8000000` (hexadecimal, a multiple of the page size) |

Test each on its own system with a recursion one million calls deep.

## Compilers
- Apple's processors return 0 for a division by zero, where the judge's stops the program. With Clang on Mac the command therefore has `-fsanitize=integer-divide-by-zero` and its trap option. Apple's Clang traps in the same way where a function ends without `return`, so the message names both.
- **Windows:** the GCC and GDB that come with the installer, in `compiler\ucrt64` beside `RustBlock.exe` ([how they are made](../../../docs/packaging.md)). The student configures nothing.
- **Mac:** Apple's command line tools. Without them, offer `xcode-select --install`.
- Apple's compiler has no `bits/stdc++.h`; RustBlock ships its own. `ext/pb_ds` does not work there: say so in the error, instead of leaving only the compiler's message.
- `bits/stdc++.h` is slow to compile. A precompiled header may help on slow computers, but it must match the exact compiler and options, so measure before adding it.
- **Python:** the Python 3 already installed. On Windows, the `python` command may only open the Microsoft Store: check that it really runs.

## Running
- Build and run (F9) and Run (F10) open a terminal window of their own, as Code::Blocks does (`core/src/console.rs`): RustBlock starts itself there with `--run-in-console`, shows `Process returned …  execution time : … s` and waits for a key. The next build ends what runs in it; on Windows the window goes with it, on a Mac Terminal keeps the finished window unless its profile says to close it. With Settings > Environment > "Run in a console window" off, or when no terminal program is found, the Program log runs it. Sample tests and debugging always stay inside RustBlock.
- A key that repeats (held down or stuck) starts one build, not one after the other (`App::held_down`).
- Run in the file's own folder, so programs that read `.INP` and write `.OUT` work.
- RustBlock runs the program from its cache, and `compile::place_beside` also puts it beside the code, `bai.exe` for `bai.cpp`, so that a generator of tests can start the programs of other files. It never replaces what is not a program.
- On a Mac, a program whose code calls `system` is linked with `core/assets/windows-commands.cpp`, so that a generator written for Windows runs unchanged: `bai.exe`, `fc`, `> nul`, `cls`, `pause`, `del`, `copy`. Such a command returns its number as on Windows; any other goes to the shell as it is. macOS's own `fc x y` succeeds without comparing.
- Programs often print a prompt without a line break. With a plain pipe, that text can stay hidden until the program ends, so the Program log needs a pseudo-terminal (ConPTY on Windows).
- On Windows the program starts through `cmd` with `chcp 65001`, or its Vietnamese output is garbled. `process::quiet_crashes` keeps the crash report of Windows, which took over 20 seconds, out of the way.
- **Stop ends the program and everything it started**: a job object on Windows, a process group on Mac.
- Limit how much output is kept. An endless loop that prints must not fill the memory or freeze the window.
- On Mac, a terminal cuts a typed or pasted line after 1024 bytes. This only concerns the Program log: give sample tests their input through a pipe.
- MinGW can fail on paths outside the system's code page. The compiler therefore runs in the file's folder and gets short path names on Windows.
- Show the exit code, and explain the common crashes (stack overflow, division by zero, memory access).

## Sample tests
- The time limit counts processor time, because on Mac the first run of a new program waits about 0.3 s, probably while the system checks the file. A program that only sleeps is stopped a little after the limit.
- Stored in `.rustblock/` beside the code.
- Each run uses a new temporary folder, removed afterwards, also after a crash or Stop. The student's own files are never touched.
- **Keyboard and screen:** input goes to stdin, stdout is compared.
- **Files:** write the input as the `.INP` name, run, read the `.OUT` name. `bai1.cpp` starts with `BAI1.INP` and `BAI1.OUT`; both can be changed. A missing `.OUT` file gets its own message, not just "wrong answer".
- **Comparing:** split both sides on whitespace and compare the words in order, like the site's `tokens` checker.
- **Results:** pass, wrong answer, too slow, crashed. A test without an answer only runs. A result disappears when its test is edited. Compiling does not count towards the time limit (1 second by default).
- Run tests one after another, because parallel runs distort the times on two cores.

## Debugging
- GDB (its MI messages) with GCC on Windows and Linux, `lldb-dap` on Mac, behind `Backend` in `core/src/debug/mod.rs`. The tests run both on Linux when `/usr/bin/lldb-dap-18` is there.
- **The debugged program is a copy.** `build_for_debugger` copies the code to `rustblock-code.cpp`, so that a debugger never has to find a breakpoint in a path with Vietnamese letters. Errors get the real name back.
- **Input and output go through named pipes**, not through the debugger. `core/assets/debug-start.cpp` is compiled in and opens them before `main`, so the output looks the same with both debuggers and on both systems.
- Input comes from the open test when the sample tests are shown and one is open, in a temporary folder like a test. Otherwise it is typed, and the program runs in the file's folder.
- Contest programs have arrays of millions. Never ask for a whole array: GDB is asked for `a[0]@101`, and LLDB for the first 100 parts, with a limit on the number of questions for each variable.
- F8 without a breakpoint, and F7, stop at the start of `main`. F4 runs to the line with the cursor, with a breakpoint that the debugger removes itself.
- **Watches** are asked again at each pause and when the list changes. One that fails shows the debugger's words in `<…>` and never ends debugging. A name can mean something else to LLDB: `half` is a type of a Mac library.
- A debugger can be chosen in the settings. `DebugTool::at` tells GDB from LLDB by the name of the file.
- GDB for Windows can't read paths with Vietnamese letters, so it gets short names (`plain_path`). It also misses the end of a program now and then, so `process::when_ended` watches the program too.
- On Mac, `debugserver` keeps a program for two seconds after LLDB is gone. `process::kill_debugged` ends it first.
- After a step, the window waits half a second before it shows the program as running. Otherwise every step would flicker.

## Check a change with
Paths with spaces and Vietnamese letters · a compile error · a warning only · an endless loop, silent and printing · one million calls deep · output without a final line break · Windows line endings · a missing `.OUT` file · debugging with typed input, with a test, and with global arrays of 100,000 and more.
