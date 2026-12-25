# Redesign, closer to the preview: results

After a trial of [step 2](redesign-step-2-results.md) the owner found that the window did not look enough like the preview. Changed: menus in the colours of the window, the title bar on Windows, line numbers with the marks beside them, colours, Watches, the Call stack, the sample tests, the status bar and the whole settings dialog.

Measured as in step 2, both programs in turns:

| Measure | Step 2 | Now |
|---|---|---|
| Start until the window is drawn, median of five | 72 ms | 69 ms |
| Memory with the file open | 43.7 MB | 44.7 MB |
| Processor time for each typed letter, 60 letters | 8.7 ms | 8.3 ms |
| Processor time in 8 seconds without use | 80 ms | 60 ms |
| Size of the program | 29.3 MB | 29.7 MB |

No package was added, and the changed copy of `muda` is gone.

## Checked on Linux

All 128 tests. By hand against the pictures of the preview: the code with and without the debugger, the settings, the start page, both themes, and 900x560.

## Checked on Windows

Windows 11 for Arm in Parallels, at 200%, with the x64 program at `e0f0e2b`: the colour of the title bar in both themes, the menus with the pointer, Alt and a letter, F10 and the arrows, the lists, a breakpoint, F8, F7, Shift+F8, F9 and the sample tests.

Mended after that, and checked only by tests and by eye on Linux: keys in the list of compilers on the settings, F10 to close a menu, a letter in a menu that only moves to its row, and the breakpoint that the arrow covered.

## Not checked

- This version on a Mac, a screen at 100%, AltGr, Windows 10, and a Windows computer with an Intel or AMD processor.
- A real slow computer.
