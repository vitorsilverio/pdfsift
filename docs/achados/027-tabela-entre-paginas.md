# Achado 027: tabela cortada por quebra de página e célula em fonte mono

## Estado
- **Feito (0.4.0-f):** uma tabela que continua na página seguinte sai como **uma** tabela, na página onde começa (antes do `<!-- page: N -->` seguinte); o cabeçalho repetido é tirado; partes em layout continuam no mesmo bloco cercado, e partes curtas demais para virar grade sozinhas entram na grade do conjunto. JSON: um item `table`/`table_layout` com a página da primeira parte. Célula em fonte mono dentro de uma tabela fica na célula (código inline na grade), em vez de sair como bloco de código depois da tabela.
- **Não feito:** continuação que sozinha não é tabela (cabeçalho repetido + 1 linha num produtor de passo uniforme: menos de 3 linhas com corte, a parte fica em parágrafos); tabela que continua na coluna seguinte da mesma página; rótulo mesclado no topo da página seguinte.
- **Próximo sugerido:** quando a página anterior termina numa tabela e a seguinte começa com o mesmo cabeçalho, aceitar a parte curta sem o mínimo de 3 linhas (o cabeçalho já é a prova).

Data: 2026-11-30. Ferramentas: `pdfsift` (branch `agent/tabela-quebra`), PDFium chromium/8179, `pdfsift blocks --words`, `evals/answerability.py` com `pdftotext` 4.00. PDFs: os 24 de `tests/corpus/generated/*/out/` e os 4 de terceiros.

## Resumo

| tabela | produtor | antes | depois |
|---|---|---|---|
| hard-tables T3 (mescladas, p. 1 → 2) | LaTeX | 2 blocos de layout; o 2º repete as 2 linhas do cabeçalho e tem só `18,4 19,2 17,9 22,1`, depois do marcador da p. 2 | 1 bloco, `Margem 21,0 …` seguido de `18,4 …`, cabeçalho uma vez, antes do marcador da p. 2 |
| hard-tables T5 (várias linhas, p. 2 → 3) | Chrome | p. 2: bloco de layout (cabeçalho + linha 1); p. 3: grade com cabeçalho e linhas 2–4 | 1 grade 5×4, **20/20** células iguais ao `source.md`, antes do marcador da p. 3 |
| hard-tables T3, T5 | Typst, LibreOffice, LibreOffice marcado | não cortadas | iguais (byte a byte) |
| rich-text, linha `Código` (`cargo test`) | Typst, LibreOffice, LibreOffice marcado, Chrome | célula vazia + bloco de código `cargo test` depois da tabela | `` | Código | `cargo test` | fonte monoespaçada | ``, sem bloco de código |
| rich-text, linha `Código` | LaTeX | idem (a tabela é bloco de layout) | `Código   cargo test   fonte monoespaçada` dentro do bloco de layout |

Avaliação de respondibilidade (44 pares): pdfsift **43 → 44 intactas**; `ht-margem-liquida` (LaTeX) passa de "partida" a intacta. `pdftotext` e `pdftotext -layout` continuam partindo esse par. Saída total dos 18 PDFs da avaliação: 159 589 → 159 296 caracteres (o cabeçalho repetido e uma cerca a menos).

Diferença de Markdown em todo o corpus (28 PDFs): mudaram 7 arquivos, exatamente as linhas da tabela acima (hard-tables LaTeX e Chrome; rich-text nos 5 produtores). Os outros 21 (kitchen-sink, two-columns, images, os 4 de terceiros) saem byte a byte iguais. Também no JSON, as mesmas 7 mudanças. Efeito colateral visto: no LaTeX T3, as colunas do bloco de layout se deslocam 1 caractere (o avanço mediano usado para posicionar as colunas é medido sobre mais palavras).

## 1. Como as tabelas se partem

Medido com `blocks --words`:

- **LaTeX** (`longtable` do pandoc): a p. 1 termina em `21,0 23,9 20,5 27,8` e no rótulo `Margem` (0,60 em abaixo, achado 026); a p. 2 começa com o cabeçalho repetido inteiro: `1º semestre 2º semestre` (base 82,8), `Indicador` sozinho (0,60 em abaixo, centrado nas duas linhas do cabeçalho), `2023 2024 2023 2024`, e então `18,4 …` (base 111,7). Borda esquerda das duas partes: 79,1 pt nas duas (diferença 0,00 pt). O rodapé (número da página) já saiu como mobília.
- **Chrome** (`thead` repetido): a p. 2 termina no cabeçalho + a linha 1 (5 baselines, células centradas na vertical); a p. 3 começa com `Etapa … Prazo` (base 42,0) e as linhas 2–4. Borda esquerda 87,8 pt nas duas (0,00 pt).
- Typst e LibreOffice (ambos) não cortam nenhuma tabela do corpus.

Em ambos os casos a continuação é o **primeiro conteúdo** da página seguinte e a parte anterior é o **último** da sua página, e o cabeçalho se repete com as mesmas palavras nas mesmas posições x.

## 2. Regra

Por documento, antes da emissão (`markdown::table_chains`), com as tabelas de todas as páginas já detectadas (`table::detect_with`):

1. **Posição** (em `markdown.rs`, que sabe o que é emitido): a tabela que termina a página *p* — depois do seu último bloco só há definições de nota de rodapé, e nenhuma imagem é posta depois dela (`place_images`) — e a tabela que abre a página *p + 1* — antes do seu primeiro bloco só notas, e nenhuma imagem antes.
2. **Continuação** (`table::join`, puro): a borda esquerda das duas partes a no máximo `PART_X_TOL` (0,5 em; medido 0,00 pt), e
   - as primeiras linhas físicas da parte nova repetem as primeiras da tabela (mesmo texto, palavras começando no mesmo x a `PART_X_TOL`), com pelo menos uma dessas linhas de 2 palavras ou mais (uma palavra sozinha não basta como cabeçalho, mas pode estar dentro dele: `Indicador` do LaTeX); essas linhas saem; **ou**
   - sem cabeçalho repetido, as mesmas faixas vazias (colunas): mesma quantidade, cada uma sobrepondo a correspondente.
3. **Junção:** a parte nova é deslocada em y para baixo da anterior, pelo passo entre a última linha do cabeçalho e a primeira linha mantida (o passo de linha da própria tabela), ou, sem cabeçalho, pelo maior passo entre linhas das duas partes; e o conjunto é analisado de novo (`analyze`, o mesmo do achado 013). Por isso a parte do Chrome na p. 2, que sozinha tem só 2 linhas lógicas e era bloco de layout, entra na grade; e o rótulo `Margem` continua indo para a linha de `21,0` (a linha de baixo, agora `18,4`, deixa a faixa do rótulo livre).
4. **Conservador:** se alguma parte era grade e o conjunto não é uma grade com o mesmo número de colunas, nada é juntado (melhor duas tabelas certas que uma errada). Cadeias de 3 ou mais páginas são aceitas uma parte por vez.
5. **Emissão:** a tabela pertence à página onde começa: é emitida inteira na posição da primeira parte, antes do marcador da página seguinte; as partes seguintes não saem de novo. Com `--pages`, a primeira parte **selecionada** emite a si mesma e as seguintes (como a continuação de uma nota de rodapé, decisão 0005); se só a 2ª página é pedida, a sua parte sai sozinha, com o próprio cabeçalho. JSON: um item, com `page` da primeira parte.
6. **Coordenadas:** as palavras da parte nova ficam deslocadas dentro da tabela juntada; `table::locate` devolve a parte e a palavra nas coordenadas da página, e as células são montadas com os chars e links da página certa (desifenização e ênfase por char, achados 009 e 022).

## 3. Célula em fonte mono

