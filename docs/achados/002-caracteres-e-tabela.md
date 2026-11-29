# Achado 002: nível de caractere, espaços, ligaduras e a tabela

- **Data:** 2026-11-29
- **PDFs:** `tests/corpus/generated/kitchen-sink/out/{pandoc-lualatex,pandoc-typst,libreoffice,chrome}.pdf`, página 2 (tabela "Produtores de PDF usados no corpus") e página 1 (parágrafo das ligaduras)
- **Ferramenta:** `pdfsift dump --chars [--region x,y,w,h]` (novo nesta rodada), PDFium chromium/8179 via pdfium-render 0.9.6
- **Comandos usados:**
  ```sh
  pdfsift dump pandoc-lualatex.pdf --pages 2 --no-tags --chars --region 150,130,300,80
  pdfsift dump pandoc-typst.pdf    --pages 2 --no-tags --chars --region 140,185,320,95
  pdfsift dump libreoffice.pdf     --pages 2 --no-tags --chars --region 60,300,480,100
  pdfsift dump chrome.pdf          --pages 2 --no-tags --chars --region 85,380,330,92
  pdfsift dump <pdf> --no-tags --paths --chars      # página inteira, para histogramas e ligaduras
  ```
  As tabelas e os histogramas abaixo foram calculados com scripts descartáveis sobre essa saída (não estão no repositório).

## O que o `--chars` mostra

Uma linha por caractere de `PdfPageText::chars()`, na ordem do PDFium:

```
 idx  char  g  loose: x y w h | tight x0-x1 | orig x  base y | size font | gapL gapT gapL/size
 219  'f'   .  347.27 152.23 5.54 14.12 | 347.54-352.52 | 347.27 163.46 | 10.0 LMRoman10-Regular | 0.00 0.44 0.00
 220  'i'   .  347.27 152.23 5.54 14.12 | 347.54-352.52 | 347.27 163.46 | 10.0 LMRoman10-Regular | -5.54 -4.98 -0.56
```

- `g`: `G` se o PDFium **gerou** o caractere (`FPDFText_IsGenerated`), `.` se ele existe no content stream.
- `loose` (`FPDFText_GetLooseCharBox`) é a caixa completa (x, y do topo, w, h). `tight` (`FPDFText_GetCharBox`) é a caixa da tinta, e mostramos só o x.
- `orig x`/`base y`: a origem do glifo (`FPDFText_GetCharOrigin`). O `base y` é a linha de base, medida do topo.
- `gapL`/`gapT`: a distância até o caractere visível anterior **na mesma linha de base** (|Δbase| ≤ 0.1·tamanho), pela caixa loose e pela tight. Espaços (reais ou gerados) não contam como "anterior". Assim o gap é a distância entre glifos, quer o produtor tenha emitido um glifo de espaço ou não.
- Sinalizadores extras: `angle=` (se ≠ 0), `hyphen`, `unicode-map-error`.

Por que a loose é a caixa principal: ela começa exatamente na origem do glifo e, nos glifos sem saliência, termina no avanço. Por isso as caixas loose de letras vizinhas **se encostam** (gap 0.00 no LaTeX). A tight é mais estreita e varia com o desenho de cada letra (gap tight de 0.4 a 0.9 pt dentro da mesma palavra). Ela é ruim para medir espaçamento, mas boa para ver a tinta.

## Resumo por produtor (tabela da página 2)

