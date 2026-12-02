# Achado 035: fuzzing das etapas puras e da extração

## Estado

- **Feito:** fuzzer determinístico das etapas puras (`src/fuzz.rs`, roda no `cargo test`); fuzzer do binário com PDFs mutados e PDFs hostis gerados no teste (`tests/fuzz_pdfs.rs`, processos filhos com tempo-limite); 6 defeitos corrigidos (abaixo); vigia de travamento (`src/watchdog.rs`) para PDFs que travam o próprio PDFium; regressões fixas (bomba de formulário, sumário cíclico).
- **Não feito:** cobertura dirigida (o gerador é aleatório, sem retroalimentação de cobertura); `columns::split` ainda leva 0,4–1,2 s (release) numa página de 14 000–38 000 palavras espalhadas: limitado, mas não linear (pares candidato × faixa); o servidor MCP termina (em vez de responder erro) quando o vigia dispara.
- **Próximo:** nada pendente nesta microtarefa; ver "Próximos passos".

- **Data:** 2026-12-02
- **Fontes:** PDFs sintéticos gerados pelos testes; `tests/corpus/generated/*/out/*.pdf` mutados byte a byte; comparação antes × depois em `tests/corpus/**` (34 PDFs).
- **Ferramenta:** `cargo test` (fuzzers novos), `pdfsift dump/blocks`, teste ignorado `fuzz::probe_file` (tempo por etapa de um PDF: `PDFSIFT_PROBE=x.pdf cargo test --release --bin pdfsift probe_file -- --ignored --nocapture`), PDFium chromium/8179.

## Resumo

| Defeito | Onde | Gatilho | Sintoma | Correção |
|---|---|---|---|---|
| 1 | `dump::print_bookmarks` | sumário com `/Next` de volta ao primeiro item | estouro de pilha (0xC00000FD) | mesmos limites de `convert::outline` (visitados, 10 000 entradas, 16 níveis) |
| 2 | `dump::dump_object` | formulário que se desenha | recursão sem limite | `MAX_FORM_DEPTH` = 64, como a extração |
| 3 | `group::lines_in` / `group::blocks` / `dominant_size` | página de texto girado: 88 000 chars, 38 000 linhas de base | travado (minutos) | métricas em cache; vizinhos e grupos por janela ordenada; mapa em `dominant_size`; fusão de índices limitada a 4000 grupos |
| 4 | `footnotes::in_note_area` | página com 16 000 blocos | 9 s em release | área de notas calculada uma vez por página (17 ms) |
| 5 | PDFium `FPDF_LoadPage` | formulário X1 que chama `/X1 Do` duas vezes (PDF de 1 KB) | travado para sempre, em todo comando | vigia: sem progresso por 60 s → `error:` e código 1 |
| 6 | `columns::columns_of` | página com 2085 faixas candidatas e 29 349 faixas | 12,6 s em release | linhas cobertas por somas de prefixo, O(1) por par (0,43 s) |

Saída Markdown e `--json` dos 34 PDFs do corpus (gerado + terceiros): idêntica byte a byte antes × depois das correções 3, 4 e 6 (as únicas que tocam a conversão); depois da fusão com a `main` (0.6.0-a/c/d/e), os snapshots (`tests/snapshots.rs`) passam sem regravação.

## 1. Os dois fuzzers

**Etapas puras** (`src/fuzz.rs`, `fuzz_pure_stages`): gerador SplitMix64 com semente fixa produz `PagePrimitives` hostis (prosa em 1 ou 2 colunas, listas, código, tabelas com e sem tags e spans de até 1000, notas, mobiliário, figuras, milhares de glifos no mesmo ponto, glifos espalhados, Unicode estranho: RTL, combinantes, U+0000, U+FFFE, sentinelas de Markdown), com geometria trocada por valores extremos (0, −0, 1e30, `f32::MAX`) e, em parte dos casos, NaN/±∞ (fora do contrato da extração, de propósito). Cada caso passa por `layout_document`, `markdown::render`, `json::document`, e pelos auxiliares puros de `figures`, `decorative`, `toc` e `place_images`, com opções e sumário também hostis (níveis 0 e `usize::MAX`, páginas inexistentes). Cada caso roda numa thread com `catch_unwind` e limite de 20 s; a falha imprime a semente. 300 casos por padrão (~10 s em debug); `PDFSIFT_FUZZ_CASES`, `PDFSIFT_FUZZ_SEED`.

