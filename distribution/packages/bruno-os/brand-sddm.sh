#!/bin/sh
# Sets the BRUNO OS wallpaper on every installed SDDM Breeze theme.
for d in /usr/share/sddm/themes/*breeze*; do
  [ -d "$d" ] || continue
  cat > "$d/theme.conf.user" <<'CONF'
[General]
type=image
background=/usr/share/wallpapers/BrunoOS/contents/images/1920x1080.png
CONF
done
exit 0
