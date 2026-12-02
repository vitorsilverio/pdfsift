# Achado 039: exportação do Google Docs (entrelinha 1,5, tabela com fios e células acolchoadas, fração)

## Estado

- **Feito (branch `agent/gdocs`):** passo de linha medido nas linhas que quebraram (`group::Leading`, `wrap_steps`); linha que muda de tamanho no meio do parágrafo continua o bloco; linhas de tabela com fios e células acolchoadas juntam-se (`table::RULED_MERGE_GAP`, tags); grade completa das tags substitui o bloco de layout; fração em destaque em forma linear (`layout::math`); documento `loose-layout` (Chrome, HTML escrito à mão) e `tests/loose_layout.rs`.
- **Não feito:** tabela do Google Docs que atravessa a página (a junção do achado 027 refaz a geometria e ignora as tags: linhas quebradas viram linhas extras com a 1ª coluna vazia); tabela com células vazias nas tags (coluna só de cor) continua bloco de layout; tabela com fios e células acolchoadas **sem tags** só junta linhas de uma linha (o caixa exige um fio abaixo da linha de baixo).
- **Próximo:** junção entre páginas guiada pelas tags; ver "Próximos passos".

- **Data:** 2026-12-02
- **Fontes:** um PDF real de empresa exportado do Google Docs (produtor "Skia/PDF m160 Google Docs Renderer", com tags, Carta, 21 páginas), **não versionado** (confidencial: aqui só a descrição genérica); `tests/corpus/generated/loose-layout/out/chrome.pdf` (novo); `tests/corpus/generated/*/out/*.pdf`.
- **Ferramenta:** `pdfsift dump`/`blocks`, PDFium chromium/8179 via pdfium-render 0.9.6; `pdftotext` 4.00 (Xpdf, Git for Windows) para comparação.

## Resumo

| Problema (PDF real) | Causa | Correção | Antes | Depois |
|---|---|---|---|---|
| Tabela 6×3 de códigos de prefixo (p. 3) sai um parágrafo por célula | linhas de uma linha a 2,85 em, 1,95 em entre núcleos > `MERGE_GAP` 1,5 em: cada linha é um grupo de 3 blocos, abaixo de `MIN_MULTI_ROWS` | grupos separados por um fio que cobre a largura comum, sem nada no vão, e (todas as palavras numa mesma `Table` das tags, ou linhas encaixotadas por fios) | 18 parágrafos | tabela GFM 6×3 igual à da página |
| Cada linha de parágrafo vira um bloco | entrelinha 1,5: 1,72 em > `MAX_LEADING` 1,45 em | passo medido nas linhas que quebraram, por tamanho; até 1,15× o passo | parágrafos inteiros só quando a linha seguinte começava em minúscula; na p. 3, dois dos sete itens numerados partidos ao meio | um parágrafo por item |
| Parágrafo que passa de 12 a 11 pt no meio da 2ª linha | `same_size` | a linha continua o bloco se sua 1ª palavra tem o tamanho da linha anterior (ou a anterior termina no tamanho desta) | dois parágrafos | um |
| Fração em destaque (p. 14) | numerador e denominador a 1,34 em: um bloco; `X =`, `(`, `)`, `× 100` blocos soltos | `layout::math::linear_fractions` | "num den" / "X =" / "× 100" / "(" / ")" | `X = ((num) / (den)) × 100` |

No documento inteiro (21 páginas): **10 tabelas** com fios, 3 delas atravessando a página. Antes (main 77b3b3c): 3 grades GFM (a matriz 13×6 e duas pequenas, com linhas a < 1,5 em), 2 blocos de layout truncados (as linhas finais viravam parágrafos) e 5 tabelas inteiras em parágrafos soltos, uma célula por parágrafo. Depois: 7 tabelas de uma página como grade GFM completa; o bloco de layout com células vazias agora completo; as 3 tabelas entre páginas com a parte da 1ª página certa e a continuação imperfeita (ver Falhas). Parágrafos: o passo de 1,72 em aparece em 160 pares de linhas a 12 pt, em todas as páginas de texto; antes, só o "começa em minúscula" do Markdown (achado 011) remendava parte deles, e os itens de lista saíam com cada linha de continuação num parágrafo à parte (p. 11). O Markdown caiu de 944 para 638 linhas.

Corpus: só `tables-ii/pandoc-typst` muda (tabela 9: bloco de layout → grade GFM idêntica ao `source.md`, ver 4). Os outros 30 PDFs: Markdown e JSON idênticos.

