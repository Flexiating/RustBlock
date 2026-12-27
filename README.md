# RustBlock

A small desktop editor for writing, running and debugging C++, with basic Python support, for Windows and Mac. It does the everyday job of Code::Blocks in a layout that its users know, is made for slow computers, and looks like part of [Minhfxb CP](https://github.com/Flexiating/Minhfxb-CP). It is not part of the Code::Blocks project.

The plan is in [docs/design.md](docs/design.md).

## Install it

- **Windows** 10 or later, 64-bit: open `RustBlock-<version>-windows.exe`. It needs no administrator rights and includes a C++ compiler and debugger. RustBlock is not signed yet (see [Code signing policy](#code-signing-policy)), so Windows may show "Windows protected your PC": choose More info, then Run anyway.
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
| Build and run | F9 | F9 |
| Build only | Ctrl+F9 | Cmd+F9 |
| Run without building, rebuild | Ctrl+F10, Ctrl+F11 | Cmd+F10, Cmd+F11 |
| Stop the program or the debugger | Shift+F8 or Shift+F9 | Shift+F8 or Cmd+. |
| Show the sample tests | Ctrl+T | Cmd+T |
| Run all sample tests | Ctrl+Shift+T | Cmd+Shift+T |
| Debug, then continue | F8 | F8 |
| Next line | F7 | F7 |
| Step into, step out | Shift+F7, Ctrl+Shift+F7 | Shift+F7, Cmd+Shift+F7 |
| Run to the cursor | F4 | F4 |
| Breakpoint | F5 | F5 |
| Open a file by name, or `:12` for a line | Ctrl+P | Cmd+P |
| Find, replace | Ctrl+F, Ctrl+R | Cmd+F, Cmd+R |
| Find in all files of the folder | Ctrl+Shift+F | Cmd+Shift+F |
| Comment, uncomment | Ctrl+Shift+C, Ctrl+Shift+X | Cmd+Shift+C, Cmd+Shift+X |
| Duplicate the line | Ctrl+D | Cmd+D |
| Cut the line, delete the line | Ctrl+L, Ctrl+Shift+L | Cmd+L, Cmd+Shift+L |
| Bookmark, next, previous | Ctrl+B, Alt+PgDn, Alt+PgUp | Cmd+B, Alt+PgDn, Alt+PgUp |
| Next error, previous error | Alt+F2, Alt+F1 | Alt+F2, Alt+F1 |
| Stress test | Tools menu | Tools menu |
| Save, save all | Ctrl+S, Ctrl+Shift+S | Cmd+S, Cmd+Shift+S |
| Graph editor | Tools menu | Tools menu |
| Show the logs, the management | F2, Shift+F2 | F2, Shift+F2 |
| Settings | Ctrl+, | Cmd+, |

## Code signing policy

The Windows installers are not signed yet. RustBlock is preparing an application to [SignPath Foundation](https://signpath.org), which signs open source programs for free. If it is accepted, this will apply to signed releases: free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- **Committers and reviewers:** [Flexiating](https://github.com/Flexiating)
- **Approvers:** [Flexiating](https://github.com/Flexiating), who approves each release by hand
- **What gets signed:** only installers that [GitHub Actions](.github/workflows/windows-installer.yml) built from this repository. The GCC and GDB inside come unchanged from MSYS2.
- **Privacy:** this program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. RustBlock has no accounts, no usage tracking and no automatic updates. Programs that you write and run in it can use the network as they like.
- **Removing it:** Windows Settings > Apps > RustBlock. Your code and settings stay.

Report a signed file that looks wrong in [Issues](https://github.com/Flexiating/RustBlock/issues).

## Licence and credits

RustBlock is free software under the [GNU General Public License, version 3](LICENSE).

Built with [Floem](https://github.com/lapce/floem). Fonts: IBM Plex. Icons: [Lucide](https://lucide.dev). Their licences are beside the files in `assets/`. The Windows installer includes GCC and GDB, unchanged, from [MSYS2](https://www.msys2.org). Every licence, and where the source of GCC and GDB is, is in the `LICENSES.txt` that is installed.
