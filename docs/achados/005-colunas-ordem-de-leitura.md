# Achado 005: detecção de colunas e ordem de leitura

- **Data:** 2026-11-29
- **Fonte:** `tests/corpus/generated/two-columns/source.md` (A5, duas colunas) e `tests/corpus/generated/kitchen-sink/source.md` (coluna única, com tabela e listas). Verificação extra sobre `tests/corpus/generated/hard-tables/` (achado 006), que entrou no `main` durante este trabalho.
- **PDFs:** `two-columns/out/` (`pandoc-lualatex`, `pandoc-typst`, `libreoffice`, `libreoffice-tagged`, `chrome`) e `kitchen-sink/out/` (os 4 produtores).
- **Ferramenta:** `pdfsift blocks [--words]` (PDFium chromium/8179 via pdfium-render 0.9.6). Código novo em `src/layout/columns.rs`; a regra de linha justificada está em `src/layout/group.rs`. As medidas de faixas vieram de uma impressão de depuração temporária dos *stripes* (removida antes do commit). A comparação com o `source.md` foi feita por um script descartável: ele procura as três primeiras palavras de cada parágrafo e cada título, na ordem dos blocos. A mesma verificação está agora em `tests/layout_blocks.rs`.

Motivação: na "Validação posterior" do achado 004, o `lines()` juntava linhas das duas colunas no LaTeX (medianiz ≈ 0,8 em < `LINE_SPLIT_GAP` 0,9) e gerava blocos de 333 pt atravessando a página. O achado 003 já tinha mostrado que nenhum limiar fixo resolve isso: vãos de palavras justificadas chegam a 20–31 pt, e as medianizes medem 8–15 pt.

## Resumo

`two-columns`, antes → depois. "Largos" são blocos com mais de 175 pt (uma coluna A5 tem 160–165 pt). "Inversões" é o número de parágrafos ou títulos do `source.md` que aparecem fora de ordem na sequência de blocos.

| | LaTeX | Typst | LibreOffice | LibreOffice tagged | Chrome |
|---|---|---|---|---|---|
| Colunas detectadas por página | 2, 2, 2 | 2, 2, 2 | 2, 2, 2, 2, 1¹ | 2, 2, 2, 2, 1¹ | 2, 2, 2 |
| Blocos | 56 → 33 | 34 → 30 | 45 → 36 | 45 → 36 | 151 → 39 |
| Largos que atravessam a medianiz | 4 → **0** | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| Largos de largura total (legítimos) | 1 → 1 (título) | 3 → 3 (título, resumo²) | 0 | 0 | 5 → 5 (título, resumo, 3 rodapés) |
| Parágrafos/títulos achados no texto | 21/21 | 21/21 | 20/21³ | 20/21³ | 15/21 → 21/21 |
| Inversões de ordem | 3 → **0** | 3 → **0** | 3 → **0** | 3 → **0** | 2 → **0** |

¹ A 5ª página do LibreOffice tem uma linha só: não há como ver uma medianiz, e ela fica como uma região.
² O Typst põe o título `Resumo` em linha com o texto, e o resumo sai em 2 blocos (`Resumo` + `Este documento…` na 1ª linha, o resto depois). Isso já acontecia antes.
³ O título `Hifenização tipográfica` é hifenizado no LibreOffice (`tipo-` ⏎ `gráfica`). O script não o encontra, mas a ordem está certa. O teste automático compara títulos sem espaços e acha esse também.

`kitchen-sink`: a saída do `blocks` ficou **idêntica byte a byte**, fora as linhas novas `-- region` (71/52/50/62 blocos, uma região por página nos 4 produtores). A tabela de 4 colunas não virou colunas de página.

`hard-tables` (achado 006): nenhuma página foi dividida em colunas. Saída idêntica no LaTeX, no Typst e no Chrome. No LibreOffice (e no tagged), 113 → 104 blocos: o parágrafo-isca justificado (vãos de até 2,31 em, achado 006) era cortado em 10 pedaços e agora sai num bloco só. As células da tabela sem bordas que vem logo depois não mudaram.

