# Achado 056: blocos de layout entre páginas saem em um pedaço por página

Data: 2026-12-10. Origem: seguimento do commit `5f8baaf` (tabela entre páginas, 1.1), que deixou os blocos de layout inteiros na primeira página. Ferramenta: pdfsift 1.2.0 (branch `agent/blocos-entre-paginas`).

## 1. Problema

Uma tabela unida entre páginas (`table::join`) é analisada inteira, mas desde `5f8baaf` cada linha da grade sai depois do marcador da própria página. Quando a análise da tabela inteira dá um **bloco de layout** (`Body::Layout`, texto em bloco cercado, colunas por x), ele continuava saindo inteiro na primeira página. Um agente que pergunta "em que página está X?" recebia a página errada para as linhas que estavam na seguinte. O comentário do código dava a razão: uma linha sozinha sob outro marcador perderia as colunas (LaTeX hard-tables: a linha `18,4` de `Margem`), porque `layout_text` calcula a coluna 0 e a largura de caractere a partir das linhas do bloco.

## 2. Medição (antes)

Os documentos do corpus que têm bloco de layout atravessando página são os que a suíte de snapshots cobre (corpus gerado e terceiros, todos os produtores). Só **um** muda de saída: `hard-tables/pandoc-lualatex` (LaTeX), tabela `Margem` com `Indicador / 1º semestre / 2º semestre`, p. 1-2. A última linha de números (`18,4 19,2 17,9 22,1`, a segunda linha da célula `Margem`) está na p. 2, mas saía na p. 1. Nenhum PDF de terceiros tem bloco de layout dividido; nos outros produtores da mesma tabela a análise dá grade (já dividida por página desde 1.1).

## 3. Algoritmo

- `TableItem::split_part(k)` para `Body::Layout`: para cada linha do bloco unido, a parte vem de `table::locate` na primeira palavra (linha sem palavras segue a anterior). O pedaço guarda o **intervalo de linhas** (`TableItem::layout_rows`), não linhas copiadas.
- `markdown::layout_piece_text(rows, range)`: `layout_text` é calculado sobre o bloco inteiro (mesma coluna 0 e mesma largura de caractere), e o pedaço é a fatia de linhas. Assim os pedaços se alinham entre si e com o bloco acima. O JSON `table_layout` usa a mesma função (`text` do pedaço; um nó por pedaço, `page` própria; aditivo, pois o esquema já permitia vários nós).
- `table_item` perde o ramo especial para layout (que mantinha o bloco inteiro na primeira página selecionada) e o parâmetro `selected`: com `--pages`, cada página mostra só o seu pedaço, como as grades. Legenda e notas seguem a regra das grades (legenda no primeiro pedaço, nota no último).
- Pedaço sem linhas (parte só com cabeçalho repetido) não gera nada.
- Sem tolerâncias novas: a geometria de partes é a de `table::join` (`PART_X_TOL`).

## 4. Resultado (depois)

| Documento | Mudou | Detalhe |
|---|---|---|
| `hard-tables/pandoc-lualatex` | sim | a linha `18,4 …` sai depois de `<!-- page: 2 -->`, num bloco cercado próprio, na mesma coluna dos números de `Margem` (alinhamento do bloco inteiro) |
| demais produtores de `hard-tables`, `tables-paged`, `tables-ii`, `third-party/*` | não | saída byte a byte igual |

Custo: +9 bytes no `.md` (5679 → 5688: uma cerca de abertura e de fechamento a mais, menos a linha movida). Corpus inteiro: variação de tokens desprezível (um bloco).

Testes: unit `a_joined_layout_block_is_split_into_pieces_that_line_up` (markdown.rs) e integração `a_layout_block_cut_by_a_page_break_follows_its_pages` (tests/tables_paged.rs, pula sem PDFium); snapshot `hard-tables/pandoc-lualatex.{md,json}`.

## 5. Limites

- Um pedaço de bloco de layout é uma linha só às vezes (como `18,4 …`): fora do contexto da linha de cima, o agente vê números sem rótulo. O rótulo (`Margem`) está na página anterior; antes a linha ficava junto dele mas com a página errada. Troca assumida: a página citada tem de estar certa.
- Não verificado: blocos de layout de mais de duas páginas (o código percorre as partes em geral, sem teste com PDF real) e `--pages` selecionando só a segunda página de um bloco de layout (coberto só por raciocínio: `split_part(j)` não depende das páginas selecionadas).
