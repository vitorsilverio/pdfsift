# Achado 033: corpus de tabelas II (documento `tables-ii`) e a linha de base da 0.5.0

## Estado
- **Feito (0.5.0-e):** documento `tests/corpus/generated/tables-ii/` com 9 tabelas, gabarito no `source.md` (comentários `<!-- esperado: … -->` conforme as decisões 0006 e 0009), filtro `tabelas.lua` (classes `fios`, `sem-fios`, `abaixo`, `duas-colunas`, `larga`), `chrome.css`, `libreoffice-odt.py` e um gancho opcional no `gen-corpus.sh`; PDFs dos 5 produtores (0,74 MB); linha de base do pdfsift (commit 475a5b4, sem as microtarefas a–d) e do `pdftotext -layout`. `tests/figures.rs` lista os 5 PDFs novos (0 figuras); `cargo test` passa inteiro.
- **Não feito:** tabela larga cujo vão entre colunas coincide com a medianiz (como a Table 1 do ICASSP 2509.23299): nenhum produtor gerou esse caso (achado 7); legenda abaixo **sem** número; tabela sem legenda (o `hard-tables` já tem uma).
- **Próximo sugerido:** usar a tabela "Linha de base" como régua das microtarefas a (spans pelas tags), b (fios e colspan de cabeçalho), c (legendas) e d (intrusão pela coluna da direita: T6 e T7 do LibreOffice são casos reais).

Data: 2026-11-30. Arquivos: `tests/corpus/generated/tables-ii/out/*.pdf`. Ferramentas: pdfsift 475a5b4 (`dump --paths`, `dump --chars`, `blocks --words`, conversão com `--no-images`), PDFium chromium/8179, `pdftotext -layout` 4.00 (Xpdf), pandoc 3.14, LuaHBTeX 1.24 (MiKTeX), Typst 0.15.1, LibreOffice 7.2, HeadlessChrome 158. Atributos de tag (`/ColSpan`, `/RowSpan`, `/Scope`, `/Headers`) contados descomprimindo os streams com `zlib`, como no achado 006.

## O documento

A4. Parte 1 em coluna única, parte 2 (classe `duas-colunas`) em duas colunas.

| Tabela | O que exercita | Classes | Legenda |
|---|---|---|---|
| T1 | cabeçalho em 2 níveis (`Região` rowspan 2; 2 grupos de 2 colunas centrados) | `fios` | acima |
| T2 | cabeçalho em 2 níveis, grupos de 3 e 2 colunas | `sem-fios abaixo` | abaixo, "Tabela 2:" |
| T3 | corpo: rowspan 3 e 2 na 1ª coluna, rowspan 2 na 2ª, colspan 3 (`sem oferta em 2024`) | `fios` | acima |
| T4 | corpo: rowspan 2 na 1ª e na **última** coluna, colspan 2 (`a definir`) | `sem-fios abaixo` | abaixo, "Tabela 4:" |
| T5 | tabela simples; **isca depois**: parágrafo "Tabela 5 mostra que…" | – | acima |
| T6 | tabela simples; **isca antes**: parágrafo "Tabela 6 resume…" logo acima | `abaixo` | abaixo, "Tabela 6:" |
| T7 | tabela estreita dentro de uma coluna | (duas colunas) | acima |
| T8 | larga, cabeçalho em 2 níveis com 3+3 colunas (formato de artigo) | `larga` | acima |
| T9 | larga, 7 colunas, sem fio nenhum | `larga sem-fios abaixo` | abaixo, "Tabela 9:" |

Todas as tabelas têm legenda, para a numeração ser a mesma em todos os produtores (o Typst conta toda `figure` de tabela, mesmo sem legenda). As células com span de T1–T4 e T8 vêm de grid tables do pandoc.

### Como cada produtor foi levado a isso

