# Redesign, step 2: results

The settings dialog, Watches, running to the cursor and finding in files, compared with [step 1](redesign-step-1-results.md) (`e0023e6`).

Measured as in step 1, on a cloud Linux machine with four cores: release builds, a C++ file of 5,000 lines, drawn by the processor on a virtual screen of 1366x768. Both programs ran in turns, twice. This machine was slower than the one of step 1, so compare the columns here only with each other.

| Measure | Step 1 | Step 2 |
|---|---|---|
| Start until the window is drawn, median of five | 72 and 70 ms | 76 and 73 ms |
| Memory with the file open | 42.9 and 42.7 MB | 43.5 and 43.0 MB |
| Processor time for each typed letter, 60 letters | 9.2 and 8.7 ms | 9.2 and 8.7 ms |
| Processor use when idle, 8 seconds | 1.0 and 0.9% | 1.0 and 0.9% |
| Size of the program | 28.6 MB | 29.3 MB |

Single starts took between 66 and 85 ms, so the difference in starting is within the noise. No package was added.

## Checked on Linux

All 121 tests, the debugger's with GDB and LLDB. By hand, in both themes and down to 900x560: every page of the settings, a debugged program with watches that work and one that does not, finding in files.

## Checked on Windows

Windows 11 for Arm in Parallels, at 200%, running the x64 program with the compiler of Code::Blocks: the menu bar, the settings, running, F4, stepping and Watches. Two faults showed only there, and are mended in `1eec34f`: the menu bar vanished whenever it was rebuilt, and Alt with a letter also typed the letter. After that, changing the theme and the language, the recent files, Alt with letters, running and debugging were tried again and work.

Left as they are: the menus that open are white in the dark theme, and Alt+S only marks Search, because Settings has the same letter.

## Not checked

- This step on a Mac, a screen at 100%, AltGr, and a Windows computer with an Intel or AMD processor.
- A real slow computer.
