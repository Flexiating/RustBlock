# RustBlock design and plan

> Draft of 24 December 2026, waiting for the owner's approval. Copied from the [shared document](https://claude.ai/artifact/VY2LN9tfaURaMmUdQUifQM), where it is edited until it is approved; after that, this file is the one to change.

## What RustBlock is

RustBlock is a small desktop editor for writing, running and debugging C++, with basic Python support, on Windows and Mac. It does the everyday job of Code::Blocks in a VS Code-style layout and looks like part of Minhfxb CP.

It is assumed to be for the students who use Minhfxb CP, many of them on slow computers.

**Goals**

- Open a single `.cpp` or `.py` file and run it with one key, with no project to set up.
- Stay quick on a computer with 4 GB of memory, two processor cores and no separate graphics card.
- Work offline once RustBlock and its language tools are installed. On Windows, C++ comes with the installer; Mac C++ and Python may need one download first.
- Share the site’s colours, fonts, logo and two languages (Vietnamese and English).

**Not in the first version**

- Any connection to the site: no sign-in, submitting or contests.
- Plugins, Git, remote development, AI features or other programming languages.
- Code::Blocks project files (`.cbp`) and programs built from several C++ files.
- A Python debugger.
- Linux.

**It has failed if** it feels slower than Code::Blocks on the same computer, or if a student has to configure a compiler by hand on Windows.

## The plan

1. **Prove it is light enough.** Build a throwaway window with Floem that opens and edits a 5,000-line C++ file, with the site’s colours. Measure start time, memory and typing delay on Windows and Mac, both with the graphics card and with processor drawing forced on. Check that Vietnamese typing (Telex, UniKey) works. Windows is tested in Parallels on Cropy’s Mac, limited to 4 GB of memory and two cores. That shows whether it works and how much memory it uses, but its speed is only a rough guide to a real slow computer. If it misses the limits below, switch to the Slint toolkit before building more.
2. **Write and run code.** Build the real app: files, tabs, code colouring, find and replace, and one key to compile and run C++ or Python, and the compiler settings. Compiler errors are listed and clickable. At the end of this step it is usable for daily practice.
3. **Test and debug.** Add saved sample tests with pass or fail results, for keyboard input and for .INP/.OUT files, then the C++ debugger: breakpoints, stepping and variable values.
4. **Package it.** Make the Windows and Mac installers, include the C++ compiler on Windows, and try the result on a real slow computer.

**Limits for step 1** are proposed targets, not measurements:

| Measure | Target on the 4 GB computer |
| --- | --- |
| Start to a usable window | Under 2 seconds |
| Memory with one file open | Under 150 MB |
| Delay from key press to letter on screen | Under 50 ms |
| Processor use when idle | Close to 0% |

## What you see and do

The window follows VS Code: files on the left, code in the middle, tests on the right, results at the bottom.

```
+----+-----------+----------------------------+--------------+
| () | FILES     | bfs.cpp  x | dsu.cpp       |  [> Run  F9] |
|    |           +----------------------------+--------------+
| F  | bfs.cpp   |  1  #include <bits/stdc++> | TESTS        |
| S  | dsu.cpp   |  2  using namespace std;   | 1  pass 15ms |
| D  | trie.py   |  3                         | 2  fail 12ms |
|    |           |  4  int main() {           | + Add test   |
|    |           +----------------------------+--------------+
| *  |           | PROBLEMS | OUTPUT | DEBUG                  |
|    |           | bfs.cpp:12  expected ';'                  |
+----+-----------+-------------------------------------------+
| C++17   Ln 4, Col 12                          Tiếng Việt   |
+------------------------------------------------------------+
```

- **Look.** Dark by default with a light theme, using the site’s own colour values. Orange marks only the Run button and the current selection. Text is IBM Plex Sans and code is IBM Plex Mono. The globe is the app icon.
- **Editing.** Tabs, line numbers, bracket matching, automatic indentation, undo, and find and replace. Unsaved work comes back after a crash.
- **Suggestions.** Words from the open file, C++ and Python keywords, and snippets are always on. Full C++ code completion (clangd) is a setting, off by default because it uses much more memory.
- **Running.** The program runs in the Output panel, where the student can type input. It starts in the file’s own folder, so programs that read `.INP` and write `.OUT` files work. A Stop button ends an endless loop.
- **Tests.** Each file keeps its own list of inputs and expected outputs. Results show pass, wrong answer, too slow (1 second by default) or crashed. Answers are compared word by word, ignoring extra spaces and line breaks. A program can use the keyboard and screen, or .INP and .OUT files. The file names start as the code’s name (bai1.cpp uses BAI1.INP and BAI1.OUT) and can be changed. Tests run in a temporary folder, so the student’s own files are never overwritten.
- **Debugging C++.** Click beside a line to set a breakpoint, step through the code, and see variables, including the contents of a `vector` or `map`. Input comes from a chosen sample test, or is typed if there is none.

