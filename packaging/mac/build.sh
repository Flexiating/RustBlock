#!/bin/bash
# Makes target/package/RustBlock-<version>.dmg for Apple and Intel Macs. Runs on a Mac.
# Needs both Rust targets: rustup target add aarch64-apple-darwin x86_64-apple-darwin
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=11.0
targets=(aarch64-apple-darwin x86_64-apple-darwin)
out=target/package
stage=$out/mac
app=$stage/RustBlock.app
rm -rf "$stage"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

for target in "${targets[@]}"; do
    cargo build --release --locked --target "$target"
done
lipo -create -output "$app/Contents/MacOS/RustBlock" \
    target/aarch64-apple-darwin/release/rustblock target/x86_64-apple-darwin/release/rustblock
sed -e "s/VERSION/$version/" -e "s/MINIMUM/$MACOSX_DEPLOYMENT_TARGET/" \
    packaging/mac/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
cp assets/app-icon/rustblock.icns "$app/Contents/Resources/"
python3 packaging/licences.py aarch64-apple-darwin,x86_64-apple-darwin "$app/Contents/Resources/LICENSES.txt"
cp LICENSE "$app/Contents/Resources/LICENSE.txt"
cp "$app/Contents/Resources/"LICENSE*.txt "$stage/"

# Without a paid certificate this only keeps the app whole. Macs still warn at the first start.
codesign --force --sign - "$app"
codesign --verify --strict "$app"

ln -s /Applications "$stage/Applications"
dmg=$out/RustBlock-$version.dmg
hdiutil create -volname RustBlock -srcfolder "$stage" -format UDZO -ov "$dmg"
echo "$dmg"
