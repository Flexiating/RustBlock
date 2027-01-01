# RustBlock design and plan

> Approved by the owner on 25 December 2026. This file is the one to change; ask the owner before changing what it promises.
>
> Later that day the owner approved a new interface, laid out like Code::Blocks: [the design (Vietnamese)](superpowers/specs/2026-12-25-codeblocks-ui-design.md). It is built in four steps. This file describes what is built: the first three steps are.

## What RustBlock is

RustBlock is a small desktop editor for writing, running and debugging C++, with basic Python support, on Windows and Mac. It does the everyday job of Code::Blocks, in a layout that its users know, and looks like part of Minhfxb CP.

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

The window follows Code::Blocks, which students know from contests: menus and a toolbar on top, Management on the left, the code in the middle, Logs & others at the bottom. The sample tests on the right are RustBlock's own.

```
+-------------------------------------------------------------+
| File Edit View Search Build Debug Tools Settings Help       |
| [new open save] [undo] [cut] [find] [build run ..] C++17 .. |
+-----------+------------------------------------+------------+
| Management| bai1.cpp x | bai2.cpp              |Sample tests|
| Files|Open|  1  #include <bits/stdc++.h>       | [Run all]  |
|  bai1.cpp |  2  using namespace std;           | 1  pass    |
|  bai2.cpp |  3                                 | 2  wrong   |
|           +------------------------------------+            |
|           | Logs & others                      |            |
|           | Build log|Build messages|Program|..|            |
+-----------+------------------------------------+------------+
| D:\VOI\bai1.cpp      C/C++  UTF-8  Line 3, Col 1  Minhfxb CP |
+-------------------------------------------------------------+
```

- **Names.** Menus, panes with their buttons and fields, and other terms of Code::Blocks are English in both languages, as in the contest room. Hints, messages and RustBlock's own parts follow the chosen language.
- **Menus** open in the colours of the window on Windows, with Alt and a letter, F10, or the pointer. On Mac they are at the top of the screen. What does nothing now is grey.
- **Toolbar.** Building is yellow, running green, debugging and aborting red. In a narrow window the last buttons move into a menu.
- **Panes** can be resized and hidden, and stay so for the next start. Without an open file there is the Start here page, with the recent files.
- **Whose it is.** The logo, colours and fonts are Minhfxb CP's. Nothing carries the name or the pictures of Code::Blocks, and About says that RustBlock is not part of that project.
- **Look.** Dark by default with a light theme, using the site’s own colour values, and a classic light theme that writes code in the colours of Code::Blocks. Orange marks only the tab in front and the main button of a pane. Text is IBM Plex Sans and code is IBM Plex Mono. The globe is the app icon.
- **Editing.** Tabs, line numbers, bracket matching, undo, and find and replace. A right click offers what Code::Blocks offers for the code. Unsaved work comes back after a crash.
- **Help while typing,** as in Code::Blocks 20.03 and with its switches: `( [ {` and quotes close themselves and are typed over; a `{` alone on its line becomes a block; a `struct`, `class`, `union` or `enum` gets its `;`; `#if` gets its `#endif`; the one statement of an `if` or a loop goes in, and the next line back out; `case`, `public:` and the like stand with their block; Backspace removes an empty pair or a step of indentation; brackets go around chosen code. Tab goes to the next stop with spaces or a tab, as the settings and the line say, and Shift+Tab takes lines back by one step. Python gets its indentation, brackets and `"""`.
  Different on purpose: quotes also close after `cout<<`; a `struct` that a function returns, as in `struct S f() {`, gets no `;`; a typed `}` takes the one that is there already instead of adding a second; `(` before a line break in brackets indents by one step; and Tab moves chosen code in, also within one line, and never replaces it.
