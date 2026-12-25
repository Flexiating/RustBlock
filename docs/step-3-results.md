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

## Mac and Windows

Mac is macOS 27 on an M5 with Apple clang 21 and LLDB. Windows is Windows 11 for Arm in Parallels, with GCC 14.2 and GDB 16.2 of Code::Blocks, running x64 programs, so its times are only a rough guide.

| | Mac | Windows |
|---|---|---|
| One step to the next line, without drawing | 14 to 23 ms | 57 to 263 ms |

Sample tests, with the keyboard and with files, got the right verdicts on both. The first run on a Mac was not taken for too slow. Debugging showed `vector`, `map`, `string` and arrays of 100,005 as their contents on both. What did not work at first is fixed:

- Mac: going on after a crash never ended the program, and Stop took 2 s.
- Windows: no debugging in folders with Vietnamese names. GDB sometimes missed the end of the program, and Stop right after the start could take up to 60 s. With the fixes, none of 62 repeated runs hung.

## Known gaps

- On Windows, a breakpoint that is set while the program runs counts from the next pause. Set it before, or stop and start again.
- Python can't be debugged, as in the design.

## Not checked yet

- A normal Windows PC, a slow computer, and a Windows user name with Vietnamese letters.
