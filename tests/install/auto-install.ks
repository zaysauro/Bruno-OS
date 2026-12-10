# Unattended installation used by the VM install test (tests/install/README.md).
# WIPES THE FIRST DISK. Never use on a real machine.
text
xconfig --startxonboot
# Payload: the live root filesystem from the boot media.
liveimg --url=file:///run/initramfs/live/LiveOS/squashfs.img
lang pt_BR.UTF-8
keyboard --vckeymap=br --xlayouts='br'
timezone America/Sao_Paulo --utc
ignoredisk --only-use=vda
zerombr
clearpart --all --initlabel --disklabel=gpt --drives=vda
autopart --type=btrfs
bootloader --location=mbr --boot-drive=vda
rootpw --lock
user --name=bruno --gecos="Bruno Test" --groups=wheel --password=bruno-test --plaintext
poweroff
