# BRUNO OS — platform packages.
#
# Built from a staged tree produced by scripts/stage.sh (which compiles the
# Rust and Qt components inside the Fedora builder container):
#   rpmbuild -bb --define "stagedir /src/out/stage" bruno-os.spec

%global debug_package %{nil}
%{!?stagedir: %global stagedir %{_topdir}/../stage}

Name:           bruno-os
Version:        0.1.0
Release:        1%{?dist}
Summary:        BRUNO OS — a personal AI operating system
License:        GPL-3.0-or-later
URL:            https://github.com/zaysauro/bruno-os
BuildArch:      x86_64

BuildRequires:  systemd-rpm-macros

Requires:       bruno-ai = %{version}-%{release}
Requires:       bruno-os-apps = %{version}-%{release}
Requires:       bruno-os-branding = %{version}-%{release}

%description
Meta package that installs the BRUNO OS platform on top of Fedora with KDE
Plasma: the BRUNO AI service, BRUNO applications and the BRUNO OS identity.

%package -n bruno-ai
Summary:        BRUNO AI — native local AI service and CLI
Requires:       bruno-llama-cpp
Requires:       poppler-utils
%{?systemd_requires}

%description -n bruno-ai
The BRUNO AI daemon (bruno-aid, a per-user systemd service) and the `bruno`
command-line client. Runs language models locally with llama.cpp (or
Ollama), keeps persistent memory in SQLite, indexes documents for semantic
search and offers permissioned tools with an audit log.

%package -n bruno-ai-starter-models
Summary:        Small starter models so BRUNO AI works offline out of the box
Requires:       bruno-ai = %{version}-%{release}
License:        Apache-2.0

%description -n bruno-ai-starter-models
Qwen2.5 0.5B Instruct (chat) and all-MiniLM-L6-v2 (embeddings), both
Apache-2.0, quantized GGUF. Larger models for the LITE, STANDARD and
ADVANCED profiles are downloaded on demand.

%package -n bruno-os-apps
Summary:        BRUNO OS applications (Welcome, AI, Calculator)
Requires:       qt6-qtdeclarative
Requires:       qt6-qtsvg
Requires:       glib2
Requires:       rsms-inter-fonts
Requires:       bruno-os-branding = %{version}-%{release}

%description -n bruno-os-apps
bruno-app (Qt 6 / QML host), the BrunoUI design system, the welcome
screen, the BRUNO AI chat window and the BRUNO Calculator.

%package -n bruno-os-branding
Summary:        BRUNO OS visual identity
Requires:       plymouth-plugin-script
Requires:       rsms-inter-fonts
Requires:       bruno-os-logos = %{version}-%{release}

%description -n bruno-os-branding
Logo, icons, wallpapers, the BrunoDark color scheme, the Plasma
look-and-feel (dock layout and splash), the Plymouth boot animation and
the BRUNO OS identity in os-release.

%package -n bruno-os-logos
Summary:        BRUNO OS logos for the system (replaces fedora-logos)
BuildArch:      noarch
Provides:       system-logos = %{version}-%{release}
Conflicts:      fedora-logos
Conflicts:      generic-logos

%description -n bruno-os-logos
BRUNO OS artwork installed under the file names other packages expect from
the system logos package: start menu and installer icons, the logo shown in
System Information, the installer sidebar and header, and the boot
watermark.

%prep
test -x %{stagedir}/usr/bin/bruno-aid || { echo "run scripts/stage.sh first"; exit 1; }

%build

%install
cp -a %{stagedir}/. %{buildroot}/

%post -n bruno-ai
%systemd_user_post bruno-ai.service

%preun -n bruno-ai
%systemd_user_preun bruno-ai.service

%post -n bruno-os-branding
%{_libexecdir}/bruno-os/brand-os-release || :
%{_libexecdir}/bruno-os/brand-sddm || :
%{_libexecdir}/bruno-os/brand-chromium || :

%triggerin -n bruno-os-branding -- chromium
%{_libexecdir}/bruno-os/brand-chromium || :

%triggerin -n bruno-os-branding -- fedora-release-common
%{_libexecdir}/bruno-os/brand-os-release || :

%triggerin -n bruno-os-branding -- sddm-breeze
%{_libexecdir}/bruno-os/brand-sddm || :

%files

