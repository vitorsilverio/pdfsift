# Achado 055: `pdfsift find` / `pdf_search` (onde está X, com o contexto exato)

## Estado

- **Feito:** `pdfsift find <arquivo.pdf> <termo>... [--pages] [--max] [--json] [--password]` e a ferramenta MCP `pdf_search {path, query, pages?, max?, password?}`. Módulo `src/find.rs` (busca e formatação puras sobre `json::Document`; a parte PDFium é só `find::find`, que chama `convert::convert` com `json: true`).
- **Medido:** 29 tarefas de `evals/agents/tasks.json` com 1-2 termos por tarefa (seção 5): `find` devolveu a resposta em 20/29, `pdfsift | grep -i -n` em 16/29 e `pdftotext | grep -i -n` em 11/29, com 25,6 mil, 47,6 mil e 63,6 mil caracteres no total.
- **Não feito / limites:** ver seção 6 (rodapé repetido removido pela conversão, empates em ordem do documento, tabela contínua só reconhecida por heurística de dígitos).

Data: 2026-12-07. Origem: marco 1.1 (o agente precisa ser mais preciso e mais barato que o fluxo padrão `pdftotext`/`Read` + `grep`), tarefa 1.1-e. Achados 048 e 050 mostraram que o agente usa `pdfsift arq.pdf | grep -n palavra` e recebe um parágrafo ou uma linha de tabela sem cabeçalho de coluna e sem página.

## 1. Decisão: buscar no mesmo documento que a conversão produz

A busca não extrai de novo: ela chama a conversão com `--json` (sem escrever imagens) e percorre os `Node` (`heading`, `paragraph`, `quote`, `list`, `code`, `footnote`, `figure_text`, `image` com alt/legenda, `table`, `table_layout`). Então o texto buscado é exatamente o de `pdfsift arq.pdf`: ordem de leitura, sem hifenização de fim de linha, sem cabeçalhos/rodapés, com a mesma tabela e as mesmas legendas. A conversão sempre roda no documento inteiro, mesmo com `--pages`: o caminho de seção (`3 Results > 3.2 Tables`) precisa dos títulos das páginas anteriores, e `--pages` só filtra os acertos. `Converted` ganhou o campo `document: Option<json::Document>` (preenchido só com `json: true`).

## 2. Algoritmo

1. **Normalização** (`fold`): minúsculas, acentos removidos (Latin-1 e Latin Extended-A por tabela, mais marcas combinantes U+0300-036F; `ß`→`ss`, `æ`→`ae`, `œ`→`oe`), hífen suave e caracteres de largura zero descartados, aspas e travessões tipográficos viram ASCII, qualquer espaço (incluindo NBSP) vira um espaço só. Cada byte do texto dobrado guarda o índice do caractere original, para cortar o trecho no texto original. Sem dependência nova (nenhum crate de normalização).
2. **Termos**: dobrados, vazios e repetidos descartados; subcadeia literal; vários termos são OU.
3. **Unidade do acerto**:
   - parágrafo, citação, nota de rodapé: a **frase** que contém o acerto (um acerto por frase). Fim de frase: `. ! ? …` seguido de espaço e de maiúscula, dígito ou abertura de aspas/colchete; não após abreviações (`Fig`, `Dr`, `e.g`, `et al`, `No`, `p`...), letra solitária (iniciais) nem o número que abre o texto (`6. Offtake`).
   - item de lista, título, linha de código, texto de figura, alt/legenda de imagem: a unidade inteira.
   - tabela com linha acertada: legenda + cabeçalho + linha (uma por linha acertada; linhas consecutivas da mesma tabela dividem o cabeçalho na saída de texto). Sem linha acertada: o cabeçalho (acerto no cabeçalho), senão a legenda, senão as notas.
   - `table_layout`: a linha de texto acertada, com a legenda.