- **New files.** File > New and the first button of the toolbar make a C/C++ source, a C/C++ header, a Python source, an empty file, or a file from one of the student's templates; New from template shows the code of each first. The kind says the language and the ending until the file is saved. The cursor starts in the first line with only spaces, and an untouched template closes without a question. The wizards for projects and classes are left out, because there are no projects.
- **Default code and templates** are in Settings > Editor, as in Code::Blocks. Four templates come ready made: `main` for C++ and Python, `main` with `.INP`/`.OUT`, and many tests in one file. They can be changed and deleted like the student's own.
- **Abbreviations.** Ctrl+J turns the word at the cursor into its code, such as `forb` into a loop with a block. The C++ ones are those of Code::Blocks 20.03. `|` is where the cursor goes, and `$(name)` is asked for.
- **Suggestions.** A list under the cursor opens after two letters, after `.` and `->`, or with Ctrl+Space. It has the names of the open file, the last used first, with the type that they are declared with, then the keywords and names of C++ or Python, those used every day before the rest of the library. After a dot come the members of the `struct` or container, as far as a quick look at the text tells its type; otherwise all members that the file has. Enter or Tab puts a name in, a function with its brackets, and Escape sends the list away. Code::Blocks waits for three letters, which the settings can bring back. Nothing is compiled: a letter in a file of 5,000 lines costs about 2 ms on the cloud Linux machine. After `#include <` come the headers of the standard library, those of contests first. Hints for arguments are left out. Abbreviations are not in the list; they have their own key. Full C++ code completion (clangd) is a setting, off by default because it uses much more memory.
- **Running.** Build log shows the command and its result in the words of Code::Blocks, and Build messages lists the errors, each a click away from its line. The program runs in the Program log, where the student can type input. It starts in the file’s own folder, so programs that read `.INP` and write `.OUT` files work. As in Code::Blocks, the program also stays beside its code, `bai.exe` for `bai.cpp`, so a generator of tests can call `system("bai.exe")` and compare it with a slow program. A file of that name that is not a program is never written over. On a Mac, where the program is `bai`, the same generator runs unchanged: `system` of a program understands `bai.exe`, `fc`, `> nul`, `cls`, `pause`, `del` and `copy`. Without that the shell's own `fc` compares nothing and a wrong solution looks right. Abort ends an endless loop.
- **Tests.** Each file keeps its own list of inputs and expected outputs. Results show pass, wrong answer, too slow (1 second by default) or crashed. Answers are compared word by word, ignoring extra spaces and line breaks. A program can use the keyboard and screen, or .INP and .OUT files. The file names start as the code’s name (bai1.cpp uses BAI1.INP and BAI1.OUT) and can be changed. Tests run in a temporary folder, so the student’s own files are never overwritten.
- **Files that can't be read yet.** macOS holds the first look into Documents until its question is answered. The window opens without waiting for that, and the last session appears in it afterwards; until then it stays in the recovery file.
- **Opening from File Explorer or Finder.** A file opens in the window that is there already, as in Code::Blocks. Starting RustBlock without a file still opens another window.
- **Debugging C++.** Click a line number to set a breakpoint, step through the code, and see variables, including the contents of a `vector` or `map`. While debugging, Watches takes the place of the sample tests: expressions the student adds, the arguments and variables of the function, and the global ones, in groups that fold. The Debugger log becomes the Call stack: number, function with its arguments, and line. Input comes from a chosen sample test, or is typed if there is none. The first time, a note says that Code::Blocks only debugs a file that is in a project.

**Keys** are those of Code::Blocks where it has one:

| Action | Key |
| --- | --- |
| Build and run / build | F9 / Ctrl+F9 |
| Run what was built last / rebuild | Ctrl+F10 / Ctrl+F11 |
| Abort, stop the debugger | Shift+F8, also Shift+F9 |
| Start or continue debugging | F8 |
| Next line / step into / step out | F7 / Shift+F7 / Ctrl+Shift+F7 |
| Run to the cursor | F4 |
| Breakpoint | F5 |
| Show the sample tests / run them all | Ctrl+T / Ctrl+Shift+T |
| Find / replace / next match | Ctrl+F / Ctrl+R / F3 |
| Find in files | Ctrl+Shift+F |
| Go to line / open file by name | Ctrl+G / Ctrl+P |
| Comment / uncomment / either | Ctrl+Shift+C / Ctrl+Shift+X / Ctrl+/ |
| Duplicate line | Ctrl+D |
| Suggest names | Ctrl+Space, on Mac too |
| Put in the code of an abbreviation | Ctrl+J |
| New C++ file / empty file | Ctrl+N / Ctrl+Shift+N |
| Save / save all | Ctrl+S / Ctrl+Shift+S |
| Show the logs / the management | F2 / Shift+F2 |
| Cut line / delete line | Ctrl+L / Ctrl+Shift+L |
| Cut / copy / paste, besides Ctrl+X, C and V | Shift+Delete / Ctrl+Insert / Shift+Insert |
| Uppercase / lowercase | Ctrl+Shift+U / Ctrl+U |
| Go to the matching brace | Ctrl+Shift+B |
| Toggle bookmark / next / previous | Ctrl+B / Alt+PgDn / Alt+PgUp |
| Next error / previous error | Alt+F2 / Alt+F1 |
| Close all files | Ctrl+Shift+W |
| Larger or smaller letters | Ctrl and the wheel |
| Graph editor: move, add node, connect, colour, erase | V, N, E, C, X on the drawing |
| Graph editor: steps, play | Left / Right, Space |

As in Code::Blocks, build and run opens a terminal window for the program's input and output. It shows the exit code and the time, and waits for a key. A setting runs it in the Program log below instead.

On Mac, Cmd replaces Ctrl, and Cmd+. also aborts. The keys of the commands in the menus can be changed under Settings > Environment > Keyboard shortcuts.

### Graph editor

The graph editor of Minhfxb CP as a tab beside the files, from Tools, the toolbar or the Start here page. It is written in Rust, works without a network, and is only made when the tab is first opened.

- **Drawing.** Move, add a node, connect two, colour, erase. The wheel zooms, dragging the background moves the view, and a bar over the drawing changes what is selected. Undo reaches back 100 changes.
- **Edge list.** It and the drawing follow each other. Lines with a mistake are named, and the others count. The first line is `n m` unless that is switched off, as in most problems.
- **Layouts.** Automatic, tree, or as it is. The automatic one stops by itself, so that it costs nothing afterwards.
- **Algorithms.** BFS, DFS, Dijkstra, Kruskal, topological sort, bridges and cut vertices, step by step, with the words of the site.
- **Sample tests.** A drawing can come from the input of a test of an open file, and become a new test of the file that was in front before.
- **Sharing.** Links are the same as on the site, both ways. RustBlock only copies and reads them. Pictures are PNG or SVG.
- **Limits** are the site's: 200 nodes, 1,000 edges, names of 12 letters. The last drawing is there again at the next start.

Different from the site on purpose: the header line is on at first, the wheel zooms without Ctrl, and what is typed as a name or a weight counts at once.

### Settings

The dialog has the sections of Code::Blocks: Environment (language, theme, start-up, autosave, logs), Editor (general settings, margins and caret, suggestions, default code and templates, abbreviations), Compiler, Debugger, and the sample tests. Nothing counts until OK. The compiler's page has the tabs and the wording of Code::Blocks. Its choices apply to every C++ file, and a button restores the defaults.

