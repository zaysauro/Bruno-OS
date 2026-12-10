# BRUNO OS

**A Personal AI Operating System** — um sistema operacional Linux real, baseado
em Fedora 45 e KDE Plasma 6, com uma IA nativa que roda **localmente e offline**.

> Status: **0.1 Experimental** (em desenvolvimento). Veja o [ROADMAP](ROADMAP.md).

## O que é

* **Base:** Fedora 45 x86_64, systemd, KDE Plasma 6 (Wayland), Flatpak/Flathub.
* **BRUNO AI:** serviço local (`bruno-aid`, Rust) com chat, memória
  persistente, busca semântica em documentos, ferramentas com permissões e
  confirmação, log de auditoria. Motor llama.cpp com modelos GGUF; Ollama e
  provedores online opcionais. Perfis LITE / STANDARD / ADVANCED escolhidos pelo
  hardware. Funciona sem internet desde o primeiro boot.
* **Apps:** Boas-vindas, BRUNO AI, Calculadora (Qt 6/QML, design system
  BrunoUI), Chromium, LibreOffice, Dolphin, Okular, GIMP, VLC, Thunderbird.
* **Identidade própria:** azul-marinho escuro, azul elétrico, violeta,
  glassmorphism, fonte Inter, dock flutuante, animação de boot.

## Capturas de tela

| Sessão live | Sobre este sistema |
|---|---|
| ![Desktop live do BRUNO OS](docs/screenshots/live-desktop.png) | ![Informações do sistema](docs/screenshots/about-system.png) |
| **Menu de boot** | **Menu de aplicativos** |
| ![GRUB](docs/screenshots/grub.png) | ![Instalar o BRUNO OS](docs/screenshots/menu-install.png) |
| **BRUNO AI (assistente local)** | **`bruno status` no terminal** |
| ![BRUNO AI](docs/screenshots/bruno-ai.png) | ![bruno status](docs/screenshots/terminal-bruno-status.png) |
| **Menu iniciar** | **Arquivos (Dolphin)** |
| ![Menu iniciar](docs/screenshots/start-menu.png) | ![Arquivos](docs/screenshots/files.png) |
| **Writer (LibreOffice)** | **Calculadora** |
| ![Writer](docs/screenshots/writer.png) | ![Calculadora](docs/screenshots/calculator.png) |
| **Tela de bloqueio** | **Loja (Discover, offline)** |
| ![Tela de bloqueio](docs/screenshots/lock-screen.png) | ![Loja](docs/screenshots/store.png) |

Capturas feitas da ISO 0.1 rodando em QEMU (UEFI, sem aceleração de hardware),
sessão live em pt-BR, sem rede. O modelo de IA não vem na ISO, por isso o BRUNO AI
aparece como *offline* até um modelo ser baixado.

## Download

A ISO **BRUNO OS 0.1 Experimental** (x86_64, BIOS e UEFI, ~5 GB) ainda não está
publicada em [Releases](https://github.com/zaysauro/Bruno-OS/releases). Quando
estiver, virá em partes de até 1,9 GB (limite de 2 GB por arquivo do GitHub).
Enquanto isso, construa a ISO com os passos de [Construindo a ISO](#construindo-a-iso).
Como juntar, verificar e instalar: [docs/installation.md](docs/installation.md).

## Uso rápido do BRUNO AI

```sh
bruno status                 # motor, modelos, perfil, online/offline
bruno chat "Resuma meu dia"  # conversa (REPL sem argumentos)
bruno index ~/Documentos     # indexa documentos para busca semântica
bruno search "contrato"      # busca híbrida
bruno write proofread -f texto.md   # revisa um arquivo (ou stdin)
bruno setup                  # baixa o modelo recomendado para o seu hardware
bruno audit                  # o que a IA fez e com qual permissão
```

## Construindo a ISO

Requisitos: Linux x86_64, Docker ou Podman, ~40 GB livres, acesso a
`dl.fedoraproject.org`.

```sh
scripts/builder.sh image                         # container de build Fedora 45
scripts/builder.sh run scripts/build-llama.sh    # RPM do motor llama.cpp
scripts/builder.sh run scripts/build-packages.sh # RPMs do BRUNO OS -> out/repo
scripts/builder.sh run scripts/build-iso.sh      # ISO -> out/iso
```

Instalação e teste em máquina virtual: [docs/installation.md](docs/installation.md).

## Documentação

* [ARCHITECTURE.md](ARCHITECTURE.md) — arquitetura e decisões
* [SECURITY.md](SECURITY.md) — modelo de segurança da IA
* [docs/design-system.md](docs/design-system.md) — cores, tipografia e componentes QML
* [ROADMAP.md](ROADMAP.md) · [CHANGELOG.md](CHANGELOG.md) · [CONTRIBUTING.md](CONTRIBUTING.md)
* [docs/](docs/) — instalação, ferramentas da IA, capturas de tela

---

## English

BRUNO OS is a real, installable Linux distribution (Fedora 45 + KDE Plasma 6)
with a native, local-first AI assistant: a Rust user service exposing a
loopback-only API, llama.cpp inference with offline starter models, SQLite
memory with semantic document search, permissioned tools with confirmations
and an append-only audit log. Build instructions are above; architecture in
[ARCHITECTURE.md](ARCHITECTURE.md).

## Licença / License

GPL-3.0-or-later (ver [LICENSE](LICENSE)). Modelos incluídos: Apache-2.0.
BRUNO OS é baseado no Fedora, mas não é um produto do Projeto Fedora.
