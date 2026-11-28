#!/bin/sh
set -e
cd "$(dirname "$0")/../crates/app/assets"
source=brand/veiled-clipit-icon.png
mkdir -p glyph-icon tray
for s in 16 22 24 32 48 64 96 128 192 256; do
    magick "$source" -resize "${s}x${s}" -gravity center -background none -extent "${s}x${s}" "glyph-icon/$s.png"
done
for s in 16 20 24 28 32 40 48 64; do
    magick "$source" -resize "${s}x${s}" -gravity center -background none -extent "${s}x${s}" "tray/glyph-$s.png"
    dot=$((s * 27 / 100))
    [ "$dot" -lt 4 ] && dot=4
    inset=$((s * 4 / 100))
    [ "$inset" -lt 1 ] && inset=1
    cx=$((s - inset - dot / 2))
    cy=$((inset + dot / 2))
    edge=$((cy - dot / 2))
    for state in clipping:3DD68C recording:FF5050 streaming:A970FF; do
        name=${state%%:*}
        colour=${state##*:}
        magick "tray/glyph-$s.png" -fill "#$colour" -stroke '#07101f' -strokewidth 1 -draw "circle $cx,$cy $cx,$edge" "tray/$name-$s.png"
    done
done
magick "$source" -resize 1024x1024 -gravity center -background none -extent 1024x1024 icon-1024.png
magick "$source" -resize 1024x1024 -gravity center -background none -extent 1024x1024 glyph.png
magick "$source" -resize 36x36 -gravity center -background none -extent 36x36 tray-mac.png
echo "CLIPIT icons made"
