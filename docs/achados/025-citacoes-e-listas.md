# Achado 025: citações em bloco e listas que atravessam blocos e páginas

## Estado
- **Feito (0.4.0-d):** citações em bloco (`> `, aninhadas `> > `, `>` entre parágrafos da mesma citação, atribuição `— Autor` dentro dela), por tags `BlockQuote` e por geometria; listas que continuam depois de uma quebra de página sem perder numeração nem aninhamento; parágrafos adicionais de um item (recuados sob o item); o parágrafo que um item engolia (arXiv 2509.09931, achado 021) sai como parágrafo; enumeradores colados do LibreOffice (`10.Remover`) viram itens; travessão no início da linha não é marcador de lista. JSON: nó `quote {page, paragraphs: [{text, depth}]}`; parágrafos extras de um item entram no `text` do item depois de `\n\n`.
- **Não feito:** listas dentro de citações e citações dentro de listas; citação de uma linha só sem tags e sem vizinha de duas linhas; a página de uma nota de rodapé entre duas partes de uma lista continua interrompendo a lista no CommonMark (a nota fica no fim da página, decisão 0005).

Data: 2026-11-30. Arquivos: `tests/corpus/generated/{kitchen-sink,rich-text,two-columns,hard-tables,images}/out/*.pdf` (5 produtores), `tests/corpus/third-party/**` (4 PDFs). Ferramentas: pdfsift (esta branch), PDFium chromium/8179, `pdfsift blocks --words`, `dump --chars`, `dump` (árvore de estrutura).

## Resumo

| documento | produtor | citações (parágrafo, profundidade) | listas | antes |
|---|---|---|---|---|
| kitchen-sink | chrome | 1/1 | aninhada, ok | citação como parágrafo |
| kitchen-sink | libreoffice | 1/1 | `Outro subitem` volta ao nível 2 depois da quebra de página | citação como parágrafo; `- Outro subitem` no nível 1 |
| kitchen-sink | pandoc-lualatex | 1/1 | ok | citação como parágrafo |
| kitchen-sink | pandoc-typst | 1/1 | `3.` continua a lista depois da nota | citação como parágrafo |
| rich-text | chrome | 7/7 | 24/24 numerados, 6+18 marcadores, 2/2 parágrafos de item | sem citações, `- Autor` |
| rich-text | libreoffice-tagged | 7/7 | idem | idem + `10.Remover…24.` num parágrafo só |
| rich-text | libreoffice | 7/7 | idem | idem |
| rich-text | pandoc-lualatex | 7/7 | idem (item 9 desifenizado através da página) | sem citações, `- Autor`, subitens no nível 1 depois da quebra |
| rich-text | pandoc-typst | 7/7 | idem | idem |
| arXiv 2509.09931 | Word | 0 | item termina em `30 MMAC`, parágrafo `Numerous CNN…` separado | item engolia o parágrafo |
| two-columns, hard-tables, images (15), arXiv 2502.12447, 2509.23299, USGS | – | 0 falsos positivos | sem mudança | – |

"Citações": os 7 parágrafos citados do `source.md` do rich-text (5 de nível 1, 1 de nível 2, a atribuição) com a profundidade exata, na ordem. Diff da saída Markdown antes/depois em todo o corpus: só os 10 arquivos acima mudam (4 kitchen-sink, 5 rich-text, arXiv 2509.09931); cada mudança está explicada abaixo.

## 1. Como as citações aparecem

Medido com `blocks --words` (bordas da região = a coluna):