| | LaTeX | Typst | LibreOffice | Chrome |
|---|---|---|---|---|
| Corpo da tabela | 10.0pt LMRoman10 | 11.0pt Libertinus | 12.0pt Times New Roman | 12.0pt Times New Roman |
| Objetos de texto | **1 por linha da tabela** | 1 por célula | 1 por célula (+1 por linha quebrada) | 1 ou mais por célula (`"LaT"`+`"eX "`) |
| Espaço **entre** células | gerado (`G`) | gerado (`G`, sem fonte, size 1.0) | gerado | gerado |
| Espaço **dentro** da célula | **gerado** | **real** (glifo, w=2.75) | **real** | **real** |
| Gap entre palavras (na célula) | 3.31–3.32 pt = **0.33 em** | 2.74–2.76 = **0.25 em** | 3.00–3.07 = **0.25 em** | 2.93–3.00 = **0.25 em** |
| Menor gap entre colunas | 11.95 = **1.19 em** | 12.00 = **1.09 em** | **4.20 = 0.35 em** | 12.00 = **1.00 em** |
| Razão (menor coluna / palavra) | 3.6 | 4.4 | **1.4** | 4.0 |
| Bordas esquerdas das colunas 1, 2, 4 (dispersão) | 0.00 | 0.00 | 0.00 | 0.00 |
| Bordas direitas da coluna numérica (dispersão) | 0.00 | 0.00 | 0.05 | 0.02 |
| Linhas vetoriais (`--paths`) | 3 réguas horizontais (booktabs) | 1 régua (sob o cabeçalho) | **nenhuma** | 3 réguas, **cada uma partida em 4 segmentos, um por célula** |
| Tags de tabela | — | `Table > THead/TBody > TR > TH/TD` | — | `Table > TR > TH/TD` |
| Célula com texto quebrado em 2 linhas | não | não | **sim** ("Documento de" / "escritório") | não |

## Achados

### 1. Os espaços entre colunas são sempre sintetizados pelo PDFium. Os espaços entre palavras, depende do produtor
- **LaTeX não emite glifo de espaço nenhum.** Todos os 22 espaços da região da tabela são `G`: 15 entre células e 7 entre palavras dentro de células. O espaço gerado tem caixa de largura zero, posta na origem do caractere seguinte (`' ' G 220.04 … w 0.00`), e herda a fonte e o tamanho da linha.
- **Typst, LibreOffice e Chrome emitem um glifo de espaço real dentro da célula** (7 em cada, um por espaço do texto-fonte), com caixa do tamanho do avanço (Typst: `w=2.75`). Entre células, o espaço é gerado pelo PDFium na fronteira entre objetos. Esse espaço vem **sem fonte e com `size 1.0`**, colado na borda direita do caractere anterior. É por isso que `"LaTeX "` aparece com espaço no fim no `dump` de objetos: o espaço não está no PDF.
- `\r\n` no fim de cada linha também são gerados (`G`, `size 1.0`, sem fonte).
- **Consequência:** "espaço real vs gerado" é uma pista fraca de fronteira de célula (real = mesma célula) em 3 de 4 produtores, mas é **inútil no LaTeX**. A decisão de separar palavras e colunas tem de vir da **geometria** (gaps). Os espaços do PDFium servem só como sugestão. Ao montar o texto de uma palavra, ignorar os espaços gerados e os reais e reinseri-los pela geometria.

### 2. Gap entre letras vs entre palavras: separação limpa em todos os produtores
Histograma de `gapL/size` em todas as páginas, entre caracteres visíveis consecutivos na mesma linha de base:

| | intra-palavra (sem espaço entre) máx. | entre palavras (com espaço) mín. | entre palavras, faixa típica |
|---|---|---|---|
| LaTeX | 0.03 em | 0.26 em | 0.30–0.60 (texto justificado) |
| Typst | 0.05 em | 0.19 em | 0.20–0.35 |
| LibreOffice | 0.01 em | 0.17 em | 0.25 |
| Chrome | 0.03 em | 0.17 em | 0.25–0.30 |

- Gaps **negativos** dentro de palavras são normais: kerning (`Ta`, `Te`: −0.08 em) e glifos com saliência. No Times, o `f` invade o caractere seguinte (−1.22 pt = −0.10 em) porque a caixa loose de um glifo é, ao que parece, a união da caixa de avanço com a da tinta. Também se vê isso no `j`, com loose x0 < origem. Isso é inferência, a partir de LibreOffice e Chrome.
- **Consequência:** separar palavras quando `gapL > 0.1 × tamanho`. A margem é larga dos dois lados: o maior gap intra-palavra é 0.05 e o menor inter-palavra é 0.17.

