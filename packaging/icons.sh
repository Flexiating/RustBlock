#!/bin/bash
# Makes the icon files from the drawings in assets/app-icon. Only needed after changing those.
# Needs rsvg-convert, icotool (icoutils) and png2icns (icnsutils).
set -euo pipefail
cd "$(dirname "$0")/../assets/app-icon"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
for size in 16 20 24 32 40 48 64 256; do
    rsvg-convert -w $size -h $size windows.svg -o "$work/w$size.png"
done
icotool -c -o rustblock.ico $(printf "$work/w%s.png " 16 20 24 32 40 48 64) --raw="$work/w256.png"
for size in 16 32 128 256 512 1024; do
    rsvg-convert -w $size -h $size mac.svg -o "$work/m$size.png"
done
png2icns rustblock.icns "$work"/m*.png
