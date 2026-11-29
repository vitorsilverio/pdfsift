# Achado 014: imagens no corpus gerado (documento `images`)

## Estado
- **Feito:** documento `tests/corpus/generated/images/` (microtarefa 0.2.0-a) com JPEG de "foto", PNG com alfa, gráfico vetorial com rótulos, ornamento repetido em 4–5 páginas, ícones numa célula de tabela e no meio de uma linha, texto alternativo diferente da legenda e uma página digitalizada (mais uma variante com camada OCR invisível só no LaTeX). Gerado pelos 5 produtores; o `cargo test` passa sem mudar nenhum teste.
- **Não feito:** variante OCR fora do LaTeX (Typst não tem modo de renderização 3; Chrome e LibreOffice não testados); imagem CCITT/JBIG2 (nenhum produtor local gera); imagem em cabeçalho corrente.
- **Próximo sugerido:** usar este documento nos testes da extração de imagens (0.2.0) com as contagens da tabela abaixo como gabarito.

Data: 2026-11-29. Arquivos: `tests/corpus/generated/images/out/*.pdf` (5 PDFs, 0,99 MB no total). Ferramentas: pdfsift `dump` (`--marks`, `--paths`), PDFium chromium/8179, um script Python que lista os dicionários `/Subtype /Image` dos bytes crus (dicionários de stream nunca ficam em object streams), pandoc 3.14, LuaLaTeX (MiKTeX), Typst via pandoc, LibreOffice 7.2, HeadlessChrome 158, `pdftoppm` (Poppler do MiKTeX).

## Como as imagens foram feitas

Tudo por scripts do projeto (`make-assets.sh`):
- `make-images.py` (stdlib) desenha as imagens. JPEG sai de um codificador baseline próprio (`jpeg_enc.py`, tabelas do Anexo K da T.81), porque o `ffmpeg` local só grava JPEG YCbCr (o encoder `mjpeg` não aceita `gray`) e a página digitalizada precisava de um JPEG de **1 componente**.
- `grafico.svg` e `grafico.figpdf` (o mesmo gráfico em PDF escrito à mão, Helvetica não embutida) saem das mesmas coordenadas. O LuaLaTeX não lê SVG sem `rsvg-convert`/Inkscape (ausentes), então recebe o PDF como form XObject, como uma figura do matplotlib num artigo. A extensão não é `.pdf` porque os testes de integração tratam todo `*.pdf` sob `generated/` como documento do corpus; uma `\DeclareGraphicsRule` faz o LaTeX ler o arquivo como PDF.
- A página digitalizada: `scan.md` composto pelo pandoc + LuaLaTeX com a mesma página do `gen-corpus.sh` (A4, margens de 2,5 cm), rasterizado pelo `pdftoppm -gray -r 100` (827 × 1170 px), com tom de papel e ruído, gravado como JPEG cinza (62,5 KB). Não há `tesseract`/`ocrmypdf` na máquina; a camada OCR do LaTeX é o próprio `scan.md` convertido para LaTeX (`scan-texto.tex`) e composto com `pdfrender` (`TextRenderingMode=Invisible`) sobre a imagem.
- `digitalizada.lua` (filtro usado por todos os `<produtor>.yaml`) transforma o `::: digitalizada` do `source.md` numa página só com a imagem, do jeito de cada produtor.

## Resumo

Recurso × produtor (o que o PDF de fato contém, conferido no `dump` e nos bytes):

