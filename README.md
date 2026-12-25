# RustBlock

A small desktop editor for writing, running and debugging C++, with basic Python support, for Windows and Mac. It does the everyday job of Code::Blocks in a layout like VS Code, is made for slow computers, and looks like part of [Minhfxb CP](https://github.com/Flexiating/Minhfxb-CP).

It is not finished: there are no installers yet. The plan is in [docs/design.md](docs/design.md).

## Build it

You need [Rust](https://rustup.rs) 1.96 or later, and a C++ compiler for your programs: Apple's command line tools on Mac (`xcode-select --install`), or GCC on Windows, for example the one that comes with Code::Blocks.

```bash
cargo run --release
```

You can also give it files or a folder to open: `cargo run --release -- bai1.cpp`.

## Keys

| Action | Windows | Mac |
|---|---|---|
| Compile and run | F9 | F9 |
| Compile only | Ctrl+F9 | Cmd+F9 |
| Stop the program | Shift+F9 | Cmd+. |
| Show the sample tests | Ctrl+T | Cmd+T |
| Run all sample tests | Ctrl+Shift+T | Cmd+Shift+T |
| Debug, then continue | F8 | F8 |
| Next line | F7 | F7 |
| Step into, step out | Shift+F7, Ctrl+F7 | Shift+F7, Cmd+F7 |
| Breakpoint | F5 | F5 |
| Open a file by name, or `:12` for a line | Ctrl+P | Cmd+P |
| Find | Ctrl+F | Cmd+F |
| Find and replace | Ctrl+H | Cmd+Option+F |
| Comment lines | Ctrl+/ | Cmd+/ |
| Settings | Ctrl+, | Cmd+, |

## Credits

Built with [Floem](https://github.com/lapce/floem). Fonts: IBM Plex. Icons: [Lucide](https://lucide.dev). Their licences are beside the files in `assets/`.
