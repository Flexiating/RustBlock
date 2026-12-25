# Step 1 results: is Floem light enough?

**Recommendation: keep Floem.** It meets the limits for starting and typing on every computer tried. Idle use needs one known fix. Two checks are still open: Vietnamese typing and a real slow computer.

Measured on 25 December 2026 with the throwaway test window (`spike/` at commit `e9adf3e`, removed in step 2), Floem `555c1c5`, a C++ file of 5,000 lines and a window of 1280x800. Medians of five runs, except Linux.

| Measure | Target | Mac, graphics card | Mac, processor | Windows in Parallels, processor | Linux, processor |
|---|---|---|---|---|---|
| Start to first frame | under 2 s | 0.16 s | 0.17 s | 0.21 s | 0.11 s |
| Memory, resident | under 150 MB | 100 MB | 182 MB | 85 MB | 33 MB |
| Letter handed over to frame painted | under 50 ms | 4 ms | 20 ms | 18 ms | 8 ms |
| Idle, of one core | close to 0% | 0.7% | 6.5% | 6.4% | 1.1% |
| Pixels per point | | 2x2 | 2x2 | 2x2 | 1x1 |

- **Mac:** M5, 24 GB. **Windows:** 11 on Arm, two cores, 4 GB, running the x64 program through translation. **Linux:** a cloud machine, median of three runs, two of them with a later build that can change the cursor blinking.
- The first start of a new build took longer: 1.3 s on the Mac and 0.6 s on Linux.
- Typing times leave out the keyboard, the system and the screen.

## What to know
- **Mac memory depends on how it is counted.** `footprint` gives 148 MB with the graphics card (78 MB of it is graphics memory) and 111 MB with the processor. The real app has very little room left there.
- **Just after Windows starts, everything is slower.** Two trial runs and the first two real runs took about 49 ms per letter, with a slowest of 167 ms. One trial start took 2.2 s. Later runs were steady.
- **The blinking cursor causes the idle use.** Without the graphics card, Floem draws the whole window again for each blink. On Linux, stopping the blink took idle use from 1.2% to 0.0% (two runs each). Not measured again on Mac and Windows. In the real app, stop blinking after a few seconds without typing, or make Floem redraw only the cursor.
- **All pixels are redrawn on each letter too**, so a slow processor with a large screen is the risk to watch.

## Not checked
- Drawing with a graphics card on Windows. Parallels offered only Microsoft's software driver, and Floem then draws with the processor without saying so.
- A real computer with 4 GB of memory and a slow processor.
- Typing Vietnamese with Telex on Mac and with UniKey on Windows.
- How the window looks on Windows.