- **LaTeX** (`tabelas.lua`): `fios` = booktabs do longtable; `sem-fios` = `\toprule`/`\midrule`/`\bottomrule` vazios num grupo (achado 006); `abaixo` = a legenda sai do longtable e vira `\captionof{table}{…}` depois dele (pacote `caption` no `header-includes`). Na parte de duas colunas, `\twocolumn` (página nova) e **as tabelas viram `table`/`table*` com um `tabular` montado pelo filtro** (`\multirow`, `\multicolumn`, `\cmidrule(lr)` sob os rótulos de grupo quando há fios), porque o longtable dá erro em modo de duas colunas ("longtable not in 1-column mode"). `table*` usa `[t]`, `\small` e `\tabcolsep` de 4 pt (sem isso a T9 passava da margem direita).
- **Typst** (`tabelas.lua`): a div vira `#block[…]`, então as regras ficam locais: `fios` = `set table(stroke: 0.5pt)` (grade completa), `sem-fios` = `set table.hline(stroke: none)`, `abaixo` = `show figure.where(kind: table): set figure.caption(position: bottom)`. `duas-colunas` = `#set page(columns: 2)` **fora** do bloco (dentro dá erro: `set page` não é permitido em contêiner); `larga` = `#place(top + center, scope: "parent", float: true)[…]`.
- **Chrome** (`chrome.css`, sem filtro; o pandoc mantém as divs com as classes): `fios` = bordas em todas as células; `sem-fios` = nenhuma; `abaixo` = `caption-side: bottom` e `caption::before { content: "Tabela " counter(tabela) ": " }`. O contador precisa de `counter-reset` no `body`: sem ele, cada div abriu um contador próprio e a T2 saiu "Tabela 1:". `duas-colunas` = `columns: 2` com `break-before: page`; `larga` = `column-span: all`.
- **LibreOffice:** o writer ODT do pandoc escreve os estilos de célula como estilos automáticos com `fo:border="none"` no `content.xml`, que um `reference.odt` não sobrepõe. Por isso o `tabelas.lua` escreve marcadores (`<!--fios-->`, `<!--abaixo-->`) e `<text:section text:style-name="SecaoDuasColunas">` como OpenDocument cru, e o `libreoffice-odt.py`, que o `gen-corpus.sh` roda sobre o `.odt` quando o arquivo existe, aplica: bordas de 0,5 pt; legenda movida para depois da tabela com o prefixo literal "Tabela N: " (um campo `text:sequence` seria renumerado pelo LibreOffice contando só as legendas numeradas); estilo da seção de 2 colunas; e **as células cobertas que o pandoc omite**, com o alinhamento de cada célula refeito pela coluna da grade. A tabela larga fica entre duas seções de 2 colunas (fecha a seção, tabela, abre outra).
- **Bug do pandoc 3.14 corrigido no pós-processamento** (achado 006): o estilo de parágrafo de cada célula é dado pela **posição na linha**, não pela coluna. Na T3, `40` e `388` (linha depois do rowspan de `Centro` e `Direito`) recebiam o estilo da 1ª e da 2ª coluna (esquerda), e na T1 o `2010` da 2ª linha de cabeçalho recebia o de `Região`. O script lê o alinhamento de cada coluna de uma linha de corpo sem spans e cria estilos `TabII_*` por alinhamento.
- O gancho no `gen-corpus.sh` só age quando `libreoffice-odt.py` existe. Verificação: `hard-tables` regenerado numa cópia temporária dá o mesmo `dump --paths` nos 5 produtores, exceto o documento (caminho) e, no Chrome, a data do cabeçalho e a URL do rodapé (y ≈ 17 e ≈ 820), que mudam a cada geração.

## Resumo: o que cada produtor desenha

