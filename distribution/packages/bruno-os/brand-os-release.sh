#!/bin/sh
# Applies BRUNO OS identity to /usr/lib/os-release while keeping Fedora
# compatibility fields (ID, VERSION_ID, PLATFORM_ID) untouched, so dnf,
# Flatpak and hardware enablement keep working. Re-run by an RPM trigger
# whenever fedora-release rewrites the file.
set -e
f=/usr/lib/os-release
[ -f "$f" ] || exit 0
VERSION="0.1"
sed -i \
  -e 's/^NAME=.*/NAME="BRUNO OS"/' \
  -e "s/^PRETTY_NAME=.*/PRETTY_NAME=\"BRUNO OS $VERSION Experimental\"/" \
  -e 's/^LOGO=.*/LOGO=bruno-os/' \
  -e 's|^HOME_URL=.*|HOME_URL="https://github.com/zaysauro/bruno-os"|' \
  -e 's|^DOCUMENTATION_URL=.*|DOCUMENTATION_URL="https://github.com/zaysauro/bruno-os/tree/main/docs"|' \
  -e 's|^SUPPORT_URL=.*|SUPPORT_URL="https://github.com/zaysauro/bruno-os/issues"|' \
  -e 's|^BUG_REPORT_URL=.*|BUG_REPORT_URL="https://github.com/zaysauro/bruno-os/issues"|' \
  -e 's/^VARIANT=.*/VARIANT="Experimental"/' \
  -e 's/^VARIANT_ID=.*/VARIANT_ID=bruno/' \
  -e 's/^DEFAULT_HOSTNAME=.*/DEFAULT_HOSTNAME="bruno-os"/' \
  "$f"
grep -q '^VARIANT=' "$f" || echo 'VARIANT="Experimental"' >> "$f"
grep -q '^VARIANT_ID=' "$f" || echo 'VARIANT_ID=bruno' >> "$f"
grep -q '^BRUNO_OS_VERSION=' "$f" && sed -i "s/^BRUNO_OS_VERSION=.*/BRUNO_OS_VERSION=$VERSION/" "$f" || echo "BRUNO_OS_VERSION=$VERSION" >> "$f"

# /etc/system-release names the product in Anaconda and GRUB
# (GRUB_DISTRIBUTOR). Point it at the BRUNO OS release file; /etc/fedora-release
# and /etc/redhat-release stay as shipped for compatibility.
if [ -f /usr/lib/bruno-release ]; then
  ln -sfn ../usr/lib/bruno-release /etc/system-release
fi