**Observado.** O agrupamento põe `cargo test` (fonte mono) num bloco próprio, que a classificação trata como código; a detecção de tabelas excluía blocos mono (achado 013: tabela inteira em mono vira bloco de código), então a célula ficava vazia e o código saía depois da tabela, nos 5 produtores.

**Regra** (`table::detect_with`): blocos mono não formam candidatos (não ligam blocos lado a lado), mas **entram** numa tabela quando estão dentro da extensão dela (a mesma regra que absorve uma célula de rowspan). Na grade, a palavra mono sai como código inline (`inline.rs`, já existente). Uma tabela toda em mono continua sendo bloco de código (nenhum bloco não-mono para semear o candidato).

## Tolerâncias

| Constante | Valor | Motivo |
|---|---|---|
| `PART_X_TOL` | 0,5 em | borda esquerda das partes e início das palavras do cabeçalho repetido: 0,00 pt no LaTeX e no Chrome; só absorve arredondamento |
| reusadas | `BASELINE_TOL` 0,15, `MIN_GUTTER` 0,3, `MIN_STEP` 0,5 | achados 004 e 013 |

## Falhas conhecidas e não verificado

- **Parte curta sem tabela:** se a continuação tem só o cabeçalho e uma linha num produtor de passo uniforme (LaTeX, LibreOffice), ela não passa do mínimo de 3 linhas com corte (achado 013) e fica em parágrafos; a junção nem é tentada. Não ocorre no corpus.
- **Sem cabeçalho repetido**, duas tabelas diferentes com as mesmas colunas, uma no fim de uma página e outra no começo da seguinte, seriam juntadas (o cabeçalho da 2ª viraria linha de dados). Não ocorre no corpus; a regra das faixas iguais só foi exercitada em teste unitário.
- Tabela que continua na **coluna** seguinte (duas colunas na mesma página), legenda repetida ("Tabela 3 (continuação)") antes da parte nova, e mobília não removida no topo da página seguinte impedem a junção (não vistos).
- Só os dois cortes do hard-tables são reais; Typst e LibreOffice não cortam tabelas no corpus, e os 4 PDFs de terceiros não têm tabela cortada.

## Testes

- `src/layout/table.rs`: `a_repeated_header_is_dropped_when_parts_join` (inclui `locate`), `without_a_header_parts_join_only_with_the_same_columns`, `parts_at_another_x_do_not_join`, `a_monospace_cell_inside_a_table_joins_it` (e blocos mono lado a lado não viram tabela).
- `tests/tables.rs`: `tables_cut_by_a_page_break_are_joined` (em todo produtor do hard-tables: `18,4` logo depois de `Margem 21,0`, `Indicador` e `| Etapa |` uma vez; Chrome: grade inteira antes do marcador da p. 3, `--pages 3` dá só as linhas 2–4 com cabeçalho, `--pages 2` no LaTeX dá só a parte da p. 2, JSON com um item); `monospace_cells_stay_in_the_table` (rich-text, 5 produtores); `source_pipe_tables_come_out_cell_by_cell` sem a exceção do Chrome.

## Atualização (2026-12-08, 1.1.0): um pedaço por página

A junção continua igual na análise (colunas, cabeçalho, tipo da tabela), mas a emissão mudou: cada linha sai depois do marcador da sua página, num pedaço de tabela por página. Antes, a tabela inteira saía na página onde começava, e o experimento com agentes mostrou o custo disso (rodada 4, `evals/agents/diario.md`): na tabela HIRS/3 do guia KLM da NOAA, as linhas da p. 13 saíam na p. 12, e o `find` e os agentes citavam a página errada. O pedaço seguinte repete o cabeçalho só onde o PDF repete (`Shift::repeats_header`); senão, sua primeira linha é o cabeçalho, como na conversão daquela página sozinha. Os blocos de layout continuam inteiros na primeira página (uma linha de layout sozinha perde as colunas). O usuário decidiu tratar a mudança como correção na 1.1, não como quebra de contrato.
