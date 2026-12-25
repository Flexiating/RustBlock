#!/bin/bash
# Makes target/package/RustBlock-<version>-windows.exe, the Windows installer. Runs on Linux.
# Needs the Rust target x86_64-pc-windows-gnu and, on Debian or Ubuntu:
#   apt install nsis zstd python3 mingw-w64
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
target=x86_64-pc-windows-gnu
out=target/package
files=$out/windows
rm -rf "$files"
mkdir -p "$files"

# Else the program holds the folders that it was built in.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/rustblock"
cargo build --release --locked --target "$target"
cp "target/$target/release/rustblock.exe" "$files/RustBlock.exe"
python3 packaging/windows/compiler.py \
    "$out/downloads" "$files/compiler/ucrt64" "$out/compiler-licences"

names=()
for folder in "$out"/compiler-licences/*/; do
    name=$(basename "$folder")
    [ "$name" = SOURCES-LICENSE ] && name="Source code of the C++ compiler"
    names+=("$name=$folder")
done
python3 packaging/licences.py "$target" "$files/LICENSES.txt" "${names[@]}"
sed 's/$/\r/' LICENSE > "$files/LICENSE.txt"

# The name must not be setup.exe: Windows loads other files from Downloads for that name.
installer=$out/RustBlock-$version-windows.exe
makensis -V2 -INPUTCHARSET UTF8 "-DVERSION=$version" "-DFILES=$PWD/$files" "-DROOT=$PWD" \
    "-DOUTPUT=$PWD/$installer" packaging/windows/installer.nsi
ls -lh "$installer"
