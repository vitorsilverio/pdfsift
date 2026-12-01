# Achado 029: tabelas com células mescladas pela árvore de tags

## Estado
- **Feito:** leitura dos atributos de estrutura (`/A`, com o dono `/O`) em `src/tags.rs` (`Elem::attrs`, também no `pdfsift dump`); célula de tag por char (`CharSource::struct_cell`, `TagCell`) em `src/layout/extract.rs`; reconstrução da grade pelas tags em `src/layout/table/tagged.rs`, com a regra de consistência da decisão 0009; achatamento puro `table::flatten` + `table::header_text` (ADR 0006); `Body::Grid::head` (cabeçalho de vários níveis) no Markdown e no `--json`. T3 sai como pipe table certa (30/30 células) em Chrome, Typst e LibreOffice tagged; nenhuma outra saída do corpus mudou. Testes unitários (`table.rs`, `extract.rs`) e de integração (`tests/tables.rs`) passam; `cargo fmt`, `clippy -D warnings` e `cargo test` limpos.
- **Não feito:** tabelas que a geometria não detecta (sem blocos lado a lado) não são procuradas pelas tags; `/Scope`, `/Headers` e o `Caption` filho de `Table` não são usados (o `Caption` é da 0.5.0-c); uma tabela com tags partida entre páginas continua sendo juntada só pela geometria (achado 027).
- **Integração com a main (0.5.0-b, c, d, e):** feita; uma só API de spans (ver "Integração" no fim). `tables-ii` medido nos 5 produtores (achado 033, coluna "depois de 0.5.0-a+b+c+d").
- **Próximo:** deixar as tags trocarem um layout que não vem de mescla quando a grade de tags é completa e lê na ordem (Typst `tables-ii` T9, cabeçalho quebrado); procurar candidatos a partir das tags quando a geometria não acha nenhum (tabela de 2 colunas com vão < 0,9 em).

Data: 2026-11-30. Arquivos: `tests/corpus/generated/*/out/*.pdf` (todos), `tests/corpus/third-party/**` (4 PDFs). Ferramentas: pdfsift (esta branch, `dump` agora mostra os atributos), PDFium chromium/8179 via pdfium-render 0.9.6 (feature `pdfium_latest`), `pdftotext` 4.00 (Xpdf).

## Resumo

Células certas da T3 (`Células mescladas`, 6 linhas × 5 colunas depois de achatar = 30 células, comparadas com o achatamento do `source.md` pela ADR 0006):

| produtor | tags de tabela | antes | depois |
|---|---|---|---|
| Chrome | `Table > TR > TH/TD`, `/ColSpan` e `/RowSpan` em todas as células | bloco `layout` | **30/30**, pipe table |
| Typst | `Table > THead/TBody > TR > TH/TD`, spans só nas mescladas | bloco `layout` | **30/30** |
| LibreOffice tagged | `Table > TR > TH/TD`, spans só nas mescladas | bloco `layout` | **30/30** |
| LibreOffice (sem tags) | — | bloco `layout` | igual (decisão 0009: mescla no corpo sem tags fica layout) |
| LaTeX | — | bloco `layout` (partido p1→p2) | igual |

Saída achatada (igual nos três):

```
| Indicador | 1º semestre / 2023 | 1º semestre / 2024 | 2º semestre / 2023 | 2º semestre / 2024 |
|---|---:|---:|---:|---:|
| Receita líquida | 1.240,5 | 1.318,2 | 1.402,9 | 1.511,0 |
| Despesa total | 980,1 | 1.002,7 | 1.115,3 | 1.090,4 |
| Investimento | sem investimento | sem investimento | 87,6 | 120,0 |
| Margem | 21,0 | 23,9 | 20,5 | 27,8 |
| Margem | 18,4 | 19,2 | 17,9 | 22,1 |
```

Não regressão (Markdown e `--json` de todos os PDFs de `generated/*/out` e dos 4 terceiros, antes × depois): **só a T3 dos três produtores com tags mudou**; o resto é byte a byte igual. Onde as tags existem, elas confirmaram a grade geométrica (mesmas dimensões, mesmas células):

