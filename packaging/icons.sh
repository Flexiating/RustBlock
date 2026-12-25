#!/bin/bash
# Makes the icon files from the drawings in assets/app-icon. Only needed after changing those.
# Needs rsvg-convert, icotool (icoutils) png2icns (icnsutils) and Pillow for Python.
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
rsvg-convert -w 300 -h 300 windows.svg -o "$work/globe.png"
python3 - "$work" <<'END'
import sys
from PIL import Image
work = sys.argv[1]
# The icon of the window: plain pixels, so that RustBlock needs no code to read pictures.
open("window.rgba", "wb").write(Image.open(f"{work}/w64.png").convert("RGBA").tobytes())
# The side of the installer's last page, three times its size for sharp screens.
side = Image.new("RGB", (492, 942), "#141415")
globe = Image.open(f"{work}/globe.png").convert("RGBA")
side.paste(globe, (96, 300), globe)
side.save("installer.bmp")
END