| Recurso | LaTeX | Typst (tags) | LibreOffice | LibreOffice tagged | Chrome (tags) |
|---|---|---|---|---|---|
| Páginas | 5 (A4) | 4 | 4 | 4 | 4 (A4 pelo `chrome.css`) |
| XObjects de imagem (distintos) | 6 + 1 SMask | 6 + 1 SMask | 6 + 1 SMask | 6 + 1 SMask | 6 + 1 SMask |
| Desenhos de imagem na página | 14 | 13 | 13 | 13 | 13 |
| Imagem repetida (ornamento ×5, ícone ×4) | 1 XObject reutilizado | idem | idem | idem | idem |
| JPEG da foto (20 011 B) | `DCTDecode`, bytes idênticos | idênticos | **recodificado** (22 155 B) | recodificado | idênticos |
| PNG com alfa (`selo.png`) | Flate RGB + SMask Flate | Flate ICC + SMask | **DCT RGB** (1 717 B, com perda) + SMask Flate | idem | Flate ICC + SMask |
| PNG cinza (ornamento) | Flate `DeviceGray`, `/Predictor 10` (IDAT copiado) | Flate ICC cinza | Flate `DeviceGray` | idem | Flate ICC **RGB** (cinza expandido, bpp 24) |
| Espaço de cor | `Device*` | `ICCBased` | `Device*` | `Device*` | `ICCBased` (salvo a página digitalizada: `DeviceGray`) |
| Gráfico vetorial | 1 form XObject (22 objetos: 9 caminhos, 13 textos Helvetica não embutida, um texto por rótulo) | caminhos na página (10) + **um objeto de texto por glifo** (ArialMT embutida) | caminhos (10) + um texto por rótulo (LiberationSans) | idem, rótulos dentro de `Figure` | caminhos (10) + um objeto por glifo ou par (ArialMT) |
| `/Alt` do texto alternativo | – (sem tags) | sim, `Figure` (e `Span/Alt` no BDC) | – | **não** (o writer ODT do pandoc não grava `svg:desc`) | sim, `Figure` |
| Legenda | "Figura 1: …" | "Figura 1: …" (com NBSP), `Caption` **antes** da `Figure` na árvore | sem número, itálico | `Caption` irmão depois de `P > Figure` | sem número, `Figure > (Figure, Caption)` |
| Imagem decorativa sem alt | – | `Figure` sem alt | – | `Figure` | `Figure` sem alt (não `Artifact`) |
| Ícones na tabela | imagem na célula | `TD > Figure alt="sim"` | imagem na célula | `TD > Figure` sem alt | `TD > Figure alt="sim"` |
| Página digitalizada | p. 4: imagem 595,3 × 841,9 em (0,0), sem texto | p. 4: 595,3 × 842,2 em y = −0,1 | p. 4: **458 × 648 dentro das margens** + número de página "4" | idem | p. 4: 595,5 × 842,2, sem cabeçalho/rodapé do Chrome |
| Página digitalizada com OCR (Tr 3) | p. 5: mesma imagem (mesmo XObject) + 11 linhas `mode=Invisible` | – | – | – | – |

## Achados

### 1. Toda repetição de imagem já vem deduplicada
- **Observado:** nos 5 PDFs há exatamente um XObject por arquivo de imagem distinto. O ornamento aparece 5 vezes e o ícone verde 4 vezes (1 na linha de texto, 3 na tabela), sempre com o mesmo objeto; no LaTeX a imagem da página digitalizada é o mesmo XObject (obj 40) nas p. 4 e 5.
- **Consequência:** a extração deve gravar uma imagem por **XObject** (chave: número do objeto ou hash do stream), não por desenho, e apontar todas as ocorrências para o mesmo arquivo. Isto pede acesso ao objeto (ou ao hash dos bytes), não só ao `PdfPageImageObject` de cada desenho.

### 2. JPEG copiado sem perda em 3 produtores; o LibreOffice recodifica tudo
- **Observado:** os bytes de `foto.jpg` e `scan.jpg` aparecem idênticos dentro do LaTeX, do Typst e do Chrome. O LibreOffice 7.2 recodifica os dois (22 155 e 81 169 B) e também passa a parte de cor do PNG com alfa para `DCTDecode` (1 717 B), deixando o alfa em Flate. É o padrão de exportação do LibreOffice (compressão JPEG 90 %), não uma opção nossa.
- **Consequência:** "copiar o `DCTDecode` como `.jpg`" (decisão 0004) é sempre seguro; só não dá para supor que o JPEG do PDF é o original. Um `DCTDecode` com `SMask` existe (LibreOffice): copiar o JPEG perde o alfa; nesse caso é preciso decodificar e gravar PNG com o alfa, ou aceitar a perda e avisar.

