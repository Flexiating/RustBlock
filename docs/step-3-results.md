# Step 3 measurements

Same file, window and Linux machine as in [step 2](step-2-results.md), at commit `935aab0`. The machine is faster than the computers RustBlock is made for.

| Measure | Linux |
|---|---|
| Start until the window is drawn, five times | 63 to 74 ms |
| Memory with the file open, before and after typing | 43 MB, 44 MB |
| Processor time for each typed letter | 6 ms |
| Processor use when idle for 10 seconds | 0% |

One step of the debugger, in a program with global arrays of 100,005 and 50,000,000 numbers, a table of 5005 x 5005 and 100,005 vectors, one run each: 10 ms with GDB, 303 ms with LLDB.

A sample input of 150,000 numbers on one line (about 1 MB) takes 0.5 s to open in the Tests panel, once.

## Not checked yet

- Mac and Windows.
- A slow computer.