Desde a fusão com a `main`, os chars também recebem direções de leitura (`Direction::Up/Down/UpsideDown/Other`, em corridas e soltos) e as páginas um `Frame` hostil (caixas com NaN, 1e30, `f32::MAX`; `/Rotate` 45, −90, `i32::MIN`), o que passa por `turned::lay_flat`; os auxiliares puros de `frame` (`point`, `vector`, `rect`, `turned`, `contains`, `direction`, `across_scale`, `page_turn` com contagens enormes) são chamados com valores extremos.

Resultado: 20 000 casos (release) sem pânico, antes e depois da fusão (caso mais lento: 42 ms). As etapas puras já eram defensivas (`total_cmp`, `get`, `saturating_*`); os gargalos só apareceram com o volume de um PDF real (seção 3).

**Binário** (`tests/fuzz_pdfs.rs`, `fuzz_hostile_pdfs`; regressões fixas em `form_bomb_ends_with_an_actionable_error`): metade dos casos é um PDF do corpus com mutações (bytes trocados, truncamento, número trocado por valor extremo, trecho apagado/duplicado/zerado, palavra-chave quebrada: `endstream`, `/Length`, `/Kids`, `xref`…); a outra metade é um PDF escrito pelo teste com fluxo de conteúdo **sem compressão**, para que as mutações atinjam os operadores: todo operador de texto (`Tf` com tamanho 0, negativo, 1e39; `Tm`/`cm` degenerados; `Tz`, `Tr` 0–8, `TJ` com kerning de ±3000, cadeias com bytes de controle e BOM UTF-16 truncado, corridas de 20 000 glifos), 5000 `q`/`Q` desbalanceados, conteúdo marcado (`ActualText`, `Artifact`, MCID −1 e 2³¹−1, `EMC` sobrando), formulários que se chamam, fonte Type3, imagens com tamanho declarado mentiroso e filtros DCT/JPX/CCITT/JBIG2 com dados aleatórios, árvore de páginas que se contém, `/Count` errado, `MediaBox`/`CropBox`/`/Rotate` absurdos, sumário e árvore de estrutura cíclicos, `/Link` com `Rect` e URI estranhos, xref e `startxref` errados. Cada caso roda **um** comando (`pdfsift x.pdf` com ou sem `--json`/`--no-images`, `info`, `toc`, `blocks`, `dump --marks --paths`) num processo filho, porque um travamento dentro do PDFium não pode ser interrompido e uma falha nativa derrubaria o executor de testes. Falha: pânico, morte sem código, código fora da decisão 0007 (0, 1, 3, 4), linha de stderr que não é `warning:`/`error:`, travamento em etapa do próprio pdfsift, ou mais de 60 s. O corpus mutado inclui `tests/corpus/encrypted/*.pdf` (RC4 40/128, AES-128/256, achado 036), e 30 % dos casos passam `--password` certa (`usuario`), errada, vazia ou com não-ASCII. O PDF de um caso que falha fica em `target/tmp/fuzz_pdfs/case-<semente>/`. 48 casos por padrão em 4 processos paralelos; `PDFSIFT_FUZZ_PDF_CASES`, `PDFSIFT_FUZZ_PDF_SEED`.

## 2. Defeitos 1–2: recursão no `dump`

`convert::outline`, `tags` e `layout::extract` já tinham limites (visitados, `MAX_DEPTH` 64), mas o `dump` tinha cópias próprias sem limite. Caso 3039829188181104664 (sintético, 3 itens de sumário, o último com `/Next 10 0 R`): `thread 'main' has overflowed its stack`, código 0xC00000FD. Consequência: toda recursão sobre estrutura do PDF passa pelos mesmos limites; as constantes do sumário agora são `pub(crate)` em `convert`.

## 3. Defeito 3: agrupamento quadrático