| Setting | Choices | Default |
| --- | --- | --- |
| C++ version | C++11, 14, 17, 20, 23 | C++17 |
| Optimisation | `-O0`, `-O1`, `-O2`, `-O3`, `-Ofast`, `-Os` | `-O2` |
| Warnings | Tick boxes for `-Wall`, `-Wextra`, `-Wshadow` | `-Wall` on |
| Other flags | 26 flags that Code::Blocks lists for GCC: 18 warnings, `-flto`, `-g`, static linking and more. Those that Apple’s linker cannot do are hidden on Mac, and a debug build leaves out `-s` and `-flto` | Off |
| Stack memory | Any size in MB | 128 MB, about the same as the site’s judge |
| Time limit for tests | Any number of seconds | 1 second |
| #defines | Names with or without a value, for example `LOCAL` | Empty |
| Other options, linker options | Free text boxes | Empty |
| Auto indent, Smart indent, Brace completion, Backspace unindents | On or off | On, as in Code::Blocks |
| Font | The name of any font on the computer | IBM Plex Mono |
| TAB size, Use TAB character, Detect indent style | 1 to 8, on or off | 4, off, on |
| Strip trailing blanks, End files with blank line | On or off, done when saving. The line with the cursor keeps its spaces | On, as in Code::Blocks |
| End-of-line mode | As the computer, CR LF, LF, for new files | As the computer |
| Word wrap | On or off. Not as in Code::Blocks, asked for by the owner | On |
| Use changebar | On or off: yellow beside the lines that changed, green once they are saved | On, as in Code::Blocks |
| Highlight text beyond margin | On or off, with the column of the right margin hint | Off |
| Words considering CamelCase | On or off: Ctrl with an arrow stops inside `soLuong` | Off, as in Code::Blocks |
| Simple Home key, Show indentation guides, Right margin hint | On or off | Off, as in Code::Blocks |
| Smooth caret | On or off: the caret glides to its new place | On |
| Caret blink rate, caret width | 100 to 1000 ms, 1 to 3 | 500 ms, 2 |
| Caret style, Editor caret buffer | Line or block, 0 to 10 lines that stay in view around the caret | Line, 1 |
| Highlight braces, Scroll beyond last line | On or off | On |
| Autoselect single match | On or off: Ctrl+Space puts in the only name that fits | Off |
| Search directories | Folders for the compiler and for the linker | Empty |
| Compiler logging, Max nr. of errors | Full command line or task description, 0 to 1000 | Full command line, 0 for no limit |
| Message logs' font size | 8 to 24 | 13 |
| Watch function arguments, Watch local variables | On or off | On |
| Catch C++ exceptions | On or off: stops where one is thrown | Off |
| Debugger initialization commands | Commands of GDB, one in each line | Empty |
| Show spaces in editor | No, around the code, always | No |
| Line numbers, breakpoints by clicking, line under the caret, blinking caret | On or off | On |
| Reopen files, Check for modified files, Show logs when building, Focus first error | On or off. Unsaved work always comes back | On |
| Autosave | Off, or every 1 to 60 minutes, for files with a name. It never goes over a change from another program | Off |
| Selection brace completion | On or off | Off, as in Code::Blocks |
| Code completion, Case sensitive | On or off | On, off |
| Theme | Dark, light, classic | Dark |
| Highlight occurrences of the chosen word | On or off, in files up to 300 KB. Case sensitive, whole words only, and from 1 to 20 letters | On, on, on, 2 |
| Keyboard shortcuts | A key for each command of the menus. The keys that edit text stay as they are, and a key that another command had is taken from it | As in Code::Blocks |
| Toolbar icon size | Small, normal, large | Small |
| Evaluate expression under cursor | On or off: while a debugged program waits, resting the pointer on a variable or on chosen code shows its value | On |
| Run in a console window | On or off | On |
| Autolaunch after typing # letters | 1 to 9 | 2 |
| Default code | A text for each of C/C++ source, C/C++ header and Python source | Empty, `#pragma once`, empty |
| Templates, abbreviations | Any number, each with a name, a language and its code | See above |
| Debugger | The one that belongs to the compiler, or another GDB or LLDB | Automatic |
| Compiler | The included one, or another on the computer | Included on Windows, Apple’s on Mac |

Left out of Code::Blocks' settings: folding, the other colour themes, multiple selections, encodings other than UTF-8, and all that belongs to projects.

The compiler's page shows the full compile command as it changes, so students can see what each choice does.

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

RustBlock itself is under GPL 3, chosen by the owner on 2026-12-25. The code structure, the libraries for code colouring and debugging, and the exact Mac version are left to the builder.
