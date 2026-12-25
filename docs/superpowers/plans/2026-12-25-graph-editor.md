# Graph editor: plan

**Goal:** Step 3 of [the design](../specs/2026-12-25-codeblocks-ui-design.md): the graph editor of Minhfxb CP as a tab of RustBlock, without the network.

**Rules:** those of [AGENTS.md](../../../AGENTS.md). Limits of the site: 200 nodes, 1,000 edges, names of 12 characters. No new package in the build. Nothing of it is made before the tab is opened.

**Same as the site** is tested, not claimed: `core/src/graph/site.json` holds what the site's own code gives for a few graphs (links, layouts, every step of every algorithm, edge shapes), and the tests compare.

## Parts

| File | Holds |
|---|---|
| `core/src/graph/mod.rs` | `Graph`, `Node`, `Edge` (its ends are places in `nodes`), limits, `is_name` |
| `core/src/graph/list.rs` | the edge list and the line of node weights, both ways |
| `core/src/graph/link.rs` | share links: `encode`, `decode`, `code_in` a pasted text |
| `core/src/graph/random.rs` | random graphs |
| `core/src/graph/layout.rs` | `force_step`, `settle`, `tree` |
| `core/src/graph/algorithms.rs` | `run` gives the steps as changes; `Run::picture(i)` puts them together |
| `core/src/graph/shapes.rs` | the paths of edges, the place of weights, bounds, SVG |
| `src/graph.rs` | the state of the tab: history, text kept in step, running layout, player, the file it is kept in |
| `src/ui/graph_page.rs`, `graph_canvas.rs` | the tab, and the drawing with the mouse and keys |

The tab is in front when it is open and no file is active, so commands for a file switch off by themselves.

## Likely to go wrong, so tested

1. A damaged, huge or hostile link or kept file changes nothing and does not crash.
2. The layout stops by itself, also while nothing moves, and does not start again.
3. Closing the tab or a file leaves something sensible in front, and the unsaved file stays as it was.
4. A letter typed into the edge list is no tool, and Ctrl+Z there does not undo the drawing.
5. An input of a sample test that is not a graph says so and leaves the drawing.

## Tasks

- [ ] **1. Core**, compared with the site.
- [ ] **2. The tab:** state, canvas, five tools, edge list, weights, colours, layouts, undo, the kept drawing. Menu, toolbar, Start page, status bar.
- [ ] **3. The player** for six algorithms.
- [ ] **4. Around it:** sample tests both ways, links, random graphs, PNG and SVG.
- [ ] **5. Finish.** Guides, pictures against the preview, measurements, the Windows build, a review of the whole difference.