## O algoritmo (etapa 4, `layout::columns`)

Roda sobre as **palavras**, antes do `lines()`, de modo que nenhuma linha atravessa uma medianiz.

1. **Linhas da página** (`rows`): palavras agrupadas por baseline na página inteira, sem cortar em x (tolerância `BASELINE_TOL`). Linhas com texto de um lado só são normais: Chrome e LibreOffice não alinham as baselines das duas colunas.
2. **Faixas** (`stripes`): varre as linhas de cima para baixo e mantém os intervalos de x vazios em todas as linhas até ali. Cada faixa estreita conforme as linhas entram e morre quando uma palavra a cruza. Todo intervalo livre de uma linha com pelo menos `MIN_GUTTER` de largura inicia uma faixa, a menos que já exista uma faixa viva exatamente igual a ele (ver o achado 3 abaixo). As faixas externas (margens) entram no cálculo, porque uma linha com texto só à esquerda não cruza a medianiz.
3. **Faixa consistente** (`consistent`): tem `MIN_ROWS` linhas com texto **de cada lado**. As linhas iniciais só com texto à esquerda, e mais de `MAX_LEADING` acima da primeira linha com texto à direita, saem da faixa e ficam para a banda de cima.
4. **Medianiz** (`gutters`): as colunas que a faixa separa têm de parecer prosa. Cada uma precisa ter pelo menos `MIN_COLUMN_WIDTH` de largura e mediana de preenchimento de pelo menos `MIN_FILL` (largura do texto da linha dividida pela largura da coluna). A coluna é limitada pelas **faixas vizinhas**: qualquer outra faixa vazia que cubra pelo menos `NEIGHBOR_OVERLAP` das linhas dela. Numa tabela, as colunas entre as faixas são estreitas, e a tabela é rejeitada.
5. **Fusão:** medianizes que se sobrepõem em x e em linhas são uma só (linhas unidas, x intersectado).
6. **Bandas e regiões** (`split`): as linhas cobertas pelo mesmo conjunto de medianizes formam uma banda, e uma banda com n medianizes tem n + 1 regiões-coluna. Cada palavra vai para a coluna pelo centro em x. **Ordem de leitura:** bandas de cima para baixo e, dentro de cada banda, colunas da esquerda para a direita. Depois, `lines_in` → `attach_path_markers` → `blocks` rodam **por região**, e os blocos são emitidos região por região.

A saída do `pdfsift blocks` anuncia cada região antes dos blocos dela:

```
-- region 1: band 1, column 1/2  x=42.1 y=136.0 w=164.6 h=419.6
[  2] x= 42.5 y=136.0 w= 56.3 h= 20.5  1 line  14.3pt bold
```

`Page` ganhou `regions: Vec<Region>` e `Block` ganhou `region: usize`.

## Tolerâncias

Todas em em do tamanho dominante da página (por caracteres).

