# Achado 012: detecção de colunas robusta nos PDFs reais

## Estado

- **Feito:** 1. texto de figuras (form XObjects < 50 % da página) não abre faixas internas (Word p. 2 corrigida). 2. vizinha que é recuo de lista não limita a coluna (USGS p. 1: 3 colunas achadas; col. 3 ainda partida em 2 bandas, item 5).
- **Em andamento:** 3. intrusão (`table*`, ICASSP p. 4).
- **Próximo:** intrusão (`table*`, ICASSP p. 4); teste de integração sobre os PDFs de terceiros; 4. preenchimento só em prosa; 5. XY-cut (USGS p. 1).

- **Data:** 2026-11-29
- **Fontes:** `tests/corpus/third-party/**` (achado 010) e `tests/corpus/generated/*/out/`.

## 1. Texto de figuras

- **Sinal:** o PDFium liga cada char ao objeto de página (`FPDFText_GetTextObject`, achado 009); o caminho `[i, j, …]` diz se o objeto está dentro do form XObject de topo `i`. A extração (`extract::figure_forms`) guarda o retângulo dos forms de topo com área < `FIGURE_MAX_PAGE_SHARE` = 50 % da página (figuras com texto: 13 %, 18 %, 34 %; um `\includepdf` cobre 100 %) em `CharSource::figure`; `Word::figure` vale quando todos os chars da palavra vêm do mesmo form.
- **Regra (`columns::occupied`):** na detecção de medianizes, cada palavra de figura ocupa a união x das palavras **posicionadas** da sua figura (centro dentro do retângulo do form ± `FIGURE_RECT_TOL` = 0,5 em). As lacunas internas do diagrama somem; uma figura de largura total continua cruzando (e cortando) a medianiz. Palavras de figura fora do retângulo (os emojis Type3 do achado 010, item 6) não ocupam nada.
- **Resultado:** 2509.09931 p. 2 passa de 1 região para 2 colunas (rótulos e legendas na col. 1, por y). Nenhuma outra saída de `blocks` mudou (corpus gerado e os outros 3 PDFs reais, byte a byte).

## 2. Lista com recuo pendente ao lado da medianiz

- **Regra (`columns::hanging_indent`):** uma faixa vizinha à **direita** do candidato não limita a coluna quando a fatia entre os dois mede menos de `LIST_INDENT_MAX` = 1,5 em e cada trecho de texto nela (nas linhas comuns) é uma palavra marcador (`group::is_marker`), com ao menos um. Só à direita: aplicada à esquerda, a medianiz real deixava de limitar a faixa marcador → texto, que virava medianiz (primeira tentativa: USGS p. 1 com 4 colunas, a 3ª com 0,4 em).
- **Resultado:** USGS p. 1: banda do título; banda [abertura | topo da col. 3]; banda [col. 1 | col. 2 | col. 3]. Antes: col. 3 em 3 pedaços intercalados com a col. 2. Ainda errado: a col. 3 sai em 2 pedaços (topo depois da abertura) — é o achado 010, item 4 (bandas globais). Nenhuma outra saída mudou.

## 3. `table*` sobre a medianiz: intrusão e réguas

Medido no 2509.23299 p. 4 (`blocks --words`, `dump --paths`): só a linha de cabeçalho da Tabela 1 (`OVRL ↑`, até x = 304,0) passa da borda justificada da col. 1 (298,2). As **linhas de dados terminam exatamente na borda** (`1.392` em 275,7 + 22,4 = 298,1), então a intrusão sozinha não tira a tabela das colunas. O que a mostra são as réguas booktabs (y = 105,4 … 291,1, x = 59…554).

- **Intrusão (`cut_intrusions`):** borda justificada da coluna da esquerda = o agrupamento mais populoso de finais de linha (± `EDGE_TOL` = 0,05 em, ≥ `EDGE_SHARE` = 30 % das linhas e ≥ `MIN_ROWS`); linhas que passam dela mais que `INTRUSION` = 0,3 em saem da faixa e a cortam. Linhas com palavras de figura não entram (a figura do Word p. 2 virava a "borda"). **Só a coluna da esquerda**: a borda esquerda da coluna da direita é cruzada legitimamente por rótulos de referência pendurados (`[12]`), marcadores e títulos; a primeira versão, simétrica, tirou as colunas das p. 5–6 do ACM e cortou o Word p. 2 e o USGS p. 2.
- **Réguas (`extract::page_rules`, caminhos de topo com altura ≤ 3 pt e largura ≥ 20 pt):** uma régua que entra `RULE_REACH` = 2 em nas duas colunas parte a faixa entre as duas linhas de texto que ela separa. Cada pedaço precisa passar de novo por `consistent` e pelo teste de largura/preenchimento; os pedaços dentro da tabela têm < `MIN_ROWS` linhas e somem, e as linhas da tabela vão para uma banda de largura total.
- **Vizinhas contadas nas linhas do seu lado:** depois do corte, a medianiz abaixo da tabela tem 50 linhas de página, e as faixas da Tabela 2 (dentro da col. 1) cobriam 29 delas (58 % ≥ `NEIGHBOR_OVERLAP`) porque as linhas da tabela não compartilham baseline com a col. 2. A sobreposição passa a ser contada só nas linhas com texto do lado da vizinha (12 de ~43 linhas da col. 1). No corpus gerado nada mudou (lá as tabelas estão em páginas de uma coluna, onde as duas contagens coincidem).
- **Resultado:** 2509.23299 p. 4: banda de largura total com legenda + Tabela 1 (y = 83…289), depois 2 colunas. USGS p. 1: o rodapé (`U.S. Department of the Interior` | `Fact Sheet 2024–3057`) sai numa banda de largura total no pé, em vez de no fim das col. 1 e 3 (efeito colateral das réguas do rodapé; melhor que antes, e é furniture para a etapa 5). Nenhuma outra saída mudou.

## 5. Decomposição recursiva (XY-cut)

- **Regra (`columns::xy_cut`):** dentro de uma caixa (linhas × faixa de x), corta pela medianiz que cobre mais linhas da caixa (empate: a mais à esquerda); decompõe na ordem: linhas acima, lado esquerdo, lado direito, linhas abaixo. Caixa sem medianiz = região. `Region::columns` = 1 + medianizes que cobrem a linha do meio da região; `band` = componentes de regiões com linhas sobrepostas.
- Com medianizes sobre as mesmas linhas é exatamente o modelo de bandas do achado 005: no corpus gerado e nos três arXiv, a saída de `blocks` ficou **idêntica byte a byte**.
- **Resultado:** USGS p. 1: título → abertura → col. 1 → col. 2 → col. 3 inteira (y = 165,7…509) → rodapé. Antes a col. 3 vinha em 2 pedaços (topo logo depois da abertura).