Caso 7164858835918230322: página 2 com `Tm` girado e formulários aninhados; PDFium dá 88 102 chars, 38 188 palavras, quase uma linha de base por palavra. Medido por etapa (release): colunas 1,2 s, `lines_in` sem terminar em minutos, `blocks` 3,1 s.

- `lines_in`, passo 2 (fusão de índices/expoentes): comparava todo par de grupos **recalculando** `cluster_metrics` (que percorre o grupo e calcula o tamanho dominante) a cada par: O(grupos × palavras). Agora as métricas ficam em cache e só o grupo que recebeu uma fusão é recalculado; o passo é pulado acima de `MAX_SCRIPT_CLUSTERS` = 4000 grupos numa região (páginas reais: no máximo algumas centenas de linhas por região).
- `lines_in`, passo 3 (`has_neighbour`): cada linha percorria todas as outras. Agora as linhas ficam ordenadas pela base e cada uma olha só a janela `±MAX_LEADING × tamanho`, que contém todo vizinho possível: mesmo resultado.
- `blocks`: cada linha percorria todos os grupos e refazia a união das caixas de cada grupo. Agora a caixa de cada grupo fica em cache e os grupos abertos ficam num `BTreeSet` pela base da última linha; uma linha só consulta os grupos até `MAX_LEADING × tamanho / (1 − SIZE_TOL)` acima, porque `joins` recusa qualquer passo maior (mesmo tamanho dentro de 5 % e passo ≤ `MAX_LEADING` × o maior tamanho). Se o grupo mais próximo está mais longe que isso, o resultado antigo também era "novo bloco": mesmo resultado. Grupos com base não finita entram sempre como candidatos; tamanho não positivo nunca junta.
- `dominant_size`: lista percorrida por bucket (quadrática com milhares de tamanhos distintos) → `BTreeMap`; o desempate pela chave já tornava o resultado independente da ordem.

Depois: `lines_in` 30 ms, `blocks` 16 ms, documento inteiro 3,2 s (release, com extração).

## 4. Defeito 4: área de notas quadrática

Caso 9373612245609009818: página com 16 690 linhas em poucos blocos e outra com milhares de blocos; `markdown::render` levava 9,6 s, 9,2 s dos quais em `footnotes::apply`. `in_note_area(page, bi)` percorria todos os outros blocos chamando `has_figure` (todas as palavras) e `note_sized` (todos os chars, por `tagged_note`) e era chamada duas vezes por bloco. Agora `note_area(page)` calcula as marcas por bloco uma vez e compara só candidatos × bloqueadores: 17 ms.

## 5. Defeito 5: PDF que trava o PDFium (bomba de formulário)

Casos 13598524742725382573 e 461893625688031922 travavam já em `doc.pages().get(0)`. Reduzido a 7 objetos (`tests/fuzz_pdfs.rs`, `bomb_pdf`):

| X1 chama X1 | Resultado (`dump`, release) |
|---|---|
| 1 vez | termina; 90 linhas (PDFium corta pela profundidade) |
| 2 vezes | não termina em 30 s |
| X1 → X2 → X1, 2 a 4 vezes | não termina em 30 s |

PDFium (chromium/8179) não detecta o ciclo de formulários: expande até o limite de profundidade, 2^profundidade vezes, dentro de `FPDF_LoadPage`. Nada no Rust pode interromper essa chamada, e a trava global do PDFium (`thread_safe`) bloqueia qualquer outra. Um PDF de 1 KB travava **todos** os comandos (`toc` escapa quando há sumário, pois não carrega página).

Correção: `src/watchdog.rs`. Uma thread vigia o **progresso**, não o tempo total: os laços por página (`analyze_document`, `scan_notes`, `collect_images`, `dump`) chamam `watchdog::tick(página)`; sem tick por `STALL` = 60 s, o processo imprime

```
error: gave up on x.pdf: no progress for 60 s on page 1; the PDF is damaged or built to stall PDF readers (e.g. a form that draws itself repeatedly); open it in a PDF viewer, or print it to a new PDF and convert that
```

