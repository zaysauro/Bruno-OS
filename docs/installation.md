# Instalação do BRUNO OS 0.1 Experimental

> Versão experimental: teste primeiro em máquina virtual. Não instale em um
> computador com dados importantes sem backup.

## Requisitos
| | Mínimo | Recomendado |
|---|---|---|
| CPU | x86_64 com SSE4.2 | x86_64 com AVX2 |
| RAM | 4 GB (perfil LITE) | 16 GB (STANDARD) · 24 GB+ (ADVANCED) |
| Disco | 30 GB | 60 GB+ (modelos maiores ocupam 1–9 GB cada) |
| Firmware | BIOS ou UEFI (Secure Boot: usa o shim/kernel assinados do Fedora) | |

## 1. Baixe e verifique a ISO
A ISO (~5 GB) fica na página de
[Releases](https://github.com/zaysauro/Bruno-OS/releases) dividida em partes de
até 1,9 GB, porque o GitHub limita cada arquivo a 2 GB. Baixe todas as partes
`bruno-os-0.1-x86_64.iso.part-*` e o arquivo `.sha256` na mesma pasta e junte:

```sh
cat bruno-os-0.1-x86_64.iso.part-* > bruno-os-0.1-x86_64.iso   # Linux/macOS
sha256sum -c bruno-os-0.1-x86_64.iso.sha256
```
No Windows (PowerShell ou cmd):
```bat
copy /b bruno-os-0.1-x86_64.iso.part-aa + bruno-os-0.1-x86_64.iso.part-ab + bruno-os-0.1-x86_64.iso.part-ac bruno-os-0.1-x86_64.iso
certutil -hashfile bruno-os-0.1-x86_64.iso SHA256
```

## 2. Pendrive
```sh
sudo dd if=bruno-os-0.1-x86_64.iso of=/dev/sdX bs=4M status=progress oflag=sync
```
(Substitua `/dev/sdX` pelo pendrive — **todo o conteúdo será apagado**.) No
Windows/macOS use o Fedora Media Writer ou balenaEtcher.

## 3. Máquina virtual (QEMU/virt-manager, VirtualBox, GNOME Boxes)
* 4+ CPUs, 6+ GB de RAM, disco de 40 GB, vídeo virtio ou VMSVGA com 3D desligado.
* Teste automatizado sem interface: `scripts/test-iso.sh out/iso/bruno-os-0.1-x86_64.iso uefi`.

## 4. Sessão live e instalação
1. No menu de boot escolha **Start BRUNO OS 0.1**.
2. A sessão live entra no Plasma com o usuário `liveuser` (sem senha); a tela
   de boas-vindas abre automaticamente.
3. Clique em **Instalar o BRUNO OS**. O instalador é o Anaconda (do Fedora),
   com a identidade do BRUNO OS: escolha idioma, disco, crie o usuário e aguarde.
4. Reinicie e remova a mídia.

## 5. Primeiro uso
* A janela de boas-vindas mostra seu perfil de hardware e permite baixar o
  modelo recomendado (requer internet). Sem internet, o BRUNO AI usa o modelo
  inicial incluído (Qwen2.5 0.5B) — respostas simples, porém funcionais.
* No terminal: `bruno status`, `bruno setup`.

## Problemas conhecidos
Ver a seção "Problemas conhecidos" do [CHANGELOG](../CHANGELOG.md) e as issues.
