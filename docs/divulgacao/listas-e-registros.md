# Listas e registros: checklist de divulgação (1.0-c)

Tarefa 1.0-c. Tudo aqui foi **preparado, nada foi enviado**. Pesquisado em 2026-12-03 nas páginas públicas de cada serviço; o que não deu para confirmar está marcado **(não verificado)**. Os textos para colar estão em inglês, de propósito. Ordem sugerida: 0 → 1 → 2 → 3 → 4 (o Registro Oficial alimenta outros diretórios).

Arquivos prontos neste repositório: [`server.json`](../../server.json), [`context7.json`](../../context7.json), [`docs/usage.md`](../usage.md) (referência em inglês, usada pelo Context7), e uma edição em `.github/workflows/release.yml` (job `publish-npm`) que põe `mcpName` no pacote npm.

## 0. Pré-requisito: uma release nova com `mcpName`

O pacote npm `@vitorsilverio/pdfsift@0.7.0` **já publicado não tem `mcpName`**, e o registro compara o `mcpName` do pacote com o `name` do `server.json`. Versões npm são imutáveis, então é preciso publicar uma versão nova (0.7.1, 0.8.0 ou a própria 1.0.0) **depois** de mesclar a edição do workflow. Na hora de publicar:

- Mude `version` e `packages[0].version` em `server.json` para a versão nova (hoje `0.7.0`, como pedido).
- Se quiser entrada PyPI também, ponha o marcador no README antes da release PyPI (seção 1.4).

### Como o `mcpName` entra no pacote npm

O cargo-dist 0.34 gera o `package.json` sozinho e **não tem opção** para campos extras (a página do instalador npm só lista `npm-scope`, `npm-package`, `npm-shrinkwrap`). Solução mínima, já implementada em `.github/workflows/release.yml`: no job `publish-npm`, que já tem edição manual (`allow-dirty = ["ci"]`), antes do `npm publish` o tarball `*-npm-package.tar.gz` é aberto, o `package/package.json` ganha `"mcpName": "io.github.vitorsilverio/pdfsift"` (com `jq`, que o job já usa), o `jq -e` confere o resultado e o tarball é refeito. Se algo falhar, o `bash -e` do Actions para o job **antes** de publicar.

Risco: baixo, mas **não foi exercitado numa release real**. O `actionlint` 1.7.7 passa e a lógica de tar/mv foi testada localmente com um tarball de mentira (sem `jq` na máquina, então a expressão `jq` em si não foi rodada aqui). Duas ressalvas: (1) o tarball muda depois do `host`, então uma atestação de build, se existir para ele, não bate com o que vai ao npm (o npm gera a própria proveniência via trusted publishing); (2) depois de um `dist generate` é preciso reaplicar o trecho (há um comentário no workflow). Alternativa sem risco no CI: publicar a primeira versão com `mcpName` à mão (`npm pack`, editar, `npm publish`), o que perde o trusted publishing.

## 1. Registro oficial MCP (registry.modelcontextprotocol.io)

Fonte: docs do repositório `modelcontextprotocol/registry` (quickstart, package-types, github-actions). O registro está em *preview*: pode mudar.

Nome do servidor: **`io.github.vitorsilverio/pdfsift`** (autenticando com a conta GitHub `vitorsilverio`, o prefixo `io.github.vitorsilverio/` é obrigatório). `server.json` já validado contra o esquema `2025-12-11` (descrição até 100 caracteres, versão exata, sem faixas).

### 1.1 Passo a passo

