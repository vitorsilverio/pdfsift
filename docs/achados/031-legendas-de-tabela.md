# Achado 031: legendas de tabela

## Estado
- **Feito (0.5.0-c):** `captions::find_tables` (puro) acha a legenda de cada tabela; `markdown.rs` a tira do fluxo e a emite como parágrafo próprio logo antes da tabela (grade e bloco de layout, também na tabela juntada entre páginas, com uma legenda só); `--json` ganhou `caption` em `table` e `table_layout` (sem repetir a legenda como `paragraph`). Uma legenda `(continued)/(continuação)` no topo da página seguinte não impede a junção do achado 027 e não sai de novo. Testes unitários em `captions.rs` e de integração em `tests/table_captions.rs`. 33/33 legendas certas, 0 falsos positivos; o `toc` não mudou.
- **Não feito:** legenda abaixo sem rótulo; legenda partida em blocos acima da tabela (só o bloco mais próximo e os que vêm depois dele); legenda em outra coluna ou página que não seja a da tabela; uso das tags `Caption` (Chrome, Typst, LibreOffice marcado; achado 006 item 8).
- **Próximo:** quando entrar no corpus uma tabela com legenda abaixo ou uma legenda "(continuação)" real (microtarefa e, `tables-ii`), conferir as regras dos passos 4 e 6 com dados reais.

Data: 2026-11-30. Ferramentas: `pdfsift` (branch `agent/legenda-tabela`), PDFium chromium/8179, `pdfsift blocks`, um `eprintln!` temporário em `markdown::build` (para cada tabela, os blocos acima e abaixo que se sobrepõem a ela em x: vão em em, estilo, linhas, desvio do centro). PDFs: os 24 de `tests/corpus/generated/*/out/` e os 4 de terceiros (ACM 2502.12447, Word 2509.09931, ICASSP 2509.23299, USGS fs20243057).

## Resumo

| documento | produtor | tabelas | com legenda (fonte) | certas | erradas | falsos positivos |
|---|---|---|---|---|---|---|
| hard-tables | Chrome | 6 | 5 | 5 | 0 | 0 |
| hard-tables | LibreOffice | 6 | 5 | 5 | 0 | 0 |
| hard-tables | LibreOffice marcado | 6 | 5 | 5 | 0 | 0 |
| hard-tables | LaTeX | 6 | 5 | 5 | 0 | 0 |
| hard-tables | Typst | 6 | 5 | 5 | 0 | 0 |
| kitchen-sink | Chrome, LibreOffice, LaTeX, Typst | 1 cada | 1 cada | 4 | 0 | 0 |
| rich-text | 5 produtores | 1 cada | 0 | – | – | 0 |
| images | Chrome, LaTeX, Typst (tabela de ícones) | 1 cada | 0 | – | – | 0 |
| two-columns | 5 produtores | 0 | 0 | – | – | 0 |
| arXiv Word 2509.09931 | Word | 2 | 2 (`TABLE I`, `TABLE II`) | 2 | 0 | 0 |
| arXiv ICASSP 2509.23299 | LaTeX | 2 | 2 (`Table 1:`, `Table 2:`) | 2 | 0 | 0 |
| ACM 2502.12447, USGS | – | 0 | 0 | – | – | 0 |
| **total** | | | **33** | **33** | **0** | **0** |

Parágrafos que começam com o rótulo e não são legenda: ICASSP `Table 1 reports the DNSMOS…` (p. 3) e `Table 2 further compares WER…` (p. 4, logo abaixo da Table 2). Os dois continuam parágrafos. Na hard-tables T6 (sem legenda) o bloco acima é o parágrafo justificado; na rich-text é a frase de introdução `E dentro das células de uma tabela:`. Nenhum dos dois foi pego.

Diferença na saída em todo o corpus (28 PDFs, Markdown e JSON): **só o ICASSP muda** no Markdown, e no JSON muda só isto: o parágrafo de cada legenda passa para o campo `caption`. Nos geradores, a legenda já saía como parágrafo logo antes da tabela (todas estão acima), então o Markdown fica byte a byte igual. No ICASSP, a legenda da Table 1 (topo da p. 4) estava colada ao fim do parágrafo da p. 3 (`…their ad-**Table 1**: DNSMOS…`), e o resto (`vantage in enhancing…`) saía depois das tabelas. Agora o parágrafo sai inteiro (`advantage in enhancing…`), e a legenda vem logo antes da Table 1.