## 1. A tabela: geometria e tags

Observado na p. 3 (`dump --paths`, `blocks`):

- **Fios:** 7 fios horizontais de 2 pt (x 110–566, y 529,5 … 700,5, passo 28–29 pt) e 4 verticais de 2 pt de largura e 174 de altura; 3 retângulos de fundo nas células do cabeçalho. `extract::page_rules` já aceitava os horizontais (altura ≤ 3 pt); os verticais não são lidos (não fizeram falta).
- **Texto:** 10 pt, cada célula um bloco de uma linha; colunas 2 e 3 começam em x = 178,8 e 290,6 exatos, a 1ª é centrada. Passo entre linhas: 28,5 pt = 2,85 em; núcleo (0,9 em) a núcleo: **1,95 em**. O achado 013 mediu 0,18–0,85 em dentro de uma tabela e ≥ 4,79 em entre tabelas, daí `MERGE_GAP` 1,5.
- **Tags:** `Table > TR > TH|TD > P mcid` — cada célula tem um `P` (às vezes vários: linhas vazias para centrar na vertical). `collect_struct_cells` já desce pela subárvore: as palavras tinham `struct_cell` certo. As tags estavam boas; o candidato geométrico é que nunca se formava, e `tagged::rebuild` só roda sobre um candidato.

Hipóteses descartadas pela medida: retângulos de 2 pt (são lidos como fios), células ignoradas por blocos partidos (cada célula era exatamente um bloco).

**Regra (`table::candidates`):** dois grupos de blocos lado a lado, mais distantes que `MERGE_GAP`, são uma tabela quando

1. todas as palavras deles e de toda linha no vão estão numa mesma `Table` das tags (a qualquer distância); ou
2. sem tags: até `RULED_MERGE_GAP` = 3,0 em, um fio cobre `RULED_COVER` = 90 % da largura comum no vão, nada mais está no vão, e há fio também acima do grupo de cima e abaixo do de baixo (linhas encaixotadas).

Um fio no vão não basta. Na primeira tentativa (só fio + vão vazio) duas regressões no corpus mostraram por quê: `tables-ii` LaTeX (o fio de baixo da tabela 8, booktabs, é o único entre ela e a tabela 9 sem fios, a 2,6 em: as duas viravam um bloco de layout) e `images` Chrome p. 3 (prosa partida por um ícone na linha, logo acima do fio de cima de uma tabela). O caixa (fio acima e abaixo) recusa as duas. Mas uma linha alta, com uma célula quebrada em várias linhas, não tem fio a 3 em do seu grupo lado a lado (as outras linhas da célula não estão lado a lado): no PDF real a tabela da p. 6 caía. Daí as tags: no Google Docs, a linha quebrada no vão pertence à mesma `Table`.

**Linha quebrada sob a última linha:** um bloco de uma linha logo abaixo do grupo (até `RULED_MERGE_GAP`), dentro da largura dele e na mesma `Table` das tags, entra no candidato (o `CONT_GAP` de 0,5 em não alcança 1,72 em). Sem a exigência de estar logo abaixo, o hard-tables Chrome p. 2 (tabela entre páginas) perdia a junção.

**Grade das tags no lugar do layout (`tagged::rebuild`):** com linhas quebradas a 1,72 em e linhas da tabela a ~2,9 em, a geometria não separa linha de célula de linha da tabela (`GAPPED_RATIO`) e dá bloco de layout. A decisão 0009 só deixava as tags valerem sobre layout com célula mesclada. Agora valem também quando **toda linha das tags tem uma célula em cada coluna** (grade completa, sem ambiguidade de célula vazia) e a ordem das tags confere com a página (`reads_in_order`). No corpus isso muda uma tabela (ver 4).

## 2. Entrelinha 1,5

- Corpo 12 pt Arial: passo entre linhas de um parágrafo **1,72 em** (20,7 pt = 1,15 × 1,5 × 12: a entrelinha "1,5" do Google Docs sobre a altura de linha 1,15 da Arial); entre parágrafos **2,56 em** (+10 pt de espaço depois). O Chrome com `line-height: 1.725` dá 1,69/1,75 alternados (arredondamento a 0,75 pt).
- `MAX_LEADING` (1,45 em, achado 004) vem de produtores com entrelinha simples (1,12–1,31 em). Subir a constante juntaria linhas de tabela do Chrome (1,50) e do Typst (1,75) e parágrafos a 1,79 em.