| tabela | Chrome | Typst | LibreOffice tagged | Word (2509.09931) |
|---|---|---|---|---|
| hard-tables T1 (6×2) | confirmada | confirmada | confirmada | – |
| T2 (8×6, 11 células vazias fora da árvore) | confirmada, linhas curtas postas por x | idem | idem | – |
| T4 (6×13) | confirmada | confirmada | confirmada | – |
| T5 (5×4) | p. 3: confirmada (parte com 4 linhas); p. 2 fica layout e é juntada pela geometria (achado 027) | confirmada | confirmada | – |
| T6 (6×3) | confirmada | confirmada | confirmada | – |
| kitchen-sink, rich-text | confirmadas | confirmadas | confirmada (rich-text) | – |
| Table I (3×12), Table II (3×11) | – | – | – | confirmadas |
| images p. 3 (layout, sem mescla) | rejeitada (fica layout) | rejeitada | – | – |

## Algoritmo

1. **Extração** (`extract.rs`, `collect_struct_cells`): para cada `Table` da árvore da página (pré-ordem; tabela aninhada ganha seus MCIDs), as linhas são os `TR` filhos diretos ou dentro de `THead`/`TBody`/`TFoot`, as células os `TH`/`TD` de cada `TR`. Cada MCID da subárvore da célula recebe `TagCell { table, row, cell, col_span, row_span, header }`: `row` e `cell` são posições na árvore **por página**, `header` = `TH` ou dentro de `THead`. Span = `/ColSpan`/`/RowSpan` de dono `Table`, inteiro em 1..=1000, senão 1.
2. **Candidato** (`table::detect_with`, inalterado) → `tagged::rebuild`: toda palavra do candidato precisa ter célula (primeiro char com `struct_cell`) de uma mesma tabela de tag. Blocos fora do candidato com palavras dessa tabela entram se forem inteiramente dela e elegíveis; senão, nada muda.
3. **Grade:** linhas = `TR` vistos na página, em ordem. Colocação pelo modelo HTML (cada célula no próximo slot livre da linha, depois dos ocupados por rowspans de cima). Uma linha com menos slots que a tabela perdeu células vazias (o PDFium não as mostra; o Chrome nem as escreve): as faixas de x das colunas são medidas nas células de 1 coluna das linhas completas, e cada célula da linha curta vai para os slots livres com maior sobreposição em x (empate: o da esquerda).
4. **Consistência** (decisão 0009): se a geometria deu grade, as tags precisam dar o mesmo número de colunas (as linhas podem diferir: ver "Integração"); se deu layout, as tags precisam ter uma célula mesclada. Também: dentro de cada linha, as células em ordem de coluna têm centros crescentes em x, e as linhas descem na página (menor baseline das células de uma linha só). Qualquer falha devolve a geometria.
5. **Achatamento** (`table::flatten`, puro e genérico): conteúdo repetido em todos os slots cobertos, na horizontal e na vertical; no cabeçalho (`head` = linhas iniciais só de células de cabeçalho), um span vertical fica só no slot de cima. Emissão: os `head` primeiros níveis viram uma linha com `table::header_text` (não vazios, ` / `). Alinhamento por coluna medido só nas células de 1 coluna (`column_aligns`, a mesma função da geometria).

### API para a 0.5.0-b (spans geométricos)

```rust
pub struct SpanCell<T> { pub row: usize, pub col: usize, pub row_span: usize, pub col_span: usize, pub content: T }
pub fn flatten<T: Clone + Default>(nrows: usize, ncols: usize, head: usize, cells: &[SpanCell<T>]) -> Option<Vec<Vec<T>>>
pub fn header_text<S: AsRef<str>>(levels: &[S]) -> String
// Body::Grid { align, rows, head }: rows inclui os `head` níveis do cabeçalho (≥ 1).
```

`flatten` devolve `None` em sobreposição, célula fora da grade ou span 0. Com `T = Cell` sai direto o `rows` de `Body::Grid`. Quem monta uma grade de cabeçalho de dois níveis só precisa pôr `head: 2`; o Markdown e o JSON juntam os níveis.

## Tolerâncias

