# Achado 038: `"schema": 1`, o JSON Schema publicado e o contrato da decisão 0010 conferido no corpus

## Estado
- **Feito (0.6.0-e):** `"schema": 1` como primeira chave de `--json`, `info --json` e `toc --json` (um contador por saída); `docs/schema/pdfsift.schema.json` (JSON Schema 2020-12: a raiz é a conversão, `#/$defs/info` e `#/$defs/toc` as outras duas); `tests/json_schema.rs` valida as 4 saídas JSON dos 34 PDFs do corpus (30 gerados + 4 de terceiros) contra uma cópia **estrita** do schema, e confere o lado Markdown da decisão 0010 (comentários, marcadores de página, `--no-images`) nos mesmos 34. Nenhuma divergência no código; `docs/uso.md` e a Agent Skill descreviam propostas antigas e foram corrigidos.
- **Não feito:** itens `no_text_layer` e `blank_page` não aparecem no corpus (o schema os descreve, mas só o teste sintético os exercita); MSRV 1.85 não conferida com a dev-dependency nova (máquina com rustc 1.93).
- **Próximo sugerido:** os snapshots da 0.6.0-a tornam visível qualquer mudança de forma; a 0.7.0 (contrato completo em `uso.md`) pode apontar para o schema em vez de repetir cada campo.

Data: 2026-12-02. Arquivos: `tests/corpus/generated/*/out/*.pdf` (7 documentos × 4–5 produtores) e `tests/corpus/third-party/{arxiv,usgs}/*.pdf`. Ferramentas: pdfsift 0.5.0 + branch `agent/schema-json`, PDFium chromium/8179, crate `jsonschema` 0.64.1 (sem features padrão).

## Resumo por produtor

Saída `--json --no-images` de cada PDF; todas validam contra o schema estrito, e também com imagens gravadas (`--json -o`), `info --json` e `toc --json`.

| Produtor | PDFs | Itens | Tipos de item presentes | Falhas de schema | Falhas Markdown (0010) |
|---|---:|---:|---|---:|---:|
| Chrome | 6 | 195 | heading, paragraph, list, quote, code, table, image, figure_text, footnote, scanned_page | 0 | 0 |
| LibreOffice | 6 | 197 | idem + table_layout | 0 | 0 |
| LibreOffice tagged | 5 | 167 | idem, sem code | 0 | 0 |
| pandoc → LuaLaTeX | 7 | 210 | idem + table_layout, ocr_page | 0 | 0 |
| pandoc → Typst | 6 | 194 | idem + table_layout | 0 | 0 |
| Terceiros (arXiv ×3, USGS) | 4 | 314 | heading, paragraph, list, table, image, figure_text, footnote | 0 | 0 |

## Achados

### 1. Um schema, três saídas, cada uma com seu contador

**Observado:** o commit 00d07da já punha `schema` como primeira chave nas três saídas, com constantes separadas (`json::SCHEMA`, `info::SCHEMA`, `toc::SCHEMA`); `info`/`toc` usam um invólucro `Versioned` com `#[serde(flatten)]` para não carregar o campo na forma de texto. Os comentários de documentação apontavam para três arquivos (`convert-1`, `info-1`, `toc-1.schema.json`) que não existiam, e o de `toc.rs` começava com `////`.

**Consequência:** um arquivo só, `docs/schema/pdfsift.schema.json` (o nome do roadmap), com a conversão na raiz e `$defs/info` e `$defs/toc` endereçáveis por fragmento (`pdfsift.schema.json#/$defs/info`). Os comentários foram corrigidos. Os três contadores continuam independentes: o `const: 1` de cada um está no seu `$defs`.

### 2. O schema publicado é permissivo; o teste usa uma cópia estrita

**Observado:** a decisão 0010 diz que campos e tipos de item novos são aditivos e que o consumidor deve ignorar o que não conhece. Um schema com `additionalProperties: false` faria a cópia de um consumidor rejeitar uma saída 1.x mais nova que só acrescentou um campo.

**Consequência:**
- O schema publicado não fecha objetos. Os itens são um objeto genérico (`type` string, `page` ≥ 1) com um `allOf` de `if {type: const X} then {$ref X}`: um tipo conhecido precisa ter a forma certa, um desconhecido passa. (`oneOf` rejeitaria tipos novos.)
- `tests/json_schema.rs` deriva uma cópia **estrita**: `additionalProperties: false` em todo schema `"type": "object"` que lista `properties` (exceto o item genérico) e `type` do item restrito aos 14 tipos do `allOf`. Um campo novo no código sem entrada no schema falha o teste, então o schema não fica para trás. O teste sintético confere as duas faces: o publicado aceita `{"type": "math"}` e um campo `lang` extra, a cópia estrita os rejeita.
- **Armadilha encontrada:** a primeira versão da cópia estrita fechava *todo* objeto com `properties`, incluindo os discriminadores `if` (`{"properties": {"type": {"const": "heading"}}}`). Fechado, nenhum `if` casa com um item real (que tem `page`, `text`…), nenhum `then` se aplica, e **tudo passava**, até `level: 7`. O teste sintético pegou (o corpus passava em silêncio). Por isso só se fecham schemas com `"type": "object"`, e o teste do corpus exige ver os tipos principais (guarda contra validar o vazio).

