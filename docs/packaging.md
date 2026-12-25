# Making the installers

| | Windows | Mac |
|---|---|---|
| Command | `packaging/windows/build.sh`, on Linux | `packaging/mac/build.sh`, on a Mac |
| Result in `target/package/` | `RustBlock-<version>-windows.exe` | `RustBlock-<version>.dmg` |
| Holds | The program, GCC, GDB, licences | One program for Apple and Intel Macs, licences |

What each needs is at the top of its script. The version comes from `Cargo.toml`. Neither result is signed, so both systems warn at the first start. Both scripts take the folders of the computer out of the program (`--remap-path-prefix`), so that no account name is shared.

**False virus alarms.** An unsigned program that few people have started is judged by guesses, and two scanners on VirusTotal took 0.2.0 for malware (`Wacatac.C!ml` of Microsoft; `ml` stands for machine learning). What the build does about it: the program and the installer say who made them and which version they are (`build.rs`, `installer.nsi`), the manifest `assets/app-icon/rustblock.manifest` says that no administrator rights are asked for, and nothing is packed. Before a release, scan the installer with an up-to-date Windows Defender. To check that a program came from this source, build its commit again with the same Rust: only the time, the checksum, the build folder and the order of the import table may differ. Only a signature gives the program a known publisher.

## The C++ compiler for Windows

`packaging/windows/compiler.txt` lists the MSYS2 packages (UCRT64) with their checksums, and `compiler.py` keeps only what compiling and debugging one C++ file needs: about 350 MB of 840 MB.

- The folder must be called `ucrt64`. GCC looks for the headers of Windows through that name.
- It lies in `compiler\` so that installing into a folder such as `C:\msys64` can't replace someone's own `ucrt64`.
- GCC does not work below a folder with Vietnamese letters. The installer then proposes `C:\RustBlock`, and refuses such a folder.
- After changing the packages, or what is left out, try on Windows: `bits/stdc++.h`, `pb_ds`, threads, `-O2`, `-Wl,--stack`, `-static`, and a breakpoint with a `vector` and a `map` on screen.

## Licences

RustBlock is under GPL 3. Whoever gets an installer must be able to get the source of that version, so tag the commit it was made from, and make the source available together with the installer. `packaging/licences.py` collects the licence texts of everything inside into `LICENSES.txt`, which for Windows also names the source packages of GCC and GDB.

## Known limits

- On a Mac, files can't be opened with RustBlock from Finder, because Floem does not pass them on. Dragging a file onto the window works.
- Installing and removing never touch the settings and unsaved work. Removing deletes the programs that RustBlock built.
- Wine is good enough for a first check of the installer. It needs `wine32`, because the installer is a 32-bit program.