Nenhuma nova constante geométrica: a reconstrução usa a ordem da árvore e comparações de x (sobreposição > 0, centros estritamente crescentes). Reusadas: `BASELINE_TOL` (linhas dentro de uma célula), `ALIGN_EM`/`ALIGN_MIN_PT` (alinhamento). Limites de sanidade sobre dados do arquivo: span ≤ 1000, ≤ 1000 colunas, ≤ 256 dicionários de atributo e chaves por elemento.

## Achados

### 1. O PDFium lê os atributos de estrutura, inclusive nomes
Ao contrário dos parâmetros de marca (achado 007, nomes ilegíveis), `FPDF_StructElement_Attr_GetValue` + `FPDF_StructElement_Attr_GetStringValue` devolvem os nomes: `/O /Table`, `/Scope /Column`, `/Placement /Block`. Números vêm por `Attr_GetNumberValue` (float). Valores medidos (`pdfsift dump`, que agora imprime `dono:chave=valor`):
- **Chrome:** `TH Table:Scope=/Column Table:RowSpan=1 Table:ColSpan=1` em todo `TH`; `TD Table:Headers=<array> Table:RowSpan=1 Table:ColSpan=1`. T3: `Indicador` `RowSpan=2`, `1º semestre`/`2º semestre` `ColSpan=2`, `sem investimento` `ColSpan=2`, `Margem` `RowSpan=2`.
- **Typst:** `Table:Headers`, `Table:Scope=/Column` nos `TH`, `Table:ColSpan`/`RowSpan` só nas 5 mescladas, mais `Layout:BorderColor/BorderStyle/BorderThickness` (arrays). Usa `THead`/`TBody`.
- **LibreOffice tagged:** só `Layout:*` (`Width`, `Height` em polegadas, `Placement`, `BBox` na `Table`) e `Table:ColSpan`/`RowSpan` nas 5 mescladas; nenhum `Scope`. A largura por célula (`Layout:Width=1.686`, `2.41`…) daria a coluna de uma célula; não foi preciso.
- **Word (arXiv 2509.09931):** `Table > TR > TH/TD` sem atributos; a 1ª coluna das linhas de corpo é `TH` (cabeçalho de linha). Como `head` exige a linha toda de cabeçalho, só a 1ª linha conta.

### 2. Células vazias não estão na árvore por página
Confirma o achado 006 (finding 8): em T2, as linhas aparecem com 6, 5, 4, 4, 5, 4, 4, 6 células em Typst e LibreOffice tagged (que escrevem os `TD` vazios no arquivo) e no Chrome (que não os escreve). Por isso a posição na `TR` não é a coluna. O modelo HTML resolve as linhas completas; as curtas vão por x. Nas 3 implementações isso reproduziu exatamente a grade geométrica da T2 (48/48).

### 3. Negrito de um nível só de números
No cabeçalho de dois níveis do Chrome e do LibreOffice, o 2º nível (`2023`, `2024`) é negrito e não tem letras; `inline::row_style` não decidia nada (sem letras, sem estilo de linha) e o render não apagava o negrito de célula sem letras: saía `1º semestre / **2023**`. Agora os níveis do cabeçalho compartilham um estilo de linha (são uma linha emitida), e numa célula a linha decide mesmo sem letras.

### 4. Comparação com `pdftotext -layout`
- Chrome e LibreOffice tagged: o `-layout` **embaralha** a T3: `Receita líquida 2023 … 2024 2023`, `Despesa total 18,4 1.402,9 1.511,0`, `Margem 980,1 1.002,7 87,6 120,0` (valores de uma linha em outra). Typst: alinhado, mas com `sem investimento` numa coluna só e `Margem`/`18,4` em linhas soltas.
- pdfsift: cada linha autossuficiente, e o Markdown ficou menor (hard-tables: Chrome 5.460 → 5.304 bytes, LibreOffice tagged 5.552 → 5.317, Typst 5.592 → 5.360), porque o bloco de layout gastava espaços de alinhamento.