4. **Corte** (`excerpt`): unidade > `UNIT_CAP` = 300 caracteres é cortada em torno do acerto, em limite de palavra, com `…`. Medida: frases de artigos têm 150-250 caracteres; 300 deixa as frases com números inteiras e custa cerca de 75 tokens.
5. **Ranking**: ordenação estável por número de **termos distintos** na unidade (para linha de tabela, contam também a legenda e o cabeçalho: `find A-4b 1996` põe a linha 1996 da Tabela A-4b antes das linhas 1996 das outras tabelas). Empate: ordem do documento.
6. **Tabelas largas**: mais de `WIDE_TABLE` = 6 colunas mostram só a coluna do rótulo da linha + as colunas acertadas (`(columns shown: 2 of 19)`); se o acerto está no rótulo da linha, a linha inteira (o agente quer o valor de alguma coluna). Em tabela larga o cabeçalho é encurtado (`short_header`): cada célula guarda a menor cauda de segmentos ` / ` única na tabela e com pelo menos 12 caracteres (`Mean household income of quintiles / Lowest quintile` e `Shares of household income quintiles / Lowest quintile` continuam distintos; `Gini index of income inequality` fica sozinho). A legenda no título do acerto é cortada antes do primeiro ` (` (a nota entre parênteses do Census) e limitada a 110 caracteres; pontilhado de rótulo (`1996 . . . .`) sai na exibição (o JSON mantém o texto original).
7. **Tabela contínua sem cabeçalho repetido** (arborização, Tabela 1, p. 5-6): a conversão emite a tabela da p. 6 com a primeira linha de dados como "cabeçalho" (achado 027). A busca reconhece a continuação (`continues`: página seguinte, sem legenda, mesmo número de colunas, e o "cabeçalho" tem dígitos onde o cabeçalho anterior não tem) e usa legenda e cabeçalho da tabela anterior, buscando também aquela primeira linha. Heurística conservadora: um cabeçalho de palavras é uma tabela nova.
8. **Saída**: `p.N · <legenda da tabela ou caminho da seção>` e a unidade (`> frase` ou tabela GFM pequena). Marcas `[footnote]`, `[caption]`, `[heading]`, `[code]`, `[figure text]` só nos tipos não óbvios. Rodapé: `N hits (showing M, raise --max for more); read a page with: pdfsift arq.pdf --pages P` (P = página do primeiro acerto; no MCP, a chamada `pdf_to_markdown` com `"pages"`). Páginas sem camada de texto no intervalo viram uma linha `note:` (não podem acertar).
9. **Sem acertos**: exit 0 (não é erro; `grep` devolve 1, mas aqui 1 é erro de arquivo) com uma linha dizendo `no hits for "x" in N pages` e sugerindo ortografia, `pdfsift info` e `pdfsift toc`. Os códigos da decisão 0007 valem: 2 (`--pages` fora do documento, termo vazio), 3 (criptografado), 4 (documento todo sem texto; a saída é escrita antes). Nenhum código novo.
10. **JSON** (`find --json`, uma linha, `schema: 1`, `#/$defs/find`): `terms`, `total_hits`, `shown`, `hits[]` com `page`, `section[]`, `kind` (`paragraph|list|table|footnote|caption|heading|code|figure`), `text`, e para tabela `caption`, `header`, `row` inteiros (sem encurtar), mais `unsearched_pages`.

Constantes (todas em `src/find.rs`): `UNIT_CAP` 300, `WIDE_TABLE` 6 (tabelas do corpus têm 3-6 colunas; o Census A-4b tem 19), `CAPTION_CAP` 110, `HEADER_CELL_CAP` 60, `MIN_LABEL` 12, `CAPTION_MIN` 25, `PATH_CAP` 120, `DEFAULT_MAX` 10. Não são tolerâncias geométricas (a busca não mede coordenadas).

## 3. Exemplos reais