| | LaTeX | Typst | LibreOffice | LibreOffice tagged | Chrome |
|---|---|---|---|---|---|
| Páginas | 4 | 6 | 4 | 4 | 6 |
| Fios em T1, T3 (`fios`) | booktabs: 3 réguas, nenhuma vertical | grade completa (T1: 8 H + 6 V; a régua entre as linhas de cabeçalho só existe de x = 175,8 em diante, sob os grupos) | grade completa (16 H + 14 V na p. 1) | igual | grade completa, segmentos por célula (p. 1: 39 H + 40 V) |
| Fios em T5, T6, T7 (padrão) | booktabs | 1 régua sob o cabeçalho | **nenhum** | nenhum | réguas horizontais do CSS do pandoc |
| Fios em T8 | booktabs + 2 `\cmidrule` sob os grupos (5 réguas) | 1 régua sob o cabeçalho | nenhum | nenhum | réguas do CSS |
| Fios em T2, T4, T9 (`sem-fios`) | nenhum | nenhum | nenhum | nenhum | nenhum |
| Legenda acima | "Tabela N:" centrada | "Tabela N:" centrada | sem número, itálico, à esquerda | igual | sem número, centrada |
| Legenda abaixo | "Tabela N:" (`\captionof`/`\caption`) | "Tabela N:" | "Tabela N:" literal, itálico | igual | "Tabela N:" (CSS `::before`) |
| Tags de tabela | – | `Table > THead/TBody > TR > TH/TD`, `Caption` filho de `Table` | – | `Table > TR > TH/TD`, `Caption` **irmão** (antes ou depois, conforme a posição) | `Table > TR > TH/TD`, `Caption` filho |
| `/ColSpan`, `/RowSpan` | – | só nos 16 spans (ColSpan 2 ×4, 3 ×4; RowSpan 2 ×7, 3 ×1) | – | idem, exatos | em todas as células (1 ×231) mais os 16 spans |
| `TH` / `TD` | – | 50 / 189 | – | 50 / 189 | 50 / 189 |
| `/Scope`, `/Headers` | – | 50, 239 | 0, 0 | – | 50, 189 |
| Tabelas largas | `table*` no alto da p. 4 (T8 e T9 juntas), texto embaixo | T8 no alto da p. 4 (**antes** do título da seção), T9 no alto da p. 5 | entre seções de 2 colunas (p. 3) | igual | `column-span: all`, T8 p. 4, T9 p. 5 |

Os 16 spans do gabarito (T1: 1 rowspan + 2 colspan; T2: 1 + 2; T3: 3 rowspans + 1 colspan; T4: 2 + 1; T8: 1 + 2) aparecem **exatamente** nos três produtores com tags, e o número de células físicas (239 = 50 `TH` + 189 `TD`) bate nos três: não há célula vazia neste documento.

## Linha de base

pdfsift 475a5b4 (antes das microtarefas a–d). **Células** = células do gabarito achatado iguais na tabela pipe que o pdfsift emitiu (0 quando sai bloco de layout). **Linhas** = linhas físicas da tabela (o texto impresso em cada linha, sem os valores repetidos pelas mesclas) cujo texto aparece inteiro e em ordem numa linha da saída. Scripts descartáveis, fora do repositório.

### pdfsift