e sai com código 1 (PDF estragado, decisão 0007). Um documento longo nunca é cortado (cada página renova o prazo); a página mais lenta do corpus leva bem menos de 1 s. `PDFSIFT_STALL_SECS` muda o limite (0 desliga); os testes usam 2 e 10 s. No `mcp`, o vigia fica ocioso entre pedidos (`watchdog::idle`); um pedido travado encerra o servidor, porque toda chamada seguinte ao PDFium travaria também. Como a página só é carregada dentro do iterador de `pages()`, o tick anuncia a página seguinte antes de carregá-la.

O teste do binário trata a mensagem do vigia **com página** como resultado aceito (o PDFium travou), e **sem página** como falha (travamento numa etapa do próprio pdfsift, depois da extração).

## 5b. Defeito 6: faixas vizinhas quadráticas

Caso 2986302075244761345 (sintético, 19 438 chars, 13 891 linhas de página): `columns::split` levava 12,7 s (release); o vigia do teste (10 s, em debug) disparou **sem página**, isto é, numa etapa do próprio pdfsift. `stripes` deu 29 349 faixas e 2085 candidatas; `columns_of` contava, para cada par (candidata, faixa), as linhas cobertas percorrendo-as. Com somas de prefixo de `has_left`/`has_right` a contagem é O(1): 0,43 s, mesmo resultado.

## 6. Desempenho em escala (etapas puras, release)

| Entrada | layout | Markdown | JSON |
|---|---|---|---|
| 1 página, 16 000 chars em prosa densa | 7 ms | 15 ms | — |
| 1 página, 16 000 chars espalhados | 65 ms | 85 ms | — |
| 100 páginas de prosa em 2 colunas | 37 ms | 100 ms | 100 ms |
| 400 páginas | 210 ms | 600 ms | 570 ms |
| 1600 páginas | 780 ms | 2,0 s | 3,9 s |

Quase linear; o JSON cresce um pouco mais rápido (7× para 4× páginas), sem risco de travamento.

## 7. Falha silenciosa intermitente (questão aberta 17)

O coordenador viu duas vezes, sob carga, o binário sair com código ≠ 0 e stderr vazio (`tests/footnotes.rs` com USGS e `tests/figures.rs` com hard-tables Typst). Nos ~4000 casos deste fuzzer (4 processos paralelos, binários debug e release), nenhuma saída sem código nem código fora de 0/1/3/4 apareceu com stderr vazio; o único código nativo visto foi 0xC00000FD (estouro de pilha, defeito 1), sempre **com** a mensagem do Rust no stderr. Tentativa dirigida: 144 conversões (12 processos paralelos × 12, debug, `--no-images`) alternando USGS fs20243057 e hard-tables Typst: todas código 0, stderr vazio. Não reproduzido. Inferência (não verificada): um estouro de pilha do Rust imprime sua mensagem, então stderr vazio aponta para falha nativa (0xC0000005 no PDFium) ou para o processo morto de fora; o fuzzer agora registraria o código (qualquer código fora de 0/1/3/4 é falha com o código impresso).

## 8. Resultados

| Execução | Casos | Falhas |
|---|---|---|
| `fuzz_pure_stages`, release, antes e depois da fusão | 20 000 + 20 000 | 0 |
| `fuzz_hostile_pdfs`, release, primeira rodada | 600 | 1 estouro de pilha (defeito 1/2), 4 travamentos (defeitos 3 e 5) |
| idem, depois das correções 1–5 | 1000 | 1 travamento em etapa própria (defeito 6) |
| idem, depois da fusão (rotação, cifrados, `--password`) | 1500 | 0 (caso mais lento 18,6 s, com progresso) |
| `cargo test` padrão | 300 + 48 | 0 (~10 s + ~11 s em debug) |

## 9. Próximos passos

- `columns::stripes` + `consistent` em páginas de dezenas de milhares de palavras espalhadas (1–2 s release, ~15 s debug): limitar o número de faixas fechadas avaliadas.
- MCP: rodar cada pedido num processo filho, para responder erro em vez de encerrar quando o PDFium trava.
- Fuzzing guiado por cobertura (cargo-fuzz/libFuzzer) numa máquina Linux, com os mesmos geradores como sementes.