### 3. Alfa sempre como `SMask` separado; cinza pode virar RGB
- **Observado:** o `selo.png` (RGBA) virou cor + `SMask` `DeviceGray` 160 × 160 nos 5. O PNG cinza do ornamento ficou cinza no LaTeX, Typst e LibreOffice, mas o Chrome o gravou como RGB ICC (bpp 24). O LaTeX copia o IDAT do PNG (`/DecodeParms << /Predictor 10 /Colors n /Columns w >>`), os outros recomprimem.
- **Consequência:** a reconstrução do PNG precisa juntar imagem + `SMask` e tratar preditores PNG no Flate (o PDFium já devolve os pixels decodificados; vale usá-lo em vez de ler o stream cru). Profundidade de cor não é sinal confiável do original.

### 4. Gráfico vetorial: três formas bem diferentes
- **Observado:** LaTeX: um form XObject 283 × 181 pt com 22 objetos (13 textos inteiros por rótulo, fonte Helvetica **não embutida**). O `dump` mostra os filhos do form em coordenadas locais (o título do gráfico em y = 605,8, quando o form está em y = 410…591), como já visto no achado 010. Typst e Chrome: o SVG vira caminhos na própria página (10: fundo + 4 barras + 5 traços de eixo) e **um objeto de texto por glifo** (Typst: `"P"`, `"á"`, `"g"`…; Chrome: idem, às vezes pares como `"in"`), com espaços como objetos vazios. LibreOffice: caminhos + um texto por rótulo, em `LiberationSans` (substituta da Helvetica, não embutida). Nos PDFs com tags os rótulos ficam **dentro** do `Figure` (Chrome `Figure mcid=7`, LibreOffice-tagged `Figure mcid=14`, Typst com `Span(Alt=…)` no BDC).
- **Consequência:** para achar a figura vetorial, os sinais são: form XObject (LaTeX), conteúdo marcado dentro de `Figure` (Typst/Chrome/LO-tagged) e, sem tags, um aglomerado de caminhos preenchidos com textos curtos ao redor (LibreOffice sem tags). Hoje a saída do LaTeX já sai como `<!-- figure text: … -->`, mas no Chrome e no LibreOffice os rótulos viram parágrafos soltos (`Páginas por segundo, por produtor`, `LaTeX`, `Typst`…).

### 5. Texto alternativo: só Typst e Chrome, e só com o atributo `alt`
- **Observado:** com `fig-alt=` (sintaxe do Quarto) o pandoc ignorou o atributo e Typst/Chrome usaram a **legenda** como `/Alt`. Com `{alt="…"}` o `/Alt` sai certo nos dois. O LibreOffice-tagged emite `Figure` sem `/Alt` porque o writer ODT do pandoc 3.14 não grava `svg:title`/`svg:desc` no `draw:frame` (que o LibreOffice usaria: **não verificado**). Imagens sem alt (ornamento) viram `Figure` sem `/Alt` em todos os três produtores com tags; nenhum as marca como `Artifact`.
- **Consequência:** `/Alt` é o melhor texto para `![alt](…)` quando existe; sem ele, usar a legenda (`Caption` irmão ou filho) e, por último, vazio. "Decorativa" não pode ser inferida de `Artifact` nestes produtores; um critério geométrico (imagem pequena e larga, repetida, sem legenda) seria o sinal.

