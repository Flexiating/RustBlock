# RustBlock

A small desktop editor for writing, running and debugging C++, with basic Python support, for Windows and Mac. It does the everyday job of Code::Blocks in a layout like VS Code, is made for slow computers, and looks like part of [Minhfxb CP](https://github.com/Flexiating/Minhfxb-CP).

The plan is in [docs/design.md](docs/design.md).

## Install it

- **Windows** 10 or later, 64-bit: open `RustBlock-<version>-windows.exe`. It needs no administrator rights and includes a C++ compiler and debugger. RustBlock is not signed, so Windows may show "Windows protected your PC": choose More info, then Run anyway.
- **Mac** with macOS 11 or later, Apple or Intel: open the `.dmg` and drag RustBlock to Applications. The first time, macOS refuses to open it: go to System Settings > Privacy & Security and choose Open Anyway. C++ needs Apple's command line tools, which RustBlock offers to install.

Python is not included. How the installers are made is in [docs/packaging.md](docs/packaging.md).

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

## Licence and credits

RustBlock is free software under the [GNU General Public License, version 3](LICENSE).

Built with [Floem](https://github.com/lapce/floem). Fonts: IBM Plex. Icons: [Lucide](https://lucide.dev). Their licences are beside the files in `assets/`. The Windows installer includes GCC and GDB, unchanged, from [MSYS2](https://www.msys2.org). Every licence, and where the source of GCC and GDB is, is in the `LICENSES.txt` that is installed.
