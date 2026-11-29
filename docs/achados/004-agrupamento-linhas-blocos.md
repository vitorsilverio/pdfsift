# Achado 004: agrupamento caractere → palavra → linha → bloco

- **Data:** 2026-11-29
- **Fonte:** `tests/corpus/generated/kitchen-sink/source.md`
- **PDFs:** os 4 de `tests/corpus/generated/kitchen-sink/out/` (LaTeX/LuaTeX, Typst, LibreOffice, Chrome)
- **Ferramenta:** `pdfsift blocks` (novo subcomando de depuração), PDFium chromium/8179 via pdfium-render 0.9.6. Código em `src/layout/` (`extract.rs`: PDFium → tipos nossos; `group.rs`: heurísticas puras).

```sh
pdfsift blocks arquivo.pdf [--pages 2-3] [--words] [--chars]
```

`--words` mostra cada linha com as palavras, a posição, o passo vertical (`step`) e o maior vão entre palavras (`gap`), ambos em em. `--chars` mostra os caracteres crus do PDFium. Os valores deste achado saíram dessas duas opções.

## Resumo

| Elemento do `source.md` | LaTeX | Typst | LibreOffice | Chrome |
|---|---|---|---|---|
| Blocos (total) | 50 | 62 | 52 | 71 |
| Parágrafos (inclui a citação): um bloco cada | ✅ 13/13 | ✅ 13/13 | ✅ 13/13 | ✅ 13/13 |
| Títulos (título, autor, H1–H3) separados | ✅ | ✅ | ✅ (título em 2 linhas = 1 bloco) | ✅ |
| Itens de lista: um bloco por item | ✅ 12/12 | ✅ 12/12 | ✅ 12/12 | ✅ 12/12 (marcadores vetoriais, achado 6) |
| Continuação do item longo no mesmo bloco | ✅ | ✅ | ✅ | ✅ |
| `"Intr"` + `"odução"` (Chrome) | n/a | n/a | n/a | ✅ uma palavra |
| Código inline caractere a caractere (Chrome) | n/a | n/a | n/a | ✅ `código` `inline` |
| Bloco de código: 1 bloco mono de 6 linhas | ✅ | ✅ | ✅ | ✅ |
| Chamada de nota sobrescrita na linha certa | ✅ `1` 7pt | ❌ `frase.1` (achado 5) | ✅ `1` 7pt | ✅ `1` 10pt |
| Texto da nota: bloco próprio | ✅ | ✅ (`1Notas`, colado) | ✅ (recuo deslocado) | ✅ (lista no fim, `1.`) |
| Tabela | células; colunas do corpo viram 1 bloco cada | 1 bloco por célula | parcial (achado 8) | 1 bloco por célula |
| Cabeçalho/rodapé de página separados | ✅ | ✅ | ✅ | ✅ (data, título, URL, `n/3`) |
| Ligaduras inteiras (`eficiência`) | ✅ (após correção, achado 2) | ✅ | ✅ | ✅ |

Os 13 parágrafos são os 12 de texto corrido do `source.md` (inclusive as frases que introduzem listas, tabela e código) mais a citação. "Um bloco" significa: a primeira e a última palavra do parágrafo estão no mesmo bloco, e nada mais. Os casos críticos estão fixados em `tests/layout_blocks.rs`.

## O algoritmo

### Extração (`extract.rs`)
- Um `Char` por caractere de `PdfPageText::chars()`: `loose_bounds()` (avanço na horizontal, ascendente..descendente da fonte na vertical), `origin_y()` como baseline, `scaled_font_size()`, nome da fonte sem o prefixo de subset, `is_generated()`.
- Negrito, itálico e mono vêm **do nome da fonte** e das flags (`FORCE_BOLD`, `ITALIC`, `FIXED_PITCH`), nunca do peso (achado 001). `LMMono10` não tem a flag de passo fixo: só o nome resolve.
- Caracteres sem caixa, com NaN ou sem `unicode_char` são descartados.
- Além dos caracteres, coleta caminhos vetoriais pequenos e quase quadrados (1–12 pt de lado) como **candidatos a marcador de lista** (achado 6).

