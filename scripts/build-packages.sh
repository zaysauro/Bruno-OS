#!/usr/bin/env bash
# Builds every BRUNO OS RPM into out/repo (run inside the builder container).
set -euo pipefail
cd /src
mkdir -p out/rpms out/repo .cache

# Flathub remote definition shipped in bruno-os-branding.
if [ ! -s .cache/flathub.flatpakrepo ]; then
  curl -fsSL https://dl.flathub.org/repo/flathub.flatpakrepo -o .cache/flathub.flatpakrepo
fi

scripts/stage.sh
rpmbuild -bb --define "_topdir /src/out/rpmbuild" --define "stagedir /src/out/stage" \
  distribution/packages/bruno-os/bruno-os.spec
find out/rpmbuild/RPMS -name '*.rpm' -not -name '*debug*' -exec cp -u {} out/rpms/ \;

rm -rf out/repo && mkdir -p out/repo
cp out/rpms/*.rpm out/repo/
createrepo_c -q out/repo
echo "==> Repository:"
ls -la out/repo