**Regra (`group::wrap_steps`, `Leading::from_wraps`):** um par de linhas consecutivas (a de baixo é a próxima linha que se sobrepõe na horizontal) conta como **quebra** quando a 1ª palavra da linha de baixo não caberia na de cima: `direita(cima) + 0,17 em + largura(1ª palavra) > direita da região`. Mesmo tamanho, sem monoespaçada, a de baixo não é item de lista e começa onde a de cima começa (ou até 3 em à esquerda: recuo da 1ª linha; ou sob o texto do item: recuo pendente). A última linha de um parágrafo é curta, então o passo para o próximo parágrafo quase nunca entra. Por tamanho de fonte, no **documento inteiro** (uma página pode ter poucas quebras): mediana dos passos, com ≥ `MIN_WRAPS` = 3 amostras e pelo menos metade a ±`PITCH_TOL` 0,05 em da mediana; o bloco aceita até `PITCH_SLACK` = 1,15 × a mediana, nunca menos que `MAX_LEADING`. Passos acima de `MAX_WRAP_PITCH` = 2,6 em não contam (entrelinha dupla do Word: 2,3–2,44 em; não verificado).

- PDF real: 160 quebras a 12 pt, mediana 1,72 → limite 1,98 em (parágrafos a 2,56: separados).
- Corpus: o Typst tem mediana 1,31 → limite 1,51 em; nenhum bloco muda (linhas de tabela a 1,75, parágrafos ≥ 1,79). Os outros produtores ficam abaixo de 1,45/1,15.

A medida corre entre a formação das linhas e a dos blocos: `layout_document` agora forma regiões e linhas de todas as páginas, mede, e só então agrupa os blocos.

**Tamanho que muda no meio do parágrafo.** Um parágrafo do PDF real tem as duas primeiras palavras da 2ª linha a 12 pt e o resto a 11 pt (estilo trocado pelo autor no meio do parágrafo): o tamanho dominante da linha é 11 e `same_size` partia o bloco. A linha continua o bloco quando a 1ª palavra dela tem o tamanho da linha anterior, ou a última palavra da anterior tem o tamanho dela.

Efeito colateral visto: no PDF real esse mesmo parágrafo é um `H2` nas tags e no sumário (o autor aplicou estilo de título a um parágrafo longo); inteiro, ele casa com a entrada do sumário e sai como `##`. É o que o documento diz.

## 3. Fração em destaque

Observado na p. 14: equação "NOME = ( fração ) × 100" num só `P` (mcid 14), fonte CambriaMath (letras itálicas matemáticas, U+1D400 em diante: pares substitutos, corrigido no main em 46b79a4; dobradas para letras comuns em adc0c48, decisão 0010).

- Barra de fração: um retângulo cheio de 257 × 2 pt (x 221–478), no mesmo mcid; entra em `page_rules`.
- Numerador e denominador a 8,5 pt, centrados na barra (centros a < 0,1 em do dela); linha de base do numerador 0,25 em acima do topo da barra, do denominador 0,86 em abaixo do pé. A barra é 1,0 em mais larga que o denominador.
- `NOME =` e `× 100` a 12 pt e parênteses a 22,5 pt, todos com o núcleo (base − 0,7 em … base + 0,2 em) atravessando a barra; vãos até a próxima peça 0,19–0,30 em; os parênteses encostam nas pontas da barra (1,5 de 5 pt).
- `pdftotext -layout` dá letras soltas em três linhas; `pdftotext` simples, só os acentos e os parênteses.

**Regra (`layout::math::linear_fractions`, depois dos blocos):** uma régua é barra de fração quando há exatamente uma linha com a base até `NUM_ABOVE` = 0,6 em acima dela e uma até `DEN_BELOW` = 1,3 em abaixo (contam só linhas com mais da metade da largura sobre a barra: os parênteses não), do mesmo tamanho, centradas na barra a `CENTRE_TOL` = 1 em, barra no máximo `BAR_OVERHANG` = 2 em mais larga, ambas dentro das pontas da barra a `INSIDE_TOL` = 0,5 em, os blocos delas sem outras linhas, e nada ao lado a `CLEAR` = 3 em: nenhuma outra régua na mesma altura e nenhuma linha (fora as do eixo) na altura do numerador ou do denominador. As peças do eixo de cada lado são encadeadas até `SIDE_GAP` = 1,5 em. Tudo vira um bloco de uma linha: `X = ((num) / (den)) × 100`, com o tamanho da peça do eixo que tem letras ou dígitos; as palavras movidas perdem os chars (senão o numerador, acima do eixo, viraria sobrescrito).

