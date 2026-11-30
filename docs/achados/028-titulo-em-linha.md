# Achado 028: título em linha (run-in) separado por um quadratim

- **Data:** 2026-11-30 · **Microtarefa:** 0.4.0-g
- **Fontes:** `tests/corpus/third-party/arxiv/2509.23299v2.pdf` (ICASSP, LaTeX), os 4 PDFs de terceiros e os 24 gerados (`tests/corpus/generated/*/out/`).
- **Ferramentas:** `pdfsift blocks --words`, diff da saída Markdown e de `blocks` de todo o corpus antes × depois, `evals/answerability.py`.
- **Código:** `src/layout/group.rs` (`RUN_IN_MAX_GAP`, `run_in_gap`, chamado em `lines_in`); teste `tests/run_in_headings.rs`.

## Resumo

| Documento | Antes | Depois |
|---|---|---|
| 2509.23299 `Baseline Systems.` | 3 parágrafos: `Baseline Systems.` / `We compare MeanFlowSE with` / `SOTA SE models…` | `**Baseline Systems.** We compare MeanFlowSE with SOTA SE models…` |
| 2509.23299 `ABSTRACT` | parágrafo próprio | igual (linha centrada sozinha: não é título em linha) |
| two-columns Typst `Resumo` | `Resumo` / resumo | `**Resumo** Este documento…` |
| two-columns LaTeX, Chrome, LibreOffice (2) | `Resumo` em linha própria | igual (o PDF põe `Resumo` sozinho na linha) |
| 2502.12447 (ACM) `**Reasoning** Recent…` | ok | igual |
| 2509.23299 `**Training configuration.** All…` | ok | igual |
| hard-tables, kitchen-sink, images, rich-text (todos os produtores), Word 2509.09931, USGS | — | **saída idêntica** (Markdown e `blocks`) |

Respondibilidade (`evals/answerability.py`): pdfsift 43/44, igual a antes.

## 1. Por que a linha era partida
- **Observado** (`blocks --words`, p. 3): a linha `Baseline Systems. We compare MeanFlowSE with` tem `Systems.` terminando em 408,3 e `We` começando em 421,7: **1,34 em** (texto de 10 pt). Os outros espaços da linha medem 0,59 em. É o `\paragraph` do LaTeX: o título em negrito (`NimbusRomNo9L-Medi`) seguido de um quadratim mais o espaço esticado. 1,34 em > `LINE_SPLIT_GAP` (0,9 em), então a linha virava duas.
- A regra da linha justificada (`is_justified`, achado 005) teria salvo a linha (o espaço depois de `.` pode ir a 3× o menor; 1,34/0,59 = 2,27), mas ela exige as **duas** pontas nas bordas da coluna, e a linha começa com recuo de primeira linha de **1,50 em** (330,2 contra 315,2).
- Depois do corte, `We compare MeanFlowSE with` (x = 421,7) não se junta ao bloco seguinte (recuo de 10,6 em > `MAX_FIRST_INDENT`) e `Baseline Systems.` (negrito inteiro) também não (`all_bold`, achado 022): três blocos.
- `**Training configuration.** All…`, na mesma coluna, tem só 0,53 em depois do título: nunca foi cortado. ACM `Reasoning` idem.
- Typst `Resumo` (two-columns, resumo de largura inteira): `Resumo` termina em 95,9 e `Este` começa em 108,8: **1,33 em**, sem pontuação; a linha vai até a borda direita da região. Os outros produtores compõem `Resumo` numa linha própria.
- USGS: as legendas `Figure 1.` → `The 2024 federally funded` têm 1,0 em, mas o texto é alinhado à esquerda (a linha não chega à borda direita). Já saem certas: a etapa de legendas junta tudo no alt da imagem.

## 2. Alternativa rejeitada: tolerar o recuo em `is_justified`
- Aceitar o recuo de primeira linha (até `MAX_FIRST_INDENT`) na regra justificada consertou `Baseline Systems.`, mas **quebrou a Tabela 1 do Word (2509.09931)**: a linha `General 38.94 62.28 …` começa recuada, vai até a borda e tem espaços **uniformes** (2,8 em depois do rótulo, 3,7 em entre números, corpo 7 pt), então passou por linha justificada e a tabela virou um parágrafo. Também mudou uma referência embaralhada do ACM ([66]). Rejeitada.

## 3. Regra (`run_in_gap`)
O primeiro espaço da linha maior que `LINE_SPLIT_GAP` não corta a linha quando **todas** as condições valem:

1. a linha tem vizinha do mesmo tamanho a até `MAX_LEADING` (como a regra justificada) e não é justificada;
2. começa na borda esquerda da coluna ou dentro do recuo de primeira linha (`−ALIGN_TOL` … `MAX_FIRST_INDENT`) e termina na borda direita (`ALIGN_TOL`): linha de prosa cheia;
3. nenhuma palavra mono;
4. tudo antes do espaço (o título) tem pelo menos uma palavra com letra e todas as palavras com letra em negrito;
5. a primeira palavra depois do espaço não é negrito, e o resto da linha não tem espaço > `LINE_SPLIT_GAP` (um trecho só de prosa, não mais células);
6. o espaço é no máximo `RUN_IN_MAX_GAP` = **2,0 em** (observado 1,33–1,34 em; células de tabela do Word a 2,8–3,7 em).

Pontuação final **não** é exigida (Typst `Resumo` não tem ponto). O que protege as tabelas: cabeçalhos são negrito do começo ao fim (condição 5), rótulos de linha são seguidos de mais células (condição 5) e células ficam mais longe que um quadratim (condição 6). Depois da linha inteira, `joins` já põe a linha no parágrafo (o título em linha não é `all_bold`, achado 022) e `inline` marca o trecho em negrito.

## 4. Diff de todo o corpus (28 PDFs, Markdown e `blocks`)
Só dois documentos mudaram, ambos explicados acima: 2509.23299 (1 parágrafo em vez de 3, blocos 20–22 → 20) e two-columns Typst (`Resumo` + resumo → 1 bloco de 4 linhas). hard-tables (5 produtores), kitchen-sink, images, rich-text, Word, ACM e USGS: bytes idênticos. Nenhuma junção nova através de calha (a regra só olha uma linha dentro de uma região já cortada pelas colunas).

`tests/inline_markdown.rs::documents_without_inline_styling_gain_none` supunha two-columns sem ênfase; o Typst agora mostra o `**Resumo**` que o PDF tem em negrito. O teste ignora essa linha, com comentário.

## Falhas conhecidas e não verificado
- Título em linha em texto **alinhado à esquerda** (sem borda direita) e com espaço > 0,9 em continua cortado (USGS legendas saem certas por outro caminho). Não visto em parágrafo no corpus.
- Tabela de duas colunas com rótulo em negrito e uma célula de prosa que preenche a linha até a borda direita, a ≤ 2 em: viraria `**Rótulo** texto`. Não visto no corpus; a saída continua legível.
- Título em linha em itálico ou versalete (sem negrito) não é coberto.
- Justificado com espaços > 0,9 em **no resto** da linha (Chrome chega a 3,7 em) depois de um título em linha recuado: a condição 5 recusa; não visto.
- `ABSTRACT` do ICASSP é uma linha centrada sozinha: continua parágrafo próprio (não vira título `#`: classificação de títulos não mudou).
