# Step 4: the installers, tried

Built from this branch as [packaging.md](packaging.md) says. Mac is macOS 27 on an M5. Windows is Windows 11 for Arm in Parallels, running x64 programs, so its times are only a rough guide.

| | Windows | Mac |
|---|---|---|
| Download | 49 MB | 20 MB |
| Installed | 372 MB, of which about 350 MB is GCC and GDB | |
| Time to install | about 17 s | |
| First compile with `bits/stdc++.h`, and later ones | 6.0 s, about 1.5 s | |

**Worked on Windows:** installing without administrator rights, with the window and with `/S`; refusing a folder with Vietnamese letters; the included GCC 16.2 chosen by itself although Code::Blocks was there; `bits/stdc++.h`, `pb_ds`, `-O2`, `-O3`, `-Wextra`, stack size, compile errors, `.INP`/`.OUT` tests; debugging with `vector` and `map`; a folder called "Bài tập"; Stop; installing again over an older copy; removing, which keeps settings and files that are not from the installer.

**Worked on Mac:** starting from the `.dmg`, compiling, running and debugging. The Intel part works through Rosetta.

**Fixed after the first try:** `Uninstall.exe` could stay behind when removing right after installing, removing one of two copies took away the shortcuts of the other, long compiler paths ran out of the Settings page, the window had no icon on Windows, and GDB showed the compiler's own variables inside `for (int x : v)`. The Windows installer with these fixes was tried only in Wine, with two copies and with removing right after installing.

## Known gaps

- Neither installer is signed. macOS refuses the first start until it is allowed in System Settings, and Windows may warn.
- Installing and removing can leave a folder of about 29 KB in Windows' Temp folder.

## Not checked yet

- A real slow computer, a Windows PC with an Intel or AMD processor, an Intel Mac.
- A Windows user name with Vietnamese letters, and Windows' warning about a downloaded file.