| Constante | Valor | Motivo (medido) |
|---|---|---|
| `MIN_GUTTER` | 0,7 | medianizes (faixa vazia em todas as linhas da coluna): LaTeX **0,75–0,80**, Typst 1,12–1,16, LibreOffice 1,19–1,21, Chrome 1,42. Precisa ficar acima do vão marcador → texto (≤ 0,59, achado 004), que é vazio em todas as linhas de uma lista com recuo pendente. **Margem pequena no LaTeX (0,05 em).** |
| `MIN_ROWS` | 6 | rios ≥ 0,7 em duram no máximo 8 linhas de página (Chrome; ≈ 4 linhas de uma coluna, já que as colunas não alinham baselines). Colunas reais têm 20–55 linhas por página. |
| `MIN_COLUMN_WIDTH` | 10 | colunas do corpus: 13,3 em (LibreOffice, 12 pt) a 16,5 em (LaTeX). Um rio corta uma coluna de 16 em em metades de no máximo 7,5 em. |
| `MIN_FILL` | 0,5 | prosa justificada: 0,97–1,00. O menor valor foi **0,59** (LibreOffice p. 1: título de 28 pt em 4 linhas e resumo recuado nos dois lados, na coluna 1). |
| `NEIGHBOR_OVERLAP` | 0,5 | a tabela do kitchen-sink tem faixas em todas as suas linhas; uma tabela pequena dentro de uma coluna longa não a estreita. |
| `JUSTIFIED_RATIO` (group) | 1,5 | maior/menor vão de uma linha justificada: 1,00–1,01 nas ~50 linhas com vão > 0,9 em. Linhas que não são prosa e ocupam a região: 4,5 (título em linha do Typst), 41 (cabeçalho do Chrome), 66 (linha de tabela do LibreOffice). |
| `SENTENCE_GAP_RATIO` (group) | 3,0 | vão depois de `. ! ? :`. O LaTeX sem *French spacing* estica mais o espaço de fim de frase: `ções.` → `Sejam` mede 1,87 em contra 0,81 nos outros vãos (2,32×). |

## Achados

### 1. A medianiz real do LaTeX é menor que o `\columnsep`
- O `\columnsep` padrão é 10 pt. A faixa vazia em **todas** as linhas da coluna mede 7,5–8,0 pt (x = 206,7…214,4). Algumas linhas da coluna 1 passam da largura nominal da coluna (caixa *loose* do último glifo, hífen pendurado), e a faixa que vale é a interseção.
- **Consequência:** `MIN_GUTTER` tem de ficar abaixo de 0,75 em. Entre o vão de marcador de lista (0,59) e a medianiz do LaTeX (0,75) sobra pouca folga. Uma lista com marcador a mais de 0,7 em do texto e recuo pendente cria uma faixa consistente, mas ela é estreita e é rejeitada pela largura de coluna (o marcador fica numa "coluna" de 1 em).

### 2. A consistência vertical separa medianiz de vão justificado, mas os rios existem
- No Chrome, que justifica sem hifenizar, aparecem **rios** de 0,7–2,5 em que duram 3–8 linhas de página (ex.: p. 3, x = 140,0…150,8, 1,08 em, 7 linhas; x = 177,9…187,4, 8 linhas). Nenhum chegou a ter 6 linhas com texto dos dois lados, porque as baselines das duas colunas do Chrome não coincidem e cada linha de página tem texto de uma coluna só.
- Com baselines compartilhadas (LaTeX), um rio de 8 linhas passaria de `MIN_ROWS`. O que o barra então é a largura (as metades de uma coluna de 16 em têm ≤ 7,5 em < 10) e a vizinhança (a medianiz da página cobre o rio inteiro).
- **Consequência:** são três defesas independentes (linhas, largura, vizinhos). Rios em texto de **coluna única** larga não foram vistos (vãos ≤ 0,6 em no kitchen-sink, e rios de 0,30–0,39 em no hard-tables, achado 006, abaixo de `MIN_GUTTER`).

### 3. Uma faixa estreita viva não pode esconder uma faixa larga que começa
- Primeira versão: um intervalo livre só abria faixa nova se não tocasse nenhuma faixa viva. No Chrome p. 1 a medianiz **não foi achada**: as margens (x = 23…42,5 e 377…384) ficam vivas a página inteira, e o intervalo livre largo de uma linha só da coluna 2 (x < 217) tocava a faixa da margem esquerda e era descartado.
- **Correção:** todo intervalo livre abre faixa, a menos que exista uma faixa viva idêntica a ele. Faixas que estreitam para o mesmo intervalo são deduplicadas (fica a mais antiga), e no fim as medianizes sobrepostas são fundidas. Há um teto de 256 faixas vivas, para páginas patológicas.