### Palavras
Uma palavra termina em: qualquer espaço (real ou gerado pelo PDFium), vão horizontal > `WORD_GAP` (0,15 em), salto para trás > `BACKTRACK` (0,1 em, medido a partir da borda **esquerda** do caractere anterior), mudança de baseline > `BASELINE_TOL` (0,15 em) ou mudança de fonte/tamanho/estilo. No último caso, sem vão, a palavra seguinte fica marcada `glued`, para que `negrito` + `,` vire `negrito,` sem espaço inventado.

**Espaços gerados pelo PDFium:** são tratados como quebra de palavra. No LaTeX não existe nenhum caractere de espaço no conteúdo (463 espaços e 63 `\r\n` gerados nas 2 páginas); sem eles, teríamos de refazer a mesma análise de vãos. Nos 4 PDFs não apareceu nenhum espaço gerado dentro de palavra. Os `\r\n` gerados são só separadores: as linhas são refeitas pela geometria.

### Linhas
1. Ordena as palavras por (baseline, x) e agrupa as de baseline igual (tolerância `BASELINE_TOL`).
2. Grupos de fonte menor (≤ `SCRIPT_MAX_RATIO` = 0,9 do tamanho) cujo **núcleo** (`baseline − 0,6 em` .. baseline) cobre ≥ `SCRIPT_OVERLAP` (30 %) do núcleo de uma linha vizinha são fundidos nela: sobrescritos e subscritos. Não dá para comparar as caixas *loose*: elas têm 1,41 em de altura e as linhas estão a 1,12–1,31 em, então as caixas de linhas vizinhas se sobrepõem.
3. Dentro da linha, ordena por x e **corta em vãos > `LINE_SPLIT_GAP` (0,9 em)** (3 em entre palavras monoespaçadas). Exceção: uma única palavra-marcador ou número curto no início da linha não é cortada do texto (nota do LibreOffice: `1`, 0,91 em, `Notas`).

### Blocos
Para cada linha (de cima para baixo), procura o bloco cuja última linha é a mais próxima acima e se sobrepõe na horizontal. A linha entra nele se:
- tem o mesmo tamanho (±5 %) e o mesmo negrito/mono **majoritário** (mais da metade dos caracteres);
- não começa com marcador de lista (`• ◦ ▪ ‣ – — ∗ …`, `1.`, `2)`, `a)`, `(iv)`, `U+F0B7`);
- o passo de baseline é ≤ `MAX_LEADING` (1,45 em) e, a partir da terceira linha, ≤ `LEADING_GROWTH` (1,3) × o passo das duas primeiras;
- está alinhada: mesma esquerda ou mesmo centro (±0,5 em), ou é continuação de primeira linha recuada (até 3 em), ou alinha com a segunda palavra da primeira linha (recuo deslocado: itens de lista, notas), ou é código mono com recuo ≥ o do bloco.

Decisão: **um bloco por item de lista**, não um bloco por lista. O item é a unidade que a classificação precisa (marcador, recuo, continuação), e juntar itens consecutivos numa lista é trivial depois. Um bloco por lista exigiria decidir o que é lista já nesta etapa.

O estilo da linha é decidido **por flag e por maioria** (não pela combinação mais comum): a linha do LaTeX com negrito, itálico e negrito-itálico tem 33 caracteres regulares contra 38 em negrito, divididos entre duas combinações.

## Achados

### 1. Os passos verticais separam parágrafos com folga
Passo de baseline entre linhas, em em do tamanho da linha:

| | LaTeX | Typst | LibreOffice | Chrome |
|---|---|---|---|---|
| Dentro do parágrafo | 1,20 | 1,31 | 1,15 | 1,12 |
| Dentro do bloco de código | 1,20 | 1,41 | 1,13 | 1,25 |
| Entre parágrafos | 1,79–1,84 | 1,86 | 1,87–2,07 | 2,12–2,75 |
| Entre itens de lista | 1,20 | 1,31 | 1,15 | 1,12 |
| Entre linhas de tabela | 1,20 | 1,75 | 1,15 | 1,50 |

