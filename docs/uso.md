# Uso e interface

Interface da linha de comando e **contrato de saída** que a 1.0 congela. Pontos marcados com **(?)** estão em [questoes-abertas.md](questoes-abertas.md).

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

## Contrato de saída

O que esta seção descreve é o que a **1.0 congela** ([decisão 0010](decisoes/0010-contrato-de-saida.md)): mudar a forma de uma construção abaixo, ou o tipo de um campo do JSON, exige versão *major* (ou `schema` novo). A **qualidade das heurísticas não é congelada**: um bloco de layout que passa a grade GFM, um título que muda de nível ou um parágrafo que passa a ser lista são correções, não quebras. Cada construção traz um exemplo tirado de `tests/snapshots/`, o que é **garantido** e o que **pode mudar**. Avisos de stderr e mensagens de erro: seção [Avisos e erros](#avisos-e-erros).

### Regras gerais

- Dialeto: CommonMark mais tabelas pipe do GFM. UTF-8, NFC, fim de linha `\n`, ligaduras (`ﬁ`) normalizadas, uma linha em branco entre blocos, um `\n` final. Mesma entrada e mesma versão dão saída idêntica byte a byte (sem data, sem caminho absoluto fora do stdout; ver [imagens](#imagens-e-figuras)).
- **Sem estrutura inventada**: na dúvida, parágrafo simples. Cabeçalhos e rodapés correntes, números de página e hifenização de fim de linha somem; colunas saem na ordem de leitura.
- **Escape** (só onde o texto seria lido como Markdown): `\`, `*` e `` ` `` sempre; `_` na borda de palavra; `[`/`]` só quando fechariam um link (`[14]` fica como está); `<` só se abre uma tag; no começo de bloco, `# > - + = ~ |` e `1.`/`1)`. Dentro de `<!-- … -->`, `--` vira `- -`.
- Metadados e avisos são **comentários HTML** (`<!-- … -->`): invisíveis quando renderizados, lidos pela LLM. Há quatro formas, todas abaixo: o cabeçalho, `<!-- page: N -->`, `<!-- pdfsift: page N … -->` e `<!-- figure text: … -->`.
- O JSON ([abaixo](#saída-estruturada---json)) é escrito da mesma lista de itens, então as decisões são as mesmas; só o texto é simples (sem escape).

### Cabeçalho e marcadores de página

```markdown
<!-- pdfsift: source=pandoc-lualatex.pdf pages=1-2/2 images=pandoc-lualatex_assets/ -->
<!-- page: 1 -->
# Documento de Referência do pdfsift
```

| Garantido | Pode mudar |
|---|---|
| Primeira linha sempre `<!-- pdfsift: source=<nome do arquivo> pages=<selecionadas>/<total>[ images=<dir>] -->`; `pages` é lista de intervalos (`1-3,7/12`) em ordem do PDF a partir de 1, não a numeração impressa; `images=` só quando um arquivo foi gravado. Sem frontmatter YAML. | Novos pares `chave=valor` ao fim da linha (aditivo: leia por chave). |
| `<!-- page: N -->` abre cada página selecionada (também a vazia), sem linha em branco entre ele e o item seguinte; `--no-page-markers` os omite (o JSON não muda). Uma lista ou citação que continua na página seguinte não leva linha em branco no marcador. As notas de rodapé da página vêm **antes** do marcador seguinte. | |

### Títulos

```markdown
# Listas
```

| Garantido | Pode mudar |
|---|---|
| ATX (`#` a `######`), nunca setext; um `#` final do texto é escapado. Sem ênfase dentro do título. Uma fonte por documento: outline, senão tags, senão tipografia. O título do documento também é `#`; pode haver vários `#`. | Quais blocos são títulos e o nível de cada um. Níveis podem pular (`#` e depois `###`) quando a fonte pula. |

JSON: `heading` ([esquema](schema/pdfsift.schema.json#/$defs/heading)).

### Parágrafos

| Garantido | Pode mudar |
|---|---|
| Linhas juntas por espaço simples; hifenização de fim de linha desfeita; parágrafo que atravessa coluna ou página sai inteiro (JSON: `page` é a de início). Dígitos e sinais elevados fora de nota viram sobrescrito Unicode (`m³`, `x⁻¹`); subscritos ficam como texto. | Onde um parágrafo termina; a decisão de hifenização (hífen que fica ou que sai); o que conta como cabeçalho corrente. |

JSON: `paragraph` ([esquema](schema/pdfsift.schema.json#/$defs/paragraph)).

### Listas

```markdown
1. Preparar o ambiente
2. Gerar os PDFs a partir desta fonte
   - com LaTeX
   - com Typst
3. Comparar a extração com o original
```

| Garantido | Pode mudar |
|---|---|
| Marcador `•`/`–` etc. vira `- `; número com `.` ou `)` vira `N. ` com o **número da fonte** (não renumera); outro enumerador (`(1)`, `a)`) fica no texto: `- (1) texto`. Subnível indentado pela largura do conteúdo do pai (2 espaços sob `- `, 3 sob `1. `). Parágrafo extra de um item entra indentado, depois de uma linha em branco. No Markdown, a lista que continua após quebra de página segue sem linha em branco no marcador. | Aninhamento, e se um parágrafo é item de lista. |

JSON: `list` ([esquema](schema/pdfsift.schema.json#/$defs/list)): itens consecutivos **da mesma página**, para cada item ter uma só `page` citável. A lista que continua na página seguinte é outro item `list` com `"continued": true` (o campo some nos demais); o `depth` é mantido. Se o item da página anterior continua com um parágrafo na página nova, esse parágrafo é a **primeira entrada** do `list` continuado (o `depth` do item, sem `number`), e não um `paragraph` solto; `ordered` de uma lista continuada herda o da anterior. `depth` 0 é o topo; `number` só em item numerado; o enumerador que não é número fica no início de `text`; parágrafos extras vão no `text` do item, separados por linha em branco.

### Citações

```markdown
> Uma citação em bloco aparece recuada e, às vezes, em itálico. Ela pode ocupar mais de uma linha.
```

| Garantido | Pode mudar |
|---|---|
| `> ` por nível (`> > ` é citação dentro de citação); entre parágrafos da mesma citação, uma linha só com `>`. | O que é citação (tags, ou recuo medido): um bloco recuado pode não ser reconhecido, ou um resumo recuado ser tomado por citação. |

JSON: `quote` com `paragraphs: [{text, depth}]` ([esquema](schema/pdfsift.schema.json#/$defs/quote)); parágrafos consecutivos **da mesma página** formam um item; a continuação na página seguinte abre outro `quote` com `"continued": true` (campo ausente nos demais).

### Ênfase, links e código em linha

```markdown
Um parágrafo também pode conter **texto em negrito**, *texto em itálico*, ***os dois ao mesmo tempo***, `código inline` e um [link para o repositório](https://github.com/vitorsilverio/pdfsift).
```

| Garantido | Pode mudar |
|---|---|
| `**negrito**`, `*itálico*`, `***ambos***`, `` `código` `` (fonte monoespaçada; a cerca cresce se o texto tem crases; nada é escapado dentro), `[texto](uri)` (anotação `/Link` sobre o texto). Marcadores colam no texto (`**palavra** seguinte`). Ênfase que cobre **todas** as letras do item é descartada (o título, a legenda e o parágrafo todo em negrito já se leem como tal). Ênfase sem letra nem dígito, ou que o CommonMark não leria, é descartada. Fontes de matemática (`CMMI10`…) não geram itálico. Link cujo texto é a própria URL fica URL pura. Não há `~~riscado~~`, sublinhado, HTML nem links sem anotação. | Quais trechos são ênfase ou código (depende dos nomes e flags das fontes); links não detectados. |

No JSON o texto é simples: nenhuma ênfase, código ou link aparece.

### Notas de rodapé

```markdown
… Há ainda uma nota de rodapé ao final desta frase.[^1]

[^1]: Notas de rodapé costumam usar uma fonte menor, ficar na parte inferior da página e ser referenciadas por um número sobrescrito no texto.
```

| Garantido | Pode mudar |
|---|---|
| Chamada `[^n]` no texto e definição `[^n]: texto` ao fim da **mesma página** (antes do marcador seguinte); nota de fim fica onde está. Se o número repete no documento, o rótulo é `p<página>-<n>` (`[^p2-1]`). Só se emite quando se acha chamada **e** nota com o mesmo número; senão o sobrescrito fica como dígito Unicode. | A detecção (um sobrescrito pode deixar de ser chamada, ou o contrário). |

JSON: `footnote` com `label` e `text`; a chamada fica como `[^label]` dentro do `text` dos outros itens ([esquema](schema/pdfsift.schema.json#/$defs/footnote)).

### Tabelas

```markdown
População e área urbana por região (dados ilustrativos).

| Região | População (mil hab.) / 2010 | População (mil hab.) / 2022 |
|---|:---:|:---:|
| Norte | 15.864 | 17.355 |
```

(Exemplo de `tables-ii/chrome.md`, cortado às três primeiras colunas.)

| Garantido | Pode mudar |
|---|---|
| **Grade certa**: tabela pipe GFM. Cabeçalho = primeira linha lógica; cabeçalho de vários níveis vira uma linha com os níveis unidos por ` / ` (`Matrículas / Manhã`; `rows` do JSON já sem os níveis). Linha de alinhamento medido: `---` esquerda, `---:` direita, `:---:` centro. Célula com várias linhas: linhas juntas (e desfeitas as hifenizações); `|` vira `\|`; célula vazia fica vazia. Célula mesclada: **achatada**, valor repetido em cada célula coberta (decisões [0006](decisoes/0006-celulas-mescladas.md), [0009](decisoes/0009-spans-e-legendas-de-tabela.md)); sem HTML, sem `colspan`. Legenda: parágrafo **antes** da tabela (movido para cima se estava embaixo), com o texto original; no JSON, `caption` e não repetida como parágrafo. Tabela que atravessa páginas sai uma vez, na página onde começa, sem o cabeçalho repetido. Ênfase da linha inteira (cabeçalho em negrito) é descartada; monoespaçado na célula vira código em linha. | **Grade ou bloco de layout**: o que é grade, quantos níveis de cabeçalho, onde cortam as colunas, o alinhamento, e a legenda achada. |

**Bloco de layout** (grade incerta: fronteira de coluna rejeitada, mescla sem tag): bloco cercado com as palavras dispostas por x, como `pdftotext -layout`, para a LLM ler as colunas; mesma legenda antes. Exemplo de `hard-tables/libreoffice.md` (cabeçalho em dois níveis sem tags):

````markdown
```
Indicador                                   1º semestre                     2º semestre
                        2023                      2024             2023            2024
Receita líquida                 1.240,5         1.318,2         1.402,9          1.511,0
```
````

Garantido: cerca ```` ``` ```` (quatro crases se o texto tem três), sem linguagem. Pode mudar: o conteúdo e a decisão de usar o bloco (uma tabela pode virar grade numa versão melhor, no mesmo formato).

JSON: `table` e `table_layout` ([`table`](schema/pdfsift.schema.json#/$defs/table), [`table_layout`](schema/pdfsift.schema.json#/$defs/table_layout)); `header`, cada linha e `align` têm o mesmo tamanho.

### Bloco de código

````markdown
```
fn main() {
    let doc = load("exemplo.pdf");
}
```
````

| Garantido | Pode mudar |
|---|---|
| Cerca ```` ``` ```` (quatro crases se o código tem três), **sem linguagem**; recuo e quebras reproduzidos a partir da posição x (largura mediana do caractere), espaços finais cortados. | Quais blocos são código (linhas em fonte monoespaçada). |

JSON: `code` ([esquema](schema/pdfsift.schema.json#/$defs/code)).

### Imagens e figuras

```markdown
![Pôr do sol sintético sobre colinas, gerado por script](chrome_assets/p001-01.jpg "Paisagem com céu azul que fica alaranjado perto do horizonte")
```

(Exemplo de `images/chrome.md`, o título cortado.)

| Garantido | Pode mudar |
|---|---|
| `![alt](caminho)` no ponto da ordem de leitura onde a imagem está; `![alt](caminho "título")` quando o `/Alt` da tag diz mais que a legenda. `alt` = legenda detectada, senão `/Alt`, senão vazio (nunca inventado), espaços colapsados, `[`/`]` soltos escapados. Arquivos `p<página>-<índice>.<ext>` (`.jpg` quando o JPEG pôde ser copiado, senão `.png`); a mesma imagem (logo repetido) é gravada uma vez e citada de novo. Caminho: `<saída>_assets/` com `-o`, `<tmp>/pdfsift/<nome>-<hash8>/` absoluto no stdout, `--assets DIR` vence; barras `/`; `<…>` em volta se há espaço ou parêntese. Figura vetorial com rótulos (gráfico) é renderizada inteira como **um** PNG, sem repetir os rótulos no texto (JSON: `kind: "figure"`). | Quais objetos são imagem (ornamentos e fios somem), o agrupamento de uma figura, a legenda achada. |

**`--no-images`** (decisão 0010): nada é gravado e a imagem vira `\[image: alt\]` (`\[image: alt — descrição\]` com título); sem alt nem legenda, **nada** (JSON: nenhum item). Uma figura vetorial não renderizada deixa os rótulos num comentário, na ordem de leitura, separados por ` | `:

```markdown
\[image: Desempenho fictício de quatro produtores de PDF — Gráfico de barras: LaTeX 42, Typst 35, LibreOffice 27 e Chrome 19 páginas por segundo\]

<!-- figure text: Páginas por segundo, por produtor | 50 | 42 | 35 | 27 | 25 | 19 | 0 | LaTeX | Typst | LibreOffice | Chrome | Valores fictícios, só para o teste. -->
```

**Páginas sem texto** (comentário, e imagem para a escaneada):

| Caso | Markdown | JSON |
|---|---|---|
| Escaneada (imagem da página, sem camada de texto) | `<!-- pdfsift: page 4 has no text layer (scanned); run OCR if its text is needed -->` e `![page 4 (scanned)](chrome_assets/p004-page.jpg)` (exemplo de `images/chrome.md`; sem a imagem, só o comentário) | `scanned_page` e depois `image` com `kind: "scan"` e `alt: "page 4 (scanned)"`, o mesmo texto do Markdown |
| Escaneada com camada OCR invisível (o texto da camada é emitido) | `<!-- pdfsift: page N is a scan; its text comes from an OCR layer -->` | `ocr_page` |
| Sem texto e que a análise de escaneadas não classificou (sem imagem gravada) | `<!-- pdfsift: page N has no text layer -->` | `no_text_layer` |
| Em branco | `<!-- pdfsift: page N has no text -->` | `blank_page` |

Garantido: o texto de cada comentário até `page N`, a imagem `p<página>-page.<ext>`, a ordem (comentário, depois imagem). Pode mudar: o que é "escaneada", e a parte do comentário depois de `page N …` (a mensagem pode ser reescrita; leia por `page N`).

### Frações e letras matemáticas

```markdown
T = ((correções feitas no período) / (entregas feitas no mesmo período)) × 100
```

(Exemplo de `loose-layout/chrome.md`.)

| Garantido | Pode mudar |
|---|---|
| **Fração em destaque** (numerador sobre barra sobre denominador): uma linha em forma linear `X = ((num) / (den)) × 100`, com os dois lados entre parênteses, no Markdown e no JSON. **Letras matemáticas** do Unicode (U+1D400–1D7FF: negrito, itálico, sem serifa e monoespaçado; latinas, gregas e dígitos; mais `ℎ` U+210E) saem como letras e dígitos comuns (`𝑇𝑜𝑡𝑎𝑙` vira `Total`); script, fraktur e double-struck (`ℒ`, `𝔤`, `𝔸`, `𝟙`) ficam, porque ali o estilo tem significado ([decisão 0010](decisoes/0010-contrato-de-saida.md)). | Quais equações são reconhecidas como fração (só uma linha de numerador e uma de denominador, centradas na barra); outras equações não são reescritas: saem como o texto que o PDF dá, na ordem de leitura. |

## Saída estruturada (`--json`)

`pdfsift arquivo.pdf --json` (ou `--json -o saida.json`) emite um documento JSON espelho da conversão, para programas e agentes que querem a estrutura em vez do texto. É escrito a partir da **mesma lista de itens** que o Markdown (`markdown::build`), então as decisões são idênticas: títulos, parágrafos juntados entre colunas e páginas, listas, tabelas, imagens e legendas, avisos de página. As imagens são gravadas como no Markdown ([decisão 0004](decisoes/0004-imagens-caminhos.md)), e `path` é o mesmo link que o Markdown usaria. O formato (campos, tipos, obrigatoriedade) está em [`docs/schema/pdfsift.schema.json`](schema/pdfsift.schema.json) (JSON Schema 2020-12); a tabela abaixo diz só como cada item se relaciona com o Markdown, e `tests/json_schema.rs` valida os snapshots contra o esquema.

Diferenças só de forma:
- os marcadores de página viram o campo `page` de cada item (a página onde o item começa); não há itens de página, e `--no-page-markers` não muda o JSON;
- o texto é **simples**, sem escape de Markdown (`*`, `_`, `[`… saem como estão) e sem ênfase, código ou link em linha; as chamadas de nota continuam `[^label]`;
- listas e citações que atravessam a página recomeçam como outro item na página seguinte, marcado com `"continued": true` (o Markdown as continua sem linha em branco); o parágrafo de continuação de um item de lista fica dentro do item (primeira entrada do `list` continuado);
- a página escaneada: `scanned_page` seguido de `image` com `kind: "scan"` e `alt: "page N (scanned)"`, como no Markdown;
- os avisos aparecem em `warnings` (os mesmos de stderr, na mesma ordem; stderr continua recebendo-os, salvo com `-q`).

Chaves em ordem fixa, UTF-8, JSON indentado com 2 espaços e uma quebra de linha final; mesma entrada, mesma saída (`info --json` e `toc --json` são uma linha só).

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

Itens (`type`), em ordem de leitura, todos com `page`. Campos e tipos no [esquema](schema/pdfsift.schema.json#/$defs/item):

| `type` | Markdown correspondente | Notas |
|---|---|---|
| [`heading`](schema/pdfsift.schema.json#/$defs/heading) | `# …` | `level` 1–6 |
| [`paragraph`](schema/pdfsift.schema.json#/$defs/paragraph) | parágrafo | |
| [`list`](schema/pdfsift.schema.json#/$defs/list) | `- ` / `N. ` | `depth`, `number?`; enumerador que não é número fica em `text` |
| [`code`](schema/pdfsift.schema.json#/$defs/code) | bloco cercado | |
| [`quote`](schema/pdfsift.schema.json#/$defs/quote) | `> ` | `paragraphs[].depth` |
| [`table`](schema/pdfsift.schema.json#/$defs/table) | tabela pipe | `caption?` (no Markdown, parágrafo antes); `header` já com os níveis unidos por ` / ` |
| [`table_layout`](schema/pdfsift.schema.json#/$defs/table_layout) | bloco cercado de layout | `caption?`, `text` |
| [`image`](schema/pdfsift.schema.json#/$defs/image) | `![alt](path "title")` | `path` null com `--no-images`; `kind`: `image`, `figure` (vetorial renderizada), `scan` |
| [`figure_text`](schema/pdfsift.schema.json#/$defs/figure_text) | `<!-- figure text: … -->` | `texts` |
| [`footnote`](schema/pdfsift.schema.json#/$defs/footnote) | `[^label]: …` | fecha os itens da página; nota de fim fica onde está |
| [`scanned_page`, `ocr_page`, `no_text_layer`, `blank_page`](schema/pdfsift.schema.json#/$defs/page_note) | `<!-- pdfsift: page N … -->` | só `type` e `page` |

Campos de topo: `schema`, `source` (só o nome do arquivo), `pages` (`selected`, `total`), `images_dir` (null quando nenhuma imagem foi gravada), `warnings`, `items`. Com `--no-images`, uma imagem sem texto alternativo não gera item (como no Markdown).

### `info --json` e `toc --json`

`pdfsift info arquivo.pdf` imprime um diagnóstico curto em texto; com `--json`, uma linha JSON ([`#/$defs/info`](schema/pdfsift.schema.json#/$defs/info)):

```text
pages: 4
pdf version: 1.4
encrypted: no
tagged: yes
outline: none
page size: 595 x 842 pt (A4)
text: 3/4 pages; scanned: 4
images: 4; figures: 1
markdown: ~1.0k tokens (4049 chars); largest page: 2 (~385 tokens)
next: pdfsift images.pdf
next: run OCR on the scanned pages to get their text (e.g. ocrmypdf images.pdf images-ocr.pdf), then convert the new file
```

(Saída de `info` sobre `tests/corpus/generated/images/out/chrome.pdf`, cortada nos metadados e com o caminho encurtado.) Garantido: os campos do esquema (`file` é o caminho como foi dado, não só o nome, então o JSON de `info` varia com o diretório), `markdown_tokens` como estimativa (caracteres / 4), `page_tokens[0]` = página 1, `suggestions` como linhas de comando e, com páginas escaneadas sem camada OCR, uma última sugestão em texto (`run OCR on the scanned pages to get their text (e.g. ocrmypdf x.pdf x-ocr.pdf), then convert the new file`; `next: …` no texto de `info`). Pode mudar: as linhas de texto de `info` (o texto é para leitura; programas leem o JSON), os próximos passos sugeridos e os números estimados.

`pdfsift toc arquivo.pdf` imprime o sumário em texto, com `--json` uma linha ([`#/$defs/toc`](schema/pdfsift.schema.json#/$defs/toc)):

```text
<!-- toc from outline; 2 pages -->
- Introdução (p. 1)
  - Motivação (p. 1)
- Listas (pp. 1-2)
```

```json
{"schema":1,"source":"outline","pages":2,"entries":[{"level":1,"title":"Introdução","page":1,"end_page":1},{"level":1,"title":"Listas","page":1,"end_page":2}]}
```

Garantido: `source` é `outline`, `headings` ou `none`; `end_page` nunca antes de `page` e é a página em que a próxima seção começa (compartilhada) ou a última do documento, o que serve direto para `--pages page-end_page`. Pode mudar: quais títulos entram quando não há outline (`headings`), e o texto do modo legível.

**Versão e esquema** ([decisão 0010](decisoes/0010-contrato-de-saida.md), [achado 038](achados/038-schema-json.md)): a primeira chave é `"schema": 1`, também em `info --json` e `toc --json` (um contador por saída). Ela só sobe numa mudança incompatível (campo removido, renomeado ou com outro tipo); campos e tipos de item novos são aditivos e não a sobem, então **ignore campos e tipos de item que você não conhece**. A raiz do esquema descreve a conversão, `#/$defs/info` e `#/$defs/toc` as outras duas saídas.

## Onde ficam as imagens

Decisão 0004 (aceita):
- Com `-o saida.md`, as imagens vão para `saida_assets/`.
- Em stdout, sem `--assets`, as imagens vão para `<tmp>/pdfsift/<nome-do-pdf>-<hash8>/` e o Markdown usa o caminho absoluto; o comentário do topo informa o diretório ([decisão 0004](decisoes/0004-imagens-caminhos.md)). `--no-images` não grava nada.
- Com `--no-images`, nada é gravado: uma imagem com texto alternativo ou legenda vira `\[image: alt\]` (`\[image: alt — descrição\]` quando o `/Alt` diz mais que a legenda), uma sem texto não deixa nada (uma marca vazia gasta tokens e não diz nada; decisão 0010); o texto de uma figura vetorial continua em `<!-- figure text: … -->`.

## Avisos e erros

O catálogo completo, com o texto exato de cada uma das 77 mensagens, onde aparece, o código de saída e quando dispara, está em [`tests/messages/catalogue.txt`](../tests/messages/catalogue.txt). Um teste o fixa, então qualquer mudança de texto aparece no diff ([achado 042](achados/042-mensagens.md)). O `--help` de cada comando está fixado do mesmo jeito em [`tests/messages/help.txt`](../tests/messages/help.txt).

- **Forma:** um prefixo por canal (`error:` ou `warning:`), depois o caminho do arquivo como foi passado, o que aconteceu e, após `;`, o que fazer. Uma linha cada. A exceção é o erro "PDFium library not found", que lista os caminhos procurados.
- **Avisos** vão para stderr. Páginas e imagens com o mesmo problema viram um aviso só, com intervalos:
  `warning: pages 1-3 have no text layer (scanned?): saved to /tmp/pdfsift/doc-1a2b3c4d/p001-page.png … /tmp/pdfsift/doc-1a2b3c4d/p003-page.png; run OCR if their text is needed`
- **Erros**, por exemplo:
  - `error: doc.pdf: encrypted; rerun with --password <password>`
  - `error: doc.pdf: not a PDF (it starts with "<html><head>"); pass a PDF file`
  - `error: doc.pdf: --pages asks for page 99, but it has 3 pages; choose pages within 1-3`
  - `error: doc.pdf: no progress for 60 s on page 7; the PDF is damaged or built to hang readers (…). Print it to a new PDF from a viewer and convert that, or convert the other pages with --pages` ([achado 035](achados/035-fuzzing.md))
- **PDF criptografado** ([achado 036](achados/036-criptografados.md)):
  - Com senha de usuário vazia, abre sem `--password` (RC4, AES-128, AES-256). Se pede senha, sai com código 3 e o erro acima.
  - Uma `--password` errada num arquivo que abre sem senha é descartada: `warning: doc.pdf: the --password given is wrong, but the file opens without one; omit --password`.
  - Permissões que proíbem copiar texto não impedem a conversão: `warning: doc.pdf: its owner forbids copying text; converted anyway, so check that you may use the content`. Não há aviso quando o arquivo foi aberto com a senha de dono.
  - `info` mostra a mesma informação na linha `encrypted:` e, no JSON, em `password_required` e `copy_restricted`.
- `-q` suprime os avisos, nunca os erros.
- Com `--json`, os avisos também aparecem em `warnings`.
- O texto do sistema operacional dentro de alguns erros (arquivo ilegível, falha ao gravar) vem no idioma do sistema e varia entre máquinas.

### Códigos de saída

[Decisão 0007](decisoes/0007-codigos-de-saida.md):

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
