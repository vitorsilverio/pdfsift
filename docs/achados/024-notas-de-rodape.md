# Achado 024: notas de rodapé e de fim

- **Data:** 2026-11-30
- **Microtarefa:** 0.4.0-c (implementa a [decisão 0005](../decisoes/0005-notas-de-rodape.md))
- **Fontes:** `tests/corpus/generated/kitchen-sink/out/*.pdf` (1 nota), `tests/corpus/generated/rich-text/out/*.pdf` (7 notas, 0.4.0-b, achado 023), `tests/corpus/third-party/arxiv/2509.23299v2.pdf` (ICASSP, 2 notas com URL), `2509.09931v1.pdf` (Word, afiliações `¹`); todo o resto do corpus como controle negativo.
- **Ferramentas:** `pdfsift blocks`, `pdfsift dump` (árvore de estrutura), PDFium chromium/8179.
- **Código:** `src/footnotes.rs` (puro), `src/markdown.rs` (classificação e emissão), `src/json.rs` (item `footnote`), `src/layout/extract.rs` (`CharSource::struct_note`).

## Resumo

| Documento | Produtor | Chamadas convertidas | Definições colocadas | Sem par (ficam sobrescritas) |
|---|---|---|---|---|
| kitchen-sink | LaTeX | 1 | 1 (fim da p. 1) | 0 |
| kitchen-sink | Typst | 1 | 1 (fim da p. 1) | 0 |
| kitchen-sink | LibreOffice | 1 | 1 (fim da p. 1) | 0 |
| kitchen-sink | Chrome | 1 | 1 (nota de fim, p. 3, no lugar) | 0 |
| rich-text | LaTeX | 7 | 7 (`[^p2-1]`…: numeração reinicia) | 0 |
| rich-text | Typst | 7 | 7 | 0 |
| rich-text | LibreOffice | 7 | 7 (uma continua na p. 8) | 0 |
| rich-text | LibreOffice tagged | 7 | 7 | 0 |
| rich-text | Chrome | 7 | 7 (notas de fim, uma com 2 parágrafos) | 0 |
| arXiv 2509.23299 (ICASSP) | LaTeX | 2 | 2 (fim da p. 3, coluna 2) | expoentes `δ²`, `∥u∥²`, `10⁻³`, afiliações `²,¹` |
| arXiv 2509.09931 | Word | 0 | 0 | afiliações `Tan¹` (não são notas de rodapé, ver 5) |
| demais 19 PDFs | todos | 0 | 0 | `m³` (hard-tables) |

Nenhum falso positivo no corpus. Diferenças de Markdown antes/depois: só kitchen-sink (4 produtores) e ICASSP; o resto do corpus é byte a byte igual.

## Achados

### 1. Onde está a nota (geometria)

Bloco de nota no pé da página, **menor que o corpo** e começando pelo número:

| Produtor | Tamanho nota/corpo | Marca na nota |
|---|---|---|
| LaTeX | 8/10 = 0,80 | `¹` elevado (vira sobrescrito em 0.1.1-a) |
| Typst | 9,4/11 = 0,85 | glifo sobrescrito no tamanho do corpo, colado (`¹Notas`, achado 011) |
| LibreOffice | 10/12 = 0,83 | `1` **na linha de base**, palavra separada |
| ICASSP (LaTeX) | 8/10 = 0,80 | `¹ url` e `² url` em **um** bloco, uma linha cada |

Regra (`in_note_area`): bloco com tamanho ≤ `NOTE_RATIO` (0,95) × corpo, ou com todos os caracteres marcados `Note`/`FENote` na árvore de estrutura, sem texto de figura nem mono, e **sem bloco do tamanho do corpo abaixo dele na mesma faixa de x**. "Abaixo na faixa de x" (e não "último bloco da página") é o que acha a nota do ICASSP no pé da coluna 2 enquanto a coluna 1 vai até mais baixo, e o que rejeita a afiliação do Word (corpo abaixo dela). Blocos pequenos abaixo (outra nota, uma linha de copyright) não impedem.

Dentro de um bloco, uma linha abre nova nota só se começa pela marca do **número seguinte** (`¹` → `²`): uma linha de continuação que começa por `2020` fica na nota.

Marca da nota (`note_mark`): sequência de dígitos sobrescritos (até 3), colada ou não ao texto (`¹Notas` é separado), ou palavra só de dígitos ASCII (LibreOffice). `1Notas` com dígito de base não é marca.

### 2. Chamada (sobrescrito com par)

Desde 0.1.1-a (achado 011) as chamadas já são dígitos Unicode sobrescritos (`frase.¹`, `palavra¹`, `[24]¹`). Uma sequência de dígitos sobrescritos é candidata a chamada, **exceto**:

- depois de letra grega ou operador matemático (U+0370–03FF, U+2200–22FF, U+27C0–27EF, U+2980–2AFF, `^`), ou ao lado de sinal sobrescrito (`⁺⁻⁼⁽⁾`): no ICASSP p. 3, `δ²` e `∥uˆ − u∥²` estão **na mesma página** da nota 2, e sem esse filtro virariam `[^2]`;
- em lista de marcas com vírgula (`²,¹`, afiliações).

Só vira `[^n]` se existir nota `n` aceita: nota de rodapé na **mesma página**, ou nota de fim em qualquer página. Uma nota só é aceita se ao menos uma chamada da sua página casa com ela. Sem par dos dois lados, nada muda (decisão 0005: na dúvida, não converter). `m²` ainda seria convertido se houvesse nota 2 na página: nada o distingue de `palavra²`.

### 3. Continuação da nota

O agrupamento corta notas em vários blocos (o recuo da linha seguinte é diferente da linha da marca):