### 3. Gap entre colunas: não dá para separar colunas só pelo gap numa linha
- Em 3 produtores, o menor gap entre colunas fica em 1.0–1.2 em, contra 0.25–0.33 em entre palavras. Um limiar de ~0.8 em funcionaria.
- **No LibreOffice, não.** A coluna numérica é alinhada à direita e a seguinte é alinhada à esquerda, então o espaço entre `4` (borda direita 421.0) e `Tipografia` (borda esquerda 425.2) é de só **4.20 pt = 0.35 em**, contra 0.25 em entre palavras na mesma célula. A razão é de 1.4.
- Além disso, o texto justificado tem gaps entre palavras de até 0.6 em (LaTeX, Typst) e 0.9 em (LibreOffice). Nenhum limiar por linha separa "coluna estreita" de "palavra esticada".
- **Consequência:** colunas não são uma propriedade de uma linha. São uma propriedade de um **bloco de linhas**.

### 4. As colunas se recuperam pelas posições x entre as linhas, com folga
Para cada tabela, calculamos o "**gutter**": o intervalo de x **sem tinta em todas as linhas** do bloco (a tinta de cada linha é a união das caixas loose dos caracteres visíveis):

| Produtor | Gutters encontrados (x, largura) | Dispersão da borda à esquerda / à direita do gutter |
|---|---|---|
| LaTeX | 208.08–220.04 (11.96), 255.05–267.00 (11.95), 300.69–312.64 (11.95) | col.2 esq. 0.00; col.3 dir. **0.00**; col.4 esq. 0.00 |
| Typst | 207.35–219.35 (12.00), 254.07–266.07 (12.00), 300.81–312.81 (12.00) | idem, 0.00 |
| LibreOffice | 130.69–191.20 (60.51), 230.36–381.00 (150.64), 421.00–425.20 (**4.20**), mais **um espúrio de 0.07 pt** em 125.30 | col.3 dir. 0.05; col.4 esq. 0.00 |
| Chrome | 152.39–164.41 (12.02), 203.54–215.55 (12.01), 255.56–267.56 (12.00) | col.3 dir. 0.02; col.4 esq. 0.00 |

- Em todos os produtores, os gutters dão **exatamente as 4 colunas**. Entre palavras dentro de uma célula, os gaps nunca se alinham entre as linhas. Na coluna 4 do LibreOffice, por exemplo: 475.4–478.5, 482.6–485.6, 481.2–484.2, 474.5–477.5, cuja interseção é vazia.
- O **alinhamento** sai dos mesmos dados. Colunas de texto: bordas esquerdas idênticas (dispersão 0.00) e direitas espalhadas (16–30 pt). **Coluna numérica**: bordas direitas idênticas (0.00–0.05), inclusive a do cabeçalho `Páginas`, e esquerdas espalhadas (16–34 pt). Isso dá o `---:` do Markdown.
- A **célula quebrada** do LibreOffice (`escritório`, `HTML` em linhas próprias) não atrapalha. As linhas de continuação só têm tinta na coluna 4, então não ocupam nenhum gutter. Elas se reconhecem por ter a primeira coluna vazia.
- O espaçamento vertical não basta para separar linhas de tabela de linhas de continuação no LibreOffice: 13.80 pt nos dois casos.

### 5. As linhas vetoriais ajudam, mas não podem ser exigidas
- **LaTeX** (booktabs): 3 réguas horizontais, `toprule` (y=134.1, h=1.6), `midrule` (151.6, h=1.0) e `bottomrule` (204.2, h=1.6), de x=159.5 a 435.7. Isso coincide com a extensão da tinta da tabela (160.3–435.0). Não há réguas verticais.
- **Typst**: 1 régua só (y=202.7, h=2.0, x=150.2–445.0), entre o cabeçalho e a primeira linha.
- **LibreOffice**: **nenhum** path na página 2. A tabela é só texto.
- **Chrome**: 3 réguas (topo y=379.5, sob o cabeçalho 399.8, base 472.5), **cada uma em 4 segmentos**, um por célula. Os segmentos vão de x = 90.0 / 158.2 / 209.2 / 261.8 a 409.6, ou seja, dão as fronteiras das células. As fronteiras 158.2, 209.2 e 261.8 caem **dentro** dos gutters do achado 4. A primeira coluna começa 6 pt após o início da célula (padding).
- **Consequência:** réguas são confirmação (elevam a confiança e delimitam o bloco) e, no Chrome, dão as fronteiras exatas. Mas **um em cada 4 produtores não desenha nada**, e por isso a detecção não pode depender delas.

