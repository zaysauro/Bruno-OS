# BRUNO OS — Arquitetura / Architecture

> Português primeiro; English summary at the end.

## Visão geral

BRUNO OS é uma distribuição Linux baseada em **Fedora 45**, com **KDE Plasma 6
(Wayland)**, systemd e Flatpak. A camada própria do BRUNO OS é instalada como
pacotes RPM sobre o Fedora e é composta por:

```
┌──────────────────────────────────────────────────────────────────────┐
│  Aplicações QML (bruno-app)                                          │
│  Welcome · BRUNO AI (chat) · Calculadora · BrunoUI (design system)   │
├─────────────────────────────── HTTP loopback + token ────────────────┤
│  bruno-aid (serviço systemd de usuário, Rust)        CLI `bruno`     │
│  ├─ router local/online/auto      ├─ memória SQLite + FTS5 + vetores │
│  ├─ agente com ferramentas        ├─ indexação de documentos (RAG)   │
│  ├─ política de permissões        ├─ log de auditoria append-only    │
│  └─ motores: llama.cpp gerenciado | Ollama | API compatível OpenAI   │
├──────────────────────────────────────────────────────────────────────┤
│  bruno-llama-cpp (llama-server, CPU com dispatch AVX/AVX2/AVX512 +   │
│  Vulkan) · modelos GGUF                                              │
├──────────────────────────────────────────────────────────────────────┤
│  Fedora 45 · KDE Plasma 6 · SDDM · Plymouth · Flatpak/Flathub        │
└──────────────────────────────────────────────────────────────────────┘
```

## Mapa do monorepo

| Diretório | Conteúdo |
|---|---|
| `core/bruno-core` | Biblioteca Rust comum: caminhos XDG, configuração em camadas (`/etc/bruno-os` → `~/.config/bruno-os`), logging, **política de permissões** e **auditoria**. |
| `ai/daemon` | `bruno-aid` (pacote `bruno-ai`): API HTTP, agente, memória, documentos, ferramentas, provedores, detecção de hardware, perfis. |
| `ai/cli` | CLI `bruno`. |
| `desktop/shell/host` | `bruno-app`, host Qt 6/QML em C++ com ponte (`Bruno`) para a API do BRUNO AI. |
| `desktop/shell/qml/BrunoUI` | Design system em QML (Theme, GlassPanel, BrunoButton, BrunoLogo…). |
| `desktop/welcome`, `desktop/ai-panel` | Tela de boas-vindas e janela do BRUNO AI. |
| `applications/calculator` | BRUNO Calculadora (parser seguro em JS, testado). |
| `branding/` | Logo, ícones, papel de parede, esquema de cores, look-and-feel do Plasma, tema Plymouth. |
| `distribution/packages` | Specs RPM (`bruno-os`, `bruno-llama-cpp`). |
| `distribution/kickstart` | Kickstart da imagem live. |
| `distribution/iso` | Configuração do initramfs da ISO. |
| `infrastructure/build` | Imagem de build (container Fedora; versão em `distribution/FEDORA_RELEASE`) e repositórios fixados. |
| `scripts/` | `builder.sh`, `build-llama.sh`, `stage.sh`, `build-packages.sh`, `build-iso.sh`, `test-iso.sh`. |
| `docs/` | Documentação detalhada. |

Ajustes em relação à estrutura sugerida: os módulos WRITER, FILES, STORE,
BROWSER e SETTINGS ainda não têm diretório próprio porque, na versão 0.1, são
atendidos por componentes integrados (endpoint `/v1/write` + LibreOffice,
Dolphin, Discover/Flathub, Chromium, System Settings). Os diretórios serão
criados quando houver implementação real — não criamos pastas vazias.

## BRUNO AI

### Motores
* **llama.cpp gerenciado (padrão).** O `bruno-aid` inicia `llama-server` sob
  demanda (um processo para chat com `--jinja` para tool calling e outro para
  embeddings), descarrega após `idle_minutes` sem uso e mata os filhos quando
  morre (`PR_SET_PDEATHSIG`). Offload para GPU só quando há GPU real
  (AMD/NVIDIA/Intel via Vulkan).
* **Ollama** (`backend = "ollama"`) e **provedores online compatíveis com a
  API OpenAI** (desativados por padrão; chave lida de arquivo 0600).

