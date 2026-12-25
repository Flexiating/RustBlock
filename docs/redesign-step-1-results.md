# Redesign, step 1: results

The new window of [the Code::Blocks design](superpowers/specs/2026-12-25-codeblocks-ui-design.md), compared with 0.1.0 (`e760077`) on the same computer.

Release builds with a C++ file of 5,000 lines, drawn by the processor (`FLOEM_FORCE_TINY_SKIA=1`) on a virtual screen of 1366x768. The computer is a cloud Linux machine with four cores, faster than the computers RustBlock is made for, so the times are not proof for a slow one.

| Measure | 0.1.0 | New window | Target |
|---|---|---|---|
| Start until the window is drawn, median of five | 54 ms | 58 ms | under 2 s |
| Memory with the file open, one run | 38 MB | 42 MB | under 150 MB |
| Processor time for each typed letter, 60 letters | 6.5 ms | 6.8 ms | under 50 ms from key to screen |
| Processor use when idle, 8 seconds | 0.6% | 0.75% | close to 0% |
| Size of the program | 28.3 MB | 28.6 MB | |

The first start of each program is left out of the median. No package was added.

## Tried by hand on Linux

Both themes, 1366x768, 1024x600 and 740x500: Start here, building with and without errors, a program that reads what is typed, debugging, the menu of buttons that do not fit.

## Mac

Clippy, all 113 tests and a release build pass at commit `f79c163`. The program starts, uses about 113 MB (resident) and 0% of the processor when idle. The window itself was not looked at.

## Not checked

- The menu bar on Windows and Mac, and the look of the window there. The Windows program is built on Linux and was not started.
- A real slow computer.
- The delay from key to screen.