## Falhas conhecidas
- A regra de consistência confia na contagem de linhas da geometria quando ela dá grade; uma tabela com tags certas e geometria com outras dimensões fica com a geometria (não ocorre no corpus).
- `TR` sem nenhuma célula visível (linha toda vazia) some da página, e um rowspan que a atravessa seria contado errado; a verificação de ordem e de dimensões é a única proteção.
- Tags fora da ordem de leitura (InDesign, achado 010) fazem a reconstrução desistir (fica a geometria), mesmo quando os spans estariam certos.
- Uma palavra sem célula (texto da tabela fora das tags, artefato no meio) faz desistir da tabela inteira.

## Mudanças fora dos módulos novos
- `src/tags.rs`: `Attr`, `Elem::attrs`, `Elem::num_attr`, `MarkValue::Num`, `read_attrs`.
- `src/dump.rs`: atributos na árvore; `MarkValue::Num`.
- `src/layout/mod.rs`: `TagCell`, `CharSource::struct_cell`.
- `src/layout/table.rs`: `SpanCell`, `flatten`, `header_text`, `column_aligns` (extraída de `analyze`), `Body::Grid::head`, gancho em `detect_with`.
- `src/markdown.rs`: `header_and_body`, estilo de linha comum aos níveis do cabeçalho. `src/json.rs`: idem. `src/inline.rs`: o estilo de linha vale para célula sem letras.
- `tests/tables.rs`: T3 achatada (Markdown e JSON) nos produtores com tags; layout nos outros.

## Não verificado
- Tabelas com tags e mescla em PDFs de terceiros (o Word do corpus não tem mescla).
- `/Scope /Row` e `/Headers` como fonte de cabeçalho de linha.
- RoleMap (papéis próprios mapeados para `TD`): só os nomes padrão são lidos.

## Integração com a 0.5.0-b, c, d, e (merge da main)

- **Uma só API de spans.** A 0.5.0-b tinha `Spanned { row, col, rows, cols, cell }`, um `flatten` que cortava spans fora da grade e deixava a última célula ganhar, e `join_header`. Ficou o genérico `SpanCell<T>` / `flatten(nrows, ncols, header, cells) -> Option` / `header_text`: o `header_cells` da 0.5.0-b monta `SpanCell<Cell>` (span vertical 1) e o `spanned_header` desiste do `k` quando `flatten` devolve `None`. `header_text` herdou a regra do `join_header` ("o mesmo rótulo logo abaixo conta uma vez"), para a saída da 0.5.0-b não mudar. O campo de `Body::Grid` ficou com o nome da main, `header`. O alinhamento por coluna é uma função só (`column_aligns`) nos dois caminhos.
- **Estilo do cabeçalho:** cada nível usa o estilo da própria linha (como na main); um nível sem letras usa o do cabeçalho inteiro.
- **Consistência relaxada para as linhas.** No `tables-ii`, a geometria (com a 0.5.0-b) dá grades com o número de colunas certo e o de linhas errado: conta as linhas físicas de um cabeçalho quebrado ou de dois níveis (Chrome T1 8 contra 7 `TR`, T2 7 contra 6; LibreOffice tagged T9 7 contra 6) ou junta duas linhas de um rowspan (LibreOffice tagged T3 6 contra 7, com `Enfermagem Pedagogia` numa célula). As linhas são o que as tags sabem exatamente, então basta o mesmo número de colunas, mais as verificações de antes (toda palavra numa célula da mesma tabela, ordem de leitura). No corpus, isso só mudou tabelas do `tables-ii` com tags, todas para a grade do gabarito.
- **Saída contra a main** (Markdown e `--json` de todos os PDFs de `generated/*/out` e dos 4 terceiros): mudam só a T3 do `hard-tables` e as tabelas do `tables-ii` nos três produtores com tags, e, no LibreOffice sem tags, o negrito de células só com números numa linha toda em negrito (`População (mil hab.) / **2010**` → `/ 2010`, como no gabarito; efeito do achado 3).
- **`tables-ii`, células certas por tabela (contagem por linha e coluna):** Chrome 9/9 tabelas inteiras (242/242 células); Typst 8/9 (T9 fica layout); LibreOffice tagged 7/9 (T6 e T7: a faixa de duas colunas do achado 033, §6, põe uma palavra do texto no candidato e as tags desistem). Sem tags, nada muda em relação à main. Tabela completa no achado 033.