## 1. Onde fica a legenda de tabela (medido)

Vão = topo da tabela (caixa solta do primeiro bloco) − base da caixa da legenda, em em do tamanho da legenda. Centro = centro da legenda − centro da tabela.

| produtor | rótulo | posição | vão | estilo | centro |
|---|---|---|---|---|---|
| LaTeX (pandoc) | `Tabela N:` | acima | 0,74 | igual ao corpo | 0,00–1,22 em |
| Typst (pandoc) | `Tabela N:` | acima | 0,80–0,88 | igual | 0,00–0,77 em |
| LibreOffice (os dois) | nenhum | acima | 0,54 | **itálico**, alinhada à esquerda | −6 a −13 em |
| Chrome | nenhum | acima | 1,08 | igual, **centrada** (na tabela ou na página) | 0,00 (tabela) ou 5,55 (tabela à esquerda; centrada na página) |
| Word 2509.09931 | `TABLE I` (sem pontuação) | acima | 0,41–0,56 | 8 pt (corpo 10), centrada | −0,11 a −0,03 em |
| ICASSP 2509.23299 | `Table N:` (rótulo em negrito) | acima | 0,53–0,68 | igual | 0,00 |

Nenhuma legenda abaixo no corpus. O que fica perto de uma tabela e **não** é legenda:

- acima: parágrafo justificado da T6 (LibreOffice 0,40 em, LaTeX 0,83 em e centrado a 0,08 em, porque o parágrafo ocupa a largura do texto e a tabela está centrada), a introdução `E dentro das células de uma tabela:` (LibreOffice 0,40 em, LaTeX 0,99, Chrome 1,44), títulos de seção;
- abaixo: títulos (0,78–1,59 em), parágrafos (≥ 1,27 em), e a legenda da tabela seguinte (Word: `TABLE II` 2,73 em abaixo da Table I e 0,56 em acima da sua; ICASSP: `Table 2:` 2,67 em abaixo da Table 1, em outra coluna).

Consequência: só o vão não separa uma legenda sem rótulo de um parágrafo (0,40 em de parágrafo contra 1,08 em de legenda do Chrome). O que separa é o estilo (itálico) ou a forma (linhas centradas num eixo, sem ocupar a região), como nas figuras (achado 018).

## 2. Rótulos

`label(b, labels)` dá `None`, `Weak` ou `Strong`:

- **Strong**: rótulo + número seguido de pontuação (`.` `:` `–` `—` `-` `|`) ou fim de linha, rótulo em negrito seguido de texto normal, ou marca de continuação (`(continued`, `(cont.`, `(continuação`, `(continuación`, `(suite`, `(fortsetzung`, `continued from`).
- **Weak**: rótulo + número seguido de texto: `Table I Class-Wise…` (Word), mas também `Table 2 shows…`.
- Número: algarismos (com subnúmeros `2.1`) ou **numeral romano** (`TABLE IV`, IEEE), que precisa terminar a palavra (`Table in…` não é número).
- Rótulos de tabela: `tableau`, `tabelle`, `tabela`, `table`, `tab.`. Um rótulo não pode ser o começo de palavra maior (`Tables 1 and 2`, `Tableau` lido como `table`). Os rótulos de figura passaram a aceitar romanos também (`Figure IV.`). No corpus isso não muda nada.

## 3. Algoritmo (`captions::find_tables`)

Para cada página, com os blocos de cada tabela já detectados (`table::detect_with`):

