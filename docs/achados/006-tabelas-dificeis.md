# Achado 006: tabelas difíceis e a regra das faixas vazias

- **Data:** 2026-11-29
- **Fonte:** `tests/corpus/generated/hard-tables/source.md` (A4, coluna única, seis tabelas: mínima de 2 colunas; células vazias e alinhamentos à direita/centro; células mescladas em grid table; tabela larga de 13 colunas; células com várias linhas; tabela sem bordas e sem legenda logo depois de um parágrafo justificado com palavras longas)
- **PDFs:** `tests/corpus/generated/hard-tables/out/` (`scripts/gen-corpus.sh`): `pandoc-lualatex`, `pandoc-typst`, `libreoffice`, `libreoffice-tagged`, `chrome`
- **Ferramentas:** `pdfsift dump [--paths] [--chars [--region]]` e `pdfsift blocks --words` (PDFium chromium/8179 via pdfium-render 0.9.6). As faixas vazias foram calculadas por scripts descartáveis em Python sobre a saída do `dump --chars` (não estão no repositório). Os atributos de tag (`/ColSpan`, `/RowSpan`, `/Scope`), que o `dump` não mostra, foram contados descomprimindo os streams dos PDFs com `zlib`.
- **Produtores:** pandoc 3.14; LuaHBTeX 1.24.0 (MiKTeX 25.12); Typst 0.15.1; LibreOffice 7.2; Chrome 158 (Skia/PDF m158).
- **Gabarito das fronteiras:** T1 = 1, T2 = 5, T3 = 4, T4 = 12, T5 = 3, T6 = 2. Total: 27 fronteiras de coluna por produtor.

## Resumo por produtor

| | LaTeX | Typst | LibreOffice | LibreOffice tagged | Chrome |
|---|---|---|---|---|---|
| Páginas | 3 | 3 | 3 (a 3ª tem 1 linha) | 3 | 3 |
| Corpo | LM Roman 10pt | Libertinus 11pt | Times New Roman 12pt | igual | Times New Roman 12pt |
| Mescladas (colspan/rowspan) | sim (`\multicolumn`/`\multirow`) | sim (`table.cell`) | sim, com um bug de alinhamento do pandoc (achado 4) | igual | sim (`colspan`/`rowspan`) |
| Texto da célula com rowspan | **centrado na vertical**, numa baseline própria entre as linhas | no topo, na baseline da 1ª linha | no topo | igual | **centrado na vertical** |
| Células da mesma linha com texto quebrado | baselines alinhadas (topo) | alinhadas (topo) | alinhadas (topo) | igual | **centradas na vertical**: baselines deslocadas em meia linha |
| Fios (paths) | booktabs: 3 réguas por tabela, nenhuma na T6 | 1 régua sob o cabeçalho, nenhuma na T6 | **nenhum** | nenhum | réguas **partidas por coluna da grade** (fronteiras exatas), nenhuma na T6 |
| Legenda | acima, "Tabela N:" | acima, "Tabela N:" | acima, sem número, itálico | igual | acima, sem número, centrada |
| Tags de tabela | — | `Table > THead/TBody > TR > TH/TD` | — | `Table > TR > TH/TD` | `Table > TR > TH/TD` |
| `/ColSpan`, `/RowSpan` | — | só nas 5 células mescladas (3 + 2) | — | só nas 5 células mescladas | em **todas** as células (1 ou 2) |
| Células vazias na árvore | — | `TD` vazio (171 TD no PDF) | — | `TD` vazio (171) | **omitidas** (160 TD) |
| Tabela quebrada entre páginas | T3 (p1→p2), cabeçalho repetido | não | não | não | T5 (p2→p3), cabeçalho repetido |
| Maior vão entre palavras no parágrafo-isca | 0,41 em | 0,65 em | **2,31 em** | igual | **2,60 em** |

Recuperação das fronteiras de coluna pelas faixas vazias (achado 5). Nenhuma regra marcou fronteira espúria nos parágrafos-isca com 3 ou mais linhas, exceto onde está indicado.

