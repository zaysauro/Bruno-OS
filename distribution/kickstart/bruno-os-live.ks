# BRUNO OS 0.1 Experimental — live image (Fedora @FEDORA@, KDE Plasma 6, x86_64)
#
# Build with:  scripts/build-iso.sh
# The @BRUNO_REPO@ placeholder is replaced by the local package repository
# produced by scripts/build-packages.sh.

lang pt_BR.UTF-8
keyboard --vckeymap=br --xlayouts='br'
timezone America/Sao_Paulo --utc
selinux --enforcing
firewall --enabled --service=mdns
xconfig --startxonboot
zerombr
clearpart --all
part / --size 15360 --fstype ext4
services --enabled=NetworkManager,ModemManager,livesys,livesys-late --disabled=sshd
network --bootproto=dhcp --device=link --activate
rootpw --lock
shutdown

url --url=https://dl.fedoraproject.org/pub/fedora/linux/releases/@FEDORA@/Everything/x86_64/os/
repo --name=fedora-updates --baseurl=https://dl.fedoraproject.org/pub/fedora/linux/updates/@FEDORA@/Everything/x86_64/
repo --name=bruno --baseurl=@BRUNO_REPO@ --cost=10

%packages
@^kde-desktop-environment
@anaconda-tools
anaconda-live
livesys-scripts
dracut-live
kernel
kernel-modules
kernel-modules-extra
langpacks-pt_BR
langpacks-en

# BRUNO OS platform
bruno-os
bruno-ai
bruno-ai-starter-models
bruno-os-apps
bruno-os-branding
bruno-os-logos
bruno-llama-cpp
plymouth-plugin-script
rsms-inter-fonts
poppler-utils
mesa-vulkan-drivers
vulkan-loader

# Applications
chromium
libreoffice-writer
libreoffice-calc
libreoffice-impress
libreoffice-langpack-pt-BR
okular
gimp
vlc
thunderbird
dolphin
konsole
kate
ark
gwenview
spectacle
plasma-discover
plasma-discover-flatpak
flatpak

# Not needed on the live image
-@dial-up
-@input-methods
-kde-l10n*
-plasma-welcome-fedora
-plasma-welcome
# Fedora artwork: replaced by bruno-os-logos (provides system-logos).
-fedora-logos
-generic-logos
-initial-setup
-initial-setup-gui
%end

%post --erroronfail
set -e

# Live session: KDE autologin user, installer shortcut.
sed -i 's/^livesys_session=.*/livesys_session="kde"/' /etc/sysconfig/livesys

# Boot animation.
plymouth-set-default-theme bruno

# Identity (also applied by the bruno-os-branding package triggers).
/usr/libexec/bruno-os/brand-os-release
/usr/libexec/bruno-os/brand-sddm

# Installer shortcut: BRUNO icon and name instead of the Fedora ones.
if [ -f /usr/share/applications/liveinst.desktop ]; then
    sed -i -e 's/^Icon=.*/Icon=bruno-os/' \
        -e 's/^Name=.*/Name=Install BRUNO OS/' \
        -e 's/^Name\[pt_BR\]=.*/Name[pt_BR]=Instalar o BRUNO OS/' \
        -e 's/^Name\[pt\]=.*/Name[pt]=Instalar o BRUNO OS/' \
        /usr/share/applications/liveinst.desktop
fi

# Flathub for the software center.
flatpak remote-add --system --if-not-exists flathub /usr/share/bruno-os/flathub.flatpakrepo

# Live media hygiene (as in Fedora's live kickstarts).
systemctl disable dnf-makecache.timer || :
rm -f /var/lib/rpm/__db*
rm -f /etc/machine-id && touch /etc/machine-id
rm -f /var/lib/systemd/random-seed
echo "BRUNO OS 0.1 Experimental (built $(date -u +%Y-%m-%d))" > /etc/bruno-os/build-info
%end

%post --nochroot
# Record the package list next to the ISO for the release report.
rpm --root "$INSTALL_ROOT" -qa --qf '%{NAME}-%{VERSION}-%{RELEASE}.%{ARCH}\n' | sort > /tmp/bruno-os-packages.txt || :
%end
