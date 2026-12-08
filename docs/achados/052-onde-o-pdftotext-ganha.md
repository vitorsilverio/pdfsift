# Achado 052: onde o pdftotext ganha do pdfsift (comparação determinística, sem LLM)

## Estado

- **Feito:** `evals/compare.py` (stdlib; lê `evals/agents/tasks.json` dinamicamente) converte cada PDF com `pdfsift -q --no-images`, `pdftotext -enc UTF-8` e `pdftotext -layout -enc UTF-8`, mede recall do gabarito, custo de `grep -i -n` e `grep -i -n -C2` por tarefa (caracteres devolvidos e se o gabarito vem junto da palavra-chave) e tamanho total. Relatório: `evals/compare-results.md` (gerado). Arquivos auxiliares: `evals/compare-grep.json` (palavras-chave manuais para 17 tarefas; o campo `grep` da própria tarefa tem prioridade) e `evals/compare-causes.json` (causa de cada vitória do pdftotext, classificada lendo as saídas).
- **Medido:** das 29 tarefas, o pdftotext (raw ou `-layout`) ganha em 14 em algum critério. As causas, em ordem de excesso de custo: linhas longas (6 tarefas, 34 075 caracteres a mais), texto de figura em comentário HTML de uma linha (1 tarefa, 17 678), pontilhado em tabela (700) e sintaxe de tabela (223); mais duas causas que não são de custo: conteúdo perdido (rodapé do DOI) e alcance do contexto em listas (4 tarefas).
- **Não feito:** nenhuma heurística foi alterada (só ferramentas de avaliação). Quebra semântica de linha é estudada em outro achado; aqui só se mede o efeito.
- **Data:** 2026-12-07. pdfsift 1.0.0 (branch `agent/comparacao`, depois do achado 050), `pdftotext` 4.00 (Xpdf).

## 1. Método e limites

- `grep` é simulado em Python com o formato do GNU grep (`N:linha`, `N-linha` no contexto, `--` entre grupos): o custo é reproduzível sem shell. Unidade: caracteres devolvidos.
- "Acerto" = o gabarito (critério de `agents/score.py`: `contains` usa a lista `all`, número usa o gabarito, tarefas de página usam o texto do título) está num bloco contíguo devolvido pelo grep. Comparação ignora espaço, caixa, acentos, hifenização de fim de linha, escapes Markdown e separador de milhar. O custo da tarefa é o menor custo entre as palavras-chave que acertam.
- Palavras-chave: campo `grep` da tarefa, ou `compare-grep.json`, ou regra fixa a partir da **pergunta** (frases entre aspas, identificadores com dígito, palavras capitalizadas, palavras longas; as mais raras no `pdftotext` primeiro; nunca o gabarito). 17 das 29 tarefas usam palavras escritas à mão (o que um agente razoável procuraria), porque a regra pura escolhia termos ruins (`II`, `W-`). **Isso é uma simulação, não o comportamento de um agente**: o agente real também lê páginas com `-f/-l` e refina o grep (achado 048).
- Critério de vitória do pdftotext: só ele tem o gabarito no texto; só ele o devolve no grep; ou o pdfsift custa mais de 1,5x o menor custo do pdftotext (`-n` ou `-C2`), com os dois acertando.

## 2. Resultados agregados

| Medida | pdfsift | pdftotext | pdftotext -layout |
|---|---:|---:|---:|
| Recall (gabarito no texto) | 28/29 | 29/29 | 28/29 |
| Acerto `grep -n` | 18/29 | 13/29 | 17/29 |
| Acerto `grep -n -C2` | 20/29 | 20/29 | 20/29 |
| Custo `-n`, mediana (só acertos) | 919 | 2 264 | 1 016 |
| Custo `-n`, soma nas 10 tarefas em que os três acertam | 29 208 | 40 768 | 18 212 |
| Custo `-C2`, mediana (só acertos) | 958 | 5 767 | 2 136 |
| Custo `-C2`, soma nas 15 tarefas em que os três acertam | 68 397 | 213 961 | 66 966 |
| Tamanho, soma dos 15 PDFs | 678 077 | 612 740 | 895 980 |
| Linha: média das médias por PDF / maior | 151 / 5 007 | 129 / 4 818 | 89 / 246 |

Leitura honesta: contra o pdftotext **padrão** o pdfsift é melhor no que o agente faz (grep acha a linha da tabela inteira: 18 contra 13 acertos, 1,4x mais barato em `-n`, 3,1x em `-C2`). Contra o **`-layout`** o pdfsift perde 1,6x em `-n` (linhas curtas) e empata em `-C2` (68 397 contra 66 966). O `-layout` é a variante que o prompt B ensina; é ela a concorrente real. O pdfsift é 11% maior que o pdftotext padrão e 24% menor que o `-layout`.