1. Mescle a edição do workflow e publique a release nova (seção 0); confirme em `npm view @vitorsilverio/pdfsift mcpName`.
2. Ajuste as versões no `server.json`.
3. Instale o `mcp-publisher`: `brew install mcp-publisher`, ou baixe o binário de https://github.com/modelcontextprotocol/registry/releases (no Windows, o `.exe` do release, colocado no PATH). Teste com `mcp-publisher --help`.
4. `mcp-publisher login github` (código em https://github.com/login/device).
5. Na raiz do repositório: `mcp-publisher publish`.
6. Confira: `curl "https://registry.modelcontextprotocol.io/v0.1/servers?search=io.github.vitorsilverio/pdfsift"`.

Se o `publish` der "Package validation failed", o pacote npm ainda não existe com aquele `mcpName` e versão.

### 1.2 Automatizar (opcional)

O quickstart traz um workflow com `mcp-publisher login github-oidc` (permissão `id-token: write`, sem segredo) que roda depois do `npm publish`, com `MCP_PUBLISHER_VERSION` fixa e verificação com cosign. Não foi adicionado: o fluxo manual acima basta para a primeira vez, e o dist já ocupa o gatilho de tag.

### 1.3 O que o `server.json` diz

stdio, pacote npm `@vitorsilverio/pdfsift`, `runtimeHint: npx`, argumento posicional `mcp`. Os clientes que lerem o registro rodam `npx @vitorsilverio/pdfsift mcp`. (Os exemplos dos documentos usam `npx -y`; o `-y` é do cliente.)

### 1.4 Entrada PyPI (`uvx pdfsift mcp`) no mesmo `server.json`

Dá para acrescentar um segundo item em `packages`:

```json
{
  "registryType": "pypi",
  "identifier": "pdfsift",
  "version": "0.7.0",
  "runtimeHint": "uvx",
  "transport": { "type": "stdio" },
  "packageArguments": [{ "type": "positional", "value": "mcp" }]
}
```

Exigência: o README publicado no PyPI deve conter `mcp-name: io.github.vitorsilverio/pdfsift`, numa linha própria ou num comentário HTML (`<!-- mcp-name: io.github.vitorsilverio/pdfsift -->`), sem pontuação colada. O `pyproject.toml` usa o `README.md` da raiz como descrição, então basta esse comentário no `README.md` **e** uma release PyPI nova (o PyPI também é imutável). Não fiz essa edição: a regra desta tarefa limita o README à linha do Usage. Se quiser, é uma linha. A versão do item PyPI tem de existir no PyPI. A posse é verificada só por esse marcador no README publicado; não há token do PyPI envolvido.

## 2. Context7

Contexto: o Context7 só indexa inglês; por isso o `context7.json` exclui os documentos de projeto em português e indexa README, `integrations/` e `docs/usage.md`. O `context7.json` valida contra https://context7.com/schema/context7.json.

1. Envie o `context7.json` para a `main` (mescle esta branch).
2. Abra https://context7.com/add-library, aba **GitHub**, cole `https://github.com/vitorsilverio/pdfsift` e envie. A biblioteca fica com ID `/vitorsilverio/pdfsift`.
3. Opcional, reivindicar (libera o painel de admin e limites de atualização maiores): no painel da biblioteca, gere a `public_key` e acrescente ao `context7.json` os campos `"url": "https://context7.com/vitorsilverio/pdfsift"` e `"public_key": "pk_…"` (os dois juntos; o esquema exige o par). Detalhes: context7.com/howto/claiming-libraries **(não verificado: a página de claim não foi lida)**.
4. Atualização: automática, conforme a popularidade; para forçar a cada push na `main`, existe a GitHub Action do Context7 (context7.com/integrations/github-actions, não adicionada).

Não verificado: se o `folders` aceita o caminho de um arquivo (usei pastas: `integrations` e `docs`, com `excludeFiles` para os `.md` em português de `docs/`); se `llms.txt` é lido (é `.txt`, e com `folders` só o README raiz entra sempre; cobri o conteúdo pelo README e `docs/usage.md`). Conferir a página do projeto depois da indexação.

## 3. Listas e diretórios

| Onde | Estado | Como enviar | Exigência |
|---|---|---|---|
| punkpeye/awesome-mcp-servers | ativa (README enorme, entradas recentes) | PR | link de volta à listagem no Glama |
| Glama (glama.ai/mcp/servers) | ativo | botão "Add Server" no site (login) | a listagem é o que o awesome pede |
| mcp.so | ativo | formulário https://mcp.so/submit | repositório GitHub; há envio pago de US$ 39 (opcional, não use) |
| PulseMCP | **fechado a envios** | nenhum; pega do Registro Oficial quando reabrir | publicar no Registro Oficial |
| modelcontextprotocol/servers | **não aceita** entradas da comunidade | n/a | o README manda usar o Registro Oficial |
| Smithery | **(não verificado)**: a página de docs deu 404 | n/a | provavelmente `smithery.yaml`/Dockerfile ou pacote MCPB para servidor stdio; só se quiser |
| OneOffTech/awesome-pdf | ativa (26 commits) | PR (ver CONTRIBUTING do repositório, **não lido**) | n/a |

### 3.1 awesome-mcp-servers (punkpeye)

Regras (CONTRIBUTING.md): repositório GitHub público; ordem **alfabética** dentro da categoria; seguir o formato existente; o PR deve trazer o **link de volta à sua listagem no Glama** (o selo no README também serve). Legenda: 🦀 Rust, 🏠 serviço local, 🍎 🪟 🐧 sistemas.

Categoria sugerida: **Search & Data Extraction** (alternativa: File Systems) **(não verificado: não consegui ler as seções; confira a mais próxima de outros conversores de PDF)**. Entrada (uma linha; o `glama.ai/mcp/servers/vitorsilverio/pdfsift` é o endereço previsto, confirme o caminho real depois de listado no Glama):

```markdown
- [vitorsilverio/pdfsift](https://github.com/vitorsilverio/pdfsift) [![vitorsilverio/pdfsift MCP server](https://glama.ai/mcp/servers/vitorsilverio/pdfsift/badges/score.svg)](https://glama.ai/mcp/servers/vitorsilverio/pdfsift) 🦀 🏠 🍎 🪟 🐧 - Converts a local PDF to structured Markdown or JSON with page numbers (headings, lists, tables, images) using heuristics only: no AI model, no OCR, no network. Tools: pdf_info, pdf_toc, pdf_to_markdown.
```

Passos: fork, edite o README na categoria, em ordem alfabética (`vitorsilverio` fica depois de `v…` existentes), abra o PR com o título `Add pdfsift`.

### 3.2 Glama

1. Entre com GitHub em https://glama.ai e use **Add Server** na listagem de servidores, com a URL do repositório. Pelas páginas públicas não deu para ver os passos (nem se há indexação automática, nem se pede Dockerfile ou `glama.json`) **(não verificado)**.
2. Reivindique a listagem como autor (filtro "Claimed" existe). Glama dá notas de licença, qualidade e manutenção; a licença MIT OR Apache-2.0 do repositório está declarada.
3. Copie o selo/URL final para a entrada da seção 3.1.

### 3.3 mcp.so

Formulário em https://mcp.so/submit: tipo **MCP Server**, URL do repositório `https://github.com/vitorsilverio/pdfsift`, nome `pdfsift`. Se houver campo de descrição:

```text
Converts a local PDF to structured Markdown or JSON for LLM agents. Headings, paragraphs, lists, tables and images in reading order, with page numbers. Heuristics only: no AI model, no OCR, no network. Run with npx -y @vitorsilverio/pdfsift mcp.
```

Config para o campo de servidor, se pedir:

```json
{ "mcpServers": { "pdfsift": { "command": "npx", "args": ["-y", "@vitorsilverio/pdfsift", "mcp"] } } }
```

### 3.4 PulseMCP, modelcontextprotocol/servers

Nada a enviar. PulseMCP diz que não aceita envios agora e que pega do Registro Oficial; a lista de servidores da comunidade em `modelcontextprotocol/servers` foi substituída pelo Registro.

### 3.5 Listas de PDF/documentos para LLM

A mais relevante achada: **OneOffTech/awesome-pdf**, seção "Parsers, OCR and extraction", formato `[nome](url) - descrição de uma linha` (lista Docling, PyMuPDF4LLM, PDF Oxide). Entrada:

```markdown
- [pdfsift](https://github.com/vitorsilverio/pdfsift) - Rust CLI and MCP server that converts PDF to structured Markdown or JSON for LLM agents, using heuristics only (no AI model, no OCR, no network).
```

Há outras listas de "PDF parsing for LLM" em posts e tópicos do GitHub (`document-parsing`), mas não encontrei outra lista mantida com guia de contribuição; não vale insistir. Não encontrei critérios de inclusão, então confira o CONTRIBUTING antes do PR.

## 4. Ordem de execução resumida

1. Mesclar esta branch; release nova com `mcpName` (seção 0).
2. Context7: adicionar a biblioteca (seção 2).
3. Registro Oficial: `mcp-publisher login github` + `publish` (seção 1).
4. Glama → awesome-mcp-servers (3.2, 3.1) → mcp.so (3.3) → awesome-pdf (3.5).

### Andamento (2026-12-03)

- Registro Oficial: publicado `io.github.vitorsilverio/pdfsift` 1.0.0 (ativo, npm + PyPI).
- Context7: adicionado (https://context7.com/vitorsilverio/pdfsift).
- Glama: listado e reivindicado (https://glama.ai/mcp/servers/vitorsilverio/pdfsift; `glama.json` na raiz); Dockerfile pelo formulário (imagem deles + `uv tool install pdfsift@latest`, CMD `pdfsift mcp`). Nota de descoberta 67% em 2026-12-03; Dependabot ligado para subir a parte de manutenção.
- awesome-mcp-servers: PR punkpeye/awesome-mcp-servers#21588 (Search & Data Extraction).
- awesome-pdf: pede issue "Add entry", não PR; aberta a issue OneOffTech/awesome-pdf#171.
- mcp.so: o formulário só mostrou envio pago; a alternativa (issues "Submit:" em chatmcp/mcpso) fica sem resposta na prática. Pulado.
- PulseMCP: automático a partir do Registro.

## 5. O que não deu para verificar

- Que a release com `mcpName` funciona de ponta a ponta (só testada a lógica do shell e o `actionlint`).
- Categoria exata e URL do Glama para o awesome-mcp-servers; passos de envio/claim no Glama; Smithery; CONTRIBUTING do awesome-pdf.
- Se o Context7 aceita arquivo em `folders`, lê `llms.txt`, e o fluxo de claim.
- Que o `mcp-publisher` aceita o `title` e o `websiteUrl` do `server.json` no registro em produção (o esquema `2025-12-11` os define, e o arquivo valida).