- LibreOffice e LaTeX, rich-text p. 3: `2 Esta nota … é comum a` / `chamada vir depois…` em dois blocos;
- LibreOffice p. 4: segundo parágrafo da nota em mais dois blocos;
- LibreOffice p. 7 → 8: a nota 7 termina na página 8 (`palavra em itálico .`, único bloco da página).

Regra: blocos da área de notas **sem marca** que vêm logo depois de uma nota (sem bloco de corpo entre eles, na ordem de leitura) continuam a última nota; na página seguinte, o primeiro bloco da área de notas continua a última nota da página anterior **se ela não terminou frase** (`.`, `!`, `?`, `…`). A definição junta tudo numa linha. Uma nota fechada não continua (uma linha de copyright no pé da página seguinte não é engolida).

### 4. Notas de fim do Chrome (pandoc HTML)

O Chrome não tem pé de página: o pandoc põe as notas numa `<ol>` no fim do documento, cada uma terminando com o link de volta `↩︎` (U+21A9 U+FE0E), e o Chrome **não** as marca como `Note` (são `L > LI > Lbl/LBody`). Antes saíam como lista ordenada (`1. Notas…↩︎`). Regra (`endnotes`): bloco que termina em `↩︎`, voltando até 5 blocos até um que começa por `n.` (nota de dois parágrafos = dois blocos, `↩︎` só no último). A definição fica **onde está**, sem o `↩︎`. Sinal específico do pandoc/HTML; outra nota de fim sem `↩︎` (Word, LaTeX `endnotes`) não é reconhecida.

### 5. Afiliações não são notas de rodapé

No Word (arXiv 2509.09931) `Ee-Leng Tan¹, …` e `¹ Smart Nation TRANS Lab…` têm a forma de chamada + nota, mas a "nota" está sob os autores (y = 177 de 792), em corpo 12 pt igual ao título, com o resumo abaixo. Não está no pé da página: fica como está. Idem para as afiliações do ICASSP (`Kang²,¹`). Convertê-las moveria a afiliação para o fim da página, longe dos nomes.

### 6. Tags `Note`

Só o Typst marca notas (`Note` com `Lbl` dentro, aninhado em `P` no rich-text). Nenhum outro PDF do corpus tem `Note`/`FENote`. A extração passa a ler o sinal (`CharSource::struct_note`, MCIDs abaixo de `Note`/`FENote`) e ele substitui o critério de tamanho: com `NOTE_RATIO` forçado a 0,5, a nota do Typst kitchen-sink ainda é achada só pela tag, e a do LaTeX não. A posição (área de notas) continua obrigatória.

### 7. Rótulos

`n` quando o número aparece uma vez entre as notas aceitas do documento todo (contado em todas as páginas, então `--pages` não muda o rótulo); senão `p<página>-<n>` (LaTeX rich-text reinicia por seção: `[^p2-1]`, `[^p3-1]`…, e a única nota 3 fica `[^3]`).

### 8. Emissão

- As chamadas são reescritas nas palavras como sentinelas (não-caracteres U+FDD0 `rótulo` U+FDD1), que atravessam o escape de Markdown e viram `[^` `]` no fim (`footnotes::resolve`); sentinelas vindas do PDF viram U+FFFD antes. Um `]` antes de uma chamada é escapado (`[24\][^1]`), para `[24][^1]` não ser lido como link de referência.
- Definições: `[^n]: texto` depois do último bloco da página, antes do próximo `<!-- page: N -->`; notas seguidas ficam em linhas seguidas (sem linha em branco). Nota de fim: no lugar.
- Os blocos de nota ficam fora de tabelas e legendas; um parágrafo que continua na página seguinte pula as definições (`continue_paragraph`).
- No sumário (`toc`), o título perde a chamada (`footnotes::strip`).
- JSON: item `footnote {page, label, text}`; a chamada fica em `text` dos outros itens como `[^n]` (documentado em `docs/uso.md`).

## Tolerâncias

| Constante | Valor | Motivo |
|---|---|---|
| `NOTE_RATIO` | 0,95 × corpo | notas medidas 0,80–0,85; mesmo valor que `markdown::FOOTNOTE_RATIO` |
| `MAX_MARK_DIGITS` | 3 | número de nota; sequência mais longa não é marca |
| `MAX_ENDNOTE_BLOCKS` | 5 | parágrafos de uma nota de fim do Chrome (rich-text: 2) |

## Limitações e falhas conhecidas

- Notas com símbolo (`*`, `†`, `‡`) não são convertidas: 0.1.1-a não as transforma em sobrescrito e não há caso no corpus.
- Várias notas na **mesma linha** (`¹ url ² url` lado a lado) não são separadas; no ICASSP estão em linhas próprias.
- Notas de fim só com `↩︎` (pandoc/HTML). Notas de fim do Word/LaTeX ficam como texto.
- Nota de rodapé que continua na página seguinte: só quando a nota fica sem pontuação final e o bloco seguinte está na área de notas. Uma nota que acaba em frase completa e continua com outro parágrafo na página seguinte não é juntada.
- Se a página da nota não é selecionada (`--pages`) mas a continuação é, a continuação sai como parágrafo.
- Os fios curtos acima das notas (LaTeX `\footnoterule`, LibreOffice) não são usados; seriam uma confirmação.
- `m²` numa página com nota 2 seria convertido.
- Texto da nota em uma linha só: o segundo parágrafo de uma nota é juntado ao primeiro com espaço.
- `itálico .` (LibreOffice rich-text nota 7) é um espaço do agrupamento, não desta etapa.

## Próximos passos

- Ler o fio acima da área de notas (`extract::page_rules`) como confirmação, se aparecer um falso positivo.
- Notas com símbolo, quando houver caso real.
- Notas de fim sem `↩︎`: seção `Notas`/`Notes` com itens numerados casando com chamadas.
