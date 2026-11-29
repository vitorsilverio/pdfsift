# Achado 012: detecção de colunas robusta nos PDFs reais

## Estado

- **Feito:** 1. texto de figuras (form XObjects < 50 % da página) não abre faixas internas (Word p. 2 corrigida).
- **Em andamento:** 2. vizinha que é recuo de lista (USGS p. 1).
- **Próximo:** 3. intrusão (`table*`, ICASSP p. 4); teste de integração sobre os PDFs de terceiros; 4. preenchimento só em prosa; 5. XY-cut (USGS p. 1).

- **Data:** 2026-11-29
- **Fontes:** `tests/corpus/third-party/**` (achado 010) e `tests/corpus/generated/*/out/`.

## 1. Texto de figuras

- **Sinal:** o PDFium liga cada char ao objeto de página (`FPDFText_GetTextObject`, achado 009); o caminho `[i, j, …]` diz se o objeto está dentro do form XObject de topo `i`. A extração (`extract::figure_forms`) guarda o retângulo dos forms de topo com área < `FIGURE_MAX_PAGE_SHARE` = 50 % da página (figuras com texto: 13 %, 18 %, 34 %; um `\includepdf` cobre 100 %) em `CharSource::figure`; `Word::figure` vale quando todos os chars da palavra vêm do mesmo form.
- **Regra (`columns::occupied`):** na detecção de medianizes, cada palavra de figura ocupa a união x das palavras **posicionadas** da sua figura (centro dentro do retângulo do form ± `FIGURE_RECT_TOL` = 0,5 em). As lacunas internas do diagrama somem; uma figura de largura total continua cruzando (e cortando) a medianiz. Palavras de figura fora do retângulo (os emojis Type3 do achado 010, item 6) não ocupam nada.
- **Resultado:** 2509.09931 p. 2 passa de 1 região para 2 colunas (rótulos e legendas na col. 1, por y). Nenhuma outra saída de `blocks` mudou (corpus gerado e os outros 3 PDFs reais, byte a byte).