| Tabela | LaTeX | Typst | LibreOffice (= tagged) | Chrome | depois de 0.5.0-a+b+c+d: células, LaTeX / Typst / LibreOffice / LO tagged / Chrome |
|---|---|---|---|---|---|
| T1 2 níveis, fios (30 cél.) | layout, 0; linhas 7/7 | layout, 0; 7/7 | layout, 0; 7/7 | layout, 0; 7/7 | 30 / 30 / 30 / 30 / 30 |
| T2 2 níveis, sem fios (30) | layout, 0; 6/6 | layout, 0; 6/6 | layout, 0; 6/6 | layout, 0; 6/6 | 28 / 30 / 28 / 30 / 30 |
| T3 spans no corpo, fios (35) | layout, 0; 6/7 (rowspans centrados em linha própria) | layout, 0; 7/7 | **grade errada**, 25: `Enfermagem Pedagogia` e `Noite sem oferta em 2024` numa célula só; rowspans vazios | layout, 0; 6/7 | 0 / **35** / 20 / **35** / **35** |
| T4 spans no corpo, sem fios (25) | layout, 0; 4/5 | **grade com buracos**, 22: células cobertas vazias (`\| \| Digitalização \| 17/02 \| 28/03 \| \|`) | grade com buracos, 22 | layout, 0; 4/5 | 0 / **25** / 22 / **25** / **25** |
| T5 simples (15) | **layout**, 0; 5/5 | grade 15 | grade 15 | grade 15 | 0 / 15 / 15 / 15 / 15 |
| T6 simples, isca antes (15) | **layout**, 0; 5/5 | grade 15 | **espalhada** na faixa de 2 colunas abaixo: `Região`, `Sudeste Sul Nordeste Norte` em parágrafos, `Prazo mínimo` e seus números colados a um parágrafo da coluna direita; 0, 2/5 | grade 15 | 0 / 15 / 0 / 0 / 15 |
| T7 estreita numa coluna (15) | grade 15 | grade 15 | **misturada ao texto** da outra coluna num bloco de layout (a tabela atravessa a quebra de coluna); 0 | grade 15 | 15 / 15 / 0 / 0 / 15 |
| T8 larga, 2 níveis (35) | layout, 0; 6/6 | grade 29: cabeçalho em 2 linhas, rótulos de grupo em colunas próprias (`\| Método \| \| Ruído leve \| \| \|…`) | grade 29, idem | layout, 0; 6/6 | 35 / 35 / 0 / 35 / 35 |
| T9 larga, sem fios (42) | layout, 0; 6/6 | layout (`Popula-⏎ção 2010` quebra no cabeçalho), 0; 5/6 | grade 38: cabeçalho de 2 linhas em 2 linhas da tabela | grade **42/42** | 0 / 0 / 3 / **42** / 42 |

A última coluna (branch `agent/tabela-tags`, main com 0.5.0-b, c, d e e mais a 0.5.0-a, achado 029) conta as células do gabarito **na mesma linha e coluna** da tabela pipe que mais acerta (0 sem tabela pipe). É mais estrita que a contagem da linha de base para grades com uma linha a mais: o LibreOffice sem tags T9 (cabeçalho em 2 linhas) dá 3 por ela, 38 pela de cima. Com tags, as mesclas de corpo (T3, T4) e os cabeçalhos de 2 níveis saem certos em Chrome, Typst e LibreOffice tagged; o que falta nesses três é a T9 do Typst (layout: `Popula-⏎ção` quebra o cabeçalho, sem mescla, e a decisão 0009 só deixa as tags trocarem um layout que vem de mescla) e as T6/T7 do LibreOffice tagged (a faixa de duas colunas, achado 6: uma palavra do texto entra no candidato). A T2 de LaTeX e LibreOffice sem tags (28) põe `Matrículas` só sobre a coluna do meio do grupo de 3.

Legendas (pdfsift 475a5b4 não liga legenda a tabela; a legenda sai como parágrafo onde estiver na ordem de leitura):
- Acima: parágrafo logo antes da tabela, exceto **LaTeX T8**, cuja legenda (no alto da p. 4, sobre a `table*`) sai **no fim do documento**, e **Chrome T3**, cuja legenda fica no fim da p. 1 e a tabela na p. 2.
- Abaixo: parágrafo logo depois da tabela, em todos os produtores (a decisão 0009 quer antes). **Chrome T6**: a tabela fica no fim da p. 2 e a legenda sozinha no alto da p. 3.
- Iscas: "Tabela 5 mostra…" e "Tabela 6 resume…" saem como parágrafos comuns nos 5 PDFs. A isca da T6 fica imediatamente acima da tabela em LaTeX, LibreOffice e Chrome; no Typst a quebra de página cai entre a isca (fim da p. 2) e a T6 (p. 3).

### pdftotext -layout (linhas físicas inteiras)

| Tabela | LaTeX | Typst | LibreOffice | Chrome |
|---|---|---|---|---|
| T1 | 2/7 | 7/7 | 2/7 | 2/7 |
| T2 | 1/6 | 6/6 | 2/6 | 6/6 |
| T3 | 4/7 | 7/7 | 4/7 | 1/7 |
| T4 | 2/5 | 5/5 | 5/5 | 5/5 |
| T5 | 5/5 | 5/5 | 5/5 | 5/5 |
| T6 | 5/5 | 5/5 | 5/5 | 3/5 |
| T7 | 5/5 | 5/5 | 5/5 | 5/5 |
| T8 | 6/6 | 6/6 | 2/6 | 2/6 |
| T9 | 6/6 | 0/6 | 0/6 | 3/6 |

