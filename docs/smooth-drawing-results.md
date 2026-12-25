# Smoother drawing: results

What changed and why is in [the design](superpowers/specs/2026-12-25-smooth-drawing-design.md). "Old" is version 0.2.0.

Each program scrolled a C++ file of 5,000 lines and then dragged a node of the graph editor, 1,000 small steps each, by itself. The numbers are medians in milliseconds; two numbers are two runs.

Time to draw one picture:

| Computer and drawing | Scrolling, old | New | Dragging, old | New |
|---|---|---|---|---|
| Windows in Parallels, processor | 13.0 / 12.9 | 7.3 / 7.2 | 19.6 / 19.4 | 8.8 / 8.6 |
| Windows in Parallels, Floem chooses | 12.9 | 7.2 | 19.8 | 8.5 |
| Mac, processor | 11.1 / 10.8 | 9.7 / 9.6 | 13.9 / 13.6 | 10.5 / 10.4 |
| Mac, graphics card | 2.5 | 2.4 | 6.4 | 5.6 |
| Linux, processor | 21.7 | 10.6 | 25.6 | 12.8 |

Time from one picture to the next:

| Computer and drawing | Scrolling, old | New | Dragging, old | New |
|---|---|---|---|---|
| Windows in Parallels, processor | 27.7 / 27.7 | 15.9 / 9.2 | 40.5 / 40.3 | 20.0 / 19.1 |
| Windows in Parallels, Floem chooses | 27.7 | 16.6 | 41.1 | 19.3 |
| Mac, processor | 11.7 / 11.1 | 10.2 / 10.1 | 14.3 / 14.0 | 10.9 / 10.9 |
| Mac, graphics card | 8.3 | 8.3 | 8.3 | 8.3 |
| Linux, processor | 33 | 16.7 | 33 | 17.0 |

Everything at 200%. The Mac is an M5 with macOS 27 and a screen of 120 pictures a second. Windows is Windows 11 for Arm in Parallels with two cores and 4 GB, running the x64 program, so its speed is only a rough guide. Linux is a cloud machine with four cores and a virtual screen of 60 pictures a second. "Floem chooses" gave the same numbers as the processor in Parallels, so there it most likely drew with the processor too.

On the Mac with its graphics card, scrolling already kept up with the screen before this change. Lag there was reported by the owner but not seen in these runs. The layout of the graph now moves with every picture there too, instead of 30 times a second.

## Checked

- 8,997 random pictures, drawn by the old and the new renderer: one differs at an edge, where a clip ends on half a pixel. In the others no colour differs by more than 2 of 255.
- All 243 tests of RustBlock and all 30 of the renderer.
- By eye in Parallels: the graph editor is drawn whole. Scrolling text was not looked at there.

Not measured: a real slow computer.
