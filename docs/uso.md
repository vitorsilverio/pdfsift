# Uso e interface

Rascunho da interface. Pontos marcados com **(?)** estão em [questoes-abertas.md](questoes-abertas.md).

## Comandos

```sh
pdfsift <arquivo.pdf>              # converte para Markdown em stdout
pdfsift <arquivo.pdf> -o saida.md  # grava em arquivo; imagens em saida_assets/

pdfsift info <arquivo.pdf>         # diagnóstico antes de converter: páginas, metadados, criptografia, tags, outline,
                                   # tamanho das páginas, camada de texto (escaneadas/OCR), imagens, tokens estimados
                                   # do Markdown e o próximo comando sugerido; --json: o mesmo em uma linha JSON
pdfsift toc <arquivo.pdf> [--json] # sumário (outline, senão títulos detectados) com o intervalo de páginas de cada seção, p/ --pages
pdfsift mcp                        # servidor MCP via stdio
```

### Opções principais

| Opção | Efeito |
|---|---|
| `-o, --output <arquivo>` | Grava o Markdown em arquivo em vez de stdout |
| `--assets <dir>` | Diretório das imagens exportadas |
| `--no-images` | Não grava imagens; uma imagem com texto alternativo ou legenda vira `\[image: alt\]`, uma sem texto não deixa nada ([decisão 0010](decisoes/0010-contrato-de-saida.md)) |
| `--pages <intervalo>` | Ex.: `1-5`, `3`, `10-`, `1,4,7-9` |
| `--json` | Saída estruturada (blocos, metadados, avisos) em vez de Markdown |
| `--password <senha>` | Para PDFs criptografados |
| `--no-page-markers` | Omite os comentários `<!-- page: N -->`, ligados por padrão (decisão 0010) |
| `-q, --quiet` | Suprime os avisos em stderr |

## Formato de saída (Markdown)

```markdown
<!-- pdfsift: source=relatorio.pdf pages=1-12/12 -->
<!-- page: 1 -->
# Relatório Anual 2025

Texto do parágrafo, já sem hifenização de fim de linha e com **ênfase**
preservada e [links](https://exemplo.org) quando existirem.

## 1. Introdução

- Item de lista
  - Subitem

| Trimestre | Receita |
|-----------|---------|
| T1        | 1,2M    |

![Figura 1: Evolução da receita](relatorio_assets/p001-01.png)

<!-- page: 2 -->
<!-- pdfsift: page 2 has no text layer (scanned); run OCR if its text is needed -->
![page 2 (scanned)](relatorio_assets/p002-page.png)
```

Decisões de formato:
- **Comentários HTML** para metadados e avisos: não aparecem quando o Markdown é renderizado, mas a LLM lê. A primeira linha é sempre `<!-- pdfsift: source=… pages=<intervalos>/<total>[ images=<dir>] -->` (sem frontmatter YAML, decisão 0010); os demais comentários são `<!-- page: N -->`, `<!-- pdfsift: page N … -->` (página sem texto, escaneada, com camada de OCR) e `<!-- figure text: … -->`.
- **Marcadores de página** permitem citar a origem ("conforme a página 7") e combinam com `--pages`.
- **Nomes de imagem determinísticos:** `p<página>-<índice>.<ext>` (`p001-01.png`), `p<página>-page.<ext>` para uma página escaneada. Imagens repetidas (logos) são exportadas uma vez só e referenciadas pelo mesmo nome.
- **Texto alternativo da imagem:** usa a legenda detectada ("Figura 1: …"), se houver. Senão, o atributo `/Alt` da tag. Senão, fica vazio.
- **Tabelas com células mescladas** saem como pipe table achatada, com o valor repetido em cada célula coberta ([decisão 0006](decisoes/0006-celulas-mescladas.md), proposta); sem grade segura, como bloco de layout.

## Saída estruturada (`--json`)

