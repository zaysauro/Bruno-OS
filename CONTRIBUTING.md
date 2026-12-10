# Contribuindo com o BRUNO OS

## Ambiente
* Rust estável (fmt + clippy), Node 22 (testes da calculadora), Docker ou Podman.
* Tudo que depende do Fedora roda no container de build: `scripts/builder.sh image`.

## Antes de abrir um PR
```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
node applications/calculator/tests/calc.test.js
shellcheck scripts/*.sh
```

## Regras
* Uma entrega funcional por PR, com testes ou evidência (log, captura de tela).
* Não declare funcionalidade pronta sem teste; não commite interfaces fictícias.
* Nunca commite segredos, `.env`, chaves, dumps ou dados de usuário.
* Mudanças em permissões/ferramentas da IA exigem atualização de `docs/security.md`.
* Commits em português ou inglês, no imperativo; atualize o `CHANGELOG.md`.

## Licença
Ao contribuir você concorda em licenciar sua contribuição sob GPL-3.0-or-later.