| Regra | LaTeX | Typst | LibreOffice | Chrome |
|---|---|---|---|---|
| A: regra do achado 002, literal | 19/27 | 19/27 | 19/27 | 17/27 |
| B: alinhamento testado por coluna | 27/27 | 26/27 | 26/27, **+1 espúria** | 26/27 |
| B em janelas de 2–4 linhas de parágrafo (FP) | 1 de 20 | 0 de 22 | 5 de 23 | **10 de 25** |
| C: B + ≥ 3 linhas com tinta dos dois lados + rejeitar "só margens" | 23/27 | 26/27 | 26/27 | 23/27 |
| C em janelas de parágrafo (FP) | 0 de 20 | 0 de 22 | 0 de 23 | 0 de 25 |

## Achados

### 1. Como o documento foi gerado, e o que cada produtor realmente fez
- O `source.md` usa pipe tables (T1, T2, T4, T5, T6) e uma grid table com `colspan`/`rowspan` (T3). No pandoc 3.14, **todos os writers usados preservam as mesclas**: LaTeX (`\multirow{2}{=}`, `\multicolumn{2}`), Typst (`table.cell(rowspan: 2)`, `colspan: 2`), ODT (`table:number-rows-spanned`, `table:number-columns-spanned`) e HTML (`rowspan`/`colspan`). Não foi preciso HTML cru para o Chrome nem um `.odt` feito à mão para o LibreOffice.
- A T6 fica sem bordas em todos os produtores. No LaTeX, um bloco `{=latex}` esvazia `\toprule`/`\midrule`/`\bottomrule` dentro de um grupo. A definição precisa ser `\renewcommand{\toprule}{}`, **sem** argumento opcional: com `[1][]` a macro deixa de ser expansível e o `\noalign{}` que o pandoc escreve depois dá "Misplaced \noalign". No Typst, um `{=typst}` com `#set table.hline(stroke: none)`, que vale até o fim do documento (a T6 é a última tabela). No Chrome, `table:last-of-type` no `chrome.css`. No LibreOffice não há bordas de qualquer jeito.
- **Chrome e o CSS do pandoc:** com `--css`, o pandoc deixa de incluir o CSS padrão do documento (corpo de 36 em, réguas de tabela). O `chrome.yaml` põe `document-css: true` para mantê-lo. Esse CSS faz as tabelas `display: block; overflow-x: auto`: a T4 passava da largura do corpo e o Chrome a imprimia **cortada**, com glifos de seta de barra de rolagem (`\u{edd9} \u{edda}`, 6,8pt) e as colunas `Dez`/`Nov` truncadas no PDF. O `chrome.css` volta as tabelas a `display: table`.
- No corpo de 36 em, o Chrome quebra células que nos outros cabem numa linha (`Centro-⏎Oeste`, `São ⏎ Paulo`, `Mato Grosso do ⏎ Sul`). Ficou assim de propósito, porque é mais uma fonte de células com várias linhas.
- **Typst** quebra e hifeniza dentro das células: `con-⏎tratos`, `docu-⏎mento`, `exter-⏎nos`, e `15 ⏎ dias` na coluna Prazo, que é estreita.
- **LibreOffice:** hifenização desligada (padrão do `reference.odt` do pandoc). Por isso o parágrafo justificado tem vãos de até 2,31 em. O `libreoffice-reference.odt` só muda A4, margens de 2 cm, pt-BR e o "Text body" justificado. As células usam "Table Contents", cujo pai é "Standard", então não ficam justificadas.

