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

echo "==> System logos (bruno-os-logos: replaces fedora-logos, provides system-logos)"
# Same file names as fedora-logos, so Anaconda, Plasma, kinfocenter and the
# login screen show BRUNO OS artwork without patching those packages.
SYM=branding/logo/bruno-symbol.svg
WM=branding/logo/bruno-wordmark.svg
wm() { # wordmark centred on a transparent canvas: wm WIDTH HEIGHT OUT
  rsvg-convert -w "$1" "$WM" | magick - -background none -gravity center -extent "$1x$2" "$STAGE/$3"
}
H=usr/share/icons/hicolor
for s in 16 22 24 32 36 48 96 256; do
  mkdir -p "$STAGE/$H/${s}x${s}/places" "$STAGE/$H/${s}x${s}/apps"
  rsvg-convert -w $s -h $s "$SYM" -o "$STAGE/$H/${s}x${s}/places/start-here-kde-fedora.png"
  cp "$STAGE/$H/${s}x${s}/places/start-here-kde-fedora.png" "$STAGE/$H/${s}x${s}/places/start-here.png"
  cp "$STAGE/$H/${s}x${s}/places/start-here-kde-fedora.png" "$STAGE/$H/${s}x${s}/apps/fedora-logo-icon.png"
done
inst "$SYM" "$H/scalable/places/start-here.svg"
inst "$SYM" "$H/scalable/apps/start-here.svg"
inst "$SYM" "$H/scalable/apps/fedora-logo-icon.svg"
inst "$SYM" "$H/scalable/apps/anaconda.svg"
inst "$SYM" "$H/scalable/apps/org.fedoraproject.AnacondaInstaller.svg"
inst "$SYM" "$H/48x48/apps/org.fedoraproject.AnacondaInstaller.svg"
inst "$SYM" "$H/symbolic/apps/org.fedoraproject.AnacondaInstaller-symbolic.svg"
inst "$SYM" usr/share/icons/breeze/apps/48/org.fedoraproject.AnacondaInstaller.svg
inst "$SYM" usr/share/icons/breeze-dark/apps/48/org.fedoraproject.AnacondaInstaller.svg
rsvg-convert -w 48 -h 48 "$SYM" -o "$STAGE/$H/48x48/apps/anaconda.png"
mkdir -p "$STAGE/etc" "$STAGE/usr/share/plymouth/themes/spinner"
rsvg-convert -w 16 -h 16 "$SYM" -o "$STAGE/etc/favicon.png"
wm 400 115 usr/share/pixmaps/system-logo-white.png
wm 400 115 usr/share/pixmaps/fedora-logo.png
wm 280 80 usr/share/pixmaps/fedora_logo_med.png
wm 280 80 usr/share/pixmaps/fedora_whitelogo_med.png
wm 280 80 usr/share/pixmaps/fedora-gdm-logo.png
wm 140 40 usr/share/pixmaps/fedora-logo-small.png
wm 400 115 usr/share/pixmaps/fedora-logo-sprite.png
inst "$WM" usr/share/pixmaps/fedora_whitelogo.svg
inst "$WM" usr/share/pixmaps/fedora-logo-sprite.svg
wm 200 58 usr/share/plymouth/themes/spinner/watermark.png
A=usr/share/anaconda/pixmaps
mkdir -p "$STAGE/$A"
magick -size 406x767 gradient:'#111A3A'-'#060B1A' "$STAGE/$A/sidebar-bg.png"
wm 150 69 "$A/sidebar-logo.png"
magick -size 132x1040 gradient:'#111A3A'-'#2B2366' -rotate -90 "$STAGE/$A/topbar-bg.png"
wm 119 36 "$A/anaconda_header.png"
inst distribution/anaconda/bruno-os.css "$A/bruno-os.css"
inst distribution/packages/bruno-os/bruno-release usr/lib/bruno-release

inst distribution/packages/bruno-os/brand-os-release.sh usr/libexec/bruno-os/brand-os-release 0755
inst distribution/anaconda/bruno-os.conf etc/anaconda/profile.d/bruno-os.conf
inst distribution/plasmalogin/10-bruno-os.conf etc/plasmalogin.conf.d/10-bruno-os.conf
inst distribution/packages/bruno-os/brand-sddm.sh usr/libexec/bruno-os/brand-sddm 0755
if [ -f .cache/flathub.flatpakrepo ]; then
  inst .cache/flathub.flatpakrepo usr/share/bruno-os/flathub.flatpakrepo
fi

echo "==> Starter AI models (optional)"
if [ -d .cache/starter-models ]; then
  for m in .cache/starter-models/*.gguf; do inst "$m" "usr/share/bruno-os/models/$(basename "$m")"; done
fi

echo "==> Staged $(find "$STAGE" -type f | wc -l) files"
