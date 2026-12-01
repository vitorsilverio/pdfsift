# Achado 032: intrusão na medianiz pela coluna da direita

## Estado

- **Feito:** regra pela direita em `columns::cut_intrusions` (margem = início mais à esquerda das linhas justificadas, `columns::right_margin`); documento `right-intrusion` (só LuaLaTeX) que reproduz o caso; testes unitários (intrusão, rótulos pendurados) e de integração (`tests/third_party_columns.rs`: `right_intrusion_table_gets_a_full_width_band`); comparação antes × depois byte a byte em todos os PDFs do corpus.
- **Não feito:** tabela cujas linhas da direita terminam na borda justificada (define a própria margem); linhas de dados sem intrusão de uma tabela cuja só o cabeçalho invade (pela esquerda, achado 012); a tabela do caso de teste sai como bloco de layout, não como tabela GFM (etapa de tabelas, fora deste escopo).
- **Próximo:** nada pendente nesta microtarefa.

- **Data:** 2026-11-30
- **Fontes:** `tests/corpus/generated/*/out/*.pdf` (inclui o novo `right-intrusion/out/pandoc-lualatex.pdf`), `tests/corpus/third-party/**` (ACM 2502.12447, Word 2509.09931, ICASSP 2509.23299, USGS fs20243057).
- **Ferramenta:** `pdfsift blocks`, instrumentação temporária de `cut_intrusions` (removida), PDFium chromium/8179.

## Resumo

| PDF | Antes | Depois |
|---|---|---|
| two-columns (LuaLaTeX, Typst, LibreOffice, LibreOffice-tagged, Chrome) | 2 col. | `blocks` e Markdown idênticos byte a byte |
| demais documentos gerados (kitchen-sink, hard-tables, images, rich-text) | — | idênticos byte a byte |
| ACM 2502.12447, Word 2509.09931, ICASSP 2509.23299, USGS fs20243057 | — | idênticos byte a byte |
| right-intrusion (LuaLaTeX) p. 2 | Tabela 1 cortada: metade esquerda na col. 1, números na col. 2 | legenda + Tabela 1 em banda de largura total, depois 2 col. |

28 PDFs × (`blocks` + Markdown) = 56 saídas comparadas antes × depois: todas iguais.

## 1. Por que a borda "mais populosa" não serve à direita

Medido com a regra simétrica ingênua (agrupamento mais populoso dos **inícios** de linha da coluna da direita, como `justified_edge` faz com os finais à esquerda):

- ACM 2502.12447 (referências, corpo 7 pt): o agrupamento mais populoso é o recuo pendente (333,1); as linhas dos rótulos `[n]` começam em 318,0, 2,17 em antes. Em outra página, um parágrafo (318,0) seguido de lista (marcadores 328,9, texto 342,4): o parágrafo inteiro ficava 2,71 em "antes da borda".
- ICASSP 2509.23299 (referências): rótulos em 315,2, recuo em 334,5 (2,14 em).
- USGS fs20243057: linhas em 408,0 contra agrupamento em 418,0 (1,05 em).

São esses os falsos positivos que derrubaram a primeira versão (achado 012). Contiguidade não salva: o parágrafo do ACM é uma sequência de 6 linhas seguidas, idêntica em forma a uma tabela que invade.

## 2. A regra: margem das linhas justificadas

- **Margem (`right_margin`):** borda justificada da coluna da direita `R1` = agrupamento mais populoso dos **finais** de linha (mesma `justified_edge`, `EDGE_TOL` 0,05 em, `EDGE_SHARE` 30 %, ≥ `MIN_ROWS`). Margem = o menor início entre as linhas que terminam em `R1` (± 2 · `EDGE_TOL`). Essas linhas são prosa justificada; rótulos pendurados, marcadores e títulos numerados abrem linhas que também chegam a `R1` e começam na margem real, então a margem é a margem real.
- **Corte:** uma linha (não de figura) cujo trecho na coluna da direita começa antes de `margem − INTRUSION` (0,3 em, a mesma tolerância da esquerda) corta a faixa, como a intrusão pela esquerda. Os pedaços passam de novo por `consistent` e `columns_of`.
- **Medido:** em todas as 89 faixas candidatas do corpus (gerado + 4 reais), nenhuma linha da coluna da direita começa antes da margem, **nem por 0,05 em**. A margem coincidiu com o limite direito da faixa (`c.hi`) em todas. A folga até `INTRUSION` é portanto total.
- **Sem margem, sem corte:** coluna da direita sem borda justificada (USGS, alinhado à esquerda; 28 das 89 faixas) não corta nada — conservador, como à esquerda.

Alternativas descartadas pelos dados: exigir várias linhas seguidas (o parágrafo do ACM também é contíguo); exigir texto dos dois lados na mesma baseline (no LaTeX as colunas compartilham baselines, os rótulos do ICASSP também teriam); simetria de larguras de coluna (frágil, não validada).

## 3. Caso de teste: `right-intrusion`

O corpus não tinha intrusão pela direita sem réguas. `tests/corpus/generated/right-intrusion/`: `source.md` em pandoc Markdown com um bloco LaTeX cru (`table*` sem booktabs), `pandoc-lualatex.yaml` com `twocolumn` e `\columnsep` = 20 pt. A tabela usa `p{\columnwidth − 2em}` à esquerda e um salto de `\columnsep + 2em − 8pt`, de modo que as células da direita começam 8 pt (0,76 em) antes da margem da col. 2 e as da esquerda terminam bem antes da borda da col. 1.

- **Só LuaLaTeX:** o `table*` é bloco `{=latex}`, que os outros produtores descartam; só `out/pandoc-lualatex.pdf` foi gerado e commitado (gerado com os mesmos parâmetros de `scripts/gen-corpus.sh`). Rodar `gen-corpus.sh` neste diretório produziria PDFs dos outros produtores sem a tabela; não os commitar.
- **Medido (p. 2):** margem da col. 2 = 307,2; as 7 linhas da tabela (cabeçalho + 6) começam em 299,6 (0,76 em antes). A faixa sobrevivia estreitada a [289,6, 299,6] (1,0 em ≥ `MIN_GUTTER`), por isso a varredura não a interrompia.
- **Antes:** região col. 1 com `Método` + nomes dos métodos; col. 2 com `Precisão … Medida F` e os números, misturados ao texto da col. 2.
- **Depois:** banda 0 de largura total (legenda + tabela), banda 1 com 2 colunas. No Markdown, a tabela sai como bloco cercado de layout (a etapa de tabelas não a reconhece como grade; fora do escopo).

## Falhas conhecidas e limites

- **Tabela que termina na borda:** se as linhas da direita de uma tabela terminam exatamente em `R1` (por exemplo `tabular*` de largura `\textwidth` com última coluna alinhada à direita), elas mesmas definem a margem e não são detectadas. Conservador (comportamento anterior).
- **Linhas sem intrusão continuam cortadas:** como à esquerda, só as linhas que invadem saem da faixa. Uma tabela cuja coluna da direita é alinhada à direita (números) só é detectada nas linhas mais largas.
- **Intrusão grande:** se a célula deixa menos de `MIN_GUTTER` livre, a varredura já interrompe a faixa (regra desnecessária).
- **Não verificado:** tabela real de terceiros invadindo pela direita (nenhuma no corpus); escrita da direita para a esquerda; colunas da direita com recuo de primeira linha negativo (títulos pendurados na medianiz: seriam cortados, não observado).