### 2. A regra do achado 002 perde toda fronteira entre uma coluna alinhada à esquerda e uma alinhada à direita (ou centrada)
- A regra exige que a tinta **encostada** na faixa vazia esteja alinhada em pelo menos um dos lados: as bordas direitas à esquerda da faixa, ou as esquerdas à direita dela. Isso só vale se a coluna da esquerda for alinhada à direita ou a da direita for alinhada à esquerda.
- Entre `Estado` (esquerda) e `Soja` (direita), os dois lados encostados são irregulares: o fim de `Mato Grosso`/`Goiás` e o começo de `39.817`/`9.877`. Medidas da T2: LaTeX 238,57–273,82 (3,52 em), dispersão 62,36 / 8,85 pt. Typst 256,58–274,02, 62,53 / 9,10. LibreOffice 239,57–274,70, 68,35 / 10,30. Chrome 250,77–269,13, 61,65 / 10,33. A faixa tem 1,5–3,5 em, larga e limpa, e mesmo assim é rejeitada.
- A mesma coisa acontece com `Milho` (centrada) → `Feijão` (direita), com `Cidade` → `Jan` na T4, com `Responsável` → `Prazo` na T5 e com `Material` → `Quantidade` na T6. São **8 fronteiras perdidas de 27, nos 4 produtores**. Na tabela do kitchen-sink isso não apareceu porque a coluna numérica vinha antes de uma coluna alinhada à esquerda.
- Os números não são de largura fixa o bastante para salvar o lado irregular: em `39.817` / `9.877` / `2.731` a borda esquerda varia 8,9–10,3 pt. Com dígitos todos do mesmo tamanho (T4, `26,1`), a borda esquerda varia só 0,3–2,6 pt por causa do cabeçalho (`Jan` ≠ `26,1`).
- **Consequência:** o alinhamento tem de ser testado **por coluna** (entre duas faixas candidatas), olhando as bordas esquerdas, as direitas e os centros da tinta de cada linha **dentro** da coluna, e não só a borda encostada na faixa. É a variante B: ela recupera essas 8 fronteiras em todos os produtores, e também classifica o alinhamento sem erro. T2 sai `L L R C R L` nos 4 produtores (centro da `Milho` com dispersão 0,00–0,02 pt). Prazo e Quantidade saem `R`, e as colunas de mês da T4 saem `R`.
- Quando todas as células da coluna têm a mesma largura (meses da T4 com `26,1` e cabeçalho de largura parecida), esquerda, direita e centro passam juntos (`LRC`). Nesse caso é preciso desempatar: número → direita.

### 3. Testar o alinhamento por coluna sozinho cria colunas falsas em texto justificado; duas restrições resolvem
- Num parágrafo justificado, qualquer "rio" (um vão que se alinha por acaso em poucas linhas) divide o bloco em duas peças: a da esquerda alinhada na margem esquerda e a da direita alinhada na margem direita. A variante B aceita essa divisão.
- Em janelas de 2 a 4 linhas consecutivas de parágrafo (todas as linhas de largura total fora das tabelas), a variante B achou faixas em 1/20 janelas no LaTeX, 0/22 no Typst, 5/23 no LibreOffice e 10/25 no Chrome. No **parágrafo-isca do Chrome** apareceu uma faixa de 0,31 em (311,20–314,86) em **4 linhas seguidas** e outra de 1,08 em (422,42–435,42) em 3 linhas. A isca funcionou.
- A variante C acrescenta duas regras: (a) ≥ 3 linhas com tinta nas **duas colunas vizinhas** da faixa; (b) se o único alinhamento das duas colunas está nas bordas externas e essas bordas são as margens do bloco (coluna 0 só `L`, última coluna só `R`), a faixa é rejeitada. Com isso, os falsos positivos em parágrafos caem a **0 nos 4 produtores**, e a T6 continua certa (`Quantidade` é alinhada à direita numa borda interna).
- A largura não separa rio de coluna: os rios do LibreOffice e do Chrome têm 0,30–0,39 em, e as menores faixas reais do LibreOffice têm 0,35 em (`Feijão`→`Observação`, `Quantidade`→`Unidade`, as duas a 4,20 pt).
- **Custo da regra (a):** com poucas linhas de corpo, mesclas e rowspan centrado, a regra derruba tabelas inteiras. Na T3 do LaTeX, `Indicador` e `Margem` ficam em baselines próprias, `sem investimento` ocupa duas colunas, e só 2 linhas têm tinta dos dois lados da 1ª faixa. A remoção iterativa então cascateia e **as 4 fronteiras somem** (a variante B achava as 4). Na T5 do Chrome, o centramento vertical espalha as células por baselines diferentes e nenhuma faixa junta 3 linhas com tinta dos dois lados. O problema não está no limiar: o achado 7 mostra que a contagem precisa ser feita por **linha lógica da tabela**, e não por baseline.