`pdfsift arquivo.pdf --json` (ou `--json -o saida.json`) emite um documento JSON espelho da conversão, para programas e agentes que querem a estrutura em vez do texto. É escrito a partir da **mesma lista de itens** que o Markdown (`markdown::build`), então as decisões são idênticas: títulos, parágrafos juntados entre colunas e páginas, listas, tabelas, imagens e legendas, avisos de página. As imagens são gravadas como no Markdown ([decisão 0004](decisoes/0004-imagens-caminhos.md)), e `path` é o mesmo link que o Markdown usaria.

Diferenças só de forma:
- os marcadores de página viram o campo `page` de cada item (a página onde o item começa); não há itens de página;
- o texto é **simples**, sem escape de Markdown (`*`, `_`, `[`… saem como estão): quem consome JSON lê strings, não Markdown;
- os avisos aparecem em `warnings` (os mesmos de stderr, na mesma ordem; stderr continua recebendo-os, salvo com `-q`).

Chaves em ordem fixa, UTF-8, JSON indentado com 2 espaços e uma quebra de linha final; mesma entrada, mesma saída.

```json
{
  "schema": 1,
  "source": "relatorio.pdf",
  "pages": { "selected": [1, 2], "total": 12 },
  "images_dir": "relatorio_assets/",
  "warnings": ["page 2 has no text layer (scanned?): saved to relatorio_assets/p002-page.png; run OCR if its text is needed"],
  "items": [
    { "type": "heading", "page": 1, "level": 1, "text": "Relatório Anual 2025" },
    { "type": "paragraph", "page": 1, "text": "Texto do parágrafo, já sem hifenização." },
    { "type": "list", "page": 1, "ordered": true, "items": [
        { "text": "Primeiro", "depth": 0, "number": 1 },
        { "text": "Subitem", "depth": 1 } ] },
    { "type": "table", "page": 1, "header": ["Trimestre", "Receita"],
      "rows": [["T1", "1,2M"]], "align": ["left", "right"] },
    { "type": "image", "page": 1, "path": "relatorio_assets/p001-01.png",
      "alt": "Figura 1: Evolução da receita", "kind": "image" },
    { "type": "scanned_page", "page": 2 },
    { "type": "image", "page": 2, "path": "relatorio_assets/p002-page.png", "alt": "", "kind": "scan" }
  ]
}
```

Tipos de item (`type`), todos com `page`:

| `type` | Campos | Markdown correspondente |
|---|---|---|
| `heading` | `level` (1–6), `text` | `#`… |
| `paragraph` | `text` | parágrafo |
| `list` | `ordered` (o primeiro item é numerado), `items: [{text, depth, number?}]` | itens consecutivos da mesma página; `depth` 0 = topo; um rótulo como `a)` fica no início de `text` |
| `code` | `text` | bloco cercado |
| `quote` | `paragraphs: [{text, depth}]` (`depth` 1 = citação simples) | `> ` |
| `table` | `caption?`, `header`, `rows`, `align` (`left`/`right`/`center` por coluna) | pipe table (legenda como parágrafo logo antes) |
| `table_layout` | `caption?`, `text` (palavras dispostas por x) | bloco de layout de tabela incerta |
| `image` | `path` (null com `--no-images`), `alt`, `title?` (o `/Alt` quando diz mais que a legenda), `kind`: `image` \| `figure` (figura renderizada inteira, achado 020) \| `scan` (página digitalizada) | `![alt](path "title")` |
| `figure_text` | `texts` | `<!-- figure text: … -->` |
| `footnote` | `label`, `text` | `[^label]: text` (decisão 0005): a nota de rodapé fecha os itens da sua página; a nota de fim fica onde está. A chamada fica no `text` dos outros itens como `[^label]`, igual ao Markdown; `label` é o número da nota, ou `p<página>-<n>` quando o número se repete no documento |
| `scanned_page` / `ocr_page` / `no_text_layer` / `blank_page` | — | comentários `<!-- pdfsift: page N … -->` |

`images_dir` é null quando nenhuma imagem foi gravada. Com `--no-images`, uma imagem sem texto alternativo não gera item (como no Markdown).

