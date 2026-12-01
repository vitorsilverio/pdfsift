# Achado 030: fios vetoriais e cabeçalhos com grupos de colunas

## Estado
- **Feito:** `Page::rules` (réguas horizontais finas do `extract::page_rules`, antes só usadas pelas colunas) chega ao `src/layout/table.rs`. Réguas **partidas** (Chrome, Word) confirmam ou negam fronteiras de coluna. Um cabeçalho em dois níveis com rótulo de grupo centrado sobre colunas que o corpo confirma (ou sublinhado por régua) vira grade, com o cabeçalho juntado por ` / ` (decisões 0006 e 0009). Funções puras `table::flatten` e `table::join_header`. Table 1 do ICASSP sai em grade. Testes unitários (6 novos) e de integração (`tests/tables.rs`: 2 novos, 1 atualizado). Validação antes × depois em todo o corpus (Markdown e `--json`).
- **Não feito:** spans no **corpo** a partir de réguas (nenhum PDF do corpus tem réguas que mostrem uma mescla no corpo, achado 3); réguas verticais (nenhuma em tabela no corpus); extensão da tabela pelas réguas (questão 9d: a T6, a única tabela que a pede, não tem régua nenhuma).
- **Próximo:** quando a 0.5.0-a (tags) chegar, unir o `flatten` dela com o daqui (assinaturas abaixo); acrescentar ao `tables-ii` (0.5.0-e) uma tabela Word com colspan no corpo e uma `booktabs` com `\cmidrule` sob rótulo alinhado à esquerda.

Data: 2026-11-30. Arquivos: `tests/corpus/generated/{hard-tables,kitchen-sink,images,rich-text,two-columns}/out/*.pdf`, `tests/corpus/third-party/arxiv/{2509.23299v2,2509.09931v1,2502.12447v3}.pdf`, `tests/corpus/third-party/usgs/fs20243057.pdf`. Ferramentas: `pdfsift dump --paths`, `pdfsift blocks --words`, `eprintln!` temporários no `table.rs` (removidos), `pdftotext -layout` 4.00 (Xpdf). PDFium chromium/8179.

## Resumo

Réguas por tabela detectada (linhas de régua a até 2 em da tabela; "partida" = ao menos dois segmentos encostados, achado 2) e faixas vazias confirmadas/negadas:

| produtor | réguas por tabela | partidas | faixas confirmadas | negadas |
|---|---|---|---|---|
| LaTeX (booktabs) | 3 (topo, meio, base), da largura da tabela; T6 nenhuma | 0 | 0 | 0 |
| Typst | 1 sob o cabeçalho; T6 nenhuma | 0 | 0 | 0 |
| LibreOffice (ambos) | 0 | 0 | 0 | 0 |
| Chrome | 2–4 (topo, entre linhas do cabeçalho, sob o cabeçalho, base); T6 nenhuma | todas | **todas** as faixas de todas as tabelas (hard-tables, kitchen-sink, images, rich-text) | 0 |
| Word (arXiv 2509.09931) | 4 (dupla no topo, uma por linha, base) | 3 | **21/21** | 0 |
| ICASSP (arXiv 2509.23299, LaTeX) | 7 na Table 1 (inclui 3 `\cmidrule`), 6 na Table 2 | 0 | 0 | 0 |

Saída antes × depois (comparação byte a byte com o binário de `475a5b4`, Markdown e `--json`, 28 PDFs): **só duas tabelas mudaram**, ambas para melhor:

| PDF | tabela | antes | depois |
|---|---|---|---|
| arXiv 2509.23299 (ICASSP) | Table 1 (11 colunas, cabeçalho em 2 níveis) | bloco `layout` | grade 12×11, 132/132 células (cabeçalho `With Reverb / SIG ↑` …; valores conferidos linha a linha com o bloco de layout anterior; negrito dos melhores valores mantido) |
| images, Chrome | Produtor / Gera tags / Resultado (ícones na 3ª coluna) | bloco `layout` | grade 5×3 com a coluna `Resultado` vazia (os ícones são imagens, emitidas depois da tabela como antes) |

