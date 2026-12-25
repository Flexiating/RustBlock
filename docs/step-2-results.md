# Step 2 measurements

Release build with a C++ file of 4,993 lines, drawn by the processor (`FLOEM_FORCE_TINY_SKIA=1`) in a 1200x760 window on a virtual screen. The computer is a cloud Linux machine, faster than the computers RustBlock is made for, so the times are not proof for a slow one.

| Measure | Linux | Target |
|---|---|---|
| Start until the window is drawn, median of five | 97 ms | under 2 s |
| Memory with the file open, before and after typing | 40 MB, 41 MB | under 150 MB |
| Processor time for each typed letter | 10 ms | under 50 ms from key to screen |
| Processor use when idle for 10 seconds | 0% | close to 0% |

The third row is processor time, not the delay a person sees.

## Mac and Windows

The same file and window size. Mac is macOS 27 on an M5. Windows is Windows 11 for Arm in Parallels, running the x64 program without a real graphics card, so its times are only a rough guide. Start is the median of five; memory and idle use are one run each. The Mac numbers are from commit `6d42343`, and so are the Windows ones.

| Measure | Mac, graphics card | Mac, processor | Windows, default | Windows, processor |
|---|---|---|---|---|
| Start until there is a window (before it is drawn) | 196 ms, the first 1284 ms | 205 ms | 63 ms | 58 ms |
| Memory in use (resident on Mac, working set on Windows) | 109 MB | 193 MB | 96 MB | 95 MB |
| Processor use when idle | 0.2% | 0.02% to 1% | 0.8% | 0.6% |

On a Mac without a graphics card the resident memory is above the 150 MB target; macOS itself counts 107 MB for the app there.

## A program that prints without end

One run each at commit `8988a79`, 35 seconds of a loop that prints a number per line. Before it, memory grew by about 1.1 MB per second.

| | Linux | Mac |
|---|---|---|
| Memory, level all the time | 39 MB | about 118 MB |
| Processor, of one core | not measured | 76% |

## Not checked yet

- A real slow computer, and a real Windows PC.
- Typing with Telex on Mac or with UniKey itself. Letters sent the way UniKey sends them arrive on Windows.
- The delay from key to screen.

## Known gaps

- The Edit menu on Mac has no Undo, Cut, Copy or Paste. Their keys work.
- No word suggestions.
