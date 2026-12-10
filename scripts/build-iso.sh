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
rm -rf "$OUT/iso" "$OUT/tmp" && mkdir -p "$OUT/tmp"

test -f "$OUT/repo/repodata/repomd.xml" || { echo "run scripts/build-packages.sh first" >&2; exit 1; }

# 1. Kickstart: local repo, optional proxy, flatten and validate.
sed "s|@BRUNO_REPO@|file://$OUT/repo|" distribution/kickstart/bruno-os-live.ks > "$KS_DIR/bruno-os-live.ks"
if [ -n "${https_proxy:-}" ]; then
  sed -i -E "s|^(url --url=https?://[^ ]+)|\1 --proxy=$https_proxy|; s|^(repo --name=updates .*)$|\1 --proxy=$https_proxy|" "$KS_DIR/bruno-os-live.ks"
fi
ksflatten -c "$KS_DIR/bruno-os-live.ks" -o "$KS_DIR/bruno-os-live.flat.ks"
ksvalidator -v F43 "$KS_DIR/bruno-os-live.flat.ks"

# 2. Live image.
livemedia-creator \
  --make-iso --no-virt \
  --ks "$KS_DIR/bruno-os-live.flat.ks" \
  --project "BRUNO OS" --releasever 43 \
  --volid "BRUNO-OS-${VERSION/./_}" \
  --iso-name "$ISO_NAME" \
  --dracut-conf distribution/iso/dracut-live.conf \
  --resultdir "$OUT/iso" --tmp "$OUT/tmp" \
  --logfile "$OUT/logs/livemedia.log"

cp /tmp/bruno-os-packages.txt "$OUT/iso/packages.txt" 2>/dev/null || :
(cd "$OUT/iso" && sha256sum "$ISO_NAME" > "$ISO_NAME.sha256")
ls -la "$OUT/iso"