Sem mudança: todas as tabelas do hard-tables e do kitchen-sink nos 5 produtores (a T3 mesclada continua em layout em todos, como a decisão 0009 pede), rich-text, as 2 tabelas Word, a Table 2 do ICASSP. **Falsos positivos: 0**: two-columns (5 PDFs), ACM 2502.12447 e USGS com saída idêntica.

## Algoritmo

`analyze(lines, rules)` (puro, `table.rs`):

1. Igual ao achado 013 até a validação, que agora é `solve(rows, size, tol, rules) -> Solved { gaps, grid, rejected }`.
2. **Réguas da tabela** (`RuleRows::new`): segmentos de `Page::rules` cujo y fica entre a 1ª baseline − `RULE_REACH` e a última + `RULE_REACH`, com sobreposição horizontal; agrupados por linha (y a até `JOINT_GAP`). Uma linha é **partida** quando dois segmentos seguidos se encostam (vão ≤ `JOINT_GAP`); o ponto de encontro é uma **junta**.
3. **Negar:** antes da validação, sai a faixa vazia que ≥ `RULE_ROWS` linhas partidas atravessam com um segmento só e em que nenhuma tem junta (conta como fronteira rejeitada, então a tabela vira layout).
4. **Confirmar:** na validação (variante C do achado 006), uma fronteira com junta em ≥ `RULE_ROWS` linhas partidas nunca é rejeitada.
5. Se a grade inteira não é certa, **cabeçalho com grupos** (`spanned_header`): para k = 1..`MAX_HEADER_ROWS`, põe de lado as k primeiras linhas físicas e resolve o resto. O resto precisa dar uma grade certa, cuja 1ª linha lógica são os sub-rótulos. Cada rótulo das k linhas (trechos de palavras a menos de `LINE_SPLIT_GAP`) é posto assim:
   - cobre o conteúdo (extensão das palavras da coluna na grade, com folga `ALIGN_EM`) de uma coluna só, ou de nenhuma (fica no vão): célula daquela coluna;
   - cobre duas ou mais: procura o **menor** grupo contíguo de colunas que as contém cujo centro do conteúdo fica a até `CENTER_TOL` do centro do rótulo, ou que uma régua entre o rótulo e os sub-rótulos sublinha (pontas a até `RULE_ALIGN` das bordas do conteúdo). Sem grupo, o k é recusado. Toda coluna do grupo precisa ter sub-rótulo;
   - dois rótulos na mesma coluna de uma linha: recusado.
   Precisa haver ao menos um rótulo de grupo. A grade final é `flatten(k, ncols, rótulos)` seguida da grade do corpo, com `header = k + 1`.
6. **Emissão** (`markdown.rs`, `json.rs`): as `header` primeiras linhas são renderizadas e juntadas por `join_header` (por coluna, rótulos não vazios de cima para baixo com ` / `; o mesmo rótulo logo abaixo de si conta uma vez). O alinhamento vem só do corpo.

Por que o menor grupo: a tabela do ICASSP é simétrica, e o centro das colunas 2–10 cai sobre `Without Reverb` tão bem quanto o das colunas 5–7 (diferença de 0,05 pt). Por que a folga na cobertura: `Without Reverb` começa 0,2 pt antes do fim de `SIG ↑` à esquerda.

### Funções puras para o merge com a 0.5.0-a

```rust
/// Célula com span (0 conta como 1).
pub struct Spanned { pub row: usize, pub col: usize, pub rows: usize, pub cols: usize, pub cell: Cell }
/// Grade com spans → linhas achatadas (0006): valor repetido em cada posição coberta;
/// posição sem célula fica vazia; spans além de nrows × ncols são cortados; a célula
/// posterior vence.
pub fn flatten(nrows: usize, ncols: usize, cells: &[Spanned]) -> Vec<Vec<Cell>>;
/// Linhas de cabeçalho renderizadas → um cabeçalho (` / `, repetição vertical uma vez).
pub fn join_header(rows: &[Vec<String>]) -> Vec<String>;
```

`Body::Grid` ganhou `header: usize` (linhas de cabeçalho; 1 nas grades comuns).

## Tolerâncias