O `pdftotext -layout` desalinha a 1ª coluna de tabelas com cabeçalho de 2 linhas: na T1 do LaTeX, `Norte` fica na linha de `2010 2022`, e os números de `Norte` duas linhas abaixo (todas as linhas deslocadas). No LibreOffice e no Typst, a T9 (ao lado de texto de 2 colunas) sai intercalada com o texto. O pdfsift preserva todas as linhas físicas onde emite layout, mas não constrói nenhuma grade com cabeçalho de 2 níveis.

## Achados

### 1. Os três produtores com tags dão os spans exatos; o LaTeX e o LibreOffice sem tags não dão nenhum sinal além de fios
Contagem nos streams: Typst e LibreOffice tagged escrevem `/ColSpan`/`/RowSpan` só nas 16 células mescladas; o Chrome escreve nas 239 células (231 com valor 1). Nenhuma célula vazia, então a posição do `TD` mais a soma dos `ColSpan` anteriores dá a coluna, **desde que** os rowspans de cima também sejam somados (a `TR` de `Noite` na T3 tem 3 `TD`). **Consequência (microtarefa a):** com tags, T1–T4 e T8 são reconstruíveis nos 3 produtores; a régua é 30+30+35+25+35 células por produtor.

### 2. Fios: o Typst `fios` e o LibreOffice com bordas dão grades completas; a régua entre as linhas de um cabeçalho de 2 níveis mostra os grupos
- Typst T1: as verticais em x = 89,5 / 176,0 / 308,7 / 441,4 cobrem as duas linhas do cabeçalho (h = 136,2), e as de 245,2 e 377,9 começam só na 2ª linha (y = 247,1, h = 116,9): são as fronteiras **dentro** dos grupos. A horizontal entre as linhas do cabeçalho (y = 247,3) vai de 175,8 a 442,7, ou seja, não passa sob `Região` (rowspan).
- LaTeX T8: os dois `\cmidrule(lr)` (y = 104,9, h = 0,6) vão de 273,3 a 337,0 e de 346,4 a 406,1: dão a extensão de cada grupo, encurtados nas pontas pelo `(lr)`. As réguas booktabs têm 1,6 / 1,0 / 1,6 pt.
- **Consequência (microtarefa b):** onde há fios, o colspan de cabeçalho e os spans do corpo saem da forma dos segmentos (como os do Chrome no achado 006). T2, T4 e T9 não têm fio em produtor nenhum: só a geometria do texto (T2: rótulos centrados sobre 3 e 2 colunas).

### 3. Cabeçalho em 2 níveis: hoje nenhum produtor sai em grade correta
Sem tags/fios usados, o pdfsift dá layout (LaTeX, Chrome) ou uma grade com a linha de grupos como linha própria e os rótulos de grupo numa só das colunas do grupo (Typst e LibreOffice, T8). O gabarito pede `Ruído leve / P`. A posição dos rótulos é centrada em todos os produtores (`:---:` nas colunas de dados), inclusive no LibreOffice depois da correção de alinhamento.

### 4. Mesclas no corpo: duas saídas hoje mentem
- **LibreOffice T3**: grade com `Enfermagem Pedagogia` numa célula e `Noite sem oferta em 2024` noutra, ou seja, duas linhas lógicas fundidas em uma. É pior que o bloco de layout (decisão 0009).
- **Typst e LibreOffice T4**: grade com as células cobertas **vazias** (`Equipe A` só na linha 1). Pela decisão 0006, o valor deve ser repetido; vazio sugere "sem responsável".
- No LaTeX e no Chrome, o texto do rowspan é centrado verticalmente numa baseline própria (achado 006, achado 7), o que tira 1 linha física de T3 e T4 da conta.