1. **Acima, para todas as tabelas primeiro.** O bloco acima mais próximo que se sobrepõe à tabela em x (base mais baixa; à esquerda em caso de empate na linha). Assim a legenda entre duas tabelas vai para a de baixo (Word). Se o bloco não é elegível (título, item de lista, código, nota, texto de figura, bloco de outra tabela) ou tem rótulo de **figura**, não há legenda, e nunca se salta um bloco.
2. Strong: vão ≤ `MAX_GAP_LABELLED` (2,0 em, o mesmo das figuras; medido 0,53–0,88).
3. Weak ou sem rótulo: vão ≤ `TABLE_MAX_GAP_UNLABELLED` (1,5 em; medido 0,41–1,08), ≤ 3 linhas, a última não termina em `:`, e (itálico **ou** todas as linhas centradas, a ≤ `CENTRE_TOL` 0,5 em, no eixo da tabela ou no da região, **e** a legenda não ocupa a região: margem ≥ `NARROW_MARGIN` 1 em dos dois lados, ou linhas de comprimentos diferentes, cuja borda esquerda varia > 1 em). A última condição existe por causa do Chrome T3: 2 linhas centradas, a 1ª a 0,93 em da borda da região.
4. **Abaixo, só para as tabelas ainda sem legenda**: o bloco abaixo mais próximo, elegível, com rótulo **Strong** de tabela, a ≤ 2,0 em. Sem rótulo, abaixo nunca vale (não há caso no corpus, e o parágrafo depois de uma tabela é o falso positivo mais provável).
5. **Extensão:** os blocos seguintes que continuam a legenda (mesma regra `extend` das figuras: mesma linha de base ou ≤ 0,4 em abaixo, mesmo tamanho).
6. **Continuação:** a legenda com marca de continuação fica marcada como `continued`.

Emissão (`markdown::build`):

- Os blocos da legenda saem do fluxo (`is_caption`) e não podem virar legenda de imagem.
- `TableItem::caption` guarda as linhas. O Markdown emite a legenda como parágrafo (`rich_text`, ênfase preservada: `**Table 1**: …` no ICASSP), uma linha em branco, e a tabela. O JSON coloca `caption` em texto simples (notas de rodapé resolvidas como nos outros textos).
- Tabela juntada entre páginas (achado 027): sai a legenda da primeira parte mostrada. Em `table_chains`, a página seguinte pode começar com uma legenda `continued` dessa parte antes da tabela, que conta como "nada antes"; e ela não sai, porque os blocos de legenda de todas as partes ficam fora do fluxo.
- Parágrafo continuado depois de uma tabela com legenda (flutuante): `continue_paragraph` atravessa um item `Table` com legenda quando o bloco seguinte começa em minúscula (ICASSP `ad-` → `vantage`). Uma tabela sem legenda continua interrompendo o parágrafo, como antes.

## Tolerâncias

| Constante | Valor | Motivo |
|---|---|---|
| `MAX_GAP_LABELLED` | 2,0 em | reusada (achado 018); tabelas: 0,53–0,88 |
| `TABLE_MAX_GAP_UNLABELLED` | 1,5 em | Chrome 1,08, LibreOffice 0,54, Word 0,41–0,56; o estilo decide, não o vão |
| `CENTRE_TOL` | 0,5 em | legendas centradas: 0,00–0,11 em do eixo |
| `NARROW_MARGIN` | 1,0 em | o parágrafo justificado da T6 no LaTeX está "centrado" (0,08 em), mas ocupa a região; a legenda Chrome de 2 linhas fica a 0,93 em da borda, por isso também vale a variação da borda esquerda (> 1 em) |
| `MAX_UNLABELLED_LINES` | 3 | reusada; legendas sem rótulo do corpus: 1–2 linhas |

## Falhas conhecidas e não verificado

- **Não verificado em PDF real:** legenda abaixo (passo 4) e `(continued)` (passo 6). Há só testes unitários (`table_caption_below_only_when_labelled`, `table_caption_continued`). A microtarefa e (documento `tables-ii`) pode trazer esses casos.
- Legenda sem rótulo abaixo da tabela (Chrome com `caption-side: bottom`) não é aceita.
- Legenda cortada em blocos **acima** (rótulo numa linha, texto em outro bloco à direita e mais acima): só o bloco mais próximo da tabela e os seguintes entram.
- Parágrafo comum em itálico, de até 3 linhas, a ≤ 1,5 em acima de uma tabela vira legenda. Não há caso no corpus.
- Uma linha centrada que não é legenda (subtítulo centrado logo acima de uma tabela, a ≤ 1,5 em) também vira legenda. Não há caso no corpus.
- As tags `Caption` (filha de `Table` no Chrome e no Typst, irmã anterior no LibreOffice marcado; achado 006 item 8) não são usadas. A geometria acertou todas sem elas.