| produtor | recuo esquerdo | recuo direito | aninhada (a mais) | espaço antes (passo de base) | tags |
|---|---|---|---|---|---|
| pandoc-lualatex | 2,49 em | 2,49–2,63 em | +2,19 em dos dois lados | 1,79 em | não |
| pandoc-typst | 1,0 em | 1,04–1,83 em | +1,0 em | 1,86–3,06 em | `BlockQuote` aninhado |
| libreoffice (ambos) | 2,37 em | 2,75–3,1 em | +0,63 em à esquerda, **mais larga** à direita (0,64 em da borda) | 1,78–2,35 em | tagged: um `BlockQuote` **plano** por parágrafo |
| chrome | 2,83–2,84 em | 1,57 em (kitchen-sink), **0** (rich-text: o CSS não tem margem direita; há uma barra vertical desenhada) | +2,85 em | 2,12–2,25 em | `BlockQuote` aninhado |

- Linha de passo dentro de um parágrafo: 1,15–1,2 em. Toda citação está separada do bloco anterior por espaço de parágrafo (≥ 1,78 em).
- Itálico e corpo menor: nenhum produtor do corpus mudou o estilo da citação (a atribuição é itálica, mas é uma linha).
- A atribuição `— Autor` (pandoc `---`) é um bloco de uma linha começando com travessão (U+2014), que `group::is_marker` aceita: virava item `- Autor` nos 5 produtores.

**Consequência:** a geometria sozinha cobre LaTeX, Typst e LibreOffice, mas não o Chrome do rich-text (sem recuo direito); as tags cobrem Chrome e Typst, com aninhamento. LibreOffice tagged tem tags planas: a profundidade vem da geometria. Por isso a profundidade final é o maior entre tags e geometria.

## 2. Algoritmo das citações (`src/quotes.rs`, puro)

Por região (coluna), sobre os blocos elegíveis (não título, tabela, legenda, texto de figura, código, item de lista nem parágrafo de item):

1. **Candidato por tag:** mais da metade dos caracteres sob `BlockQuote` (`CharSource::struct_quote`, novo, contagem de `BlockQuote` acima do MCID; `collect_struct_quote` em `extract.rs`). Âncora.
2. **Candidato geométrico** (fora da parte da frente): todas as linhas começam no mesmo x (a primeira pode ter recuo de primeira linha até `MAX_FIRST_INDENT`), esse x está ≥ `MIN_INDENT` (0,8 em) da borda esquerda da região, o passo de base desde o bloco de cima é ≥ `MIN_STEP` (1,5 em), e o tamanho é ≥ `MIN_SIZE_RATIO` (0,85) × o corpo. É *cheio* se também termina ≥ 0,8 em antes da borda direita; é **âncora** se é cheio e tem ≥ 2 linhas com média ≥ `MIN_WORDS_PER_LINE` (4) palavras.
3. Candidato recuado só à esquerda sobrevive apenas entre dois candidatos cheios (a citação aninhada do LibreOffice).
4. Uma sequência de candidatos vizinhos vira citação se tem âncora (ou continua a citação aberta no fim da página anterior, ver 4). Os níveis são os x agrupados com `ALIGN_TOL` (0,5 em); profundidade geométrica = índice do nível + 1. Uma linha solta não abre um nível mais fundo que o de um bloco de prosa (≥ 2 linhas): uma escada de rótulos de figura não vira citação de 7 níveis.
5. **Parte da frente:** na página 1, antes do primeiro título depois do título do documento, só tags fazem citação. O resumo do LibreOffice two-columns é recuado dos dois lados e o autor é centralizado; antes desta regra os dois saíam como `> > Projeto pdfsift` / `> Este documento…`.

Emissão: `> ` × profundidade antes do parágrafo; entre dois parágrafos de citação, uma linha `>` repetida até a menor das duas profundidades (igual ao `source.md`); continuação de parágrafo (`continue_paragraph`) só junta parágrafos de mesma profundidade.

### Falsos positivos que as tolerâncias tiram (medidos no primeiro protótipo)

