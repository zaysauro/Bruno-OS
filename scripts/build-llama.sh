#!/usr/bin/env bash
# Builds the bruno-llama-cpp RPM inside the builder container.
# The source tarball comes from Fedora's own llama-cpp SRPM (same upstream tag).
set -euo pipefail
cd /src
mkdir -p .cache/srpm out/rpmbuild/SOURCES out/rpms
cp infrastructure/build/fedora-pinned.repo /etc/yum.repos.d/
TAG=$(awk '/^%global tag/{print $3}' distribution/packages/bruno-llama-cpp/bruno-llama-cpp.spec)
if [ ! -f ".cache/srpm/llama.cpp-$TAG.tar.gz" ]; then
  (cd .cache/srpm && dnf -q download --source --enablerepo=bruno-fedora-source,bruno-fedora-updates-source llama-cpp \
     && rpm2cpio llama-cpp-*.src.rpm | cpio -idm --quiet "llama.cpp-$TAG.tar.gz")
fi
cp ".cache/srpm/llama.cpp-$TAG.tar.gz" out/rpmbuild/SOURCES/
dnf -y -q builddep distribution/packages/bruno-llama-cpp/bruno-llama-cpp.spec
rpmbuild -bb --define "_topdir /src/out/rpmbuild" --define "_smp_build_ncpus $(nproc)" \
  distribution/packages/bruno-llama-cpp/bruno-llama-cpp.spec
find out/rpmbuild/RPMS -name 'bruno-llama-cpp-*.rpm' -not -name '*debug*' -exec cp {} out/rpms/ \;
ls -la out/rpms
