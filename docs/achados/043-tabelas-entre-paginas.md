# Achado 043: tabelas com tags entre páginas e células vazias

## Estado

- **Feito (branch `agent/tabelas-paginas`):** `table::join` tenta primeiro a junção pelas tags (`tagged::join`): as linhas são os `TR`, o cabeçalho repetido é tirado por texto, linhas quebradas ficam na célula. Grade das tags com células vazias: `Page::tag_cells` lista toda célula da árvore, e a célula sem palavras conta, então a grade fica completa. Correção das MCIDs que o PDFium lista para outras páginas (`resolve_claims`). Documento `tables-paged` e `tests/tables_paged.rs`.
- **Não feito:** parte curta demais (1 a 2 linhas) sem tags; linha só de células vazias no começo ou no fim da tabela; tabela que continua na coluna seguinte; junção pelas tags quando uma das partes não é inteira de uma `Table`.
- **Data:** 2026-12-02. **Fontes:** um PDF real de empresa (Google Docs, tags, 21 páginas), **não versionado e confidencial**: só descrição genérica aqui; `tests/corpus/generated/tables-paged/out/chrome.pdf` (novo); o corpus inteiro. **Ferramenta:** `pdfsift dump`/`blocks`, PDFium chromium/8179.

## Causas

1. **Junção ignora as tags** (achado 027). `table::join` refaz a geometria das partes empilhadas. No Google Docs a célula quebrada tem passo próximo ao das linhas, então as linhas quebradas viravam linhas extras com a 1ª coluna vazia; e a parte da página seguinte, sem cabeçalho repetido, saía como grade à parte com a 1ª linha de dados no cabeçalho.
2. **Célula vazia não existe para quem parte das palavras.** A grade das tags era montada só com células que têm palavra; uma coluna só de cor deixava as linhas curtas e a regra "toda linha tem uma célula em cada coluna" (achado 039) falhava.
3. **MCIDs de outras páginas.** O PDFium põe um elemento na árvore de uma página se algum filho dele está nela, e então lista **todos** os filhos, inclusive os das outras páginas. Medido: o `thead` repetido do Chrome tem `mcid=15,8` (15 da p. 1, 8 da p. 2) e o 15 é, na p. 2, o número de uma célula do corpo; em outro caso o 11 do cabeçalho era o do `H1`. A célula do cabeçalho tomava as palavras (a regra antiga era "o primeiro vence"), e a grade da p. 2 saía com texto trocado. Um parágrafo que passa de uma página à outra (LibreOffice marcado, T9) lista as MCIDs das duas páginas do mesmo modo.

## Regras

- **Células vazias:** `extract::tag_cells` devolve toda célula (`TH`/`TD`) de toda `Table` da página. `tagged::collect` acrescenta como célula vazia as que não têm palavra, só nas linhas entre a primeira e a última com texto (um `TR` vazio na ponta não vira linha em branco). Célula vazia ocupa o próximo lugar livre da linha, não entra nas faixas de colunas nem na ordem de leitura. Coluna sem nada abaixo do cabeçalho alinha à esquerda (antes: `---:`, porque "todas numéricas" era verdade para zero células).
- **Junção pelas tags (`tagged::join`):** cada parte tem de ser inteira de uma `Table` (toda palavra dos blocos numa célula de uma só tabela, nenhuma palavra da tabela fora deles); mesmo número de colunas; borda esquerda a `PART_X_TOL` (0,5 em); colunas com sobreposição de x onde as duas partes têm texto. Linhas de cabeçalho no começo da parte (`TH` ou `THead`) têm de ter o mesmo texto das do começo da tabela e saem; cabeçalho diferente: não junta. O rowspan de uma célula não passa da última linha da sua parte. As palavras das partes seguintes são deslocadas em y só para manter a ordem (`MIN_STEP` em em), e `Shift::from` fica a meio passo acima: `locate` devolve a página certa. Uma parte que a geometria viu como grade com **mais** colunas que as tags recusa; com menos (coluna vazia sem faixa própria numa página sem cabeçalho) vale.
- **Resolução de MCIDs (`resolve_claims`):** uma MCID listada por um elemento é dele. Listada por vários (células e elementos de fora das células), é do que não tem MCID própria para se apoiar; se todos têm, a primeira célula fica com ela (o comportamento de antes); se mais de um não tem, some.
- Salvaguardas das decisões 0006 e 0009 mantidas: a grade das tags só vale com colunas iguais à geometria (grade) ou grade completa/mesclada (layout), e a ordem das tags tem de conferir com a página.

## Resultados

| | Antes | Depois |
|---|---|---|
| PDF real, 3 tabelas cortadas (p. 6→7, 7→8, 11→12) | cada continuação grade à parte com a 1ª linha de dados como cabeçalho; na p. 11→12 linhas extras com a 1ª coluna vazia | uma tabela cada, cabeçalho uma vez, células quebradas inteiras |
| PDF real, tabela com coluna de cor (p. 11) | bloco de layout cercado | grade GFM 3 colunas, coluna de cor vazia |
| PDF real, linhas do Markdown | 637 | 620; cercas de layout 2 → 0; linhas com a 1ª célula vazia 6 → 1 (a que sobra é da matriz de responsabilidades) |
| `tables-paged` (Chrome, 5 págs.) | tabela 1: continuação com cabeçalho repetido à parte, `---:` na coluna de cor | uma tabela de 14 linhas, `---` |

Corpus (31 documentos): `images/chrome` (coluna "Resultado" só de ícones deixa de ser `---:`) e `images/pandoc-typst` (bloco de layout → grade 3×5 com a coluna de ícones vazia, igual ao `source.md`) mudam; novo `tables-paged/chrome`. Os outros snapshots saem iguais.

Regressão achada e corrigida durante o trabalho: LibreOffice marcado T9 (`tests/tables.rs`) perdia a grade das tags porque o parágrafo que cruza a página disputava uma MCID com o cabeçalho; daí a regra "empate: a 1ª célula".

## Falhas conhecidas

- `tables-paged` tabela 2 (sem `thead`) já saía certa antes pela geometria: só guarda contra regressão. Não consegui reproduzir no Chrome o caso "linhas quebradas viram linhas extras" fora do PDF real.
- A parte seguinte precisa ser detectada como tabela sozinha (a cadeia pede `Table` nas duas páginas); com 1 a 2 linhas sem tags continua em parágrafos.
- Documento Google Docs real não é gerável offline: o Chrome é uma aproximação (`NonStruct` entre `P` e o texto, `thead` repetido, MCIDs de outras páginas só no Chrome).
- Não verificado: cabeçalho repetido com `rowspan`, tabelas aninhadas entre páginas.

## Atualização (2026-12-08, 1.1.0): um pedaço por página

A junção continua igual na análise (colunas, cabeçalho, tipo da tabela), mas a emissão mudou: cada linha sai depois do marcador da sua página, num pedaço de tabela por página. Antes, a tabela inteira saía na página onde começava, e o experimento com agentes mostrou o custo disso (rodada 4, `evals/agents/diario.md`): na tabela HIRS/3 do guia KLM da NOAA, as linhas da p. 13 saíam na p. 12, e o `find` e os agentes citavam a página errada. O pedaço seguinte repete o cabeçalho só onde o PDF repete (`Shift::repeats_header`); senão, sua primeira linha é o cabeçalho, como na conversão daquela página sozinha. Os blocos de layout continuam inteiros na primeira página (uma linha de layout sozinha perde as colunas). O usuário decidiu tratar a mudança como correção na 1.1, não como quebra de contrato.
