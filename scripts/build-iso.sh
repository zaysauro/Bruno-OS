#!/usr/bin/env bash
# Builds the BRUNO OS live ISO (run inside the builder container, privileged).
#   scripts/builder.sh run scripts/build-iso.sh
set -euo pipefail
cd /src
VERSION=0.1
ISO_NAME="bruno-os-${VERSION}-x86_64.iso"
OUT=/src/out
KS_DIR=$OUT/ks
mkdir -p "$KS_DIR" "$OUT/logs"
# Keep anaconda/lorax logs (they live in the container's /tmp).
trap 'cp -f /tmp/*.log "$OUT/logs/" 2>/dev/null || :' EXIT
rm -rf "$OUT/iso" "$OUT/tmp" && mkdir -p "$OUT/tmp"

test -f "$OUT/repo/repodata/repomd.xml" || { echo "run scripts/build-packages.sh first" >&2; exit 1; }

# 0. Build hosts whose kernel has no loadable-module support (some VMs/containers)
#    lack /proc/modules, which makes blivet (anaconda storage) crash. Patch the
#    builder container only; nothing of this reaches the image.
if [ ! -e /proc/modules ]; then
  blivet_util=$(python3 -c 'import blivet.util as u; print(u.__file__)')
  sed -i 's|    with open("/proc/modules") as f:|    if not os.path.exists("/proc/modules"):\n        return []\n    with open("/proc/modules") as f:|' "$blivet_util"
  echo "note: /proc/modules missing, blivet lsmod patched in builder"
fi

#    Same for hosts without a vfat driver: build the EFI image with mtools.
if ! grep -qw vfat /proc/filesystems && ! modprobe -q vfat 2>/dev/null; then
  command -v mcopy >/dev/null || dnf -y -q install mtools
  install -m 0755 infrastructure/build/helpers/mkefiboot-mtools /usr/sbin/mkefiboot
  echo "note: no vfat in kernel, using mtools-based mkefiboot in builder"
fi

# 1. Kickstart: local repo, optional proxy, flatten and validate.
FEDORA=$(cat distribution/FEDORA_RELEASE)
sed -e "s|@BRUNO_REPO@|file://$OUT/repo|" -e "s|@FEDORA@|$FEDORA|g" distribution/kickstart/bruno-os-live.ks > "$KS_DIR/bruno-os-live.ks"
if [ -n "${https_proxy:-}" ]; then
  sed -i -E "s|^(url --url=https?://[^ ]+)|\1 --proxy=$https_proxy|; s|^(repo --name=fedora-updates .*)$|\1 --proxy=$https_proxy|" "$KS_DIR/bruno-os-live.ks"
fi
ksflatten -c "$KS_DIR/bruno-os-live.ks" -o "$KS_DIR/bruno-os-live.flat.ks"
ksvalidator -v "F$FEDORA" "$KS_DIR/bruno-os-live.flat.ks"

# 2. Live image.
# Boot menu: show the BRUNO OS version ("Start BRUNO OS 0.1"), not the
# Fedora release lorax would use. Patched copy of the stock templates.
TPL="$OUT/lorax-templates"
rm -rf "$TPL"
cp -a /usr/share/lorax/templates.d/99-generic "$TPL"
sed -i "s/replace @VERSION@ '\${product.version}'/replace @VERSION@ '$VERSION'/" \
  "$TPL/live/x86.tmpl" "$TPL/live/efi.tmpl"
grep -q "replace @VERSION@ '$VERSION'" "$TPL/live/x86.tmpl"
grep -q "replace @VERSION@ '$VERSION'" "$TPL/live/efi.tmpl"

livemedia-creator \
  --make-iso --no-virt \
  --ks "$KS_DIR/bruno-os-live.flat.ks" \
  --project "BRUNO OS" --releasever "$FEDORA" \
  --lorax-templates "$TPL" \
  --volid "BRUNO-OS-${VERSION/./_}" \
  --iso-name "$ISO_NAME" \
  --dracut-conf distribution/iso/dracut-live.conf \
  --resultdir "$OUT/iso" --tmp "$OUT/tmp" \
  --logfile "$OUT/logs/livemedia.log"

# livemedia-creator leaves the image at images/boot.iso in some versions.
[ -f "$OUT/iso/$ISO_NAME" ] || mv "$OUT/iso/images/boot.iso" "$OUT/iso/$ISO_NAME"
(cd "$OUT/iso" && sha256sum "$ISO_NAME" > "$ISO_NAME.sha256")
ls -la "$OUT/iso"
