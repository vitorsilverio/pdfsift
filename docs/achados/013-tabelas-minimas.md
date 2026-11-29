# Achado 013: tabelas mínimas na saída Markdown

## Estado
- **Feito:** `src/layout/table.rs` (puro) detecta tabelas por página e o `src/markdown.rs` as emite como tabela GFM (grade certa) ou como bloco cercado com o texto posto por x (grade incerta, como o `pdftotext -layout`). Testes unitários (7 em `table.rs`, 1 em `markdown.rs`) e de integração (`tests/tables.rs`, 4, pulam sem PDFium) passam; os testes antigos continuam passando.
- **Não feito:** tags `Table/TR/TD` e `/ColSpan`/`/RowSpan` (exigiriam mexer no `extract.rs`, fora do escopo desta rodada); réguas do Chrome/booktabs como confirmação (`Page` não guarda as réguas); juntar uma tabela partida entre páginas; legenda ligada à tabela.
- **Próximo sugerido:** ler os atributos de tabela no `tags.rs` e levar o `TD`/`TR` por char (como `struct_heading`), para reconstruir as mescladas nos PDFs com tags; juntar a continuação da tabela na página seguinte quando o cabeçalho se repete.

Data: 2026-11-29. Arquivos: `tests/corpus/generated/*/out/*.pdf` (14 PDFs, 5 produtores), `tests/corpus/third-party/**` (4 PDFs). Ferramentas: pdfsift (esta branch), PDFium chromium/8179, `pdftotext` 4.00 (Xpdf, `/mingw64/bin`). As medidas abaixo vieram de `eprintln!` temporários no `table.rs` (removidos) e de `pdfsift blocks --words`.

## Resumo

Células certas por tabela (comparação exata com o `source.md`, célula a célula, depois de tirar os escapes):

| doc / tabela | LaTeX | Typst | LibreOffice | LibreOffice tagged | Chrome |
|---|---|---|---|---|---|
| kitchen-sink, Produtores (5×4) | 20/20 | 20/20 | 20/20 | – | 20/20 |
| T1 Siglas (6×2) | 12/12 | 12/12 | 12/12 | 12/12 | 12/12 |
| T2 vazias e alinhamentos (8×6) | 48/48 | 48/48 | 48/48 | 48/48 | 48/48 |
| T3 mescladas (grid table) | bloco `layout` (2, partida p1→p2) | bloco | bloco | bloco | bloco |
| T4 larga (6×13) | 78/78 | 78/78 | 78/78 | 78/78 | 78/78 |
| T5 várias linhas (5×4) | 20/20 | 20/20 | 20/20 | 20/20 | partida p2→p3: p2 (cabeçalho + linha 1) em bloco, p3 grade com as linhas 2–4 certas |
| T6 sem bordas (6×3) | 18/18 | 18/18 | 18/18 | 18/18 | 18/18 |
| Alinhamento das colunas (`---:`, `:---:`) | igual ao `source.md` em T2, T4, T5, T6 | igual | igual | igual | igual |

Falsos positivos (tabela ou bloco onde não há tabela): **0** nos 5 PDFs do two-columns (saída byte a byte igual à de antes), nos parágrafos do kitchen-sink e do hard-tables (parágrafo-isca e o seguinte saem inteiros), no ACM 2502.12447 (grade de autores intacta) e no USGS (saída igual à de antes).

Terceiros:

| PDF | tabela | saída |
|---|---|---|
| arXiv 2509.09931 (Word) | Table I (3×12, cabeçalhos quebrados em 2 linhas: `Metro ⏎ Station`) | grade; conferida por amostra (baselines do `blocks --words`; os pares `38.94/44.43`, `62.28/64.81`, `49.42/51.08` do `pdftotext` sem `-layout`) |
| arXiv 2509.09931 (Word) | Table II (3×11) | grade, certa |
| arXiv 2509.23299 (ICASSP) | Table 1 (`table*`, cabeçalho em 2 níveis, 9 colunas numéricas sobre o gutter da página) | bloco `layout`, legível com os níveis do cabeçalho |
| arXiv 2509.23299 (ICASSP) | Table 2 (12×5, dentro da coluna 1) | grade, certa |

## Algoritmo

Entrada: uma `Page` já agrupada (blocos por região em ordem de leitura, mobília fora). Saída: `Vec<Table>`, cada uma com os índices dos blocos que ela substitui e um corpo `Grid { align, rows }` ou `Layout { rows }`. O `markdown.rs` exclui títulos, texto de figura e blocos mono antes (`eligible`).

