# Teste de instalação em VM

1. Inicie a ISO em QEMU com um disco virtual vazio (`vda`) — ver `scripts/test-iso.sh`.
2. Na sessão live (terminal ou console serial), copie `auto-install.ks` para a VM e rode:
   ```sh
   sudo dbus-run-session -- anaconda --text --kickstart=/tmp/auto-install.ks
   ```
   (`liveinst` ignora `--kickstart`; por isso o payload `liveimg` aponta para o
   squashfs da mídia.)
   ```sh
   ```
3. A VM desliga ao final. Inicie apenas pelo disco (sem a ISO) e verifique:
   `cat /etc/os-release`, `systemctl --user status bruno-ai`, `bruno status`.

O kickstart apaga o primeiro disco: use somente em máquina virtual.
