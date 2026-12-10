# Changelog

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).

## [Não lançado] — 0.1 Experimental

### Adicionado
- `bruno-core`: caminhos XDG, configuração em camadas, logging, política de permissões, log de auditoria append-only.
- `bruno-aid`: API HTTP local com token; motores llama.cpp gerenciado, Ollama e compatível com OpenAI; roteador local/online/auto; memória SQLite com FTS5 e vetores; indexação de documentos (txt, md, html, pdf, docx, odt, epub); ferramentas com confirmação; endpoint de escrita (revisar, reescrever, resumir, traduzir…); detecção de hardware e perfis.
- CLI `bruno` (status, chat, models, setup, memory, index, search, write, actions, audit).
- `bruno-app` (host Qt 6/QML), design system BrunoUI, tela de boas-vindas, janela do BRUNO AI, calculadora.
- Identidade visual: logo, wordmark, ícones, wallpaper Aurora, esquema BrunoDark, look-and-feel `org.brunoos.desktop`, splash, tema Plymouth.
- Empacotamento RPM, build do llama.cpp, kickstart live, scripts de build da ISO, CI.
- Documentação: ARCHITECTURE, SECURITY, ROADMAP, CONTRIBUTING, guias em `docs/` (incluindo `docs/design-system.md`).
- Verificação SHA-256 dos modelos baixados: o catálogo traz o hash de cada GGUF e o `bruno-aid` apaga o arquivo se não conferir.

### Corrigido
- Tamanhos do catálogo de modelos (misturavam MB e valores errados); agora em MiB, conferidos no Hugging Face.
- Nome de host padrão `bruno-os` (antes `fedora`).

### Problemas conhecidos
- Sem KVM (emulação TCG) o desktop leva vários minutos para iniciar e a IA fica
  muito lenta; com `-cpu max` o llvmpipe derruba o KWin (problema do emulador).
- O menu do GRUB mostra a versão do Fedora ("BRUNO OS 45") em vez de "0.1".
- O atalho "Instalar no disco rígido" usa o ícone do Fedora (fedora-logos é
  dependência do Anaconda).
- `liveinst` ignora `--kickstart`; instalação automatizada usa `anaconda --text`
  com payload `liveimg` (ver `tests/install`).
- Modelo inicial (Qwen2.5 0.5B) é limitado; baixe o modelo do seu perfil com `bruno setup`.
- As 6 URLs do catálogo respondem (HTTP 302 para a CDN do Hugging Face); só o
  `nomic-embed-text` foi baixado de ponta a ponta nos testes (os demais têm 0,5–9 GB).