`INSIDE_TOL` veio do arXiv 2509.23299 (LaTeX): em `1/(t−r) ∫_r^t`, o limite inferior da integral fica na linha de base do denominador e a linha passa da barra; sem ela a equação virava `(1) / (t − r r)`. Com ela, sai como antes. A cláusula `CLEAR` veio de outra regressão: no Chrome (kitchen-sink, hard-tables) o fio sob o cabeçalho é um segmento por célula (achado 030), e cada cabeçalho sobre o seu segmento com a 1ª célula embaixo parecia uma fração.

## 4. Corpus e snapshots

- **Novo `loose-layout`** (`tests/corpus/generated/loose-layout/`): `chrome.html` escrito à mão e impresso pelo Chrome (novo gancho `chrome.html` em `scripts/gen-corpus.sh`, sem cabeçalho e rodapé do Chrome; os outros produtores são pulados; `source.md` é só a verdade de referência). Imita a exportação: Arial 12 pt, entrelinha 1,725, 10 pt depois do parágrafo; tabela 6×3 com fios de 2 pt, células com 7,5 pt de margem vertical (passo 2,85 em a 10 pt), 1ª coluna centrada, cabeçalho em negrito com fundo cinza, uma linha com célula quebrada; parágrafo que cai para 11 pt no meio; fração com letras itálicas matemáticas em Cambria Math, barra de 2 pt (borda CSS), parênteses de 22,5 pt.
  - O Google Docs também renderiza com o Skia e as tags do Chrome para `<td><p>` são `TD > P > NonStruct`, como as do Google Docs (`TD > P`). **É uma aproximação:** não dá para gerar um PDF do Google Docs offline. Diferenças conhecidas: o Chrome põe um `NonStruct` entre `P` e o conteúdo, marca `/Scope` e `/Headers`, e alterna o passo 1,69/1,75 em vez de 1,72 fixo.
  - `tests/loose_layout.rs`: o Markdown inteiro (sem comentários) é igual ao corpo do `source.md`.
- **`tables-ii/pandoc-typst.{md,json}`:** a tabela 9 (larga, sem fios, cabeçalhos quebrados em "Popula- / ção 2010") era bloco de layout; as tags do Typst dão a grade completa e ela sai igual à do `source.md`. Mudança intencional (seção 1).
- Snapshot novo `loose-layout/chrome.{md,json}`; com as letras itálicas matemáticas dobradas (adc0c48) a fórmula sai `T = ((correções feitas no período) / (entregas feitas no mesmo período)) × 100`. Nenhum snapshot existente muda pela dobra (o corpus não tinha char acima de U+FFFF).
- `tests/figures.rs` lista o documento novo (0 figuras); `tests/toc.rs` aceita "1 page" (é o primeiro documento de uma página do corpus).

## 5. Comparação com o pdftotext

Na p. 3 o `pdftotext` (sem `-layout`) já junta as linhas dos parágrafos, mas a tabela sai como sequência de células sem estrutura e o `-layout` a alinha por colunas sem dizer o que é cabeçalho. Antes desta mudança o pdfsift perdia nos parágrafos (cortes no meio) e empatava ou perdia na tabela; agora dá parágrafos inteiros, a tabela como GFM e a fórmula legível, que o `pdftotext` embaralha.

## Falhas conhecidas

- **Tabela entre páginas** (p. 6 → 7 e p. 11 → 12 do PDF real): `table::join` (achado 027) analisa de novo a geometria das partes juntas e ignora as tags; as linhas quebradas das células viram linhas extras com a 1ª coluna vazia, e a parte da p. 7, sem cabeçalho repetido nem as mesmas faixas vazias, sai como grade à parte com a 1ª linha de dados no cabeçalho.
- **Células vazias** (p. 11: uma coluna só de cor): as tags têm a célula mas sem palavras, a grade das tags não é "completa" e fica o bloco de layout.
- Tabela com fios sem tags e linhas altas: não junta (o caixa exige fio a 3 em abaixo do grupo lado a lado).
- Fração com numerador ou denominador em mais de uma linha, frações aninhadas, frações em linha de texto: não tratadas (ficam como antes).

## Próximos passos

- `table::join` usar a grade das tags quando todas as partes vieram delas (mesma `Table` em páginas seguidas, mesmas colunas).
- Grade das tags com células vazias quando as colunas medidas nas linhas completas dão a posição sem ambiguidade.
- Validar `MAX_WRAP_PITCH` e `PITCH_SLACK` em entrelinha dupla real (Word, ABNT) e em HTML com `line-height: 1.5`.