### 4. Células mescladas: o texto que atravessa a fronteira apaga a faixa
- Uma célula com colspan, alinhada à direita, ocupa a largura das duas colunas. Se o texto for mais largo que a coluna da direita, ele cruza a fronteira, e a faixa vazia desaparece da união das linhas. Na fronteira 1º sem. 2023 | 2024 da T3:
  - Typst: `sem[265,7]` começa antes do fim de `1.240,5` (272,0) e a fronteira se perde;
  - Chrome: `sem[251,8]` contra 261,1, e a fronteira se perde;
  - LibreOffice: `sem[273,2]` começa 0,4 pt depois de 272,8, a faixa tem 0,40 pt e a fronteira se perde;
  - LaTeX: `sem[274,9]` contra 266,7, uma faixa de 0,82 em, e a fronteira é achada (a variante B acha as 4 fronteiras da T3 na página 1).
- Os cabeçalhos com colspan (`1º semestre`, `2º semestre`) herdam o alinhamento à direita da coluna e cabem na coluna da direita. Por isso não apagam a faixa, mas ficam só sobre a 2ª coluna do par, e a geometria sozinha não diz que eles abrangem duas colunas.
- **Bug do writer ODT do pandoc 3.14:** ele não escreve `<table:covered-table-cell/>` nas posições cobertas, e os estilos de parágrafo das células são atribuídos pela posição na linha. Numa linha depois de um rowspan, a 1ª célula recebe o estilo da coluna 1 (`Table_20_Contents`, esquerda) em vez do da coluna 2 (direita). No PDF do LibreOffice, `2023` (1º sem.) e `18,4` saem **alinhados à esquerda** em x=192,4, enquanto o resto da coluna termina em 272,8. Isso cria uma faixa **espúria** de 216,40–236,80 dentro da coluna, que a variante B aceita (a C rejeita, porque só 2 linhas têm tinta dos dois lados). O LibreOffice monta a grade certa mesmo sem as células cobertas. O bug é só de alinhamento.
- **Consequência:** a geometria detecta as colunas da grade que alguma linha deixa livres. Ela não reconstrói os spans: para isso, uma célula cuja tinta cobre a faixa de uma fronteira que as outras linhas respeitam é candidata a colspan. Os fios por coluna do Chrome e as tags dão a resposta exata (achados 6 e 8).

### 5. Células vazias e linhas de continuação: a regra 6 do achado 002 confunde as duas
- A T2 tem a 1ª célula vazia em 4 de 8 linhas (`Goiás`, `Mato Grosso do Sul`…). As faixas da 1ª coluna continuam aparecendo, porque bastam 3–4 linhas com tinta (cabeçalho + nomes de região), e a variante B as acha.
- A coluna `Observação`, vazia nas 5 primeiras linhas, só é aceita porque 3 linhas têm tinta nela (o cabeçalho e as 2 últimas). Com uma observação a menos, a regra (a) da variante C a perderia.
- A regra 6 do achado 002 ("linha sem tinta na 1ª coluna = continuação da anterior") **juntaria `Goiás 17.650 11.920 398` à linha de `Mato Grosso`**. No LaTeX e no LibreOffice, o passo vertical não ajuda: a linha de continuação da T5 e a nova linha com a 1ª célula vazia da T2 estão ambas a 11,95 pt (LaTeX) e a 13,80 pt (LibreOffice). No Typst e no Chrome há diferença: linha nova a 19,24 pt contra continuação a 14,39 pt (Typst), e 18,0 contra 13,5 pt (Chrome).
- **Hipótese não verificada:** uma linha é continuação só se tem tinta **apenas** em colunas cuja célula na linha anterior foi quebrada (texto que chega perto da borda direita da coluna, como `Coordenação de` a 4 pt de 471) e se fica vazia nas colunas numéricas. A linha `Goiás…` tem tinta nas colunas numéricas, então é linha nova.

