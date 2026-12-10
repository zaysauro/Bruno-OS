#!/usr/bin/env bash
# Builds all BRUNO OS components inside the builder container and installs
# them into out/stage/ with the final filesystem layout (packaged by
# distribution/packages/bruno-os/bruno-os.spec).
set -euo pipefail
cd /src
STAGE=/src/out/stage
rm -rf "$STAGE" && mkdir -p "$STAGE"
inst() { install -D -m "${3:-0644}" "$1" "$STAGE/$2"; }

echo "==> Rust (bruno-aid, bruno)"
export CARGO_TARGET_DIR=/src/out/target-fedora
cargo build --release --locked ${CARGO_OFFLINE:+--offline} -p bruno-ai -p bruno-cli
inst "$CARGO_TARGET_DIR/release/bruno-aid" usr/bin/bruno-aid 0755
inst "$CARGO_TARGET_DIR/release/bruno" usr/bin/bruno 0755

echo "==> Qt host (bruno-app)"
cmake -S desktop/shell/host -B out/build-host -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr >/dev/null
ninja -C out/build-host
inst out/build-host/bruno-app usr/bin/bruno-app 0755

echo "==> QML apps and design system"
D=usr/share/bruno-os
for f in desktop/shell/qml/BrunoUI/*; do inst "$f" "$D/qml/BrunoUI/$(basename "$f")"; done
inst desktop/welcome/main.qml "$D/apps/welcome/main.qml"
inst desktop/ai-panel/main.qml "$D/apps/ai/main.qml"
inst applications/calculator/main.qml "$D/apps/calculator/main.qml"
inst applications/calculator/calc.js "$D/apps/calculator/calc.js"
for f in desktop/shell/applications/org.brunoos.{ai,calculator,welcome}.desktop; do
  inst "$f" "usr/share/applications/$(basename "$f")"
done
inst desktop/shell/applications/org.brunoos.welcome-autostart.desktop etc/xdg/autostart/org.brunoos.welcome-autostart.desktop

echo "==> AI service"
inst ai/daemon/data/ai.toml etc/bruno-os/ai.toml
inst ai/daemon/systemd/bruno-ai.service usr/lib/systemd/user/bruno-ai.service
inst ai/daemon/systemd/80-bruno-os.preset usr/lib/systemd/user-preset/80-bruno-os.preset

echo "==> Branding"
for i in bruno-os org.brunoos.ai org.brunoos.calculator; do
  inst "branding/icons/$i.svg" "usr/share/icons/hicolor/scalable/apps/$i.svg"
  for s in 48 64 128 256; do
    mkdir -p "$STAGE/usr/share/icons/hicolor/${s}x${s}/apps"
    rsvg-convert -w $s -h $s "branding/icons/$i.svg" -o "$STAGE/usr/share/icons/hicolor/${s}x${s}/apps/$i.png"
  done
done
mkdir -p "$STAGE/usr/share/pixmaps"
rsvg-convert -w 256 branding/logo/bruno-symbol.svg -o "$STAGE/usr/share/pixmaps/bruno-os.png"
inst branding/logo/bruno-wordmark.svg usr/share/bruno-os/branding/bruno-wordmark.svg
inst branding/palette.json usr/share/bruno-os/branding/palette.json

W=usr/share/wallpapers/BrunoOS
inst branding/themes/wallpaper-metadata.json "$W/metadata.json"
mkdir -p "$STAGE/$W/contents/images"
for r in 3840x2160 2560x1440 1920x1080 1366x768; do
  rsvg-convert -w "${r%x*}" -h "${r#*x}" branding/wallpapers/bruno-aurora.svg -o "$STAGE/$W/contents/images/$r.png"
done
rsvg-convert -w 400 -h 225 branding/wallpapers/bruno-aurora.svg -o "$STAGE/$W/contents/screenshot.png"

inst branding/themes/BrunoDark.colors usr/share/color-schemes/BrunoDark.colors
LNF=usr/share/plasma/look-and-feel/org.brunoos.desktop
(cd branding/themes/plasma/look-and-feel/org.brunoos.desktop && find . -type f) | while read -r f; do
  inst "branding/themes/plasma/look-and-feel/org.brunoos.desktop/$f" "$LNF/$f"
done
mkdir -p "$STAGE/$LNF/contents/splash/images" "$STAGE/$LNF/contents/previews"
rsvg-convert -w 320 branding/logo/bruno-symbol.svg -o "$STAGE/$LNF/contents/splash/images/logo.png"
rsvg-convert -w 600 -h 338 branding/wallpapers/bruno-aurora.svg -o "$STAGE/$LNF/contents/previews/preview.png"
cp "$STAGE/$LNF/contents/previews/preview.png" "$STAGE/$LNF/contents/previews/fullscreenpreview.jpg"
for f in branding/themes/xdg/*; do inst "$f" "usr/share/bruno-os/xdg/$(basename "$f")"; done
inst branding/themes/plasma-env/bruno-os.sh etc/xdg/plasma-workspace/env/bruno-os.sh

P=usr/share/plymouth/themes/bruno
inst branding/boot-animation/plymouth/bruno.plymouth "$P/bruno.plymouth"
inst branding/boot-animation/plymouth/bruno.script "$P/bruno.script"
rsvg-convert -w 320 branding/logo/bruno-symbol.svg -o "$STAGE/$P/logo.png"
magick -size 8x4 xc:'#1A2550' "$STAGE/$P/track.png"
magick -size 8x4 gradient:'#38D5FF'-'#8B5CF6' -rotate 90 "$STAGE/$P/fill.png"

inst distribution/packages/bruno-os/brand-os-release.sh usr/libexec/bruno-os/brand-os-release 0755
inst distribution/anaconda/bruno-os.conf etc/anaconda/profile.d/bruno-os.conf
inst distribution/packages/bruno-os/brand-sddm.sh usr/libexec/bruno-os/brand-sddm 0755
if [ -f .cache/flathub.flatpakrepo ]; then
  inst .cache/flathub.flatpakrepo usr/share/bruno-os/flathub.flatpakrepo
fi

echo "==> Starter AI models (optional)"
if [ -d .cache/starter-models ]; then
  for m in .cache/starter-models/*.gguf; do inst "$m" "usr/share/bruno-os/models/$(basename "$m")"; done
fi

echo "==> Staged $(find "$STAGE" -type f | wc -l) files"
