#!/usr/bin/env bash
# Renders packaging/macos/AppIcon.iconset from the icon masters of #35
# (crates/app/assets/icons). The PNGs are committed, so a bundle build needs
# only iconutil. Needs rsvg-convert (brew install librsvg). Size bands of the
# AppIcons board: 256 px and above from default.svg (64 cells), 128 px from
# tier-128.svg (32 cells), 64 px and below from tier-64.svg (16x16 drawing).
set -euo pipefail
cd "$(dirname "$0")/.."

icons=crates/app/assets/icons
set_dir=packaging/macos/AppIcon.iconset
mkdir -p "$set_dir"

# render <pixels> <master> <file name>
render() {
  rsvg-convert --width "$1" --height "$1" "$icons/$2" --output "$set_dir/$3"
}

render 16 tier-64.svg icon_16x16.png
render 32 tier-64.svg icon_16x16@2x.png
render 32 tier-64.svg icon_32x32.png
render 64 tier-64.svg icon_32x32@2x.png
render 128 tier-128.svg icon_128x128.png
render 256 default.svg icon_128x128@2x.png
render 256 default.svg icon_256x256.png
render 512 default.svg icon_256x256@2x.png
render 512 default.svg icon_512x512.png
render 1024 default.svg icon_512x512@2x.png
echo "iconset written to $set_dir"