### 4. Cortar as linhas iniciais "de um lado só" inverteu a ordem
- Segunda versão: as linhas do início da faixa com texto de um lado só iam para a banda de cima. No LibreOffice p. 1 e no Typst p. 3, a **primeira linha da coluna 2 está acima** da primeira baseline da coluna 1 (título de 28 pt; título de seção com espaço antes). Ela virava uma banda própria e era **lida antes da coluna 1**.
- Linhas só à esquerda podem subir sem mudar a ordem, porque são lidas primeiro de qualquer jeito. Linhas só à direita nunca podem subir.
- Terceira versão: subir as linhas só à esquerda partia o 1º parágrafo da coluna 1 quando as colunas têm baselines desencontradas (Chrome/LibreOffice, deslocamento < 1 linha). Ficou assim: sobem só as linhas à esquerda que estão **mais de `MAX_LEADING` acima** da primeira linha da coluna 2. É o caso da última linha curta de um resumo de largura total (Chrome: 3,8 em acima), que assim continua no bloco do resumo.

### 5. Tabelas: a guarda de vizinhos é a que segura, e precisa olhar todas as faixas
- As tabelas do kitchen-sink têm faixas consistentes com colunas de 4,7–23 em e preenchimento 0,29–1,00. Sozinhas, largura e preenchimento **não** rejeitam: no Chrome, a faixa entre `Páginas` e `Observação` tem 13,3 em / 1,00 à esquerda e 11,3 em / 0,76 à direita. O que rejeita são as faixas vizinhas, que deixam colunas de 4–5 em.
- Quando `MIN_ROWS` subiu de 5 para 6, a tabela do LibreOffice **foi dividida em colunas de página**: a faixa interna `Produtor | Motor` deixou de ser "consistente" (só 5 linhas de corpo) e parou de contar como vizinha. Agora qualquer faixa vazia conta como vizinha, consistente ou não.
- **Consequência:** a regra é conservadora com tabelas (fica uma região só, e a tabela vai para a etapa de tabela), e paga com um risco: uma lista longa com marcador a ≥ 0,7 em do texto, cobrindo metade de uma coluna, estreitaria a coluna e derrubaria a medianiz da página. A página voltaria a ser de coluna única. **Não observado.**

### 6. Linhas justificadas muito frouxas eram picotadas pelo `LINE_SPLIT_GAP`
- Com as colunas separadas, apareceu o defeito seguinte: linhas justificadas com vãos > 0,9 em viravam várias "linhas", uma por palavra, e cada pedaço virava um bloco **depois** do parágrafo (`O português usa o hífen em mui ⏎ tas ⏎ ções.` seguido dos blocos `palavras`, `compostas`, `e`, `locu`). Chrome: 151 blocos, quase todos fragmentos. Vãos medidos: até 3,7 em no Chrome (`responsabilidades … procedimentos`), 2,08 no LibreOffice, 1,04 no LaTeX e 1,08 no Typst.
- A justificação estica **todos** os vãos de uma linha por igual. Regra nova (`lines_in`): uma linha que ocupa a região inteira (as duas pontas a até `ALIGN_TOL` das bordas), tem outra linha do mesmo tamanho a até `MAX_LEADING` acima ou abaixo e tem vãos uniformes (`JUSTIFIED_RATIO`, com os vãos de fim de frase limitados por `SENTENCE_GAP_RATIO`) não é cortada.
- A condição do vizinho existe porque cabeçalhos e rodapés de largura total (`TABELAS … 2` no LaTeX, URL `… 1/3` no Chrome) têm um vão só, e portanto razão 1. Eles estão isolados, e as linhas de prosa não.
- **Consequência:** Chrome 151 → 39 blocos, e no hard-tables o parágrafo-isca do LibreOffice volta a ser um bloco só. A única linha ainda cortada no corpus de duas colunas é a do Typst `Resumo` + texto (título em linha, o que é certo).