### 6. Fios: só o Chrome dá as fronteiras exatas, e a T6 não tem nenhum em lugar nenhum
- **LaTeX:** 3 réguas booktabs por tabela (h = 1,6 / 1,0 / 1,6 pt), da largura da tabela, sem réguas verticais e sem `\cmidrule` sob os cabeçalhos com colspan. Na T3, que quebra de página, a página 2 repete topo e meio (`\endhead` do longtable) e tem a régua de baixo.
- **Typst:** 1 régua (h = 2,0) sob o cabeçalho. Na T3 ela fica sob as **duas** linhas de cabeçalho (y = 156,3).
- **LibreOffice:** nenhum path no documento.
- **Chrome:** as réguas vêm **partidas por coluna da grade**, e não por célula. Na T3, o topo (y = 159,8) tem segmentos em x = 81,8 / 192 / 267 / 342 / 417, inclusive sob os cabeçalhos com colspan. A régua entre as duas linhas de cabeçalho (y = 180,0, `border-top` dos `th` da 2ª linha) **só existe de 192 em diante**, ou seja, não passa sob `Indicador` (rowspan). Os segmentos dão as 4 fronteiras da T3, **inclusive a 267, que nenhuma regra de texto acha no Chrome**. Todas as fronteiras dos segmentos caem dentro das faixas da variante B (T1 152,2; T2 155,2 / 263,2 / 308,2 / 353,2 / 397,5; T4 132, 165, 198…; T5 124,5 / 386,2 / 471,8). Os paths das réguas trazem `mcid` (`Table mcid=0`), ou seja, são conteúdo da tabela e não artefato.
- **Consequência:** confirma o achado 002 (fios são confirmação) e acrescenta duas coisas. A forma dos segmentos do Chrome codifica a estrutura de spans. Uma tabela sem fios e sem tags (T6, em todos os produtores sem tags) depende 100% da geometria do texto.

### 7. Rowspan e células quebradas fora da baseline: agrupar por baseline não dá as linhas da tabela
- LaTeX (`\multirow`) e Chrome (`vertical-align: middle`) centram o texto da célula com rowspan **entre** as linhas que ela abrange. Exemplos: `Indicador` em base 707,20 entre 701,23 e 713,18 (LaTeX); `Margem` em 276,00 entre 267,00 e 285,00 (Chrome). Cada um vira uma "linha" própria com tinta só na 1ª coluna.
- No LaTeX, a T3 quebra de página **entre as duas linhas do rowspan**: `Margem` fica no fim da página 1 (771,98) e a 2ª linha (`18,4…`) vai para a página 2, sob o cabeçalho repetido.
- No Chrome, toda célula de uma linha com texto quebrado é centrada na vertical. Em `1 | Levantamento… (3 linhas) | Coordenação ⏎ de arquivo | 15 ⏎ dias`, as baselines são 755,25 / 762,00 / 768,75 / 775,50 / 782,25: o `1` está na linha do meio da descrição e `Coordenação`/`15` estão meia linha acima dela. São 5 baselines para 1 linha lógica.
- **Consequência:** antes de contar linhas e montar células, é preciso agrupar a tabela em **faixas horizontais** pela sobreposição vertical das caixas das células: uma linha lógica é um intervalo de y em que nenhuma célula começa ou termina. Separadores possíveis: um vão vertical que atravessa todas as colunas, uma régua horizontal, ou o par topo/fim de cada célula alinhado. Agrupar por baseline (correto para prosa, achado 002) falha aqui no LaTeX e no Chrome.