### 5. Legendas: os sinais que existem
- Número: LaTeX e Typst sempre "Tabela N:"; LibreOffice e Chrome só nas legendas abaixo (que este documento numerou de propósito). As iscas começam com "Tabela N" **sem dois-pontos** e são parágrafos justificados de várias linhas.
- Estilo: LibreOffice itálico à esquerda, Chrome centrado, LaTeX/Typst centrado; tagged: `Caption` (Typst e Chrome dentro de `Table`; LibreOffice irmão, depois da tabela quando ela é a de baixo).
- Página: a legenda acima pode ficar na página anterior à tabela (Chrome T3), e a de baixo na página seguinte (Chrome T6). Floats invertem a ordem: no Typst a T8 (com legenda) vem antes do título da seção que a cita; no LaTeX a legenda da T8 vai para o fim da saída.

### 6. Tabela junto de uma faixa de 2 colunas no LibreOffice: a coluna da direita engole a tabela
- **T6** (LibreOffice): a tabela sem fios, de largura total, fica logo acima da seção de 2 colunas (p. 2). A detecção de colunas põe a tabela dentro da faixa de 2 colunas (região `band 1` começando em y = 451,5, com a tabela em 462–520): `Prazo mínimo` (x = 303,6) e `Prazo máximo` (x = 462,3) caem na coluna da direita, e os números acabam colados no 2º parágrafo dessa coluna (`2 5 3 6 5 10 7 15 tabela. Sem fios…`).
- **T7** (LibreOffice): a tabela estreita quebra entre as colunas da p. 3, com o cabeçalho repetido no alto da coluna direita (`Sigla Grandeza Unidade` / `K temperatura kelvin`). A região do alto da página sai como **uma** coluna (x = 56,5, w = 482,0), e o bloco de layout mistura o texto da coluna esquerda, a tabela e o texto da direita.
- **Consequência (microtarefa d):** os dois são casos reais de "intrusão pela coluna da direita" num produtor comum; o T6 é o mais simples (tabela de 3 colunas acima de uma faixa de 2 colunas).

### 7. As tabelas largas atravessam a medianiz com tinta; nenhum produtor alinhou um vão da tabela com ela
Medido com `dump --chars` (medianiz pelas regiões de `blocks`): LaTeX 294,6–302,2; Typst 291,3–305,9; LibreOffice 290,5–304,9; Chrome 290,6–304,8. Em **todas** as linhas de corpo da T8 e da T9, nos 4 produtores, há tinta dentro dela: T8 a coluna `R` de `Ruído leve` (`0,84` em 297–313 no LaTeX, 295–312 no Typst, 294–314 no LibreOffice, 297–317 no Chrome); T9 a coluna `População 2022` (LaTeX `13.917` em 290–315, Typst 296–323), ou `População 2010/2022` no LibreOffice e no Chrome. Ou seja, o caso "vão da tabela coincide com a medianiz e não há fio" (ICASSP) **não foi produzido**; ajustar larguras para forçá-lo exigiria um ajuste por produtor. A microtarefa d pode criar um caso mínimo próprio (por exemplo, LaTeX com `\tabcolsep` escolhido).

## Limitações e não verificado
- O texto e as larguras determinam as quebras de página e de coluna citadas (isca da T6 no Typst, T7 do LibreOffice, legendas do Chrome). Depois de editar o `source.md`, conferir de novo com `pdfsift blocks`.
- A métrica "linhas" exige o texto inteiro de uma linha física numa linha da saída; células quebradas em 2 linhas (cabeçalho da T9 no Typst e no LibreOffice) contam como falha mesmo quando a leitura é possível.
- A árvore de tags por página do `dump` mostra 11 `Table` no Chrome: as tabelas com legenda numa página e corpo noutra (T3, T6) aparecem nas duas. O total no PDF é 9.
- A contagem de `/S /Table` no stream do LibreOffice tagged deu 248 por casamento espúrio da expressão (o `dump` mostra 9 tabelas); os demais números de atributos foram conferidos contra o gabarito.