- **Consequência:** um limite fixo de 1,45 em separa todos os parágrafos. Itens de lista **não** se separam pelo espaço (o passo é o mesmo das linhas), só pelo marcador. As linhas de tabela ficam no mesmo bloco ou não conforme o produtor, então a detecção de tabela não pode depender dos blocos (achado 8).
- O Chrome **aumenta a altura da linha** que contém o sobrescrito: 1,12 → 1,40 em. Por isso o limite a partir da terceira linha é relativo (×1,3) e não 1,12 + uma tolerância pequena. Antes do ajuste, `desta frase.¹` virava um bloco separado.

### 2. Ligaduras: o PDFium repete a caixa da ligadura em cada letra
- LaTeX: `ﬁ` em "tipográficas" vira `f` (x=211,1..216,8) e `i` (x=211,1..216,8), **a mesma caixa**. O `i` parece estar 0,57 em à esquerda do fim do `f`, e a primeira versão do algoritmo cortou "tipográf icas", "ef iciência", "LibreOf f ice".
- O texto em si vem certo (o PDFium já decompõe a ligadura; achado 001 confirmado no nível de caractere).
- **Consequência:** o salto para trás é medido entre as bordas **esquerdas** de caracteres consecutivos. Isso também protege contra kerning negativo (LaTeX `t` sobrepõe `n` em 0,5 pt a 17 pt).

### 3. Os fragmentos do Chrome somem no nível de caractere
- `"Intr"` + `"odução"`: o `r` termina em 131,3 e o `o` começa em 130,9 (sobreposição de 0,4 pt a 24 pt). Os objetos de texto separados não importam: vira uma palavra.
- O código inline (um objeto por caractere, Consolas 10,2 pt) tem avanço contínuo de 5,6 pt: `código` e `inline` saem como palavras normais. O PDFium até gera o espaço entre elas (161,5, largura 0).
- O Chrome emite espaços **reais** (com largura de 0,25 em) e às vezes um objeto que já começa com espaço depois de outro que termina com espaço (`"estreitas. "` + `"A "` + `" hifenização"`). Como qualquer espaço só fecha a palavra, espaços duplicados não geram palavras vazias.
- **Consequência:** confirmado o achado 001: trabalhar por caractere resolve a fragmentação sem regra específica do Chrome.

### 4. Sobrescritos: núcleo da linha, não caixa
- LaTeX: chamada `1` em 7 pt com baseline 3,5 pt acima (base 332,2 contra 335,7). Núcleo do `1` [328,0; 332,2], núcleo da linha [329,7; 335,7]: 60 % de sobreposição.
- Chrome: `1` em 10 pt, 5 pt acima de uma linha de 12 pt: 37 % de sobreposição.
- LibreOffice: `1` em 7 pt, mesmo comportamento do LaTeX.
- **Consequência:** a chamada fica na linha do parágrafo, como uma palavra própria de tamanho menor (`frase. 1`). A classificação pode reconhecê-la como chamada de nota (tamanho menor + baseline acima + dígitos).

### 5. Typst: a chamada de nota é geometricamente invisível
- No Typst, o `1` de `frase.1` tem **o mesmo tamanho (11 pt), a mesma fonte e a mesma baseline** do texto, colado ao ponto. O mesmo vale para o `1` no início da nota (`1Notas`, 9,4 pt como o resto da nota). O achado 001 dizia "deslocada": isso vale para o desenho, não para o que o PDFium informa. Hipótese (não verificada): o Typst usa o glifo sobrescrito da própria fonte (OpenType `sups`), então o deslocamento está no desenho do glifo, e não na matriz do texto.
- **Consequência:** sem tags não há como separar a chamada. Com tags, a `Note` do Typst resolve. Fica registrado como limite da geometria.