**Keys** keep what Code::Blocks users know for running, and VS Code for editing:

| Action | Key |
| --- | --- |
| Compile and run | F9 |
| Compile only | Ctrl+F9 |
| Run all tests | Ctrl+Shift+T |
| Start or continue debugging | F8 |
| Next line / step into | F7 / Shift+F7 |
| Breakpoint | F5 |
| Open file by name | Ctrl+P |
| Comment line | Ctrl+/ |

On Mac, Cmd replaces Ctrl.

### Compiler settings

One settings page covers what Code::Blocks users normally change. The choices apply to every C++ file, and a button restores the defaults.

| Setting | Choices | Default |
| --- | --- | --- |
| C++ version | C++11, 14, 17, 20, 23 | C++17 |
| Optimisation | `-O0`, `-O1`, `-O2`, `-O3`, `-Ofast` | `-O2` |
| Warnings | Tick boxes for `-Wall`, `-Wextra`, `-Wshadow` | `-Wall` on |
| Stack memory | Any size in MB | 128 MB, about the same as the site’s judge |
| Time limit for tests | Any number of seconds | 1 second |
| Extra options | A free text box, for example `-DLOCAL` | Empty |
| Compiler | The included one, or another on the computer | Included on Windows, Apple’s on Mac |

The page shows the full compile command as it changes, so students can see what each choice does.

## How it is built

RustBlock is a new Rust app on [Floem](https://github.com/lapce/floem), the toolkit behind Lapce. Cropy chose this over the two alternatives on 24 December 2026.

| Approach | Why or why not |
| --- | --- |
| **New app on Floem (chosen)** | Contains only what is needed. [Draws with the processor](https://docs.rs/crate/floem/latest/source/src/renderer.rs) when the graphics card can’t be used. The toolkit is still changing, so its version is locked. |
| Customise [Lapce](https://github.com/lapce/lapce) | Faster start, but a large codebase with unneeded features. |
| New app on [Slint](https://github.com/slint-ui/slint) | Steadier toolkit, but the code editor would have to be written from scratch. This is the fallback if step 1 fails. |

**Rules**

- Code taken from Lapce keeps its Apache 2.0 notice and is credited. No code is copied from Zed, whose [editor is GPL](https://zed.dev/blog/zed-is-now-open-source).
- Compiling, running and testing never freeze the editor.
- Every interface text exists in Vietnamese and English.

**Choices made for you, please check**

- **Windows compiler.** The installer includes the GCC C++ compiler and debugger, so C++ works at once. This makes the download much larger, and GCC’s licence terms must be followed.
- **Mac compiler.** RustBlock uses Apple’s free command line tools and offers to install them. Apple’s compiler lacks `bits/stdc++.h`, so RustBlock supplies its own version of that file. Other GCC-only features, such as ext/pb_ds, won’t compile on Mac in the first version.
- **Compile settings.** C++17 with `-O2`, the same settings as the site’s C++17 judge. Debugging compiles separately without optimisation, so stepping and variable values are reliable. Programs get a large stack, so deep recursion doesn’t crash only on Windows. The version can be changed in settings.
- **Python.** RustBlock uses the Python 3 already on the computer and shows a download link if there is none.
- **Systems.** 64-bit Windows 10 or later, and both Apple and Intel Macs.
- **Test storage.** Tests are saved in a `.rustblock` folder beside the code, so they move with it.
- **Installer warnings.** The first version is not signed, so Windows and Mac warn before opening it. Removing the warning needs paid certificates.

RustBlock’s own licence is still open and must be settled before the installers in step 4. The code structure, the libraries for code colouring and debugging, and the exact Mac version are left to the builder.