### 6. Ligaduras: dois produtores usam o glifo de ligadura, e o PDFium o decompõe em dois caracteres com a mesma caixa
- Nenhum produtor deixou passar U+FB00–FB04 (`ﬀ ﬁ ﬂ ﬃ ﬄ`): 0 ocorrências nos 4 PDFs.
- **LaTeX e Typst desenham um único glifo de ligadura**, e o ToUnicode o mapeia para duas letras. O PDFium devolve **dois caracteres com a caixa loose e a tight idênticas**: em `afinidade`, por exemplo, `'f'` e `'i'` aparecem ambos em `211.10 270.76 w 5.65` (LaTeX). O segundo caractere tem `gapL` = −largura (−5.65 pt, −0.57 em). Contagem: LaTeX `fi`×21, `fl`×3, `ff`×2. Typst também, e ainda `ft`×4 no título em negrito (ligadura do Libertinus Bold).
- **LibreOffice e Chrome** (Times New Roman) desenham `f` e `i` **separados**, com caixas próprias e a sobreposição do `f` (−1.22 pt).
- **Consequência:** (a) o texto sai certo (`fi`), sem normalização NFKC. (b) Um gap de ≈ −largura com caixa idêntica à do anterior é uma **ligadura, e não sobreposição de texto**. A deduplicação de texto sobreposto (negrito falso por impressão dupla, que ainda não vimos) não pode descartar esses caracteres. (c) Para medidas por caractere, o par conta como uma caixa só.

### 7. Outras observações do nível de caractere
- **As caixas loose são altas.** No LaTeX, 14.12 pt de altura para fonte de 10 pt (vem do FontBBox), com espaçamento de linha de 11.95 pt na tabela. **As caixas loose de linhas vizinhas se sobrepõem** em ~2 pt. Agrupar em linhas pela **linha de base** (origem y), e não por sobreposição de caixas.
- A ordem dos caracteres segue a dos objetos. No Chrome, `"LaT"`+`"eX "` e `"T"`+`"ypst "` são objetos diferentes, mas no nível de caractere a emenda tem gap **negativo**: −0.81 pt de T→e e −0.83 pt de T→y. É kerning, e a hipótese é que o Chrome quebra o objeto justamente onde aplica o kern. O PDFium **não** insere espaço gerado nessas emendas, e a fragmentação do Chrome some no nível de caractere.
- Nenhum caractere com ângulo ≠ 0 nem marcado como hífen nestes PDFs.

## Regra proposta para detectar colunas (para a fase 2)

Entrada: caracteres visíveis (sem `G`, sem espaços), com caixa loose, linha de base e tamanho.

1. **Linhas:** agrupar por linha de base, com |Δbase| ≤ 0.1·tamanho. Caracteres com caixa idêntica à do anterior (ligadura, achado 6) entram juntos com ele.
2. **Palavras:** dentro da linha, em ordem de x, separar quando `gap > 0.1·tamanho` (achado 2).
3. **Bloco candidato:** ≥ 3 linhas consecutivas (fora de bloco de código monoespaçado), com espaçamento regular (±20% da mediana do bloco) e mesmo tamanho de fonte dominante.
4. **Gutters:** intervalos de x sem tinta em **todas** as linhas do bloco, dentro da extensão do bloco, com:
   - largura ≥ **0.3·tamanho**. O menor gutter real observado tem 0.35 em (LibreOffice) e o espúrio, 0.07 pt. Entre palavras, os gaps não se alinham entre linhas;
   - **alinhamento** de pelo menos um dos lados: as bordas esquerdas da tinta logo à direita do gutter, ou as direitas logo à esquerda, com dispersão ≤ **max(0.5 pt, 0.05·tamanho)** entre as linhas que têm tinta dos dois lados. A dispersão observada foi de 0.00–0.05 pt, e um "rio" em texto corrido não tem esse alinhamento;
   - tinta dos dois lados em ≥ 3 linhas (descarta margens e linhas de continuação).
