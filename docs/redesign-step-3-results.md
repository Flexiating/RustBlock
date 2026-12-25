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

