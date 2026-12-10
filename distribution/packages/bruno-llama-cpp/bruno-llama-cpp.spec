# BRUNO OS build of llama.cpp: CPU (runtime-dispatched variants) + Vulkan.
#
# Fedora's llama-cpp package targets ROCm (several GB of dependencies) and
# disables AVX/AVX2/FMA. BRUNO OS needs a small engine that is fast on any
# x86_64 CPU and can use any GPU with a Vulkan driver (Mesa: AMD, Intel;
# NVIDIA proprietary). Installed in a private prefix so it never conflicts
# with Fedora's llama-cpp.

%global tag b5904
%global prefixdir %{_libdir}/bruno-os/llama
%global __brp_check_rpaths %{nil}
%global _lto_cflags %{nil}

Name:           bruno-llama-cpp
Version:        0~%{tag}
Release:        1%{?dist}
Summary:        llama.cpp inference engine for BRUNO AI (CPU + Vulkan)
License:        MIT
URL:            https://github.com/ggml-org/llama.cpp
# Same upstream tarball as Fedora's llama-cpp SRPM.
Source0:        llama.cpp-%{tag}.tar.gz
ExclusiveArch:  x86_64 aarch64

BuildRequires:  cmake
BuildRequires:  ninja-build
BuildRequires:  gcc-c++
BuildRequires:  vulkan-headers
BuildRequires:  vulkan-loader-devel
BuildRequires:  glslc
Requires:       vulkan-loader

%description
llama.cpp (%{tag}) built for BRUNO OS: llama-server with CPU backends for
every x86_64 micro-architecture level (selected at runtime) and a Vulkan GPU
backend. Used by the BRUNO AI service to run GGUF models fully offline.

%prep
%autosetup -n llama.cpp-%{tag}
# Upstream passes non-literal format strings to fprintf (-Werror=format-security).
sed -i 's/fprintf(src, data.c_str());/fputs(data.c_str(), src);/; s/fprintf(src, len.c_str());/fputs(len.c_str(), src);/' \
    ggml/src/ggml-vulkan/vulkan-shaders/vulkan-shaders-gen.cpp

%build
%cmake -G Ninja \
    -DCMAKE_BUILD_TYPE=Release \
    -DBUILD_SHARED_LIBS=ON \
    -DGGML_NATIVE=OFF \
    -DGGML_BACKEND_DL=ON \
%ifarch x86_64
    -DGGML_CPU_ALL_VARIANTS=ON \
%endif
    -DGGML_VULKAN=ON \
    -DLLAMA_CURL=OFF \
    -DLLAMA_BUILD_TESTS=OFF \
    -DLLAMA_BUILD_EXAMPLES=OFF \
    -DLLAMA_BUILD_SERVER=ON \
    -DCMAKE_SKIP_BUILD_RPATH=OFF \
    -DCMAKE_BUILD_RPATH_USE_ORIGIN=ON \
    -DCMAKE_BUILD_RPATH='$ORIGIN'
%cmake_build

%install
install -d %{buildroot}%{prefixdir}
for f in %{_vpath_builddir}/bin/llama-server %{_vpath_builddir}/bin/llama-cli %{_vpath_builddir}/bin/llama-bench %{_vpath_builddir}/bin/*.so; do
    install -m 0755 "$f" %{buildroot}%{prefixdir}/
done

%files
%license LICENSE
%{prefixdir}/

%changelog
* Thu Dec 10 2026 BRUNO OS Team <devel@brunoos.org> - 0~b5904-1
- CPU (all variants, runtime dispatch) + Vulkan build for BRUNO OS 0.1
