# Redesign, step 3: results

The graph editor, compared with [step 2](redesign-step-2-results.md).

Measured on a cloud Linux machine with four cores: release builds, a C++ file of 5,000 lines, drawn by the processor on a virtual screen of 1366x768. Both programs ran in turns.

| Measure, graph editor closed | Step 2 | Step 3 |
|---|---|---|
| Start until the window is drawn, median of five | 67 ms | 65 ms |
| Memory with the file open | 42.3 MB | 46.4 MB |
| Processor time for each typed letter, 60 letters | 8.3 ms | 7.8 ms |
| Processor use when idle, 8 seconds | 0.8% | 0.8% |
| Size of the program | 29.3 MB | 31.8 MB |

The match with the preview, made between the two, is part of the difference: it measured 44.7 MB and 29.7 MB.

| Measure, graph editor open | 6 nodes, 8 edges | 200 nodes, 1,000 edges |
|---|---|---|
| Processor time to open the tab | 80 ms | 240 to 290 ms |
| Memory afterwards | 52 MB | 53 to 63 MB |
| One core while the nodes move | about 30% | 62 to 92% |
| Until they lie still, after typing an edge | about 3.5 s | about 4 s |
| Afterwards | 0% | 0% |

After these measurements the layout learned to go farther between two pictures when drawing takes long, so that a slow computer waits no longer. That was tested, not measured.

`resvg` is now named as a dependency, for the PNG pictures. Floem already brought it into the build.

## Compared with the site

`core/src/graph/site.json` holds what the site's own code gives for several graphs: links, layouts, shapes of edges and every step of every algorithm. The tests compare all of it. The page itself was run from the site's source and used by hand next to its code; what differs on purpose is in [the design](design.md).

## Checked on Linux

All 242 tests: every tool, button, key and field of the graph editor is used in a window without a screen. By eye, in both themes, from 1366x768 down to 720x480.

Found on the way and mended: text pasted into a sample test was shown but not kept.

## Checked on Windows

Windows 11 for Arm in Parallels, at 200%, with the graphics card, the x64 program of `4f894df`: drawing, dragging, zooming, BFS step by step and playing, loops and double edges, a drawing as a new sample test, a PNG, a link, the light theme, and the last drawing after a restart. It used no measurable processor time when nothing moved. The keys in the list of compilers and F10 in a menu, which were still open from the step before, work too.

Changed after that and only tried on Linux: fewer pictures where drawing is slow, the layout in the smallest window, and the keyboard going back to the drawing after Enter in a menu.

A loop is always drawn above its node, as on the site, so it can cross an edge that leaves upwards.

## Checked on a Mac

An Apple M5 with a Retina screen, the app of `36bec7d` from its bundle: opening from the menu bar, drawing, dragging, zooming, adding, connecting and erasing, BFS step by step and playing, loops and double edges, undo, a drawing as a new sample test, the light theme, and the last drawing after a restart. With the graph open and nothing moving it used 0.07 s of processor time in 10 s, and about 122 MB of memory.

Three tests failed there because they expected the menu bar inside the window, or a key that Macs do not have. They are mended: at `b3fbab6`, 239 tests pass and the 3 for the menu bar inside the window are skipped.

The installer of 0.2.0, made from `b3fbab6`, was tried on the same Mac with the app copied out of it: it starts, compiles and runs a C++ file with F9, draws a graph, and saves a PNG through the dialog.

**Known fault:** changing from dark to light while the window is out of sight leaves the three plain buttons beside the drawing black. They were right in a picture taken about a second after the window came back. Probably Floem's `Button` fades its background and the fade stops while the window is hidden; not confirmed.

## Not checked

- An Intel Mac, a Windows computer with an Intel or AMD processor, and a real slow computer.
- The Windows installer of 0.2.0 on Windows. Its contents were unpacked and compared; Wine did not start on the machine that made it.
- Saving an SVG through the dialog.
- Typing Vietnamese with UniKey into the names of nodes.