```text
$ pdfsift find census/p60-279.pdf A-4b 1996 --pages 40
p.40 · Table A-4b. Selected Measures of Household Income Dispersion: 1967 to 2022—Con.
| Year | Mean household income of quintiles / Lowest quintile | ... | Gini index of income inequality | ... |
| --- | ... |
| 1996 | 15,100 | ... | 0.455 | 0.464 | 0.389 | 0.093 | 0.179 | 0.266 |
1 hit (showing 1); read a page with: pdfsift census/p60-279.pdf --pages 40

$ pdfsift find census/p60-279.pdf 0.455 --pages 40
p.40 · Table A-4b. Selected Measures of Household Income Dispersion: 1967 to 2022—Con.
| Year | Summary measures / Gini index of income inequality |
| --- | --- |
| 1996 | 0.455 |
(columns shown: 2 of 19)

$ pdfsift find zenodo/19543243-electricity-policy-nigeria.pdf offtake
p.11 · 2.2 Barriers to the Policy
> 6. Offtake problems

$ pdfsift find zenodo/18880565-arborizacao-florestal.pdf dracaena
p.6 · Tabela 1 - Número de indivíduos, frequência relativa por espécie identificada e origem da espécie
| NOME CIENTÍFICO | NOME POPULAR | N° INDIVÍDUOS | FREQUÊNCIA | ORIGEM |
| --- | --- | --- | --- | --- |
| Dracaena spp. | Drassena | 6 | 0,26% | E |
```

(No primeiro exemplo as reticências substituem colunas por brevidade deste documento; a saída real imprime as 19.)

## 4. Validação no corpus gerado (`tests/find.rs`)

Todo título ATX do `source.md` de cada PDF de `tests/corpus/generated/*/out/` (sem o front matter, comentários HTML e blocos de código) é achado como acerto do tipo `heading`:

| Documento | chrome | libreoffice | libreoffice-tagged | pandoc-lualatex | pandoc-typst |
|---|---|---|---|---|---|
| hard-tables | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 |
| images | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 |
| kitchen-sink | 8/8 | 8/8 | - | 8/8 | 8/8 |
| loose-layout | 1/1 | - | - | - | - |
| rich-text | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 |
| right-intrusion | - | - | - | 7/7 | - |
| rotation (handmade) | 10/10 | | | | |
| tables-ii | 4/4 | 4/4 | 4/4 | 4/4 | 4/4 |
| tables-paged | 2/2 | - | - | - | - |
| two-columns | 6/6 | 6/6 | 6/6 | 6/6 | 6/6 |

Também em `kitchen-sink`, nos 4 produtores, `find "tipografia classica" "compilador moderno"` devolve as duas linhas da tabela da p. 2 sob um só cabeçalho (`Produtor | Motor | Páginas | Observação`). Casos de terceiros (`tests/find.rs`): Census (linha 1996 com cabeçalho, p. 40), Nigéria (item 6, p. 11, caminho `2.2 Barriers to the Policy`), arborização (linha Dracaena, p. 6, cabeçalho da p. 5), insensibilidade a caixa/acento/espaço, ranking e `--max`, determinismo e tamanho máximo da unidade no arXiv 2502.12447 (todo acerto não-tabela com no máximo 310 caracteres), saída 0 sem acertos e 2 fora do intervalo. `json_schema.rs` valida `find --json` (termo `e`, `--max 1000`) em todos os PDFs do corpus.

## 5. Medida contra o fluxo padrão

Script de medição (fora do repositório): para cada tarefa de `evals/agents/tasks.json`, 1-2 termos escolhidos por mim a partir da pergunta (sem tentativas posteriores); caracteres devolvidos por `pdfsift find arq termos...` (padrão `--max 10`), por `pdfsift arq | grep -i -n -F` (todos os termos, OU) e por `pdftotext arq - | grep -i -n -F`. "ok" = a resposta (valor, frase ou página) aparece na saída; para tarefas de "em que página", só `find` conta (a página está na linha `p.N ·`; nenhum `grep` mostra a página; `grep -n` dá número de linha). Para células de tabela, "ok" do `grep` significa que o valor está numa linha, **sem o cabeçalho da coluna** (o agente ainda precisa saber a que coluna ele pertence); em `find` o cabeçalho vem junto.