Por que não o pacote `ollama` do Fedora? Em F43 ele puxa ~810 MB + ROCm
(vários GB) e não traz unidade systemd; o `llama-cpp` do Fedora é ligado a HIP
(1,7 GB) e compilado sem AVX. Por isso empacotamos `bruno-llama-cpp`
(build b5904, 7,5 MB, todas as variantes de CPU com dispatch em tempo de
execução + Vulkan) em prefixo privado `/usr/lib64/bruno-os/llama`.

### Perfis e hardware
`hardware.rs` lê `/proc/meminfo`, `/proc/cpuinfo`, `/sys/class/drm` e
`nvidia-smi`. Recomendação: ≥24 GiB RAM ou ≥12 GiB VRAM → **ADVANCED**
(qwen2.5:14b); ≥8 GiB → **STANDARD** (qwen2.5:7b); abaixo → **LITE**
(qwen2.5:1.5b). A ISO inclui modelos iniciais (qwen2.5 0.5B + all-MiniLM) para
funcionar **offline desde o primeiro boot**.

### Online/offline
`online.rs` testa conectividade (cache de 30 s). Modo `auto` usa o provedor
online apenas se estiver habilitado, configurado e com rede; caso contrário
usa o modelo local. O status (`bruno status`, `/v1/status`) mostra claramente
"offline".

### Memória e RAG
SQLite (WAL): conversas, mensagens, fatos, documentos, trechos com FTS5 e
vetores (cosseno). Busca híbrida (FTS + vetorial). Extração de txt/md/código,
HTML, PDF (pdftotext), DOCX/ODT/EPUB.

## Segurança
Ver [SECURITY.md](SECURITY.md) e [docs/security.md](docs/security.md). Em
resumo: API só em loopback com token aleatório (arquivo 0600 em
`$XDG_RUNTIME_DIR`), daemon recusa rodar como root, política por ferramenta
(allow/ask/deny) com invariantes (destrutivo nunca é automático; admin sempre
negado), sandbox de caminhos resistente a symlinks, diretórios sensíveis
bloqueados, confirmações pendentes, lixeira em vez de exclusão, conteúdo de
documentos/web marcado como **não confiável** (nunca tratado como comando),
proteção SSRF e log de auditoria imutável.

## Distribuição
1. `scripts/builder.sh image` — container Fedora com lorax, anaconda, Rust, Qt.
2. `scripts/build-llama.sh` — RPM `bruno-llama-cpp`.
3. `scripts/build-packages.sh` — compila e empacota a plataforma em `out/repo`.
4. `scripts/build-iso.sh` — `livemedia-creator --no-virt --make-iso` com o kickstart.
5. `scripts/test-iso.sh` — boot em QEMU e capturas de tela.

Identidade: `os-release` recebe `NAME="BRUNO OS"` mantendo `ID=fedora`
(compatibilidade com o ecossistema); `fedora-logos` é mantido porque
`anaconda-gui` e `breeze-icon-theme` dependem dele. O Plasma recebe os padrões
do BRUNO OS via `XDG_CONFIG_DIRS` (sem sobrescrever arquivos do Fedora).

### Instalador: Anaconda vs. Calamares
Calamares 3.3.14 está disponível no F43, mas a 0.1 usa **Anaconda live**
(`liveinst`), que é o instalador suportado pelo Fedora (SELinux, btrfs,
bootloader UEFI/BIOS testados pelo projeto). Calamares será reavaliado para
uma instalação mais personalizada (ver ROADMAP).

---

## English summary

BRUNO OS is a Fedora 45 + KDE Plasma 6 distribution. Its own layer is a set of
RPMs: `bruno-ai` (Rust daemon `bruno-aid` + `bruno` CLI), `bruno-llama-cpp`
(local inference engine), `bruno-ai-starter-models` (offline starter models),
`bruno-os-apps` (Qt 6/QML apps and the BrunoUI design system) and
`bruno-os-branding`. The daemon exposes a loopback-only, token-protected HTTP
API, manages llama.cpp processes on demand, stores memory in SQLite with
FTS5 + vectors, and runs tools behind an allow/ask/deny permission policy with
an append-only audit log. The live ISO is built with livemedia-creator from
`distribution/kickstart/bruno-os-live.ks` and installs with Anaconda.