**Versão e esquema** ([decisão 0010](decisoes/0010-contrato-de-saida.md), [achado 038](achados/038-schema-json.md)): a primeira chave é `"schema": 1`, também em `info --json` e `toc --json` (um contador por saída). Ela só sobe numa mudança incompatível (campo removido, renomeado ou com outro tipo); campos e tipos de item novos são aditivos e não a sobem, então **ignore campos e tipos de item que você não conhece**. O formato está em [`docs/schema/pdfsift.schema.json`](schema/pdfsift.schema.json) (JSON Schema 2020-12): a raiz descreve a conversão, `#/$defs/info` e `#/$defs/toc` as outras duas saídas.

## Onde ficam as imagens **(?)**

Proposta:
- Com `-o saida.md`, as imagens vão para `saida_assets/`.
- Em stdout, sem `--assets`, as imagens vão para `<tmp>/pdfsift/<nome-do-pdf>-<hash8>/` e o Markdown usa o caminho absoluto; o comentário do topo informa o diretório ([decisão 0004](decisoes/0004-imagens-caminhos.md)). `--no-images` não grava nada.
- Com `--no-images`, nada é gravado: uma imagem com texto alternativo ou legenda vira `\[image: alt\]` (`\[image: alt — descrição\]` quando o `/Alt` diz mais que a legenda), uma sem texto não deixa nada (uma marca vazia gasta tokens e não diz nada; decisão 0010); o texto de uma figura vetorial continua em `<!-- figure text: … -->`.

## Avisos e erros

- **Avisos** vão para stderr, uma linha cada, começando com `warning:` e terminando com a ação. Páginas e imagens com o mesmo problema viram um aviso só, com intervalos:
  `warning: pages 3-5 have no text layer (scanned?): saved to x_assets/p003-page.png … x_assets/p005-page.png; run OCR if their text is needed`
- **Erros** são uma linha `error: …` que diz o que fazer: `error: x.pdf is encrypted; rerun with --password <password>`, `error: x.pdf is not a PDF (it starts with "<html>"); pass a PDF file`, `error: --pages asks for page 12, but x.pdf has 10 pages; choose pages within 1-10`.
- **PDF criptografado** ([achado 036](achados/036-criptografados.md)): com senha de usuário vazia abre sem `--password` (RC4, AES-128, AES-256); se pede senha, exit 3 com o erro acima. Uma `--password` errada num arquivo que abre sem senha é descartada com `warning: the --password given is wrong, but x.pdf opens without one; omit --password`. Permissões que proíbem copiar texto não impedem a conversão: `warning: x.pdf: its permissions forbid copying text; converted anyway, so make sure you may use its content` (sem aviso se aberto com a senha de dono). `info` mostra `encrypted: yes; needs a password` / `…; its permissions forbid copying text` e, no JSON, `password_required` e `copy_restricted`.
- `-q` suprime os avisos, nunca os erros.
- Com `--json`, os avisos também aparecem na estrutura de saída.

### Códigos de saída

[Decisão 0007](decisoes/0007-codigos-de-saida.md) (proposta):

| Código | Significado |
|---|---|
| 0 | Sucesso (pode ter avisos); pipe fechado também |
| 1 | Erro: arquivo não encontrado ou ilegível, não é PDF, PDF estragado sem reparo, PDFium ausente |
| 2 | Uso inválido: argumentos, `--pages` mal formado ou além da última página |
| 3 | PDF criptografado: falta `--password`, senha errada ou criptografia não suportada |
| 4 | Nenhum texto extraível na seleção inteira (scans, páginas em branco); o Markdown é escrito mesmo assim |

## `--help` pensado para LLMs

