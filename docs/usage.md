# Usage and interface

Command-line interface and the **output contract, frozen in 1.0.0**: a change to anything marked *Guaranteed* below needs a new major version (or a new `schema` in the JSON). Heuristic quality keeps improving in minor and patch releases. The decisions and findings linked below are in Portuguese. The sample documents in the examples are in Portuguese too: they are real snapshots from the test corpus.

## Commands

```sh
pdfsift <file.pdf>                 # converts to Markdown on stdout
pdfsift <file.pdf> -o out.md       # writes to a file; images in out_assets/

pdfsift info <file.pdf>            # diagnosis before converting: pages, metadata, encryption, tags, outline,
                                   # page size, text layer (scanned/OCR), images, estimated Markdown tokens
                                   # and the suggested next command; --json: the same as one JSON line
pdfsift toc <file.pdf> [--json]    # table of contents (outline, else detected headings) with each section's page range, for --pages
pdfsift find <file.pdf> <term>... [--pages SPEC] [--max N] [--json]
                                   # where a term appears: page, section and the sentence or table row (with its header)
pdfsift mcp                        # MCP server over stdio
```

### Main options

| Option | Effect |
|---|---|
| `-o, --output <file>` | Writes the Markdown to a file instead of stdout |
| `--assets <dir>` | Directory for exported images |
| `--no-images` | Writes no images; an image with alt text or a caption becomes `\[image: alt\]`, one without text leaves nothing ([decision 0010](decisoes/0010-contrato-de-saida.md)) |
| `--pages <range>` | E.g. `1-5`, `3`, `10-`, `1,4,7-9` |
| `--json` | Structured output (blocks, metadata, warnings) instead of Markdown |
| `--password <password>` | For encrypted PDFs |
| `--no-page-markers` | Omits the `<!-- page: N -->` comments, on by default (decision 0010) |
| `--line-breaks <joined\|sentence>` | Lines inside paragraphs. `joined` (default) is the output described below, unchanged. `sentence` is an additive opt-in: see [Line breaks](#line-breaks-inside-prose---line-breaks-sentence) |
| `-q, --quiet` | Suppresses warnings on stderr |

## Output contract

What this section describes is what **1.0 freezes** ([decision 0010](decisoes/0010-contrato-de-saida.md)): changing the shape of a construct below, or the type of a JSON field, requires a *major* version (or a new `schema`). The **quality of the heuristics is not frozen**: a layout block that becomes a GFM grid, a heading that changes level or a paragraph that becomes a list are fixes, not breaking changes. Each construct has an example taken from `tests/snapshots/`, what is **guaranteed** and what **may change**. Warnings on stderr and error messages: see [Warnings and errors](#warnings-and-errors).

### General rules

- Dialect: CommonMark plus GFM pipe tables. UTF-8, NFC, `\n` line endings, ligatures (`ﬁ`) normalized, one blank line between blocks, one final `\n`. The same input and version give byte-identical output (no date, no absolute path except on stdout; see [images](#images-and-figures)).
- **No invented structure**: when in doubt, a plain paragraph. Running headers and footers, page numbers and end-of-line hyphenation disappear; columns come out in reading order.
- **Escaping** (only where the text would be read as Markdown): `\`, `*` and `` ` `` always; `_` at a word edge; `[`/`]` only when they would close a link (`[14]` stays as is); `<` only if it opens a tag; at the start of a block, `# > - + = ~ |` and `1.`/`1)`. Inside `<!-- … -->`, `--` becomes `- -`.
- Metadata and warnings are **HTML comments** (`<!-- … -->`): invisible when rendered, read by the LLM. There are four forms, all below: the header, `<!-- page: N -->`, `<!-- pdfsift: page N … -->` and `<!-- figure text: … -->`.
- The JSON ([below](#structured-output---json)) is written from the same item list, so the decisions are the same; only the text is plain (no escaping).

### Header and page markers

```markdown
<!-- pdfsift: source=pandoc-lualatex.pdf pages=1-2/2 images=pandoc-lualatex_assets/ -->
<!-- page: 1 -->
# Documento de Referência do pdfsift
```

| Guaranteed | May change |
|---|---|
| First line always `<!-- pdfsift: source=<file name> pages=<selected>/<total>[ images=<dir>] -->`; `pages` is a list of ranges (`1-3,7/12`) in PDF order from 1, not the printed numbering; `images=` only when a file was written. No YAML frontmatter. | New `key=value` pairs at the end of the line (additive: read by key). |
| `<!-- page: N -->` opens each selected page (empty ones too), with no blank line between it and the next item; `--no-page-markers` omits them (the JSON does not change). A list or quote that continues on the next page gets no blank line at the marker. A page's footnotes come **before** the next marker. | |

### Headings

```markdown
# Listas
```

| Guaranteed | May change |
|---|---|
| ATX (`#` to `######`), never setext; a trailing `#` in the text is escaped. No emphasis inside a heading. One source per document: outline, else tags, else typography. The document title is also `#`; there may be several `#`. | Which blocks are headings and the level of each. Levels may skip (`#` then `###`) when the source skips. |

JSON: `heading` ([schema](schema/pdfsift.schema.json#/$defs/heading)).

### Paragraphs

| Guaranteed | May change |
|---|---|
| Lines joined by a single space; end-of-line hyphenation undone; a paragraph that crosses a column or page comes out whole (JSON: `page` is the starting one). Raised digits and signs outside a note become Unicode superscripts (`m³`, `x⁻¹`); subscripts stay as text. | Where a paragraph ends; the hyphenation decision (hyphen kept or dropped); what counts as a running header. |

JSON: `paragraph` ([schema](schema/pdfsift.schema.json#/$defs/paragraph)).

#### Line breaks inside prose (`--line-breaks sentence`)

The guarantee above (lines joined by a single space) is the **default** and is not changed by this option: without it the output is byte-identical to previous 1.x versions. `--line-breaks sentence` (MCP: `"line_breaks": "sentence"`) is an opt-in that puts **one sentence per line** inside paragraphs, list item text, quote paragraphs and footnote definitions, after de-hyphenation. A soft line break does not end a CommonMark paragraph, so the rendered text is the same; the point is that `grep` returns one sentence instead of a whole paragraph (about half the characters, [finding 053](achados/053-quebras-de-linha-e-grep.md)).

```markdown
- Federally-funded sites: These sites are authorized by the SECURE Water Act of 2009.
  Groundwater levels are continuously measured at 15- to 60-minute intervals.
```

Continuation lines are indented as CommonMark requires (the item's content width, `> ` again in a quote, four spaces in a footnote definition). A line break is never inserted inside a word, a code span, a link, or after an abbreviation or initial (`e.g.`, `et al.`, `Fig.`, `Dr.`, `J.`); a sentence start that CommonMark would read as another block (`#`, `>`, `-`, `1.`, `|`...) stays on the previous line. Headings, tables, code and layout blocks, HTML comments and image lines are never touched, and `--json` is unaffected. Removing the inserted newlines gives the default output exactly. The sentence boundary is a heuristic: a wrong cut only adds a line break.

### Lists

```markdown
1. Preparar o ambiente
2. Gerar os PDFs a partir desta fonte
   - com LaTeX
   - com Typst
3. Comparar a extração com o original
```

| Guaranteed | May change |
|---|---|
| A `•`/`–` etc. marker becomes `- `; a number with `.` or `)` becomes `N. ` with the **source's number** (no renumbering); another enumerator (`(1)`, `a)`) stays in the text: `- (1) text`. A sublevel is indented by the parent's content width (2 spaces under `- `, 3 under `1. `). An extra paragraph of an item is indented, after a blank line. In Markdown, a list that continues after a page break goes on with no blank line at the marker. | Nesting, and whether a paragraph is a list item. |

JSON: `list` ([schema](schema/pdfsift.schema.json#/$defs/list)): consecutive items **from the same page**, so each item has a single citable `page`. A list that continues on the next page is another `list` item with `"continued": true` (the field is absent on the others); `depth` is kept. If the previous page's item continues with a paragraph on the new page, that paragraph is the **first entry** of the continued `list` (the item's `depth`, no `number`), not a loose `paragraph`; `ordered` of a continued list inherits the previous one's. `depth` 0 is the top; `number` only on a numbered item; an enumerator that is not a number stays at the start of `text`; extra paragraphs go in the item's `text`, separated by a blank line.

### Quotes

```markdown
> Uma citação em bloco aparece recuada e, às vezes, em itálico. Ela pode ocupar mais de uma linha.
```

| Guaranteed | May change |
|---|---|
| `> ` per level (`> > ` is a quote inside a quote); between paragraphs of the same quote, a line with only `>`. | What counts as a quote (tags, or measured indentation): an indented block may go unrecognized, or an indented abstract may be taken for a quote. |

JSON: `quote` with `paragraphs: [{text, depth}]` ([schema](schema/pdfsift.schema.json#/$defs/quote)); consecutive paragraphs **from the same page** form one item; the continuation on the next page opens another `quote` with `"continued": true` (field absent on the others).

### Emphasis, links and inline code

```markdown
Um parágrafo também pode conter **texto em negrito**, *texto em itálico*, ***os dois ao mesmo tempo***, `código inline` e um [link para o repositório](https://github.com/vitorsilverio/pdfsift).
```

| Guaranteed | May change |
|---|---|
| `**bold**`, `*italic*`, `***both***`, `` `code` `` (monospaced font; the fence grows if the text has backticks; nothing is escaped inside), `[text](uri)` (a `/Link` annotation over the text). Markers hug the text (`**word** next`). Emphasis that covers **all** the letters of the item is dropped (a title, caption or paragraph entirely in bold already reads as such). Emphasis with no letter or digit, or that CommonMark would not read, is dropped. Math fonts (`CMMI10`…) produce no italics. A link whose text is the URL itself stays a bare URL. There is no `~~strikethrough~~`, underline, HTML or links without an annotation. | Which spans are emphasis or code (depends on font names and flags); links not detected. |

In the JSON the text is plain: no emphasis, code or link appears.

### Footnotes

```markdown
… Há ainda uma nota de rodapé ao final desta frase.[^1]

[^1]: Notas de rodapé costumam usar uma fonte menor, ficar na parte inferior da página e ser referenciadas por um número sobrescrito no texto.
```

| Guaranteed | May change |
|---|---|
| A `[^n]` call in the text and a `[^n]: text` definition at the end of the **same page** (before the next marker); an endnote stays where it is. If the number repeats in the document, the label is `p<page>-<n>` (`[^p2-1]`). Emitted only when a call **and** a note with the same number are found; otherwise the superscript stays as a Unicode digit. | The detection (a superscript may stop being a call, or the reverse). |

JSON: `footnote` with `label` and `text`; the call stays as `[^label]` inside the `text` of the other items ([schema](schema/pdfsift.schema.json#/$defs/footnote)).

### Tables

```markdown
População e área urbana por região (dados ilustrativos).

| Região | População (mil hab.) / 2010 | População (mil hab.) / 2022 |
|---|:---:|:---:|
| Norte | 15.864 | 17.355 |
```

(Example from `tables-ii/chrome.md`, cut to the first three columns.)

| Guaranteed | May change |
|---|---|
| **Confident grid**: a GFM pipe table. Header = first logical row; a multi-level header becomes one row with the levels joined by ` / ` (`Matrículas / Manhã`; the JSON `rows` already without the levels). Alignment row from measurement: `---` left, `---:` right, `:---:` center. A multi-line cell: lines joined (and hyphenations undone); `|` becomes `\|`; an empty cell stays empty. A merged cell is **flattened**, the value repeated in each covered cell (decisions [0006](decisoes/0006-celulas-mescladas.md), [0009](decisoes/0009-spans-e-legendas-de-tabela.md)); no HTML, no `colspan`. Caption: a paragraph **before** the table (moved up if it was below), with the original text; in the JSON, `caption`, and not repeated as a paragraph. A table that crosses pages is analysed as one, then printed in one piece per page, each after its page marker, so every row stays on its own page: a piece repeats the header only where the PDF repeats it (otherwise its first row is its header, as when that page is converted alone). A layout block (below) follows the same rule since 1.3: one fenced piece per page, all with the columns of the whole block. Whole-row emphasis (a bold header) is dropped; monospaced text in a cell becomes inline code. | **Grid or layout block**: what is a grid, how many header levels, where the columns cut, the alignment, and the caption found. |

**Layout block** (uncertain grid: a column boundary rejected, a merge without tags): a fenced block with the words laid out by x, like `pdftotext -layout`, so the LLM reads the columns; same caption before. Example from `hard-tables/libreoffice.md` (two-level header without tags):

````markdown
```
Indicador                                   1º semestre                     2º semestre
                        2023                      2024             2023            2024
Receita líquida                 1.240,5         1.318,2         1.402,9          1.511,0
```
````

Guaranteed: a ```` ``` ```` fence (four backticks if the text has three), no language. May change: the content and the decision to use the block (a table may become a grid in a better version, in the same format).

JSON: `table` and `table_layout` ([`table`](schema/pdfsift.schema.json#/$defs/table), [`table_layout`](schema/pdfsift.schema.json#/$defs/table_layout)); `header`, each row and `align` have the same length.

### Code block

````markdown
```
fn main() {
    let doc = load("exemplo.pdf");
}
```
````

| Guaranteed | May change |
|---|---|
| A ```` ``` ```` fence (four backticks if the code has three), **no language**; indentation and line breaks reproduced from the x position (median character width), trailing spaces trimmed. | Which blocks are code (lines in a monospaced font). |

JSON: `code` ([schema](schema/pdfsift.schema.json#/$defs/code)).

### Images and figures

```markdown
![Pôr do sol sintético sobre colinas, gerado por script](chrome_assets/p001-01.jpg "Paisagem com céu azul que fica alaranjado perto do horizonte")
```

(Example from `images/chrome.md`, the title cut.)

| Guaranteed | May change |
|---|---|
| `![alt](path)` at the point of the reading order where the image is; `![alt](path "title")` when the tag's `/Alt` says more than the caption. `alt` = detected caption, else `/Alt`, else empty (never invented), whitespace collapsed, stray `[`/`]` escaped. Files `p<page>-<index>.<ext>` (`.jpg` when the JPEG could be copied, else `.png`); the same image (a repeated logo) is written once and cited again. Path: `<output>_assets/` with `-o`, absolute `<tmp>/pdfsift/<name>-<hash8>/` on stdout, `--assets DIR` wins; `/` separators; `<…>` around it if there is a space or parenthesis. A vector figure with labels (a chart) is rendered whole as **one** PNG, without repeating the labels in the text (JSON: `kind: "figure"`). | Which objects are images (ornaments and rules disappear), the grouping of a figure, the caption found. |

**`--no-images`** (decision 0010): nothing is written and the image becomes `\[image: alt\]` (`\[image: alt — description\]` with a title); with no alt and no caption, **nothing** (JSON: no item). A vector figure that is not rendered leaves its labels in a comment, in reading order, separated by ` | `:

```markdown
\[image: Desempenho fictício de quatro produtores de PDF — Gráfico de barras: LaTeX 42, Typst 35, LibreOffice 27 e Chrome 19 páginas por segundo\]

<!-- figure text: Páginas por segundo, por produtor | 50 | 42 | 35 | 27 | 25 | 19 | 0 | LaTeX | Typst | LibreOffice | Chrome | Valores fictícios, só para o teste. -->
```

**Pages without text** (a comment, and an image for the scanned one):

| Case | Markdown | JSON |
|---|---|---|
| Scanned (page image, no text layer) | `<!-- pdfsift: page 4 has no text layer (scanned); run OCR if its text is needed -->` and `![page 4 (scanned)](chrome_assets/p004-page.jpg)` (example from `images/chrome.md`; without the image, only the comment) | `scanned_page` then `image` with `kind: "scan"` and `alt: "page 4 (scanned)"`, the same text as the Markdown |
| Scanned with an invisible OCR layer (the layer's text is emitted) | `<!-- pdfsift: page N is a scan; its text comes from an OCR layer -->` | `ocr_page` |
| No text and not classified by the scan analysis (no image written) | `<!-- pdfsift: page N has no text layer -->` | `no_text_layer` |
| Blank | `<!-- pdfsift: page N has no text -->` | `blank_page` |

Guaranteed: each comment's text up to `page N`, the image `p<page>-page.<ext>`, the order (comment, then image). May change: what counts as "scanned", and the part of the comment after `page N …` (the message may be rewritten; read by `page N`).

### Fractions and math letters

```markdown
T = ((correções feitas no período) / (entregas feitas no mesmo período)) × 100
```

(Example from `loose-layout/chrome.md`.)

| Guaranteed | May change |
|---|---|
| **Display fraction** (numerator over bar over denominator): one line in linear form `X = ((num) / (den)) × 100`, both sides in parentheses, in the Markdown and the JSON. Unicode **math letters** (U+1D400–1D7FF: bold, italic, sans-serif and monospace; Latin, Greek and digits; plus `ℎ` U+210E) come out as ordinary letters and digits (`𝑇𝑜𝑡𝑎𝑙` becomes `Total`); script, fraktur and double-struck (`ℒ`, `𝔤`, `𝔸`, `𝟙`) stay, because there the style carries meaning ([decision 0010](decisoes/0010-contrato-de-saida.md)). | Which equations are recognized as a fraction (only one numerator line and one denominator line, centered on the bar); other equations are not rewritten: they come out as the text the PDF gives, in reading order. |

## Structured output (`--json`)

`pdfsift file.pdf --json` (or `--json -o out.json`) emits a JSON document mirroring the conversion, for programs and agents that want the structure instead of text. It is written from the **same item list** as the Markdown (`markdown::build`), so the decisions are identical: headings, paragraphs joined across columns and pages, lists, tables, images and captions, page warnings. Images are written as in the Markdown ([decision 0004](decisoes/0004-imagens-caminhos.md)), and `path` is the same link the Markdown would use. The format (fields, types, which are required) is in [`docs/schema/pdfsift.schema.json`](schema/pdfsift.schema.json) (JSON Schema 2020-12); the table below only says how each item relates to the Markdown, and `tests/json_schema.rs` validates the snapshots against the schema.

Differences in form only:
- page markers become the `page` field of each item (the page where the item starts); there are no page items, and `--no-page-markers` does not change the JSON;
- the text is **plain**, with no Markdown escaping (`*`, `_`, `[`… come out as they are) and no inline emphasis, code or link; footnote calls stay `[^label]`;
- lists and quotes that cross a page restart as another item on the next page, marked `"continued": true` (the Markdown continues them with no blank line); the continuation paragraph of a list item stays inside the item (first entry of the continued `list`);
- the scanned page: `scanned_page` followed by `image` with `kind: "scan"` and `alt: "page N (scanned)"`, as in the Markdown;
- warnings appear in `warnings` (the same as on stderr, in the same order; stderr still receives them, except with `-q`).

Keys in fixed order, UTF-8, JSON indented with 2 spaces and one final newline; same input, same output (`info --json` and `toc --json` are a single line).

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

Items (`type`), in reading order, all with `page`. Fields and types in the [schema](schema/pdfsift.schema.json#/$defs/item):

| `type` | Matching Markdown | Notes |
|---|---|---|
| [`heading`](schema/pdfsift.schema.json#/$defs/heading) | `# …` | `level` 1–6 |
| [`paragraph`](schema/pdfsift.schema.json#/$defs/paragraph) | paragraph | |
| [`list`](schema/pdfsift.schema.json#/$defs/list) | `- ` / `N. ` | `depth`, `number?`; an enumerator that is not a number stays in `text` |
| [`code`](schema/pdfsift.schema.json#/$defs/code) | fenced block | |
| [`quote`](schema/pdfsift.schema.json#/$defs/quote) | `> ` | `paragraphs[].depth` |
| [`table`](schema/pdfsift.schema.json#/$defs/table) | pipe table | `caption?` (in Markdown, a paragraph before); `header` already with levels joined by ` / ` |
| [`table_layout`](schema/pdfsift.schema.json#/$defs/table_layout) | fenced layout block | `continued?`, `caption?`, `text` |
| [`image`](schema/pdfsift.schema.json#/$defs/image) | `![alt](path "title")` | `path` null with `--no-images`; `kind`: `image`, `figure` (rendered vector), `scan` |
| [`figure_text`](schema/pdfsift.schema.json#/$defs/figure_text) | `<!-- figure text: … -->` | `texts` |
| [`footnote`](schema/pdfsift.schema.json#/$defs/footnote) | `[^label]: …` | closes the page's items; an endnote stays where it is |
| [`scanned_page`, `ocr_page`, `no_text_layer`, `blank_page`](schema/pdfsift.schema.json#/$defs/page_note) | `<!-- pdfsift: page N … -->` | only `type` and `page` |

Top-level fields: `schema`, `source` (file name only), `pages` (`selected`, `total`), `images_dir` (null when no image was written), `warnings`, `items`. With `--no-images`, an image without alt text produces no item (as in the Markdown).

### `find`

`pdfsift find file.pdf term...` answers "where is X" without reading the document. It searches the text of the conversion (the same reading order, de-hyphenation and header/footer removal as `pdfsift file.pdf`) and prints each hit with its page, the heading path of its section and the smallest useful unit: the sentence of a paragraph, footnote or caption, the list item, or, for a table, the caption, the header row and the matched row as a tiny GFM table.

```text
$ pdfsift find census.pdf 1996 Gini --pages 40
p.40 (printed 34) · Table A-4b. Selected Measures of Household Income Dispersion: 1967 to 2022—Con.
| Year | Mean household income of quintiles / Lowest quintile | ... | Gini index of income inequality | ... |
| --- | --- | ... | --- | ... |
| 1996 | 15,100 | ... | 0.455 | ... |
1 hit (showing 1); if a hit is not enough, read its page: pdfsift census.pdf --pages 40

$ pdfsift find policy.pdf offtake
p.11 (printed 1000) · 2.2 Barriers to the Policy
> 6. Offtake problems
1 hit (showing 1); if a hit is not enough, read its page: pdfsift policy.pdf --pages 11
```

- **Matching**: case, accents and whitespace are ignored (`regulacao` finds `regulação`); a term is a literal substring, not a regex. Several terms are OR-ed: hits that contain more of the terms come first; among equals, headings, then captions, then everything else, each in document order. `--pages` limits the hits, not the section context.
- **Size**: a unit is cut to about 300 characters around the match, with `…`. A table with more than 6 columns prints its row label column and the matched columns (`(columns shown: 2 of 19)`) with shortened header cells; when the match is in the row label, the whole row. Consecutive rows of one table share one header. A table that goes on from the previous page without a repeated header takes the earlier table's caption and header.
- **`--max N`** (default 10, at most 1000): hits shown. The last line says how many there are. Pages without a text layer (scans) cannot match and are named in a `note:` line.
- **No hits** is not an error: exit 0 and a line suggesting to check the spelling, `pdfsift info` and `pdfsift toc`. The exit codes of [decision 0007](decisoes/0007-codigos-de-saida.md) apply otherwise (2 for `--pages` beyond the last page, 3 encrypted, 4 when the whole document has no text; the output is still written).
- **`--json`**: one line, [`#/$defs/find`](schema/pdfsift.schema.json#/$defs/find): `{"schema":1,"source":…,"terms":[…],"total_hits":n,"shown":m,"hits":[{"page","section":[…],"kind","text"}]}`. `kind` is `paragraph`, `list`, `table`, `footnote`, `caption`, `heading`, `code` or `figure`; table hits also carry `caption`, `header` and `row` (whole, not shortened). `printed_page` is the page number printed on that page (its folio, or its `/PageLabels` label), present only when it differs from `page`; the text output shows it as `p.25 (printed 23)`. `unsearched_pages` appears when scans were skipped.

### `info --json` and `toc --json`

`pdfsift info file.pdf` prints a short diagnosis as text; with `--json`, one JSON line ([`#/$defs/info`](schema/pdfsift.schema.json#/$defs/info)):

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
next: pdfsift find images.pdf <term>
next: pdfsift images.pdf
next: run OCR on the scanned pages to get their text (e.g. ocrmypdf images.pdf images-ocr.pdf), then convert the new file
```

(Output of `info` on `tests/corpus/generated/images/out/chrome.pdf`, cut at the metadata and with the path shortened.) Guaranteed: the schema's fields (`file` is the path as given, not just the name, so `info`'s JSON varies with the directory), `markdown_tokens` as an estimate (characters / 4), `page_tokens[0]` = page 1, `suggestions` as command lines (the first, when there is text, is `pdfsift find <file> <term>` with a `<term>` placeholder to fill in) and, with scanned pages without an OCR layer, a last suggestion in text (`run OCR on the scanned pages to get their text (e.g. ocrmypdf x.pdf x-ocr.pdf), then convert the new file`; `next: …` in `info`'s text). May change: `info`'s text lines (the text is for reading; programs read the JSON), the suggested next steps and the estimated numbers.

`pdfsift toc file.pdf` prints the table of contents as text, with `--json` one line ([`#/$defs/toc`](schema/pdfsift.schema.json#/$defs/toc)):

```text
<!-- toc from outline; 2 pages -->
- Introdução (p. 1)
  - Motivação (p. 1)
- Listas (pp. 1-2)
```

```json
{"schema":1,"source":"outline","pages":2,"entries":[{"level":1,"title":"Introdução","page":1,"end_page":1},{"level":1,"title":"Listas","page":1,"end_page":2}]}
```

Guaranteed: `source` is `outline`, `headings` or `none`; `end_page` is never before `page` and is the page where the next section starts (shared) or the last of the document, which works directly for `--pages page-end_page`. Outline destinations are checked against the page text (PDFium's plain text; the conversion is not run) because some PDFs ship a wrong outline, such as a cover page prepended after the bookmarks were made. An entry whose title is not on its page is moved to the page where a line equal to the title (ignoring case, punctuation and a section number such as `3.` or `Appendix A:`) is found, looking at the 3 pages around it first, then at the whole document (up to 400 pages) when the title is on exactly one page; ambiguous, missing or very short titles keep the outline's page. When something moved, the comment says so (`<!-- toc from outline; 37 pages; 12 destinations corrected against the page text -->`) and `--json` has `"corrected": N` after `pages` (absent when 0). May change: which headings enter when there is no outline (`headings`), and the text of the readable mode.

**Version and schema** ([decision 0010](decisoes/0010-contrato-de-saida.md), [finding 038](achados/038-schema-json.md)): the first key is `"schema": 1`, also in `info --json`, `toc --json` and `find --json` (one counter per output). It only goes up on an incompatible change (a field removed, renamed or retyped); new fields and item types are additive and do not raise it, so **ignore fields and item types you do not know**. The schema root describes the conversion, `#/$defs/info`, `#/$defs/toc` and `#/$defs/find` the others.

## Where images go

Decision 0004 (accepted):
- With `-o out.md`, images go to `out_assets/`.
- On stdout, without `--assets`, images go to `<tmp>/pdfsift/<pdf-name>-<hash8>/` and the Markdown uses the absolute path; the top comment gives the directory ([decision 0004](decisoes/0004-imagens-caminhos.md)).
- With `--no-images`, nothing is written: an image with alt text or a caption becomes `\[image: alt\]` (`\[image: alt — description\]` when `/Alt` says more than the caption), one without text leaves nothing (an empty mark costs tokens and says nothing; decision 0010); the text of a vector figure stays in `<!-- figure text: … -->`.

## Warnings and errors

The full catalogue, with the exact text of each of the 77 messages, where it appears, the exit code and when it fires, is in [`tests/messages/catalogue.txt`](../tests/messages/catalogue.txt). A test pins it, so any change of text shows up in the diff ([finding 042](achados/042-mensagens.md)). Each command's `--help` is pinned the same way in [`tests/messages/help.txt`](../tests/messages/help.txt).

- **Form:** a prefix per channel (`error:` or `warning:`), then the file path as passed, what happened and, after `;`, what to do. One line each. The exception is the "PDFium library not found" error, which lists the paths searched.
- **Warnings** go to stderr. Pages and images with the same problem become a single warning, with ranges:
  `warning: pages 1-3 have no text layer (scanned?): saved to /tmp/pdfsift/doc-1a2b3c4d/p001-page.png … /tmp/pdfsift/doc-1a2b3c4d/p003-page.png; run OCR if their text is needed`
- **Errors**, for example:
  - `error: doc.pdf: encrypted; rerun with --password <password>`
  - `error: doc.pdf: not a PDF (it starts with "<html><head>"); pass a PDF file`
  - `error: doc.pdf: --pages asks for page 99, but it has 3 pages; choose pages within 1-3`
  - `error: doc.pdf: no progress for 60 s on page 7; the PDF is damaged or built to hang readers (…). Print it to a new PDF from a viewer and convert that, or convert the other pages with --pages` ([finding 035](achados/035-fuzzing.md))
- **Encrypted PDFs** ([finding 036](achados/036-criptografados.md)):
  - With an empty user password, it opens without `--password` (RC4, AES-128, AES-256). If it asks for a password, it exits with code 3 and the error above.
  - A wrong `--password` on a file that opens without one is discarded: `warning: doc.pdf: the --password given is wrong, but the file opens without one; omit --password`.
  - Permissions that forbid copying text do not prevent conversion: `warning: doc.pdf: its owner forbids copying text; converted anyway, so check that you may use the content`. There is no warning when the file was opened with the owner password.
  - `info` shows the same information in the `encrypted:` line and, in the JSON, in `password_required` and `copy_restricted`.
- `-q` suppresses warnings, never errors.
- With `--json`, warnings also appear in `warnings`.
- The operating-system text inside some errors (unreadable file, write failure) comes in the system's language and varies between machines.

### Exit codes

[Decision 0007](decisoes/0007-codigos-de-saida.md):

| Code | Meaning |
|---|---|
| 0 | Success (may have warnings); a closed pipe too |
| 1 | Error: file not found or unreadable, not a PDF, damaged PDF that cannot be repaired, PDFium missing |
| 2 | Invalid usage: arguments, malformed `--pages` or beyond the last page |
| 3 | Encrypted PDF: `--password` missing, wrong password or unsupported encryption |
| 4 | No extractable text in the whole selection (scans, blank pages); the Markdown is written anyway |

## `--help` designed for LLMs

- Short: fits at a glance (54 lines; `tests/help.rs` caps it at 60).
- `-h` and `--help` print the same compact help, one line per option (a custom flag: clap's `--help` puts each description on another line and doubles the size); this holds for the subcommands too.
- Order: one line saying what it is; 8 examples in the `info` → `toc` → `find` → `--pages` flow, plus `-o`, `--json` and `mcp`; usage, commands and options; how to read the output (top comment, `<!-- page: N -->`, image path on stdout and with `-o`, scanned page); exit codes 0–4, one per line, with the action.
- It says pages are in PDF order from 1 (not the printed numbering) and that the file is a local path.
- `dump` and `blocks` stay visible, marked `Debug:`.
- `pdfsift --help` should be enough for an agent to use the tool correctly without reading anything else; what did not fit (the `--json` schema, pitfalls) is in the [Agent Skill](../integrations/skill/pdfsift/SKILL.md). Dry run and evaluation: [finding 021](achados/021-avaliacao-agentes.md).

## MCP mode

`pdfsift mcp` is an [MCP](https://modelcontextprotocol.io) server over stdio: JSON-RPC 2.0, one message per line; stdout carries only the protocol, everything else goes to stderr. Own implementation, no SDK ([decision 0008](decisoes/0008-mcp-manual.md)); revisions 2025-11-25 to 2024-11-05.

| Tool | Parameters | Returns |
|---|---|---|
| `pdf_info` | `path`, `password?` | metadata and diagnosis (the text of `pdfsift info`, with the next steps as tool calls) |
| `pdf_toc` | `path`, `password?` | table of contents with pages (the text of `pdfsift toc`) |
| `pdf_search` | `path`, `query` (string or array of strings), `pages?`, `max?` (default 10), `password?` | where a term appears: each hit with page, section and the sentence or the table caption + header + matched row (the text of `pdfsift find`); prefer it to converting the whole PDF to look for a specific fact |
| `pdf_to_markdown` | `path`, `pages?` (`"2-4"`), `images?` (default `true`), `line_breaks?` (`"joined"` default, or `"sentence"`), `password?` | Markdown, with images in `<tmp>/pdfsift/…` by absolute path; warnings in a second text block |

- **Flow suggested to the model** (in the descriptions and in `initialize`'s `instructions`): `pdf_info` first; for a long PDF, `pdf_toc` and then `pdf_to_markdown` with `pages`; for a specific fact or term, `pdf_search`.
- **Paths**: absolute, or relative to the server's working directory (which the client chooses; in Claude Desktop it is not the project). A missing file answers with the directory used.
- **Cap**: responses above 200,000 characters are cut at the end of a line, with a comment saying where it stopped and suggesting `pages`.
- **Errors** of argument or conversion (those of [decision 0007](decisoes/0007-codigos-de-saida.md): not found, not a PDF, damaged, encrypted, pages outside the document) come back as a result with `isError: true` and the actionable message, citing the arguments (`"password"`, `"pages"`) instead of the command-line options; protocol errors come as a JSON-RPC error.
- **No text** (code 4 in the CLI: only scanned or blank pages) is **not** an error: the Markdown with the notes and the page images comes back normally, and the warning (run OCR) opens the warnings block. An `isError` would lead the model to discard the images, which are the useful answer.

### Client configuration

Through npm (downloads the binary with PDFium the first time):

```sh
# Claude Code
claude mcp add pdfsift -- npx -y @vitorsilverio/pdfsift mcp
# with pdfsift already installed on PATH
claude mcp add pdfsift -- pdfsift mcp
```

Claude Desktop (`claude_desktop_config.json`), Cursor (`.cursor/mcp.json`) and most clients:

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

Generic: any MCP client with stdio transport, command `pdfsift` and argument `mcp` (or `npx -y @vitorsilverio/pdfsift mcp`). To debug: `npx @modelcontextprotocol/inspector pdfsift mcp`.
