# Changed copies of other people's code

`floem_ui_events_winit` is from Floem at the commit in `Cargo.toml`, under Apache 2.0 or MIT; the licences are in its folder. One thing is changed, in `from_winit_keyboard_event` in `src/keyboard.rs`: a letter that a program sends on Windows, as UniKey does, arrives without a key but with its text, and that text was dropped. When Floem's version changes, copy this crate again, or remove it if Floem handles this by then.

`floem_tiny_skia_renderer` is from the same commit, under MIT. It draws the window with the processor, and all of it for each picture, so what it does there decides how smooth scrolling is without a graphics card. Changed in `src/lib.rs`:

- What lies under the last fill of the whole window is not drawn.
- A clip that is a rectangle needs no mask, except for what reaches out of it. Floem's rounded rectangles without a radius count as rectangles.
- Fills of whole pixels are quick at every scale of the screen.
- Copying to the window handles each pixel as one number.
- Clips that have no place in common hide everything, and a rectangle inside a round clip stays inside it. Both went wrong before.

One of its tests needs a font from Floem's own folder, so run them there: copy `src` over `crates/tiny_skia_renderer/src` and call `cargo test -p floem_tiny_skia_renderer`.

`floem_vger_renderer` is from the same commit, under MIT. It draws with the graphics chip. One thing is changed in `src/lib.rs`: with DirectX 12, two pictures may be on their way to the screen instead of one, as with Vulkan. On Windows 10 with an AMD Radeon Vega 8 and a 120 Hz screen, scrolling made 408 pictures for 100 steps of the wheel before and 805 after, one every 8.3 ms.

`floem_renderer` is from the same commit, under MIT. The renderers share it. Changed in `src/gpu_resources.rs`:

- The chip's memory is reserved in blocks of 8 MB and 4 MB. With DirectX 12 the default is 256 MB and 64 MB, however little is drawn.
- On Windows only DirectX 12 is asked for a graphics chip first. The drivers of Vulkan and OpenGL are loaded only when it finds none.