### 8. Tags: os três produtores tagged dão as mesclas exatas, mas cada um trata vazios e legendas de um jeito
- Contagem nos PDFs crus: 6 `Table`, 38 `TR` e 35 `TH` nos três, o que bate com o gabarito (6+8+7+6+5+6 linhas; 2+6+7+13+4+3 cabeçalhos). `/ColSpan 2` aparece 3 vezes e `/RowSpan 2` 2 vezes, exatamente as 5 células mescladas, no Typst e no LibreOffice tagged. O Chrome escreve `/ColSpan` e `/RowSpan` (1 ou 2) em **todas** as 195 células.
- **Células vazias:** Typst e LibreOffice tagged escrevem 171 `TD`, o gabarito com vazios incluídos. O Chrome escreve 160: as 11 células vazias da T2 **não existem** na árvore. A árvore por página que o `dump` mostra (via PDFium) também não mostra os `TD` vazios do Typst e do LibreOffice (as linhas da T2 aparecem com 6, 5, 4, 3, 5, 4, 4 e 6 células nos três). Por isso, a **posição de um `TD` na `TR` não é o índice da coluna**: é preciso somar os `ColSpan` e saber onde ficam os vazios, e isso a árvore por página não dá. A explicação (o PDFium omitir elementos sem conteúdo marcado na página) é inferência.
- **Outros atributos:** `/Scope /Column` nos 35 `TH` (Typst e Chrome; o LibreOffice não escreve nenhum) e `/Headers` (Typst 206, Chrome 160).
- **Legenda:** no Chrome, `Caption` é filho de `Table`. No LibreOffice tagged, é **irmão anterior** de `Table`. No Typst, é filho de `Table`, exceto na T5 (larguras relativas): lá o pandoc embrulha tudo em `Div > Caption` + `Div > Table`.
- **Tabela em duas páginas:** na árvore por página do Chrome, a T5 aparece nas páginas 2 e 3, cada uma com a `TR` de cabeçalho. Como o total de `TR` no PDF é 38, o cabeçalho repetido não cria elementos novos: o mesmo `TH` ganha conteúdo nas duas páginas. Isso também é inferência (o `dump` não mostra a identidade dos elementos).
- **Consequência:** com tags, os spans vêm de `/ColSpan`/`/RowSpan`. Hoje o `src/tags.rs` não lê atributos: é preciso ler com `FPDF_StructElement_GetAttributeCount`/`FPDF_StructElement_Attr_*` e reconstruir a grade com os vazios, ou cruzar com a geometria.

### 9. A isca do parágrafo justificado pega a etapa de linhas de hoje (achado 004), e não a regra de colunas
- Maior vão entre palavras por linha do parágrafo-isca: LaTeX ≤ 0,41 em, Typst ≤ 0,65 em, **LibreOffice 1,22 / 1,56 / 2,31 em** e **Chrome 2,60 / 2,48 / 1,09 / 1,52 em**. Os dois últimos não hifenizam (LibreOffice com a hifenização desligada no reference, e o Chrome headless sem dicionário).
- O `LINE_SPLIT_GAP` de 0,9 em do `src/layout` corta essas linhas, e o `pdfsift blocks` devolve **colunas de palavras** num documento de coluna única. No LibreOffice, a 1ª linha vira 5 blocos (`Responsabilidades`, `extraordinariamente`, `desproporcionais,`, `características`, `socioeconômicas,`). No Chrome, viram blocos de 3 linhas empilhando palavras de linhas diferentes (`extraordinariamente ⏎ inconstitucionalidades, ⏎ interdisciplinaridade`). É a margem pequena que o achado 004 apontou (0,60 → 0,90 → 1,00 em), agora com dados.
- A regra de faixas, aplicada ao parágrafo inteiro (5–7 linhas), não acha **nenhuma** faixa em nenhum produtor, com qualquer variante. Aplicada a parágrafo + tabela T6 juntos, também não acha nenhuma: o parágrafo cobre toda a largura. Assim, a tabela é **perdida**, mas não aparece coluna espúria.
- **Consequência:** (a) cortar linhas por um limiar fixo de vão é o elo fraco, e não a regra de colunas. O corte precisa ser decidido **depois** da detecção de faixas, a partir de faixas que persistem por várias linhas (o achado 004, adendo, já pedia isso para duas colunas). (b) A detecção de faixas tem de rodar em **regiões** que separem o parágrafo da tabela: mudança de passo vertical, de largura de linha (as linhas da T6 têm 136–350 pt, contra 454–482 pt do parágrafo) ou vão vertical. Rodar a regra num bloco que mistura os dois apaga a tabela.

### 10. Larguras de faixa medidas (fronteiras reais)
| | menor | típica | observação |
|---|---|---|---|
| LaTeX | 0,82 em (T3, `1.240,5` → `sem investimento`) | 1,19–1,54 em | `\tabcolsep` 6 pt |
| Typst | **0,57 em** (T5, `Etapa` → `Descrição`; `Responsável` → `Prazo`) | 0,9–1,6 em | colunas com largura relativa |
| LibreOffice | **0,35 em** (4,20 pt: T2 `Feijão` → `Observação`, T6 `Quantidade` → `Unidade`) | 0,8–2,9 em | número à direita seguido de texto à esquerda, como no achado 002 |
| Chrome | 1,00 em (12 pt, padding de 6 pt + 6 pt) | 1,0–3,2 em | |