| Constante | Valor | Motivo |
|---|---|---|
| `JOINT_GAP` | 1,0 pt | juntas do Chrome 0,0–0,1 pt (81,8 + 73,5 = 155,3 contra 155,2), Word 0,0 pt; o vão entre `\cmidrule` do ICASSP é 9,3 pt (não é junta) |
| `RULE_REACH` | 2,0 em | `\toprule` do ICASSP 1,3 em acima da 1ª baseline; borda do Chrome ~0,5 em acima |
| `RULE_ROWS` | 2 | uma linha só pode ser a borda de uma célula com colspan (Word desenha por célula) |
| `MAX_HEADER_ROWS` | 3 | ICASSP: rótulos de grupo (base 118,0), `System`/`Type` centrados na vertical (124,0, 0,6 em abaixo), sub-rótulos (134,8) |
| `CENTER_TOL` | 0,5 em | ICASSP: centro do rótulo a 0,00–0,01 em do centro do grupo nos 3 grupos (`\multicolumn{3}{c}`) |
| `RULE_ALIGN` | 1,0 em | `\cmidrule` 193,0–305,3 contra conteúdo 194,3–304,0 (0,13 em); a régua pode ir até o `\tabcolsep` (0,6 em a 10 pt) |

## Achados

### 1. O que cada produtor desenha (medido com `dump --paths`)
- **LaTeX/booktabs:** réguas da largura da tabela (h = 1,6 / 1,0 / 1,6 pt; achado 006); `\cmidrule` sob os rótulos de grupo quando o autor usa (ICASSP, h = 0,6 pt, 112,3 pt de largura, uma por grupo, separadas por 9,3 pt). Nunca partidas: nada dizem sobre colunas, mas o `\cmidrule` diz exatamente quais colunas um rótulo cobre.
- **Typst:** uma régua (h = 2,0) sob o cabeçalho; nenhuma na T6.
- **LibreOffice:** nenhum path em tabela (hard-tables e kitchen-sink); a régua de 107,7 pt do kitchen-sink p. 1 é outra coisa (fora de tabela).
- **Chrome:** um path por **coluna da grade** em cada borda horizontal (topo, entre as linhas do `thead`, sob o `thead`, base); nenhuma régua entre linhas do corpo. As juntas caem dentro das faixas vazias em 100% das fronteiras achadas pelo texto.
- **Word (arXiv 2509.09931):** um segmento por **célula** e quadradinhos de junção (0,5–1,4 pt) nas fronteiras; topo duplo (y = 81,3 / 82,2), uma régua sob cada linha, base. O `page_rules` (mínimo de 20 pt) descarta os quadradinhos, e as juntas aparecem entre os segmentos de célula.
- **Verticais:** nenhuma régua vertical em tabela no corpus. As finas verticais medidas são a barra de citação do Chrome (1,5 × 27 pt, kitchen-sink p. 2) e paths de figura. Não foram implementadas.
- **Consequência:** só Chrome e Word dão fronteiras de coluna pelas réguas; LaTeX dá grupos de cabeçalho (`\cmidrule`); Typst e LibreOffice não dão nada útil para colunas.

### 2. Juntas confirmam todas as fronteiras do Chrome e do Word e não negaram nenhuma
Medido nas tabelas detectadas: no Chrome, todas as faixas de todas as tabelas têm junta em ≥ 2 linhas; no Word, 21/21, nenhuma faixa negada em nenhum produtor. A confirmação só mudou uma saída: a tabela de ícones do `images` no Chrome, cuja 3ª coluna tem texto só no cabeçalho, e por isso a variante C (≥ 3 linhas com texto dos dois lados) a rejeitava. A negação ficou como salvaguarda (testada só com dados sintéticos).

### 3. Réguas não mostram mesclas no corpo em nenhum PDF do corpus
- Chrome: as bordas são do `thead`/`tbody`, partidas por coluna da **grade**, também sob células com colspan. Na T3, a única régua que reflete um span é a de y = 180,0 (entre as duas linhas do cabeçalho), que começa em x = 192 porque `Indicador` tem rowspan. O `sem investimento` (colspan no corpo) e o `Margem` (rowspan no corpo) não têm régua nenhuma por perto.
- Word: desenha por célula, então um colspan no corpo apareceria como segmento sem junta. As duas tabelas Word do corpus não têm mescla.
- **Consequência:** a reconstrução de spans no corpo por réguas não foi implementada: não há caso no corpus para medir nem para testar. A T3 continua em layout em todos os produtores (decisão 0009); com tags, é trabalho da 0.5.0-a.