### 7. O que ainda vai para a região errada
- **Cabeçalhos correntes que não cruzam a medianiz** (LaTeX p. 2–3: `PALAVRAS COMPOSTAS` à esquerda e `2` à direita) entram na banda das colunas: o título corrente fica no topo da coluna 1, e o número da página no topo da coluna 2. O mesmo aconteceria com um rodapé com partes nos dois lados. A etapa 5 (cabeçalhos e rodapés) remove os dois, e a ordem do resto não muda.
- Parágrafos que continuam de uma coluna para a outra (ou de uma página para a outra) saem como dois blocos. Juntá-los fica para depois da etapa 5, junto com a desifenização (achado 003).
- Um elemento de largura total no meio das colunas (figura, tabela larga) cria a ordem banda de cima (col. 1, col. 2) → elemento → banda de baixo (col. 1, col. 2). Isso foi testado só com dados sintéticos.

## Testes

- Unidade (`columns.rs`, dados sintéticos): coluna justificada com vãos de 3–5 em (não corta); duas colunas com medianiz de 0,75 em (corta); título e resumo de largura total acima de duas colunas (a última linha curta do resumo fica na banda dele); coluna 2 começando acima da coluna 1; baselines independentes; tabela de 4 colunas (não corta); tabela termo | definição com termos curtos (não corta, pelo preenchimento); lista com recuo pendente (não corta); 3 colunas; elemento de largura total entre duas seções; entrada inválida (NaN/∞) sem pânico e sem perder palavras; determinismo.
- Unidade (`group.rs`): linha justificada frouxa numa coluna não é cortada; cabeçalho corrente de largura total continua cortado; linha de tabela com vãos desiguais continua cortada; duas colunas a partir de caracteres: nenhuma linha ou bloco cruza a medianiz, e a coluna 1 vem antes.
- Integração (`tests/layout_blocks.rs`): `two_columns_reading_order` (páginas com 2 colunas por produtor; nenhum bloco de região-coluna mais largo que ela; os 21 parágrafos e títulos do `source.md` em ordem); `kitchen_sink_blocks` agora exige uma região por página; `every_corpus_pdf_keeps_blocks_inside_their_columns` percorre **todos** os documentos de `tests/corpus/generated/*/out/` (inclusive os que forem adicionados). Os testes pulam sem PDFium.

## Limitações e o que não foi verificado

- Só há PDFs A5 gerados, com colunas de largura igual. Faltam colunas de larguras diferentes, barras laterais estreitas (< 10 em, rejeitadas, e o texto volta a se intercalar), três colunas reais (só sintético), artigos reais em duas colunas (arXiv) e páginas giradas ou com CropBox deslocado.
- `MIN_FILL` só foi exercitado contra tabelas que já tinham vizinhos. A tabela de duas colunas com termos curtos só foi testada sinteticamente.
- A regra de linha justificada pode juntar uma linha de tabela de largura total, com uma palavra por célula e vãos iguais, que tenha vizinhas. A etapa de tabela trabalha sobre as palavras da linha (com x), então a informação não se perde. **Não observado.**
- O risco de lista longa (achado 5) e a folga de 0,05 em no LaTeX (achado 1) são as margens mais finas.

## Próximos passos sugeridos

1. Etapa 5 (cabeçalhos e rodapés) sobre `Page.regions`: as faixas do topo e do pé de página, inclusive quando caem dentro de uma banda de colunas (achado 7).
2. Adicionar ao corpus um PDF real em duas colunas (arXiv, licença compatível) e um layout com barra lateral, para medir `MIN_COLUMN_WIDTH` e `MIN_FILL` fora do A5.
3. Usar as tags (Typst, LibreOffice tagged, Chrome), quando houver, para confirmar a ordem de leitura e a continuação de parágrafos entre colunas (achado 003, item 5).
