# Uso e interface

Rascunho da interface. Pontos marcados com **(?)** estão em [questoes-abertas.md](questoes-abertas.md).

## Comandos

```sh
pdfsift <arquivo.pdf>              # converte para Markdown em stdout
pdfsift <arquivo.pdf> -o saida.md  # grava em arquivo; imagens em saida_assets/
pdfsift - < arquivo.pdf            # lê de stdin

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
| `--no-images` | Não exporta imagens; deixa só um marcador textual |
| `--pages <intervalo>` | Ex.: `1-5`, `3`, `10-`, `1,4,7-9` |
| `--json` | Saída estruturada (blocos, metadados, avisos) em vez de Markdown |
| `--password <senha>` | Para PDFs criptografados |
| `--page-markers <on\|off>` | Comentários `<!-- page: N -->` (padrão: on) **(?)** |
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
<!-- pdfsift: page 2 has no text layer; rendered to relatorio_assets/p002-page.png -->
```

Decisões de formato:
- **Comentários HTML** para metadados e avisos: não aparecem quando o Markdown é renderizado, mas a LLM lê.
- **Marcadores de página** permitem citar a origem ("conforme a página 7") e combinam com `--pages`.
- **Nomes de imagem determinísticos:** `p<página>-img<índice>.<ext>`. Imagens repetidas (logos) são exportadas uma vez só e referenciadas pelo mesmo nome.
- **Texto alternativo da imagem:** usa a legenda detectada ("Figura 1: …"), se houver. Senão, o atributo `/Alt` da tag. Senão, fica vazio.
- **Tabelas com células mescladas** saem como pipe table achatada, com o valor repetido em cada célula coberta ([decisão 0006](decisoes/0006-celulas-mescladas.md), proposta); sem grade segura, como bloco de layout.

## Onde ficam as imagens **(?)**

Proposta:
- Com `-o saida.md`, as imagens vão para `saida_assets/`.
- Em stdout, sem `--assets`, as imagens vão para `<tmp>/pdfsift/<nome-do-pdf>-<hash8>/` e o Markdown usa o caminho absoluto; o comentário do topo informa o diretório ([decisão 0004](decisoes/0004-imagens-caminhos.md)). `--no-images` não grava nada.
- Com `--no-images`, nada é gravado e as imagens viram `<!-- image: p001-img01, 640x480 -->`.

## Avisos e erros

- **Avisos** vão para stderr, uma linha cada, em formato legível e acionável:
  `warning: pages 3-5 have no text layer (scanned?). Rendered to x_assets/p003-page.png …; run OCR if text is needed.`
- Com `--json`, os avisos também aparecem na estrutura de saída.
- As mensagens de erro dizem **o que fazer**, não só o que falhou.

### Códigos de saída

| Código | Significado |
|---|---|
| 0 | Sucesso (pode ter avisos) |
| 1 | Erro geral (arquivo não encontrado, PDF corrompido) |
| 2 | Uso inválido (argumentos) |
| 3 | PDF criptografado: precisa de `--password` |
| 4 | Nenhum texto extraível no documento inteiro (só imagens) **(?)** |

## `--help` pensado para LLMs

- Curto: cabe numa olhada.
- Com 4 ou 5 exemplos reais logo no início.
- Lista os códigos de saída.
- `pdfsift --help` deve bastar para um agente usar a ferramenta corretamente sem ler mais nada.

## Modo MCP

`pdfsift mcp` expõe as ferramentas via stdio:

| Ferramenta | Parâmetros | Retorno |
|---|---|---|
| `pdf_info` | `path` | metadados e diagnóstico |
| `pdf_toc` | `path` | sumário com páginas |
| `pdf_to_markdown` | `path`, `pages?`, `images?` | Markdown, mais os caminhos das imagens |

A configuração no cliente será algo como `{"command": "npx", "args": ["-y", "pdfsift", "mcp"]}`.
