# Test window for step 1

Throwaway. It answers one question from [the design](../docs/design.md): is Floem light enough for RustBlock? Delete it once the answer is known.

It opens a C++ file of 5,000 lines with the site's colours. The Run button does nothing, and texts are only in Vietnamese.

```bash
cargo build --release
target/release/rustblock-spike                 # type in it; add a file name to open that file
FLOEM_FORCE_TINY_SKIA=1 target/release/rustblock-spike   # draw without the graphics card
SPIKE_BLINK_MS=0 target/release/rustblock-spike   # a cursor that does not blink
./measure.sh          # Mac and Linux: five runs each way, about five minutes. Keep the window visible
powershell -ExecutionPolicy Bypass -File measure.ps1     # Windows; -App <path> for a program built elsewhere
```

The Windows program can be built on Linux: `cargo build --release --target x86_64-pc-windows-gnu` with `mingw-w64` installed.

## What the numbers mean
- `start_ms`: from just before the program is started until its first frame is painted.
- `key_*_ms`: from a letter handed to the window until the frame that shows it is painted. The keyboard, the system and the screen add to this, so real typing is slower.
- `memory_*_mb`: resident memory. On a Mac, compare it with `footprint -p rustblock-spike`, which also counts graphics memory.
- `idle_cpu_percent`: of one core, over ten seconds with the window open and the cursor blinking.
- `drawing` only repeats `FLOEM_FORCE_TINY_SKIA`. Floem can still choose the processor by itself.

The fonts are IBM Plex, under the [SIL Open Font License](fonts/LICENSE.txt).
