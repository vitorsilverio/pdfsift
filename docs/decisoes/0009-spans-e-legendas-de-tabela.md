# 0009: Spans de tabela sem tags e legendas de tabela

- **Status:** aceita (escolha do usuário, 2026-11-30, para a 0.5.0)
- **Data:** 2026-11-30

## Contexto

A 0.5.0 (tabelas II) reconstrói células mescladas conforme a [decisão 0006](0006-celulas-mescladas.md). Faltavam duas escolhas:

1. **Questão 9f:** sem tags (`/ColSpan`, `/RowSpan`) e sem fios que mostrem as fronteiras, até onde inferir spans só pela geometria? O achado 006 mostra que a geometria acha as colunas, mas não diz o span com segurança. Uma grade errada é pior para a LLM que o bloco de layout, que pelo menos não mente.
2. **Legenda de tabela:** hoje ela é um parágrafo solto, acima (LaTeX, Typst, LibreOffice, Chrome; achado 006) ou abaixo da tabela, sem ligação com ela (achado 013).

## Decisão

**Spans pela geometria só no cabeçalho.** Pode-se inferir um colspan sem tags nem fios quando um rótulo das linhas de cabeçalho fica centrado sobre um grupo de colunas que o corpo da tabela confirma (Table 1 do ICASSP 2509.23299: `With Reverb` sobre `SIG ↑ BAK ↑ OVRL ↑`). O cabeçalho então é juntado com ` / ` (0006). Uma mescla no **corpo** só é reconstruída com tags ou fios; sem eles, continua o bloco de layout. Quando há tags consistentes com a geometria, elas mandam. **Ajuste na 0.5.0-a (achado 029):** "consistentes" passou a ser o mesmo número de **colunas** (não de linhas), mais todas as palavras da tabela dentro de células da mesma tabela de tags e células em ordem de leitura; a geometria erra a contagem de linhas em cabeçalhos quebrados ou de dois níveis (`tables-ii`: Chrome T1/T2, LibreOffice com tags T3/T9), e a tag `TR` é a verdade.

**Legenda como parágrafo logo antes da tabela.** A legenda ligada sai como parágrafo próprio imediatamente antes da tabela, movida para cima se estiver abaixo, com o texto original (sem prefixo inventado). No `--json`, a tabela ganha o campo `caption`. Isso segue o tratamento das figuras (achado 018), e a LLM lê o título antes dos dados.

## Consequências

- Cabeçalhos de dois níveis (comuns em artigos) viram pipe tables com as linhas autossuficientes; mesclas no corpo de tabelas sem tags nem fios continuam como layout, como no `pdftotext -layout` (empate, não regressão).
- A ordem do texto muda quando a legenda está abaixo da tabela. É aceitável porque a legenda descreve a tabela e o texto dela não se perde.
- A legenda sem número ("acima, sem número", LibreOffice e Chrome, achado 006) precisa de um sinal além da proximidade (estilo diferente ou vão menor que o de parágrafo), como nas figuras (achado 015).