### 6. Legendas: posição na árvore varia
- **Observado:** Typst: `Div > (Caption, Figure)`, com a legenda **antes** da figura na árvore embora venha depois na página, e "Figura\u{a0}1:" com NBSP. Chrome: `Figure > (Figure, Caption)`, sem número. LibreOffice-tagged: `P > Figure` e depois um `Caption` irmão. LaTeX e Typst numeram em português ("Figura 1:"); LibreOffice e Chrome não numeram.
- **Consequência:** ligar legenda e figura pela proximidade geométrica (bloco logo abaixo ou acima, centrado na largura da imagem), usando as tags só como confirmação.

### 7. Página digitalizada: cobertura total em 3 produtores, só a área de texto no LibreOffice
- **Observado:** LaTeX, Typst e Chrome desenham a imagem do tamanho da folha (≥ 99,9 % da área), sem nenhum texto. No LibreOffice a imagem fica dentro das margens (458 × 648 pt, 59 % da folha, ~130 dpi) e o rodapé do documento escreve o número da página ("4") abaixo da imagem. O pdfsift atual já avisa `page 4 has no text layer (scanned?)` nos 5, inclusive no LibreOffice, apesar do "4" do rodapé.
- **Consequência:** detectar página digitalizada por "uma imagem cobre a maior parte da **área útil** e o texto que sobra é só mobiliário (número de página)", não por "imagem do tamanho da página" nem "zero caracteres".

### 8. Camada OCR invisível (LaTeX)
- **Observado:** p. 5 do LaTeX: a mesma imagem de fundo e 11 objetos de texto com `mode=Invisible` (Tr 3), nas mesmas posições do `scan.pdf` original (primeira linha x = 71,2, y = 73,7, w = 453,0 nos dois; última em y = 211,1). O pdfsift atual extrai esse texto normalmente e não avisa.
- **Consequência:** texto invisível sobre uma imagem de página inteira é o caso "PDF pesquisável" e deve ser extraído como texto (a imagem vira detalhe). Texto invisível **sem** imagem por baixo é outra história (texto escondido) e merece aviso. O gabarito desta página é o `scan.md`, não o `source.md`.

### 9. Chrome: página nomeada e tamanho do papel
- **Observado:** com `@page digitalizada { margin: 0 }` o Chrome imprime a página digitalizada sem o cabeçalho/rodapé dele. O padrão do Chrome é Carta (612 × 792); sem `@page { size: A4 }` a imagem de 297 mm partia em duas páginas. A margem do `<p>` do pandoc em volta da imagem criava uma página em branco antes da digitalizada.
- **Consequência:** só para o corpus: os outros documentos do Chrome continuam em Carta; este está em A4.

## Bugs e limitações de ferramentas
- pandoc 3.14: `fig-alt` não existe (é do Quarto); o writer ODT não grava texto alternativo.
- pandoc avisa `Could not convert image … grafico.figpdf` (extensão desconhecida), mas deixa o `\includegraphics` e o LuaLaTeX inclui o PDF pela regra de gráficos.
- `ffmpeg` (encoder `mjpeg`) não grava JPEG de 1 componente: `-pix_fmt gray` vira `yuvj444p`.
- `dump`: filhos de form XObject em coordenadas locais (já no achado 010); o resumo de imagens não mostra `SMask`, `DecodeParms` nem se dois desenhos usam o mesmo XObject (foi preciso ler os bytes).

## Próximos passos sugeridos
1. Na extração (0.2.0): chave de deduplicação por XObject; `DCTDecode` sem `SMask` copiado, o resto PNG (com alfa do `SMask`).
2. No `dump`: mostrar `smask`, o número do objeto (ou hash) de cada imagem e aplicar a matriz do form aos filhos.
3. Regra de página digitalizada pela área útil (achado 7) e teste com os 5 PDFs + a p. 5 do LaTeX (com OCR: sem aviso).
4. Figura vetorial sem tags (LibreOffice): agrupar caminhos preenchidos + rótulos curtos num bloco de figura.
