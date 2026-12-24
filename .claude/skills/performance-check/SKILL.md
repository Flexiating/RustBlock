---
name: performance-check
description: Use when adding a dependency to RustBlock, or changing startup, typing, drawing, file loading or background work, and before saying that RustBlock is fast or light.
---

# Performance check

## Limits
Targets from the design, for a computer with 4 GB of memory, two cores and no separate graphics card:

| Measure | Target |
|---|---|
| Start to a usable window | under 2 seconds |
| Memory with one file open | under 150 MB |
| Key press to letter on screen | under 50 ms |
| Processor use when idle | close to 0% |

They are targets, not results. If a real computer shows that one is wrong, tell the owner; do not change it quietly.

## How to measure
1. Use a release build (`cargo build --release`). Debug builds say nothing about speed.
2. Open a C++ file of 5,000 lines.
3. Measure with the graphics card, then with `FLOEM_FORCE_TINY_SKIA=1`.
4. Repeat each time measurement five times and report the median. Count the first start after a reboot separately.
5. Include the processes RustBlock starts, such as clangd, and list them apart.
6. Compare with the main branch on the same computer.

Windows is tested in Parallels on a Mac, limited to 4 GB and two cores. Memory there is useful; speed is only a rough guide. Say "in Parallels" beside those numbers.

## Report
| Measure | Before | After | Target |
|---|---|---|---|

Add the computer, the system, how it was drawn (graphics card or processor) and the commit. If you could not measure something, write "not measured".

## Usual causes
- Colouring or measuring the whole file on each key press. Update only what changed.
- Timers or animations that run while nothing happens.
- Reading a folder with all its subfolders at startup. Load a folder when it is opened.
- Keeping all of a program's output.
- Dependencies with default features on. Use `default-features = false` and check `cargo tree`.
- clangd on by default. It stays a setting that is off.