1. **Candidatos: blocos lado a lado.** O agrupamento (achado 004) já separa as células em blocos, porque o vão entre células passa do `LINE_SPLIT_GAP` (0,9 em; colunas de tabela ≥ 1,00 em, achado 002). Prosa não produz blocos lado a lado: uma linha justificada é uma linha de um bloco (`JUSTIFIED_RATIO`), e colunas de página são regiões diferentes. Duas linhas de blocos diferentes "dividem uma linha" quando os núcleos verticais (`baseline − 0,7 em` a `baseline + 0,2 em`) se sobrepõem por mais de `ROW_OVERLAP` e as caixas são disjuntas em x. Union-find liga os blocos; grupos de ≥ 2 blocos seguidos a até `MERGE_GAP` na vertical (e com sobreposição horizontal) viram um candidato. Os blocos contidos na extensão do candidato entram (célula de rowspan centrada), e também um bloco de uma linha logo abaixo, alinhado com o início de uma linha do candidato e fora da 1ª coluna (`HTML`, última linha de uma célula quebrada no kitchen-sink do LibreOffice, que ficava abaixo de todo o resto).
2. **Linhas físicas:** as linhas dos blocos agrupadas pela baseline (`BASELINE_TOL`). Cada linha física guarda os **cortes**: os vãos entre linhas vizinhas de blocos diferentes. Um candidato precisa de `MIN_MULTI_ROWS` (3) linhas com corte.
3. **Colunas:** faixas de x sem tinta em todas as linhas físicas (caixas loose das palavras), com pelo menos `MIN_GUTTER` (0,3 em). Cada palavra vai para a coluna do seu centro.
4. **Cortes nas faixas:** o agrupamento cortou as linhas de uma tabela nos vãos entre células, então os cortes caem nas faixas vazias. É preciso haver 3 linhas com um corte dentro de alguma faixa; senão, não é tabela e os blocos ficam como estão. Isso descarta as referências do ICASSP (achado 3).
5. **Linhas lógicas** (achado 006, achados 5 e 7). Os passos entre linhas seguidas da mesma coluna dizem o modo:
   - **com folga** (mediana dos passos > `GAPPED_RATIO` × o menor): a linha dentro da célula é mais apertada que a linha da tabela (Typst, Chrome, Word). As linhas de cada coluna com passo ≤ `CELL_CHAIN` × o menor formam uma célula; as linhas lógicas são as faixas de y onde as células se sobrepõem. Isso cobre o centramento vertical do Chrome (5 baselines para 1 linha lógica).
   - **uniforme** (LaTeX, LibreOffice: o mesmo passo dentro e entre células): cada linha física é uma linha lógica, e uma linha é **continuação** da anterior quando tem a 1ª coluna vazia, só tem texto em colunas preenchidas na linha anterior e nenhuma célula numérica. `Goiás 17.650 11.920 398` (1ª célula vazia, com números) fica linha própria; `escritório`, `antigos, atas…`, `arquivo`, `dias` se juntam.