- Curto: cabe numa olhada (54 linhas; `tests/help.rs` limita a 60).
- `-h` e `--help` imprimem a mesma ajuda compacta, uma linha por opção (flag própria: o `--help` do clap põe cada descrição em outra linha e dobra o tamanho); vale também para os subcomandos.
- Ordem: uma linha do que é; 7 exemplos no fluxo `info` → `toc` → `--pages`, mais `-o`, `--json` e `mcp`; uso, comandos e opções; como ler a saída (comentário do topo, `<!-- page: N -->`, caminho das imagens no stdout e com `-o`, página escaneada); os códigos de saída 0–4, um por linha, com a ação.
- Diz que as páginas são a ordem do PDF a partir de 1 (não a numeração impressa) e que o arquivo é um caminho local.
- `dump` e `blocks` continuam visíveis, marcados como `Debug:`.
- `pdfsift --help` deve bastar para um agente usar a ferramenta corretamente sem ler mais nada; o que não coube (esquema do `--json`, armadilhas) está na [Agent Skill](../integrations/skill/pdfsift/SKILL.md). Teste a seco e avaliação: [achado 021](achados/021-avaliacao-agentes.md).

## Modo MCP

`pdfsift mcp` é um servidor [MCP](https://modelcontextprotocol.io) via stdio: JSON-RPC 2.0, uma mensagem por linha; stdout só leva protocolo, o resto vai para stderr. Implementação própria, sem SDK ([decisão 0008](decisoes/0008-mcp-manual.md)); revisões 2025-11-25 a 2024-11-05.

| Ferramenta | Parâmetros | Retorno |
|---|---|---|
| `pdf_info` | `path`, `password?` | metadados e diagnóstico (o texto de `pdfsift info`, com os próximos passos como chamadas de ferramenta) |
| `pdf_toc` | `path`, `password?` | sumário com páginas (o texto de `pdfsift toc`) |
| `pdf_to_markdown` | `path`, `pages?` (`"2-4"`), `images?` (padrão `true`), `password?` | Markdown, com as imagens em `<tmp>/pdfsift/…` por caminho absoluto; avisos num segundo bloco de texto |

- **Fluxo sugerido ao modelo** (nas descrições e no `instructions` do `initialize`): `pdf_info` primeiro; em PDF longo, `pdf_toc` e depois `pdf_to_markdown` com `pages`.
- **Caminhos**: absolutos, ou relativos ao diretório de trabalho do servidor (que o cliente escolhe; no Claude Desktop não é o projeto). Arquivo inexistente responde com o diretório usado.
- **Teto**: respostas acima de 200 000 caracteres são cortadas no fim de uma linha, com um comentário dizendo onde parou e sugerindo `pages`.
- **Erros** de argumento ou de conversão (os da [decisão 0007](decisoes/0007-codigos-de-saida.md): não encontrado, não é PDF, danificado, criptografado, páginas fora do documento) voltam como resultado com `isError: true` e a mensagem acionável, citando os argumentos (`"password"`, `"pages"`) em vez das opções da linha de comando; erros de protocolo, como erro JSON-RPC.
- **Sem texto** (código 4 na CLI: só páginas digitalizadas ou em branco) **não** é erro: o Markdown com as notas e as imagens das páginas volta normalmente, e o aviso (rodar OCR) abre o bloco de avisos. Um `isError` levaria o modelo a descartar as imagens, que são a resposta útil.

### Configuração nos clientes

Pelo npm (baixa o binário com o PDFium na primeira vez):

```sh
# Claude Code
claude mcp add pdfsift -- npx -y @vitorsilverio/pdfsift mcp
# com o pdfsift já instalado no PATH
claude mcp add pdfsift -- pdfsift mcp
```

Claude Desktop (`claude_desktop_config.json`), Cursor (`.cursor/mcp.json`) e a maioria dos clientes:

```json
{
  "mcpServers": {
    "pdfsift": {
      "command": "npx",
      "args": ["-y", "@vitorsilverio/pdfsift", "mcp"]
    }
  }
}
```

VS Code (`.vscode/mcp.json`):

```json
{
  "servers": {
    "pdfsift": { "type": "stdio", "command": "npx", "args": ["-y", "@vitorsilverio/pdfsift", "mcp"] }
  }
}
```

Genérico: qualquer cliente MCP com transporte stdio, comando `pdfsift` e argumento `mcp` (ou `npx -y @vitorsilverio/pdfsift mcp`). Para depurar: `npx @modelcontextprotocol/inspector pdfsift mcp`.
