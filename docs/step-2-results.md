# Step 2 measurements

Release build with a C++ file of 4,993 lines, drawn by the processor (`FLOEM_FORCE_TINY_SKIA=1`) in a 1200x760 window on a virtual screen. The computer is a cloud Linux machine, faster than the computers RustBlock is made for, so the times are not proof for a slow one.

| Measure | Linux | Target |
|---|---|---|
| Start until the window is drawn, median of five | 97 ms | under 2 s |
| Memory with the file open, before and after typing | 40 MB, 41 MB | under 150 MB |
| Processor time for each typed letter | 10 ms | under 50 ms from key to screen |
| Processor use when idle for 10 seconds | 0% | close to 0% |

The third row is processor time, not the delay a person sees.

Not measured yet: a real slow computer, and Vietnamese typing with Telex or UniKey.