Os rios dos parágrafos justificados do LibreOffice e do Chrome (0,30–0,39 em em 2–4 linhas) ficam **dentro** dessa faixa. Isso confirma que nenhuma largura mínima separa as duas coisas (achado 3).

## Bugs e limitações encontrados
- **pandoc 3.14, writer ODT:** não escreve `table:covered-table-cell` nas mesclas e atribui os estilos de alinhamento pela posição da célula na linha. Depois de um rowspan, a 1ª célula sai com o alinhamento da coluna 1 (achado 4). Vale um relato ao pandoc.
- **pandoc, HTML:** `--css` desliga o CSS padrão do documento (é preciso `document-css: true`), e esse CSS (`display: block; overflow-x: auto`) faz o Chrome imprimir tabelas largas **cortadas**, com setas de rolagem, perdendo texto do PDF.
- **LaTeX:** redefinir `\toprule` com argumento opcional dentro de um `longtable` quebra a compilação ("Misplaced \noalign").
- **`pdfsift dump`:** não mostra os atributos de tag (`ColSpan`, `RowSpan`, `Scope`), e a árvore por página não mostra elementos sem conteúdo (`TD` vazio). Foi preciso ler o PDF cru.
- **Medida de vão pela caixa loose:** no Times itálico, a caixa loose do `f` começa 2,08 pt antes da origem, e o vão `Resultado` → `financeiro` na legenda do LibreOffice dá 0,92 pt = **0,08 em**, abaixo do corte de 0,1 em do achado 002. O `src/layout` separa as duas palavras corretamente (o espaço real fecha a palavra, achado 004), mas uma medida só geométrica pela caixa loose as juntaria. Medir o vão até a **origem** do caractere seguinte dá 3,0 pt.

## Lacunas / não verificado
- As variantes B e C foram testadas só com as regiões das tabelas **delimitadas à mão** (intervalos de y por tabela). Achar essas regiões automaticamente é um problema separado (achado 9b).
- As janelas de falso positivo cobrem só os parágrafos deste documento, com linhas de largura total. Faltam kitchen-sink, two-columns e páginas em duas colunas, onde a faixa entre colunas de texto **é** uma faixa legítima que precisa ser classificada como layout e não como tabela.
- A hipótese de linha de continuação (achado 5) e o agrupamento em linhas lógicas por sobreposição vertical (achado 7) não foram implementados nem medidos.
- A leitura de que o PDFium omite elementos sem conteúdo na árvore por página, e de que o Chrome reaproveita o `TH` no cabeçalho repetido, é inferência.
- O Chrome põe data, hora e o caminho do HTML temporário no cabeçalho e no rodapé, então o PDF muda a cada geração (como nos outros documentos).

## Próximos passos sugeridos
1. Trocar o critério de alinhamento da regra de colunas pelo da variante C: alinhamento **por coluna** (esquerda, direita ou centro), ≥ 3 linhas com tinta nas duas colunas vizinhas e rejeição de "alinhado só nas margens do bloco". Contar as linhas por **linha lógica da tabela**, e não por baseline.
2. Agrupar as linhas lógicas da tabela por sobreposição vertical das células, para cobrir rowspan centrado (LaTeX, Chrome) e células centradas na vertical (Chrome).
3. Decidir os cortes de linha (`LINE_SPLIT_GAP`) só depois de detectar as faixas persistentes. O limiar fixo de 0,9 em quebra parágrafos justificados sem hifenização (LibreOffice, Chrome).
4. Ler `/ColSpan`, `/RowSpan` e `/Scope` em `src/tags.rs` e reconstruir a grade com as células vazias.
5. Usar os segmentos de régua do Chrome como fronteiras exatas e como pista de colspan.
6. Relatar ao pandoc o bug das células cobertas no ODT.