5. **Colunas** = gutters + 1. **Alinhamento** de cada coluna: esquerda se as bordas esquerdas coincidem (tolerância acima), direita se as direitas coincidem (coluna numérica), centro se os centros coincidem. Uma coluna com bordas direitas alinhadas e conteúdo só numérico (mais o cabeçalho) vira `---:`.
6. **Linhas de continuação:** uma linha do bloco sem tinta na 1ª coluna, com tinta só em colunas à direita, é a continuação da linha anterior (célula quebrada, achado 4). No LibreOffice, 1 cabeçalho + 4 linhas de dados = 7 linhas físicas → 5 linhas lógicas.
7. **Confirmação, não exigência:** réguas horizontais que cobrem a extensão do bloco (±2 pt) aumentam a confiança e delimitam o cabeçalho (régua logo abaixo da 1ª linha). Se houver segmentos por célula (Chrome), as fronteiras devem cair dentro dos gutters. Se não caírem, a hipótese está errada.
8. **Precedência:** se o PDF tem tags `Table/TR/TH/TD` (Typst, Chrome), usá-las e aplicar esta regra só como verificação.
9. **Conservadorismo:** com 2 colunas, sem réguas e sem tags, exigir ≥ 4 linhas. Na dúvida, emitir parágrafos.

## Bugs e limitações encontrados
- **pdfium-render 0.9.6 inverte `FPDFText_HasUnicodeMapError`.** A doc do binding diz "1 se o caractere tem mapeamento inválido", mas `has_unicode_map_error()` devolve `Ok(false)` para 1 e `Ok(true)` para 0. Na prática, **todos** os caracteres dos 4 PDFs vinham marcados como erro. O `dump` nega o resultado (com comentário), e com isso nenhum caractere fica marcado. Isso precisa ser revisto ao atualizar o crate e vale uma issue ou PR no `pdfium-render`.
- O iterador `PdfPageTextChars::iter()` **para no primeiro caractere que falha** (`next.ok()`). O `dump` itera por índice para não perder o resto da página.
- **Correção ao achado 001:** o Chrome **gera, sim**, tags de tabela (`Table > TR > TH/TD`). O 001 dizia que não tinham aparecido.

## Lacunas / não verificado
- A regra de gutters foi validada em **uma** tabela simples (4 colunas, 5 linhas), em 4 produtores. Falta testar com tabelas com células vazias, células mescladas, colunas centralizadas, tabelas de 2 colunas e páginas em **duas colunas de texto**, que também produzem um gutter persistente e alinhado. Distinguir "layout em colunas" de "tabela" ainda é uma questão aberta: largura das células, número de palavras por célula, altura do bloco.
- A explicação da caixa loose (união do avanço com a tinta) é inferida das medidas, sem conferir no código do PDFium.
- Ligaduras com `ffi`/`ffl` não ocorreram no texto.

## Próximos passos sugeridos
1. Implementar a extração caractere → linha → palavra como funções puras sobre tipos próprios, com testes unitários usando os números deste achado.
2. Implementar a detecção de gutters e testá-la em todo o corpus, inclusive nas páginas sem tabela, para medir os falsos positivos em parágrafos justificados.
3. Adicionar ao corpus uma tabela "difícil" (células vazias, mescladas, centralizadas, 2 colunas) e uma página em 2 colunas.
4. Abrir uma issue no pdfium-render sobre `has_unicode_map_error` invertido.