| PDF | o que saía como citação | regra que tira |
|---|---|---|
| arXiv 2502.12447 | rótulos de uma figura em escada (`Guardian. kill`, `Mother`, `says`…, profundidade 7) | prosa ≥ 4 palavras/linha; linha solta não abre nível |
| arXiv 2509.23299 | equações (`dz dt`, `Z t`, `1 t − r r`) | idem |
| arXiv 2509.09931, USGS | continuação de referência com recuo pendente | `MIN_STEP` (vem no passo de linha, 1,15–1,26 em) |
| arXiv 2509.23299 | nota `¹ https://…` | `MIN_SIZE_RATIO` |
| LibreOffice two-columns | autor e resumo | parte da frente |
| images (LibreOffice) | linha de uma tabela sem grade (`não sim opcional sim`) | sumiu com as regras acima juntas (não isolei qual) |

## 3. Listas dentro de um bloco (`src/lists.rs`, puro)

Observado: em todos os itens de várias linhas do corpus (13 itens, 4 produtores, 2 PDFs de terceiros) as linhas de continuação ficam no x do texto do item (recuo pendente). O defeito do arXiv 2509.09931: o item `• Maximum number of MACs per inference: 30 MMAC` e o parágrafo seguinte têm o mesmo passo (1,15 em), então são um bloco; a segunda linha volta ao x do marcador (61,2 contra 79,2) e a linha do item termina 3,1 em antes da borda.

`lists::split(bloco, item_aberto)` corta o bloco em partes:
- **novo item** numa linha que começa, no x do marcador, com o marcador seguinte (mesmo glifo, ou número + 1 com o mesmo fecho);
- **parágrafo** numa linha sem marcador que volta à esquerda do x do texto (`ALIGN_TOL`) depois de uma linha curta (`SHORT_LINE` 1 em antes da borda direita do bloco, como `FULL_LINE_TOL` do achado 011). Uma linha cheia antes protege listas sem recuo pendente (USGS: `v. 5, no. 6…` continua);
- um bloco que não começa com marcador mas cujas primeiras linhas estão no x do texto do item aberto é **texto do item** (`PartKind::Text`).

**Enumeradores colados** (LibreOffice, rich-text): quando o número não cabe na largura do rótulo, o LibreOffice desenha `10.Remover` sem espaço (gap 0,00 em entre `.` e `R` no `dump --chars`), então `10.` não é palavra e os itens 10–24 entravam no bloco do 9 ou num parágrafo. `lists::split_glued_enumerators` (em `markdown::prepare`) parte a palavra só se o enumerador anterior no início de linha (no mesmo bloco, num anterior ou na página anterior) for o número anterior, no mesmo x. `3.5` ou `1.Introduction` soltos ficam como estão.

**Travessão:** `—` e `―` no início do bloco não são marcador de lista (`lists::starts_with_marker`); `–` (U+2013) continua sendo, porque é o marcador de 2º nível do LaTeX.

## 4. Listas e citações através de páginas

- **Parágrafo de item** (`Item::ListPara`): bloco cujas linhas estão no x do texto do item aberto (nenhum outro bloco entre eles, exceto notas menores no pé da página), com o x do texto à direita do marcador. Sai recuado sob o item, depois de uma linha em branco (lista solta no CommonMark). rich-text: `E um segundo parágrafo, recuado como o item` e `O segundo parágrafo deste item…` nos 5 produtores; no Chrome também o segundo parágrafo de uma nota final (que o pandoc emite como lista numerada).
- **Texto do item que continua** (`pela so-` / `breposição`, LaTeX e LibreOffice): o texto de item é juntado ao item (com desifenização) quando começa em minúscula, o item não termina frase, e o bloco abre uma região/página ou está colado ao anterior no passo de linha (`< MIN_STEP`). Separado por espaço de parágrafo na mesma região, é parágrafo do item.
- **Aninhamento:** a pilha de níveis (`Nesting`) não é limpa por marcador de página nem por definição de nota (`Item::Footnote`). LibreOffice kitchen-sink: `- Outro subitem` → `  - Outro subitem`.
- **Notas não reconhecidas** (parágrafos < 0,95× o tamanho da lista entre as duas partes): vão para depois da parte continuada (`defer_notes`), como já acontecia com parágrafos continuados. As definições de nota reconhecidas (`Item::Footnote`, 0.4.0-c) **ficam** no fim da página (decisão 0005; o teste `tests/footnotes.rs` exige). Resultado no LibreOffice kitchen-sink:

