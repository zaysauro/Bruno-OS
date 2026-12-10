# Política de segurança / Security policy

## Reportando vulnerabilidades

Não abra issue pública para vulnerabilidades. Use o recurso **"Report a
vulnerability"** (GitHub Security Advisories) deste repositório. Responderemos
assim que possível; por ser um projeto experimental, não há SLA.

Please do not open public issues for vulnerabilities; use GitHub's private
"Report a vulnerability" feature.

## Versões suportadas

| Versão | Suporte |
|---|---|
| 0.1 Experimental | Somente correções na branch principal |

## Modelo de segurança do BRUNO AI (resumo)

* **Sem execução como root.** `bruno-aid` roda como serviço systemd do usuário,
  com `NoNewPrivileges`, e se recusa a iniciar como root.
* **API apenas local.** Escuta só em loopback; recusa endereço não-loopback. Toda
  rota (exceto `/v1/health`) exige token aleatório de 256 bits gravado em
  `$XDG_RUNTIME_DIR/bruno-os/ai-token` (modo 0600), comparado em tempo constante.
* **Permissões por ferramenta.** Cada ferramenta tem um risco (read, write,
  network, destructive, admin) e uma decisão (allow, ask, deny). Invariantes
  impostas em código: ações destrutivas **nunca** são automáticas; ações
  administrativas são **sempre** negadas. Ferramentas que escrevem pedem
  confirmação do usuário (expira em 15 min).
* **Acesso a arquivos restrito.** Raízes permitidas (padrão `~`), lista de
  diretórios negados (`~/.ssh`, `~/.gnupg`, chaveiros, perfis de navegador,
  credenciais de nuvem, históricos de shell, dados do próprio BRUNO AI…),
  resolução canônica resistente a symlinks.
* **Nada é apagado.** A única ação destrutiva é mover para a Lixeira
  (freedesktop).
* **Instruções em documentos não são comandos.** Conteúdo de arquivos e da web é
  embrulhado como `untrusted_content` e o prompt do sistema instrui o modelo a
  nunca obedecer a instruções contidas nele; mesmo que obedeça, a política de
  permissões continua valendo.
* **Rede.** Ferramentas web (leitura de páginas públicas) podem ser
  desligadas em `ai.toml`; bloqueio de IPs privados/loopback/link-local
  (SSRF), inclusive em redirecionamentos.
* **Auditoria.** Toda invocação de ferramenta e decisão fica em um log SQLite
  append-only (triggers bloqueiam UPDATE/DELETE). `bruno audit` exibe.
* **Segredos.** A chave de provedor online fica em arquivo próprio (0600),
  nunca em `ai.toml`, e o diretório de segredos é negado às ferramentas.

Detalhes: [docs/security.md](docs/security.md).
