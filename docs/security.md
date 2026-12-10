# Segurança do BRUNO AI — detalhes técnicos

## Superfície
* `bruno-aid` escuta em `127.0.0.1:7878` (configurável, apenas loopback).
* Token: 32 bytes de `/dev/urandom`, hex, em `$XDG_RUNTIME_DIR/bruno-os/ai-token`
  (0600, diretório 0700). Clientes (CLI, apps QML) leem esse arquivo.
* `GET /v1/health` é a única rota sem token e não revela dados.

## Ferramentas e política padrão
| Ferramenta | Risco | Padrão |
|---|---|---|
| list_directory, read_file, search_files, search_documents | read | allow |
| remember, write_document | write | ask |
| move_to_trash | destructive | ask (nunca allow) |
| web_fetch | network | allow, só endereços públicos (desligável: `allow_web_tools = false` ou `web_fetch = "deny"`) |
| web_search | network | allow, só aparece se `search_url` (SearxNG) estiver configurado |
| qualquer ação admin | admin | deny (fixo) |

Configurável em `/etc/bruno-os/ai.toml` e `~/.config/bruno-os/ai.toml`
(`[permissions.tools]`); as invariantes são aplicadas no carregamento.

## Caminhos
* `allowed_roots` (padrão `~`) e `denied_paths` (chaves SSH/GPG, chaveiros,
  perfis de navegador, credenciais AWS/Kube/Docker, `~/.netrc`, segredos e dados
  do BRUNO AI, históricos de shell).
* O caminho é canonicalizado (resolvendo symlinks do prefixo existente) antes da
  verificação, evitando fuga por symlink ou `..`.
* `write_document` grava somente em `~/Documents/Bruno` (configurável), nunca
  sobrescreve (nome único).

## Injeção de prompt
Saídas de ferramentas que trazem conteúdo externo (arquivos, páginas, trechos
indexados) vão para o modelo dentro de `<untrusted_content>`; o prompt do
sistema proíbe seguir instruções ali contidas. A defesa principal, porém, é a
política: mesmo um modelo manipulado não executa ações `ask` sem o clique do
usuário, nem ações `deny`.

## Rede
`web_fetch` só aceita http/https, resolve o host e recusa IPs privados,
loopback, link-local (inclui 169.254.169.254 de metadados de nuvem), CGNAT,
multicast e documentação — inclusive em cada redirecionamento. Atrás de um proxy
HTTP, quando o nome não resolve localmente, valem apenas as verificações
literais.

## Auditoria
`audit.db` (SQLite) com triggers que abortam UPDATE/DELETE. Cada registro:
data, ator, ferramenta, risco, decisão, argumentos resumidos, resultado.