Recall: o pdfsift perde um gabarito (`arbor-footnote-doi`, causa 5). O `-layout` perde um (`gen-two-col-continuation`, parágrafo em duas colunas).

## 3. Causas, em ordem

### 3.1 Linhas longas: um parágrafo por linha (6 tarefas, Δ 34 075)

O pdfsift emite cada parágrafo (e cada item de lista) numa só linha. O `grep` devolve linhas inteiras, então cada ocorrência custa o parágrafo todo. O `-layout` quebra em ~70 colunas, e uma ocorrência custa uma ou duas linhas curtas.

- `census-heading-income-inequality` (`grep -n "INCOME INEQUALITY"`): 30 ocorrências, 14 337 caracteres (média 472 por ocorrência; maiores 1 507, 1 507, 1 270, 1 085) contra 27 ocorrências e 3 134 no `-layout` (média 111) e 28 e 10 055 no pdftotext padrão. Razão 4,6x contra o `-layout`; 1,4x contra o padrão.
- `manut-heading-33` (`grep -n aplicada`): 4 ocorrências, 1 902 contra 316 (6,0x); o pdftotext padrão custa 1 838, quase igual (os mesmos parágrafos de 869 e 751 caracteres).
- `arxiv-meanflowse-wer` (`MeanFlowSE`): 7 508 contra 3 400 (2,2x); no padrão não acerta (a tabela sai em células por linha).
- `slides-en-94pct` (`-C2`, item de lista de 163 caracteres): 390 contra 219; `slides-es-centros`: 377 contra 213; `census-nativity-second`: 1 941 contra 1 200.

Efeito do comprimento de linha, medido (caracteres, PDFs de terceiros e do corpus gerado): o pdfsift tem média por PDF 151 e o `-layout` 89. Parcela dos caracteres em linhas com mais de 500 caracteres, pdfsift contra pdftotext padrão: `2502.12447v3` 59% / 56%, `manutencao` 56% / 52%, `electricity-policy-nigeria` 48% / 61%, `arborizacao` 46% / 57%. **O pdftotext padrão tem o mesmo defeito**, em escala parecida; o `-layout` tem 0% (máximo 246 caracteres). Ou seja, linha longa não distingue pdfsift de pdftotext padrão: distingue os dois do `-layout`. Não se propõe desenho aqui.

Observado, não inferido: a causa é o comprimento das linhas devolvidas. Não verificado: quanto da diferença desaparece se o agente usar `grep -o` ou `cut -c`, ou ler por páginas.

### 3.2 Texto de figura em comentário HTML de uma linha (1 tarefa, Δ 17 678)

`census-a4a-p90-2015` (`grep -n 2015`): 23 ocorrências, 6 966 caracteres; três delas são linhas `<!-- figure text: Figure 2. | Real Median Household Income... -->` (linhas 391 e 572 e outra, 3 757 caracteres, 54% do custo). Em `-C2` o pdfsift custa 19 551 contra 5 590 no padrão (3,5x). No pdftotext o mesmo texto de figura está espalhado em linhas curtas; nenhuma delas contém `2015` junto de outros rótulos. As 10 linhas de tabela com `2015` custam só 1 406 (140 por linha) e as outras 10 ocorrências 1 803. O Census inteiro tem 5 843 caracteres em comentários de figura; a soma nos 15 PDFs é de 6 359. Hipótese: trocar o comentário de uma linha por um por rótulo, ou omitir texto de figura sem `--figure-text`, reduz isso; não testado.

### 3.3 Pontilhado e preenchimento com espaços em blocos cercados (parte do Census, f1040es)

Medido nas saídas (não só nas tarefas): sequências de 4 ou mais espaços somam 74 670 caracteres no pdfsift (11,3% da saída total), 0 no pdftotext padrão e 290 969 (33,2%) no `-layout`; pontilhado (`. . . .`) 32 649 caracteres no pdfsift (4,9%) contra 12 636 (2,1%) no padrão e 12 644 no `-layout`. No pdfsift isso está quase todo no Census (65 993 caracteres de espaços e 30 790 de pontilhado, em 27 blocos cercados, contra 9 762 de pontilhado no padrão) e no 1040-ES (6 097 e 1 859). O sumário do Census (linhas 98 a 104, 30 espaços à esquerda e dezenas de pontos) é um bloco desses. Já descrito no achado 041; aqui fica o custo: `f1040es-std-deduction` (`grep -n 65`): 1 716 contra 1 016 no `-layout` (1,7x), com linhas como `| 65 or older and blind . . . . . . . . . | . | . | . | . | . | . | . | . | . | . | . | . | . | $3 300 |` (108 caracteres, das quais ~60 são `. |`).