### 6. Chrome desenha marcadores de lista como caminhos vetoriais
- Na página 2 do Chrome, nenhum `•` existe no texto: os marcadores são caminhos de 3,8 × 3,8 pt (disco, níveis 1 e 3) e 5,6 × 5,6 pt (círculo vazado, nível 2), 8,6 pt à esquerda do texto. Os números de lista ordenada (`1.`) continuam sendo texto.
- Sem eles, os itens do Chrome se juntavam num bloco só (`Primeiro item da lista ⏎ Segundo item…`), porque o passo entre itens é igual ao passo entre linhas.
- **Consequência:** caminhos pequenos e quase quadrados (lado entre 0,15 e 0,6 em do tamanho da linha, proporção até 1,5) no núcleo de uma linha e até 1,5 em à esquerda dela viram uma palavra sintética `•` (fonte `(vector path)`). Regra motivada só pelo Chrome, mas genérica: qualquer produtor HTML/CSS pode fazer o mesmo. Só os objetos do nível da página são lidos (não os de form XObjects).

### 7. Vãos horizontais: prosa, marcadores, tabelas e colunas
Vãos em em do tamanho da linha:

| | prosa (máximo) | prosa com código inline (máximo) | marcador → texto | menor vão entre colunas de tabela | cabeçalho/rodapé |
|---|---|---|---|---|---|
| LaTeX | 0,60 (linha justificada) | 0,60 | 0,46–0,50 | 1,19 | 40 |
| Typst | 0,50 | 0,59 | 0,50 | 1,09 | — |
| LibreOffice | 0,35 | 0,60 | 0,43–0,59 (nota: 0,91) | **0,35** | — |
| Chrome | 0,28 | 0,47 | 0,25 (`1.`) | 1,00 | 25–37 |

- **Consequência:** `LINE_SPLIT_GAP` = 0,9 em fica entre o maior vão de prosa (0,60) e a coluna de tabela mais próxima (1,00). Assim cada célula de tabela e cada elemento do cabeçalho/rodapé (data, título, URL, número da página) vira uma linha própria, e um texto em duas colunas também seria cortado no vão (desde que o vão seja ≥ 0,9 em: o `\columnsep` padrão do LaTeX é 10 pt, ou 1 em a 10 pt, perto do limite).
- A margem é pequena (0,60 → 0,90 → 1,00). Uma linha justificada muito esticada em coluna estreita pode passar de 0,9 em e ser cortada. **Não verificado:** o corpus não tem colunas estreitas (mesma lacuna do achado 001).
- Entre palavras mono, um espaço já mede 0,5–0,6 em, e código alinhado com vários espaços passaria do limite; por isso o limite mono é 3 em.

### 8. Tabelas: as células saem, mas a estrutura não
- **LaTeX:** 4 células de cabeçalho e 4 blocos de coluna (`LaTeX ⏎ Typst ⏎ LibreOffice ⏎ Chrome`, `4 ⏎ 4 ⏎ 5 ⏎ 5`, …), porque as linhas do corpo estão a 1,20 em, como texto comum. O cabeçalho fica separado (passo de 1,70 por causa do fio horizontal).
- **Typst e Chrome:** 1 bloco por célula (passo de linha 1,75 e 1,50 > 1,45).
- **LibreOffice:** o número alinhado à direita fica a 0,35 em da coluna seguinte, então `4 Tipografia clássica` é uma linha só. A célula que quebra em duas linhas (`Documento de ⏎ escritório`) deixa `escritório` numa linha própria, e ela se junta à linha seguinte da mesma coluna (`escritório ⏎ 5 Impressão de página`) pela regra de primeira linha recuada. No cabeçalho, `Páginas Observação` também fica junto (0,36 em).
- **Consequência:** a etapa de tabela deve trabalhar com **linhas e palavras** (alinhamento de x entre linhas consecutivas e fios vetoriais), não com blocos. Os blocos aqui são só uma pista.

### 9. Pequenas coisas
- Título do LibreOffice (28 pt, centralizado, 2 linhas) vira 1 bloco pela regra do centro alinhado.
- Cabeçalho do LaTeX: `TABELAS` está em `LMRomanSlant10-Regular` e sai `italic` pela flag `ITALIC` do descritor (o nome tem `Slant`, que agora também conta). O número da página é um bloco à parte.
- O Chrome põe as notas no fim do documento como lista ordenada (`1. Notas… ↩︎`), não no pé da página.
- Citação em bloco: nenhum produtor usou itálico; ela se separa pelo recuo (LaTeX 95,8 contra 70,9) ou pelo espaço.

