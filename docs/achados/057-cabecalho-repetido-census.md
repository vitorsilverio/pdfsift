# 057 — Custo do cabeçalho repetido nas tabelas do Census

Data: 2026-12-10. Fonte: snapshots do corpus inteiro (`tests/snapshots/**/*.md`, 1.837.482 bytes de Markdown) na 1.2.0; `pdfsift find` em `census/p60-279.pdf`.

## Pergunta

Desde a 1.1 uma tabela que continua em outra página sai em um pedaço por página, e o cabeçalho que o PDF repete sai repetido. Nas tabelas do Census o cabeçalho é longo (16 colunas, 2 níveis). Vale emitir uma forma compacta nas continuações?

## Medição

1. Procurei, em todos os `.md` dos snapshots, tabelas GFM que abrem logo depois de um marcador de página com a mesma linha de cabeçalho de uma tabela anterior do mesmo arquivo. Há **uma só tabela** (Census P60-279, Tabela A-2): o cabeçalho de 670 caracteres aparece na p. 23 (a primeira peça tem legenda, e o cabeçalho é o da p. 22) e se repete nas pp. 24, 28 e 35. Três repetições além da primeira continuação.
2. Custo das 3 repetições: 3 × 670 = 2.010 caracteres (~500 tokens, estimando 4 caracteres por token). É 0,6% de `p60-279.md` (332.852 bytes) e 0,11% do Markdown do corpus. Nenhum outro PDF do corpus repete cabeçalho de tabela (acsbr-023, econi, NOAA, Zenodo: 0 repetições idênticas; neles a continuação não repete cabeçalho e a peça usa a primeira linha, ver achado 027).
3. A legenda e as notas **não** se repetem nas continuações (a p. 23 abre direto na tabela). Só o cabeçalho se repete, então "soltar legenda e notas repetidas" não tem o que cortar.
4. A melhor forma compacta testada que mantém uma tabela GFM válida: só o último nível de cada cabeçalho (`Percent distribution / Total` vira `Total`). A linha cai de 670 para 340 caracteres, ganho de 330 por repetição, 990 no total (~250 tokens; 0,05% do corpus, 0,3% do Census). Custos dessa forma:
   - perde a ambiguidade resolvida pelo prefixo: `Estimate` aparece duas vezes (mediana e média), `Total` sozinho não diz "Percent distribution";
   - quem lê só a página N (fatiando por marcador) perde o que cada coluna significa, que é exatamente o motivo de o cabeçalho ser repetido no PDF;
   - a peça deixa de ser igual ao cabeçalho da primeira, e o `find`/`grep` por `Percent distribution` deixaria de achar as linhas das continuações.
5. `pdfsift find` nas continuações: o hit da p. 23 e da p. 24 traz `(columns shown: 3 of 16)` com o rótulo da linha mais as duas colunas casadas, e usa o cabeçalho com os dois níveis. Isso não depende de o Markdown repetir o cabeçalho (o `find` usa o cabeçalho da primeira peça), então o corte seria seguro para ele, mas o ganho não paga as perdas do item 4.

## Decisão

**Não mudar a saída.** O ganho medido (≤ 0,6% de um PDF, 0,05% do corpus) é menor que o ruído entre versões, e a forma compacta tira da página N o significado das colunas. Cada peça continua sendo uma tabela completa e legível sozinha, como o contrato da 1.1 pede. Nenhum snapshot muda, nenhum JSON muda, o marcador de página fica como está.

## Quando reabrir

Se aparecer um PDF em que o cabeçalho repetido pese uma fração relevante (por exemplo uma tabela de milhares de linhas com cabeçalho de 700 caracteres a cada 40 linhas, onde o cabeçalho passaria de 20% do total), a forma a testar é a de cabeçalho curto de uma linha com `find` apontando para a primeira peça. A condição segura para aplicar: cabeçalho da continuação idêntico ao da primeira peça, número de colunas igual. Não verificado: tokens reais (só caracteres/4).
