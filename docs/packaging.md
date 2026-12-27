# Making the installers

| | Windows | Mac |
|---|---|---|
| Command | `packaging/windows/build.sh`, on Linux | `packaging/mac/build.sh`, on a Mac |
| Result in `target/package/` | `RustBlock-<version>-windows.exe` | `RustBlock-<version>.dmg` |
| Holds | The program, GCC, GDB, licences | One program for Apple and Intel Macs, licences |

What each needs is at the top of its script. The version comes from `Cargo.toml`. Neither result is signed, so both systems warn at the first start. Both scripts take the folders of the computer out of the program (`--remap-path-prefix`), so that no account name is shared.

**False virus alarms.** An unsigned program that few people have started is judged by guesses, and two scanners on VirusTotal took 0.2.0 for malware (`Wacatac.C!ml` of Microsoft; `ml` stands for machine learning). What the build does about it: the program and the installer say who made them and which version they are (`build.rs`, `installer.nsi`), the manifest `assets/app-icon/rustblock.manifest` says that no administrator rights are asked for, and nothing is packed. Before a release, scan the installer with an up-to-date Windows Defender. To check that a program came from this source, build its commit again with the same Rust: only the time, the checksum, the build folder and the order of the import table may differ. Only a signature gives the program a known publisher.

## The Windows installer from GitHub

[`windows-installer.yml`](../.github/workflows/windows-installer.yml) runs `packaging/windows/build.sh` on GitHub's computers: for every tag `v…`, for pull requests that change the packaging or the dependencies, and by hand (Actions > Windows installer > Run workflow). It takes about ten minutes. The installer is at the bottom of the page of that run, in `windows-installer-unsigned.zip`, and the checksum is on the same page. A tag that differs from the version in `Cargo.toml` fails.

For a release, publish the installer of the tag's run, not one that was built on someone's computer, and put a link to the [code signing policy](../README.md#code-signing-policy) in the release notes: SignPath wants that term on the download page too. The workflow does not make the release, and the `.dmg` is still built on a Mac.

## Signing with SignPath

Not set up. [SignPath Foundation](https://signpath.org/terms.html) decides about the application first, then gives the organization ID and the names that the workflow needs. What it asks for and RustBlock has: an open source licence, a build from this repository, the policy in the README, an uninstaller, and the same product name and version in every file. After it accepts:

1. The formats that SignPath [can look into](https://docs.signpath.io/artifact-configuration/reference) don't include NSIS installers. So sign `RustBlock.exe` and the uninstaller first, then make the installer around them and sign that. NSIS gives out the uninstaller with `!uninstfinalize`.
2. Keep the API token as a secret of the repository, `SIGNPATH_API_TOKEN`, never in a file.
3. GCC and GDB keep the state they have in MSYS2. Never sign them with our certificate.
4. Remove "not signed yet" from the README.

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