| Tarefa | Tipo | Termos | find (chars) | ok | pdfsift\|grep | ok | pdftotext\|grep | ok |
|---|---|---|---:|:-:|---:|:-:|---:|:-:|
| census-a4a-p90-2015 | table-cell | A-4a, 2015 | 2427 | sim | 9485 | sim | 6945 | sim |
| census-a4b-gini-1996 | table-cell | A-4b, 1996 | 4355 | sim | 4575 | sim | 5797 | não |
| census-heading-income-inequality | heading-page | INCOME INEQUALITY | 1738 | sim | 14337 | não | 10089 | não |
| census-nativity-second | prose | native-born | 2293 | sim | 2140 | sim | 2268 | sim |
| census-endnote-native | footnote | were native | 346 | sim | 633 | sim | 633 | sim |
| arbor-dypsis-decaryi | table-cell-multipage | Dypsis decaryi | 435 | sim | 62 | sim | 31 | não |
| arbor-dracaena-freq | table-cell-multipage | Dracaena | 423 | sim | 51 | sim | 20 | não |
| arbor-roystonea | table-cell-multipage | Roystonea | 438 | sim | 65 | sim | 24 | não |
| arbor-heading-conclusoes | heading-page | CONCLUSOES | 201 | sim | 0 | não | 0 | não |
| arbor-footnote-doi | footnote | zenodo | 162 | não | 0 | não | 18615 | sim |
| elec-barrier-6 | list-item | Offtake | 231 | sim | 28 | sim | 272 | sim |
| elec-objective-3 | list-item | achievements | 747 | sim | 1763 | sim | 4252 | sim |
| elec-heading-barriers | heading-page | Barriers to the Policy | 219 | sim | 33 | não | 272 | não |
| manut-heading-33 | heading-page | Inovacao tecnologica | 2814 | não | 0 | não | 0 | não |
| fw9-cert-item-3 | list-item | U.S. citizen | 476 | sim | 135 | sim | 136 | sim |
| f1040es-3rd-payment | table-cell | Sept. 15 | 370 | sim | 143 | sim | 103 | sim |
| f1040es-std-deduction | table-cell | blind | 677 | sim | 434 | sim | 532 | sim |
| slides-en-94pct | heading-association | 94% | 348 | sim | 167 | não | 155 | sim |
| slides-es-apoyo-2 | list-item | Apoyo psicosocial | 685 | não | 196 | não | 273 | não |
| slides-es-centros | heading-page | Centros comunitarios | 290 | sim | 26 | não | 192 | não |
| arxiv-meanflowse-wer | table-cell | MeanFlowSE | 2116 | não | 7508 | sim | 6544 | não |
| arxiv-dewey-third | list-item | prerequisites | 769 | não | 3061 | não | 2538 | não |
| arxiv-dcase-park | table-cell | Park | 795 | não | 767 | não | 1146 | não |
| arxiv-dcase-constraint | list-item | MACs | 220 | sim | 51 | sim | 1010 | sim |
| usgs-criterion-3 | list-item | criteri | 331 | não | 444 | não | 491 | não |
| gen-ks-step-3 | list-item | Comparar | 211 | sim | 41 | sim | 84 | não |
| gen-recife-july | table-cell | Recife | 446 | sim | 98 | sim | 57 | não |
| gen-margem-s2-2024 | table-merged | margem | 226 | não | 227 | não | 191 | não |
| gen-two-col-continuation | cross-column | Ordem de leitura | 769 | não | 1105 | não | 925 | não |

Resumo (29 tarefas):

| Fluxo | Caracteres no total | Mediana por tarefa | Resposta presente |
|---|---:|---:|---:|
| `pdfsift find` | 25.558 | 438 | 20/29 |
| `pdfsift arq \| grep -i -n` | 47.575 | 167 | 16/29 |
| `pdftotext arq - \| grep -i -n` | 63.595 | 273 | 11/29 |