%files -n bruno-ai
%{_bindir}/bruno-aid
%{_bindir}/bruno
%dir %{_sysconfdir}/bruno-os
%config(noreplace) %{_sysconfdir}/bruno-os/ai.toml
%{_userunitdir}/bruno-ai.service
%{_userpresetdir}/80-bruno-os.preset

%files -n bruno-ai-starter-models
%dir %{_datadir}/bruno-os/models
%{_datadir}/bruno-os/models/*.gguf

%files -n bruno-os-apps
%{_bindir}/bruno-app
%{_datadir}/bruno-os/apps/
%{_datadir}/bruno-os/qml/
%{_datadir}/applications/org.brunoos.*.desktop
%{_sysconfdir}/xdg/autostart/org.brunoos.welcome-autostart.desktop

%files -n bruno-os-branding
%dir %{_datadir}/bruno-os
%{_datadir}/bruno-os/branding/
%{_datadir}/bruno-os/xdg/
%{_datadir}/bruno-os/flathub.flatpakrepo
%{_datadir}/icons/hicolor/*/apps/bruno-os.*
%{_datadir}/icons/hicolor/*/apps/org.brunoos.*
%{_datadir}/pixmaps/bruno-os.png
%{_datadir}/wallpapers/BrunoOS/
%{_datadir}/color-schemes/BrunoDark.colors
%{_datadir}/plasma/look-and-feel/org.brunoos.desktop/
%{_datadir}/plymouth/themes/bruno/
%{_sysconfdir}/xdg/plasma-workspace/env/bruno-os.sh
%dir %{_sysconfdir}/anaconda
%dir %{_sysconfdir}/anaconda/profile.d
%config(noreplace) %{_sysconfdir}/anaconda/profile.d/bruno-os.conf
%dir %{_libexecdir}/bruno-os
%{_libexecdir}/bruno-os/brand-os-release
%{_libexecdir}/bruno-os/brand-sddm
%{_libexecdir}/bruno-os/brand-chromium
%{_prefix}/lib/bruno-release
%dir %{_sysconfdir}/plasmalogin.conf.d
%config(noreplace) %{_sysconfdir}/plasmalogin.conf.d/10-bruno-os.conf

%files -n bruno-os-logos
%config(noreplace) %{_sysconfdir}/favicon.png
%{_datadir}/icons/hicolor/*/places/start-here-kde-fedora.png
%{_datadir}/icons/hicolor/*/places/start-here.png
%{_datadir}/icons/hicolor/*/apps/fedora-logo-icon.png
%{_datadir}/icons/hicolor/scalable/places/start-here.svg
%{_datadir}/icons/hicolor/scalable/apps/start-here.svg
%{_datadir}/icons/hicolor/scalable/apps/fedora-logo-icon.svg
%{_datadir}/icons/hicolor/scalable/apps/anaconda.svg
%{_datadir}/icons/hicolor/48x48/apps/anaconda.png
%{_datadir}/icons/hicolor/*/apps/org.fedoraproject.AnacondaInstaller*.svg
%{_datadir}/pixmaps/system-logo-white.png
%{_datadir}/pixmaps/fedora-logo.png
%{_datadir}/pixmaps/fedora_logo_med.png
%{_datadir}/pixmaps/fedora_whitelogo_med.png
%{_datadir}/pixmaps/fedora_whitelogo.svg
%{_datadir}/pixmaps/fedora-gdm-logo.png
%{_datadir}/pixmaps/fedora-logo-small.png
%{_datadir}/pixmaps/fedora-logo-sprite.png
%{_datadir}/pixmaps/fedora-logo-sprite.svg
%{_datadir}/plymouth/themes/spinner/watermark.png
%dir %{_datadir}/anaconda
%dir %{_datadir}/anaconda/pixmaps
%{_datadir}/anaconda/pixmaps/sidebar-bg.png
%{_datadir}/anaconda/pixmaps/sidebar-logo.png
%{_datadir}/anaconda/pixmaps/topbar-bg.png
%{_datadir}/anaconda/pixmaps/anaconda_header.png
%{_datadir}/anaconda/pixmaps/bruno-os.css

%changelog
* Thu Dec 10 2026 BRUNO OS contributors <bruno-os@users.noreply.github.com> - 0.1.0-1
- BRUNO OS 0.1 Experimental
- bruno-os-logos replaces fedora-logos; BRUNO login screen on Plasma Login Manager
- Chromium opens the new tab page instead of the Fedora start page
