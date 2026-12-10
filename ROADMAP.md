# ROADMAP

Legenda: ✅ feito e testado · 🔄 em andamento · ⏳ planejado

## 0.1 Experimental — primeira imagem inicializável
- ✅ Ambiente de build reprodutível (container Fedora, repositórios fixados)
- ✅ BRUNO AI: daemon `bruno-aid` + CLI `bruno` (chat, memória, RAG, ferramentas com permissões, auditoria) — 52 testes
- ✅ Motor local `bruno-llama-cpp` (CPU com dispatch + Vulkan) e modelos iniciais offline
- ✅ Detecção de hardware e perfis LITE / STANDARD / ADVANCED
- ✅ Apps QML: Boas-vindas, BRUNO AI, Calculadora; design system BrunoUI
- ✅ Identidade visual: logo, ícones, wallpaper, BrunoDark, look-and-feel do Plasma, Plymouth
- ✅ Pacotes RPM (`bruno-os`, `bruno-ai`, `bruno-ai-starter-models`, `bruno-os-apps`, `bruno-os-branding`, `bruno-llama-cpp`)
- ✅ ISO live (kickstart + livemedia-creator) — construída e com boot validado em QEMU/UEFI (GRUB, Plymouth, Plasma, BRUNO AI)
- 🔄 Base Fedora 45 (Fedora 43 chegou ao fim do suporte em 2026-12-02)
- ✅ Instalação em disco virtual (Anaconda, kickstart automatizado, UEFI + btrfs) e boot do sistema instalado até o desktop (validado com a imagem F43)
- ⏳ Teste em hardware real / KVM (desempenho do desktop e da IA)
- ⏳ CI verde no GitHub Actions
- ⏳ Release com ISO + SHA256

## 0.2 — Shell e apps próprios
- ⏳ Tema de login SDDM próprio
- ⏳ BRUNO AI no painel do Plasma (plasmoid) e atalho global
- ⏳ BRUNO WRITER (editor com ações de IA sobre `/v1/write`)
- ⏳ BRUNO SETTINGS (módulo do System Settings para IA, privacidade e modelos)
- ⏳ Integração do Dolphin com indexação ("Perguntar ao BRUNO sobre esta pasta")
- ⏳ Teste e verificação dos downloads de modelos do catálogo (Hugging Face)

## 0.3 — Instalação e atualização
- ⏳ Avaliar Calamares com branding BRUNO OS vs. Anaconda WebUI
- ⏳ Repositório RPM público assinado (GPG) e atualizações via DNF/Discover
- ⏳ BRUNO STORE (front-end Flathub curado)

## 0.4+
- ⏳ ARM64
- ⏳ Imagem atômica (bootc / Fedora Kinoite) com rollback
- ⏳ Provedores online adicionais e busca web local (SearxNG)
- ⏳ Acessibilidade, localização EN completa