### 4. Cabeçalho com grupo centrado: a Table 1 do ICASSP
- Linhas físicas: `With Reverb` / `Without Reverb` / `Real Recording` (base 118,0), `System` e `Type` centrados na vertical (124,0), `SIG ↑ BAK ↑ OVRL ↑` ×3 (134,8), corpo a partir de 151,7. Com k = 1, a 1ª linha da grade seria `System Type`, sem sub-rótulos sob os grupos, e é recusada. Com k = 2, a grade do corpo (com os sub-rótulos) é certa: 11 colunas, 12 linhas, nenhuma fronteira rejeitada.
- Centros: `With Reverb` 249,10 contra o grupo 194,3–304,0 (249,15); `Without Reverb` 370,75 contra 370,75; `Real Recording` 492,45 contra 492,45. O `\cmidrule` confirma os mesmos grupos (ficou como segunda via, para rótulos não centrados).
- Os grupos vizinhos estão a 1,20 em (gutters `303,96–315,92`): sem a separação do cabeçalho, o rótulo de grupo apaga as faixas entre `SIG`/`BAK`/`OVRL` e a grade não fecha (achado 013, achado 4).

### 5. Comparação com `pdftotext -layout` (ICASSP p. 4)
O `-layout` põe `With Reverb` sobre `SIG` e `Without Reverb` a 40 colunas de distância do seu grupo, perde as setas (`SIG  BAK  OVRL`), cola `MeanFlowSEVAE input` e `MeanFlowSEFM(40)`, e nas 3 últimas linhas desloca os valores (`3.368` sob `Without Reverb`). O pdfsift dá cada valor com o nome completo da coluna (`Without Reverb / BAK ↑`), lido em uma linha. Nas tabelas que não mudaram, vale a comparação do achado 013.

## Falhas conhecidas e limites
- Um rótulo de grupo **alinhado à esquerda ou à direita** sem `\cmidrule` não é aceito (T3 do hard-tables: `1º semestre` herda o alinhamento à direita da coluna): a tabela continua em layout. É o comportamento pedido pela 0009.
- Um rótulo de grupo que não cruza o conteúdo de duas colunas (curto, dentro de um vão) vira célula de uma coluna só; se isso deixar a grade certa sem o caminho do cabeçalho, o rótulo fica numa coluna sem repetição. Não ocorre no corpus.
- O caminho do cabeçalho só roda quando a grade inteira não é certa, então nunca muda uma grade que já saía.
- Tabelas juntadas entre páginas (achado 027) não usam réguas (as coordenadas foram deslocadas).
- Fronteiras que o texto não mostra (Chrome T3, x = 267, apagada pelo `sem investimento`) não são criadas a partir das juntas: criar a coluna obrigaria a reconstruir o span do corpo.

## Mudanças fora do `table.rs`
- `src/layout/mod.rs`, `src/layout/group.rs`: `Page::rules`.
- `src/markdown.rs`, `src/json.rs`: cabeçalho de várias linhas juntado com `join_header`.
- Construtores de `Page` nos testes (`captions.rs`, `figures.rs`, `footnotes.rs`, `quotes.rs`, `scanned.rs`, `markdown.rs`): `rules: Vec::new()`.
- `tests/tables.rs`: `third_party_tables` atualizado (ICASSP Table 1 em grade); `partitioned_rules_confirm_a_column`, `json_header_is_joined`.

## Não verificado
- Negação de faixa por régua em PDF real (nenhum caso no corpus).
- Rótulos de grupo em três níveis, ou com grupos aninhados.
- Word com colspan no corpo (segmento sem junta) e Word com bordas só externas.
- Réguas dentro de form XObjects (o `page_rules` só lê objetos de topo).