6. **Validação** (variante C do achado 006), em laço: uma fronteira entre as colunas A e B exige `MIN_BOTH` (3) linhas lógicas com texto nas duas, e um alinhamento que a sustente: A alinhada à direita ou ao centro, ou à esquerda se não for a 1ª coluna; B alinhada à esquerda ou ao centro, ou à direita se não for a última. Alinhamento = dispersão das bordas (esquerda, direita, centro) das células não vazias ≤ max(0,5 pt, 0,05 em). Alinhar só nas margens do bloco (1ª coluna à esquerda, última à direita) é o rio do texto justificado. A pior fronteira (menos linhas com as duas, depois a mais estreita) sai, e tudo é recalculado.
7. **Grade ou layout.** Grade se nenhuma fronteira foi rejeitada, há ≥ 2 colunas e ≥ 3 linhas lógicas, e nenhuma célula tem, numa linha, duas palavras a mais de `LINE_SPLIT_GAP` (uma fronteira que uma célula mesclada escondeu da regra das faixas: `1.240,5 1.318,2` na mesma "coluna" porque `sem investimento` atravessa a faixa). Caso contrário, layout.
8. **Emissão.** Grade: `| a | b |`, delimitador `|---|---:|:---:|` (esquerda, direita, centro; direita ganha o empate quando a coluna é numérica fora do cabeçalho), cabeçalho = 1ª linha lógica, linhas da célula unidas como num parágrafo (com a desifenização: `con-⏎tratos` do Typst sai `contratos`), `escape_inline` e `|` → `\|`, célula vazia vazia. Layout: bloco ```` ``` ```` com uma linha por linha física; palavras a menos de `LINE_SPLIT_GAP` ficam com um espaço, e cada trecho começa na coluna `round((x − x₀) / avanço mediano)`, com pelo menos 2 espaços depois do trecho anterior.

**Células mescladas:** não reconstruídas. A geometria não diz o span (achado 006, achado 4), e a grade que sai sem a fronteira apagada estaria errada. Por isso qualquer sinal de mescla (fronteira rejeitada, vão de célula dentro de uma célula) leva ao bloco de layout, e não a células repetidas ou vazias inventadas.

## Tolerâncias

| Constante | Valor | Motivo |
|---|---|---|
| `CORE_ASCENT` / `CORE_DESCENT` | 0,7 / 0,2 em | núcleo de 0,9 em: passos de linha ≥ 1,15 em (LibreOffice) não se sobrepõem; meia linha (Chrome 0,56 em, rowspan LaTeX 0,60 em) se sobrepõe por ≥ 0,3 em. A caixa loose não serve (LaTeX 1,41 em) |
| `ROW_OVERLAP` | 0,1 em | sobreposição mínima dos núcleos |
| `MERGE_GAP` | 1,5 em | grupos da mesma tabela a 0,18–0,85 em (Chrome 0,60–0,79, Typst 0,85, LaTeX 0,30–0,80, LibreOffice 0,25, Word 0,47–0,68); tabelas diferentes a ≥ 4,79 em |
| `CONT_GAP` / `CONT_ALIGN` | 0,5 / 0,1 em | bloco de uma linha logo abaixo: LibreOffice deixa 0,25 em entre núcleos; linhas de uma célula começam no mesmo x (dispersão 0,00, achado 002) |
| `MIN_MULTI_ROWS` | 3 | achado 002 (mínimo de 3 linhas); a menor tabela do corpus tem 6 |
| `MIN_GUTTER` | 0,3 em | menor faixa real 0,35 em (LibreOffice, número → texto); espúria de 0,07 pt (achados 002 e 006) |
| `ALIGN_EM` / `ALIGN_MIN_PT` | 0,05 em / 0,5 pt | dispersão medida 0,00–0,05 pt (achados 002 e 006) |
| `MIN_BOTH` | 3 | variante C do achado 006: 0 falsos positivos em janelas de parágrafo nos 4 produtores |
| `GAPPED_RATIO` | 1,2 | razão mediana/menor passo: Typst T5 1,34, Chrome T2 1,83 / T4 1,39 / T5 1,33, Word 1,31; LaTeX, LibreOffice e as tabelas de linha única 1,00. Word Table II 1,06 (uniforme, certo) |
| `CELL_CHAIN` | 1,15 | encadeia linhas da célula (Typst 14,39 pt dentro, 19,24 entre; Chrome 13,5 / 18) |
| `MIN_STEP` | 0,5 em | passos menores numa coluna não são passo de linha |
| reusadas | `BASELINE_TOL` 0,15, `LINE_SPLIT_GAP` 0,9 | `group.rs` |

## Achados

### 1. As células já chegam separadas em blocos, e é isso que torna a detecção barata
Em todos os produtores, cada tabela do corpus vira blocos lado a lado: por coluna no LibreOffice (`Mato Grosso ⏎ Goiás ⏎ …` num bloco de 7 linhas), por célula no Chrome e no Typst, por trecho da linha no LaTeX (um objeto de texto por linha, cortado pelo `LINE_SPLIT_GAP`). A única junção errada é a do LibreOffice entre número à direita e texto à esquerda (`98 Estiagem no verão`, `Feijão Observação`, `Quantidade Unidade`, a 0,35 em), e a regra das faixas a desfaz porque olha as palavras, não os blocos. Nos 5 PDFs do two-columns e no texto corrido dos outros não há nenhum par de blocos lado a lado com 3 linhas, então o detector nem roda ali.

### 2. Modo da linha lógica: os produtores se dividem em dois grupos, e o passo decide qual
- LaTeX (11,95 pt em 10 pt) e LibreOffice (13,8 pt em 12 pt) usam o mesmo passo dentro de uma célula e entre linhas da tabela: razão 1,00 em todas as tabelas sem mescla. Aí só a regra de continuação separa `Goiás…` (linha nova) de `escritório` (continuação), e ela acertou as 4 continuações do T5 e a do kitchen-sink nos dois.
- Typst, Chrome e Word separam as linhas da tabela com folga: razão 1,31–1,83. No Chrome, toda célula de uma linha com texto quebrado é centrada na vertical; a sobreposição das células junta as 5 baselines do T5 numa linha lógica.
- O LaTeX com rowspan centrado (T3) dá razão 2,00–2,84 (meio passo, 0,60 em), cai no modo com folga e não monta a grade; vira layout, que é o certo para essa tabela.

### 3. Referências justificadas parecem tabela, e os cortes resolvem
Nas referências do ICASSP (p. 5), o texto justificado sem hifenizar estica alguns vãos até 1,4 em (`Watanabe,` → `“Tf-gridnet:`), e o agrupamento corta essas linhas em dois blocos. Com 3 linhas assim seguidas, o candidato existia, e a faixa vazia do recuo dos rótulos `[1]`, `[2]` passava na validação (rótulos alinhados à esquerda, texto também). A saída virava um bloco de layout com as referências. O que separa isso de uma tabela: numa tabela, os cortes do agrupamento caem nas faixas vazias (o vão entre células é a faixa); nas referências, os cortes caem no meio do texto. Com a exigência de 3 linhas com corte dentro de uma faixa (passo 4), as referências voltam a ser parágrafos (como antes desta rodada), e nenhuma tabela do corpus se perde.

### 4. `table*` sobre o gutter da página: layout, não grade
A Table 1 do ICASSP ocupa a largura toda e tem um cabeçalho em dois níveis (`With Reverb` sobre `SIG ↑ BAK ↑ OVRL ↑`). As faixas entre os grupos (1,20 em, 13 linhas com texto dos dois lados) são rejeitadas por alinhamento: as células do cabeçalho de 1º nível são centradas sobre 3 colunas e quebram o alinhamento da coluna. O resultado é um bloco de layout de 14 linhas, com cada valor sob o seu cabeçalho (conferido por amostra), mais legível que a grade errada que sairia sem essas fronteiras.

### 5. Comparação com `pdftotext -layout`
- **Linhas trocadas.** No LibreOffice, o `-layout` põe `Sul` na linha de `Mato Grosso do Sul` e `Nordeste` na de `Rio Grande do Sul` (T2): a coluna da região sai deslocada uma linha. Na Table I do Word (arXiv 2509.09931), ele põe 7 dos 11 valores da linha `General` na linha `Device` e empurra 2 valores de `Device` para uma linha própria (`74.10 51.89`). O pdfsift dá as duas tabelas certas, conferidas com as baselines do `blocks --words` (`40.60` em base 106,9, a mesma de `General`).
- **Células quebradas.** O `-layout` deixa `con­` / `tratos` (com U+00AD) e as continuações em linhas soltas (`dias` sozinho embaixo de `30`). O pdfsift junta a célula e desifeniza.
- **Tamanho.** hard-tables: `-layout` 6,0–8,3 mil bytes, pdfsift 5,5–5,9 mil (antes desta rodada, 4,7–4,8 mil, com uma célula por parágrafo e sem a relação linha/coluna). As barras das tabelas GFM custam ~900 bytes por documento, menos que os espaços de alinhamento do `-layout`.
- **Onde empata:** nas mescladas (T3, Table 1 do ICASSP), o pdfsift dá o mesmo tipo de texto alinhado que o `-layout`.

## Falhas conhecidas
- **Tabela partida entre páginas:** cada parte é uma tabela. Chrome T5: a parte da p. 2 (cabeçalho + 1 linha lógica) fica abaixo de 3 linhas e sai em bloco de layout; LaTeX T3: dois blocos. O cabeçalho repetido não é juntado.
- **Mescladas** nunca viram grade (por decisão): sempre bloco de layout, mesmo com tags que dariam os spans (Typst, Chrome, LibreOffice tagged).
- **Tabelas de 2 colunas cujo vão é < 0,9 em em todas as linhas** não geram blocos lado a lado e não são detectadas (nenhuma no corpus).
- **Legendas** continuam como parágrafo antes ou depois da tabela, sem ligação.
- A regra de continuação pode juntar uma linha legítima cuja 1ª célula está vazia e cujas outras células não são numéricas e ficam sob células preenchidas (ex.: uma 2ª linha de "mesmo grupo" só com texto). Não ocorre no corpus.
- Tabelas com régua vertical e sem vão (texto encostado na régua) não foram vistas.

## Mudanças fora dos módulos novos
- `src/layout/mod.rs`: `pub mod table;`.
- `src/markdown.rs`: `Item::Table`, `table_text`, `layout_text`; a detecção roda por página antes da classificação dos blocos.

## Não verificado
- Tags de tabela e réguas como confirmação (não usadas).
- Tabelas em páginas de duas colunas de texto fora do ICASSP (Table 2 dentro da coluna 1 funcionou).
- Tabelas com mais de ~4000 linhas por região (o teste de pares é O(n²); acima disso a região é pulada).
- Tabelas em fonte mono (excluídas: viram bloco de código, como antes).