### 3.4 Alcance do contexto em listas (4 tarefas; não é custo, é acerto)

`elec-barrier-6`, `elec-objective-3`, `arxiv-dewey-third`, `usgs-criterion-3`: o pdftotext padrão (que cola a lista numa linha: `2.2 Barriers to the Policy 1.​ 1. Policy... 6.​ 6. Offtake problems 7.​ 7. Grid In...`, 279 caracteres de uma linha só) devolve o item com `grep Barriers`; o pdfsift tem um item por linha e uma linha em branco depois do título, de modo que `-C2` (título, branco, primeiro item) não chega ao 6º item (`usgs`: título na linha 44, item 3 na linha 50). Isto é um **artefato da simulação**: com a lista numa linha o grep acerta por acaso, e custa 3 528 a 8 940 caracteres; um agente que lê o título e lista as linhas seguintes (`-A8` ou `sed -n`) acerta no pdfsift por muito menos. A parcela de linhas em branco da saída é de 23% a 47% no pdfsift contra 19% a 47% no padrão (cada branco gasta uma linha do `-C2`). Não conta como falha estrutural; conta como cuidado ao ler os números de acerto do grep.

### 3.5 Conteúdo perdido: rodapé corrido removido (1 tarefa)

`arbor-footnote-doi`: o DOI `10.5281/zenodo.17939557` aparece 31 vezes no pdftotext (uma por página) e 0 no pdfsift: é removido como rodapé repetido (achado 050 §4, `furniture`). É o único caso de recall perdido por decisão de projeto. Fica aberto como no 050.

### 3.6 Sintaxe de tabela e marcação (diferença pequena)

`arbor-dypsis-decaryi` `-C2`: 576 contra 353. A sintaxe Markdown total é pequena: 13 451 de 678 077 caracteres (2,0%) nos 15 PDFs (`|`, `**`, `#`, escapes, `- `), no máximo 4,7% (`libreoffice.pdf` com tabelas) e 3,0% no Census. **Marcação não explica o excesso de tokens**; linha longa e figura/pontilhado explicam.

Defeito visto de passagem: `| *Psidium guajava--------------* | Goiabeira | ...` na tabela de espécies (linha 75): traços de preenchimento do PDF dentro do texto da célula (uma ocorrência de `-----` na saída). Não investigado.

## 4. Onde o pdfsift ganha

7 ocorrências com razão acima de 1,5x ou acerto exclusivo:

| Tarefa | Critério | pdfsift | melhor pdftotext |
|---|---|---:|---:|
| `arbor-dypsis-decaryi` | `-n` | 122 | 27 587 (padrão X; `-layout` X em `-n`) |
| `arbor-heading-conclusoes` | `-n` / `-C2` | 96 / 1 190 | 2 635 / 10 283 |
| `elec-heading-barriers` | `-C2` | 107 | 245 |
| `arxiv-dcase-park` | acerto `-n` | 3 842 | X |
| `arxiv-dcase-constraint` | `-n` | 51 | 132 |
| `gen-margem-s2-2024` | acerto `-C2` | 726 | X |

Em geral, tabela de célula única por linha: `grep Dypsis` devolve `| *Dypsis decaryi* | Palmeira-triângulo | 31 | 1,33% | E |` (122 caracteres); no `-layout` o nome científico fica numa linha e `Palmeira-triângulo 31 1,33% E` na seguinte (achado 048). Títulos (`## 5. CONCLUSÕES`) também saem isolados (96 contra 2 635), porque o pdftotext une o título ao texto ou o repete em cabeçalho.

## 5. Consequências e próximos passos

1. O custo em tokens do pdfsift contra o pdftotext vem de **linhas longas** (comum ao pdftotext padrão, ausente no `-layout`), de **texto de figura em comentário de uma linha** e de **pontilhado/preenchimento em blocos cercados**. Marcação Markdown (2%) não pesa.
2. Candidatos, sem decisão: (a) texto de figura menos custoso para `grep`; (b) pontilhado de sumário e de tabelas reduzido (`. . . .` para nada ou um separador curto) e células vazias de leader (`| . |`) removidas; (c) medir o efeito de linhas mais curtas, em outro achado.
3. Reexecutar `python evals/compare.py --out evals/compare-results.md` após qualquer mudança de saída; as tarefas novas do outro agente entram sozinhas (a regra de palavras-chave se aplica, ou o campo `grep` na tarefa).
4. Não verificado: comportamento de agentes reais (este relatório mede o piso do que um grep devolve); tamanho em tokens (usa-se caracteres); sensibilidade às palavras-chave (17 manuais).