## Bugs e limitações encontrados
- `pdfium-render` 0.9.6: `PdfPageTextChar::font()` (usado por `font_name()` e pelas flags) tem um `assert_eq!` sobre o tamanho do nome devolvido pelo PDFium. Em teoria um PDF malformado poderia causar pânico ali; não aconteceu no corpus. Vale reportar ao projeto.
- Cada chamada de flag de fonte faz duas chamadas FFI (`FPDFText_GetFontInfo`). Para os PDFs do corpus o custo é irrelevante (Chrome, 3 páginas: 0,08 s em debug), mas um documento grande pode pedir cache por objeto de texto.
- `pdfsift blocks` herda o problema do `dump`: saída num pipe fechado (`| head`) pode causar pânico.

## O que a etapa de classificação vai precisar
1. **Tamanho do corpo** = moda ponderada dos tamanhos de bloco; os blocos já trazem tamanho e estilo dominantes.
2. **Títulos:** bloco curto, de 1–2 linhas, maior que o corpo ou em negrito do mesmo tamanho (H3 do LaTeX/Typst), sem pontuação final. Esta etapa já garante que eles ficam isolados.
3. **Listas:** o primeiro "palavra" do bloco é o marcador (inclusive o sintético `•` do Chrome); o nível vem do x do marcador (LaTeX 83 → 107 → 126; Typst 90 → 99 → 109; Chrome 98 → 118 → 140). Itens consecutivos formam a lista.
4. **Notas:** chamada = palavra de tamanho menor com baseline acima, só dígitos (falha no Typst). Texto da nota = bloco de fonte menor na base da página começando com o mesmo número.
5. **Cabeçalho/rodapé:** blocos na faixa de topo/base, repetidos por posição e estilo entre páginas.
6. **Tabelas:** a partir de linhas com x alinhados e dos fios vetoriais (achado 8).
7. **Código:** o bloco mono já sai inteiro; o recuo de cada linha está no `x` da linha (falta convertê-lo em espaços na emissão).
8. **Ordem de leitura:** os blocos saem ordenados pelo topo da primeira linha. Com duas colunas isso intercala as colunas; a etapa 4 precisa ordenar por coluna.

## Questões novas (a levar para `questoes-abertas.md`)
- O limite de corte de linha (0,9 em) aguenta texto justificado em colunas estreitas? Precisa de um PDF em duas colunas no corpus.
- Marcadores vetoriais: vale a pena ler também os caminhos dentro de form XObjects?

## Próximos passos sugeridos
1. Adicionar ao corpus um documento em **duas colunas** e com **colunas estreitas** (testa `LINE_SPLIT_GAP`, `MAX_LEADING` e a ordem de leitura).
2. Usar as tags (Typst, Chrome) para a chamada de nota do Typst e para confirmar itens de lista.
3. Começar a classificação (etapa 6) sobre `layout::Page`.

## Validação posterior: documento `two-columns` (achado 003)

Rodado depois do merge, com o `blocks` sobre `tests/corpus/generated/two-columns/out/*.pdf`:

- No LaTeX (`twocolumn`, A5), o espaço entre colunas é de ≈ 0,8 em (fim de "seguinte." na coluna 1 → "são" em x=214,7 na coluna 2), **abaixo** do `LINE_SPLIT_GAP` de 0,9 em. A última linha da coluna 1 foi unida à linha da coluna 2 na mesma altura, e o bloco resultante atravessa as duas colunas (w ≈ 333 pt, contra ≈ 164 pt de uma coluna). Acontece em vários blocos nas duas páginas.
- Isso confirma a questão aberta 9c: **um limite fixo de distância não separa colunas**. O achado 003 mediu espaços de palavras em linhas justificadas de 20 a 31 pt, maiores que os próprios espaços entre colunas (10,5 a 14,8 pt).
- **Consequência:** a detecção de colunas (faixa vertical vazia contínua ao longo de muitas linhas, como nos achados 002 e 003) precisa rodar **antes** da formação de linhas, e nenhuma linha pode atravessar uma faixa detectada. É a próxima etapa da fase 2.