Somando só as tarefas em que a saída tem a resposta: `find` 16.891 caracteres, `pdfsift|grep` 27.212, `pdftotext|grep` 34.921. Nas 9 tarefas em que os três acertam, `find` gastou menos que os dois outros em 3 (Census A-4a: 2.427 contra 9.485 e 6.945; nota de fim do Census; objetivo 3 da Nigéria), mais que os dois em 3 (W-9, 1040-ES prazo e dedução padrão: 370-677 contra 103-532) e ficou no meio em 3. Nas respostas de uma linha curta (Nigéria item 6: 231 contra 28) a linha de título e o rodapé custam cerca de 200 caracteres fixos. A mediana de `grep` é menor porque `grep` sem acerto (ou com 1 linha) custa quase nada, mas é justamente onde falha em precisão: 13 das 29 saídas de `pdfsift|grep` não têm a resposta.

Leitura honesta: a vantagem de `find` não está nas respostas curtas (um `grep` de uma linha é mais barato), mas (a) em tabelas, onde traz cabeçalho e página, (b) em perguntas de página e seção, onde o `grep` não tem como responder, (c) em termos com acento (`CONCLUSOES` contra `CONCLUSÕES`), e (d) em buscas amplas, onde o limite de 10 acertos de ~300 caracteres limita o custo (`grep` de `INCOME INEQUALITY` no Census: 14.337 caracteres; `find`: 1.738).

## 6. Falhas e limites

- **Rodapé repetido** (`arbor-footnote-doi`): o DOI do Zenodo é removido pela conversão como rodapé corrido (achado 050, "Não feito"); `find` concorda com a conversão e não o acha. `pdftotext | grep` acha, mas com 18.615 caracteres de saída (a linha se repete em todas as páginas).
- **Palavra-chave que não é a do título** (`manut-heading-33`, `arxiv-meanflowse-wer`, `usgs-criterion-3`, `arxiv-dewey-third`): a resposta fica fora dos 10 primeiros acertos ou numa unidade diferente da que o termo atinge. Em `manut-heading-33` há 18 acertos e o título `3.3 Inovação tecnológica aplicada...` (p. 9) não está entre os 10 primeiros. Um desempate "título antes" (empate por número de termos) resolveria, mas a especificação pede ordem do documento no empate; **sugestão para o coordenador**: título e legenda antes do resto no empate.
- **Cabeçalho de coluna como termo** (`arxiv-dcase-park`): `Park` acerta só o cabeçalho da Tabela I (devolvido inteiro) e uma frase; a linha `Device` exige o termo `Device`. Comportamento correto; o agente faz uma segunda busca.
- **Tabela com células mescladas** (`gen-margem-s2-2024`) e **continuação entre colunas** (`gen-two-col-continuation`): a palavra-chave (`margem`, `Ordem de leitura`) não está na unidade da resposta. Não são falhas da busca.
- **Tabela contínua**: a detecção por dígitos (item 7) não reconhece continuação cujo "cabeçalho" não tenha dígitos (tabela só de texto) nem cujas colunas diferem em número; nesses casos o cabeçalho mostrado é o da conversão.
- **Fim de frase**: a lista de abreviações é inglesa e portuguesa e curta; uma abreviação fora dela corta a frase (o acerto fica mais curto, nunca some). Textos sem pontuação (slides) saem como item inteiro.
- **Custo de CPU**: cada `find` converte o documento inteiro (o Census, 62 páginas, em build debug, leva alguns segundos). Um índice em cache não foi feito (sem estado entre execuções, por determinismo e simplicidade).

## 7. Próximos passos sugeridos

- Desempate título/legenda antes do resto (decisão do coordenador).
- Número de ocorrências do mesmo termo na mesma tabela (`12 rows match`) em vez de repetir 12 linhas, quando o agente só precisa saber onde está a tabela.
- `--context N` para trazer as N frases vizinhas quando a frase sozinha não basta.