```
  - Subitem do segundo item

[^1]: Notas de rodapé costumam usar…

<!-- page: 2 -->
  - Outro subitem
    - Terceiro nível de aninhamento
- Terceiro item
```

- Sem nota no meio, o marcador de página fica colado aos itens (sem linha em branco), e uma citação que continua também.
- Citação aberta no fim da página (só blocos menores depois dela) continua no topo da seguinte (`quotes::Open`): a atribuição `— Autor` do LibreOffice abre a página 4.

## 5. Tolerâncias

| Constante | Valor | Motivo |
|---|---|---|
| `quotes::MIN_INDENT` | 0,8 em | menor recuo medido: Typst 1,0 (esq.) / 1,04 (dir.); linhas irregulares do Chrome terminam até 0,8 em antes da borda |
| `quotes::MIN_STEP` | 1,5 em | citações a 1,78–3,06 em do bloco de cima; continuação de recuo pendente a 1,15–1,26 em |
| `quotes::MIN_WORDS_PER_LINE` | 4 | equações e rótulos de figura têm 1–3 |
| `quotes::MIN_SIZE_RATIO` | 0,85 | notas a 0,8× o corpo (achado 011); citações medidas no tamanho do corpo |
| `quotes::MAX_FIRST_INDENT` | 3,0 em | igual ao recuo de primeira linha de `group` |
| `quotes::NOTE_RATIO` | 0,95 | `FOOTNOTE_RATIO` do achado 011 |
| `lists::SHORT_LINE` | 1,0 em | `FULL_LINE_TOL` do achado 011; arXiv: 3,1 em |
| reusadas | `ALIGN_TOL` 0,5 em, `SIZE_TOL` 5 % | `group.rs` |

## 6. Testes

- Unitários sintéticos: `quotes::tests` (níveis aninhados, linhas soltas e recuo de um lado só não são citação, continuação depois da quebra), `lists::tests` (parágrafo depois do item, continuação pendente e linha cheia, marcadores sequenciais), `markdown::tests::{indented_blocks_become_quotes, a_list_goes_on_after_a_page_break_and_its_notes, an_item_ends_where_the_paragraph_starts_and_keeps_its_paragraphs}`.
- Integração `tests/quotes_lists.rs` (pula sem PDFium): as 7 citações do rich-text com profundidade em todos os produtores e nenhum `- Autor`; 24 itens numerados seguidos, 6+18 marcadores, item 9 desifenizado, parágrafos de item recuados; kitchen-sink com 1 citação e subitens no nível certo; nenhuma citação em two-columns, hard-tables, images e terceiros; arXiv 2509.09931; JSON com 3 nós `quote` e profundidades `[1, 2, 1]` no Typst.

## Falhas conhecidas
- Citação de uma linha sem tags fica parágrafo, a menos que tenha vizinha de duas linhas na mesma citação.
- Um parágrafo comum recuado dos dois lados, com espaço antes, depois do primeiro título (um resumo no meio do documento, uma dedicatória) sai como citação.
- No CommonMark, a definição de nota e o comentário `<!-- page -->` entre duas partes fecham a lista; o recuo mantém o nível para quem lê o texto.
- Listas sem recuo pendente cuja linha antes da volta à margem é curta (o item tinha frase curta e continuou embaixo do marcador) seriam cortadas: nenhuma no corpus.

## Não verificado
- Word, InDesign e outros produtores de citação (só o arXiv Word e o USGS InDesign, sem citações).
- Citações em duas colunas; citações com corpo menor ou itálico de verdade (o rich-text não muda o estilo).
- `RoleMap` com papéis próprios mapeados para `BlockQuote` (só o nome padrão é lido).