### 3. Restrições do schema tiradas do código, não do corpus

`page` ≥ 1 (cada item nasce depois de um marcador de página); `heading.level` 1–6; `list.items[].depth` ≥ 0 e `number` só em item numerado; `quote.paragraphs[].depth` ≥ 1; `align` ∈ {left, right, center}; `image.kind` ∈ {image, figure, scan}; `image.path` string ou null (obrigatório, null com `--no-images`); `caption`, `title`, `number`, `version`, `metadata`, `page_sizes[].name` ausentes em vez de null (`skip_serializing_if`), então são opcionais e nunca `null`; `toc.source` ∈ {outline, headings, none}; `toc.entries[].level` ≥ 1 sem máximo (a profundidade do outline não é limitada a 6). A igualdade de largura entre `header`, cada linha e `align` de uma `table` não cabe em JSON Schema; o `tests/json_output.rs` já a confere.

### 4. Markdown e `--no-images` contra a decisão 0010: o código já cumpria

Conferido nos 34 PDFs, com `--no-images` e `--no-images --no-page-markers` (teste `markdown_comments_follow_decision_0010`):
- a primeira linha é `<!-- pdfsift: source=<nome> pages=<intervalos>/<total> -->`, sem `images=` quando nada foi gravado (também conferido sem `--no-images`: 34/34);
- um `<!-- page: N -->` por página, 1..total em ordem; `--no-page-markers` só remove essas linhas (o resto, sem linhas vazias, é idêntico);
- nenhum `![…](…)` e nenhuma marca vazia `\[image: \]`; imagem com alt ou legenda vira `\[image: alt\]` (`\[image: alt — descrição\]` quando o `/Alt` diz mais que a legenda, achado 018), imagem sem texto não deixa nada; no JSON, todo item `image` tem `path: null` e `alt` não vazio, e `images_dir` é null;
- todo comentário é de uma das formas documentadas: `<!-- pdfsift: … -->`, `<!-- page: N -->`, `<!-- figure text: … -->`.

**Divergências só na documentação** (corrigidas em `docs/uso.md`): a opção aparecia como `--page-markers <on|off>` com **(?)** (é `--no-page-markers`); `--no-images` prometia `<!-- image: p001-img01, 640x480 -->`; os nomes de imagem eram `p<página>-img<índice>` (são `p001-01.png`, `p004-page.jpg`); a página escaneada aparecia como `… has no text layer; rendered to …` (é `… has no text layer (scanned); run OCR if its text is needed -->` seguido de `![page N (scanned)](…)`); a seção `--json` não tinha `schema`, o tipo `quote` nem `caption` em `table`/`table_layout`. A Agent Skill (`integrations/skill/pdfsift/SKILL.md`) passou a citar `schema: 1`, a regra de ignorar o desconhecido e o `\[image: alt\]`.

### 5. A dev-dependency `jsonschema`

`jsonschema` 0.64.1 (MIT), com `default-features = false`: sem o resolvedor HTTP (reqwest/rustls) e sem `aws-lc-rs`, que no Windows pede cmake e nasm. Puro Rust, compilou no Windows em ~35 s na primeira vez; só entra em `[dev-dependencies]`, então o binário publicado não muda. Ela valida o schema contra o meta-schema 2020-12 (`jsonschema::meta::validate`) e implementa `$ref`, `if/then`, `const` e `enum`, que um validador escrito à mão teria de reproduzir. O lockfile ganhou ~40 pacotes (regex, fancy-regex, ahash, num-bigint…). Um deles, `wasip2`, declara rust 1.87, mas só no alvo wasm; a MSRV 1.85 não foi testada com um toolchain 1.85.

## Limitações

- O teste do corpus leva ~50 s em debug (4 execuções por PDF); o do Markdown, ~17 s.
- `no_text_layer` e `blank_page` não ocorrem no corpus.
- O schema descreve a forma, não as invariantes entre campos (largura das tabelas, páginas de `items` dentro de `pages.selected`, `end_page ≥ page`); as duas primeiras estão em `tests/json_output.rs`.

## Próximos passos sugeridos

- Roadmap: marcar a 0.6.0-e e o item "`"schema": 1` no JSON e JSON Schema publicado".
- README: citar `docs/schema/pdfsift.schema.json` junto do `--json`.
- Uma página em branco e uma página só de desenho no corpus exercitariam `blank_page` e `no_text_layer`.
