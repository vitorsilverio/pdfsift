# Achado 020: figuras renderizadas como uma imagem (0.2.0-h)

## Estado

- **Feito:** `src/figures.rs` (detecção pura + renderização de uma região da página), `layout::extract::page_drawings` (objetos de topo: tipo, caixa, conteúdo dos forms, MCIDs, `/Artifact`), integração em `convert::collect_images` (a figura é mais uma entrada a posicionar, numerada junto com as imagens) e em `markdown::render` (os blocos-rótulo saem do fluxo de texto). Mesclado com 0.2.0-f (legendas), 0.2.0-g (decorativas) e 0.2.0-i (alfa, cópia do JPEG de scan): a figura renderizada passa pelo `captions::find` como qualquer imagem, então a legenda vira o alt e não se repete. Testes: 8 unitários (`figures::tests`), `tests/figures.rs` (contagem por PDF de todo o corpus, rótulos fora do texto nos 5 produtores, `--no-images`, determinismo), `tests/images.rs` e `tests/captions.rs` atualizados.
- **Não feito:** figura vetorial **sem nenhum texto** (logotipo USGS); recortar só os objetos da figura (o recorte retangular leva junto texto vizinho que contorna a figura, mapa USGS); rotação de página.
- **Próximo sugerido:** medir em PDFs com gráficos do matplotlib/Excel colados (forms com centenas de paths) e em páginas com caixas de destaque e tabelas zebradas reais.

Data: 2026-11-30. Arquivos: os 23 PDFs de `tests/corpus/generated/*/out/` e `tests/corpus/third-party/`. Ferramentas: `pdfsift --image-stats` (linhas `figure:`), `pdfsift dump --paths --marks`, `blocks --words`, PDFium chromium/8179 via pdfium-render 0.9.6.

## Resultado por PDF

| PDF | figuras (certas/falsas) | fonte | imagens fundidas | rótulos tirados do texto | alt |
|---|---|---|---|---|---|
| images Chrome | 1/0 | tag `Figure` | 0 | 13 | legenda + `/Alt` como título |
| images LibreOffice | 1/0 | aglomerado vetorial | 0 | 13 | legenda |
| images LibreOffice tagged | 1/0 | tag `Figure` | 0 | 13 | legenda |
| images LaTeX | 1/0 | form (PDF embutido) | 0 | 13 | legenda "Figura 3: …" |
| images Typst | 1/0 | tag `Figure` | 0 | 13 | legenda + `/Alt` |
| arXiv Word 2509.09931 | 1/0 (Fig. 2) | form | 0 | 44 | "Fig. 2. Proposed GRU-CNN model…" |
| arXiv ICASSP 2509.23299 | 1/0 (Fig. 1) | form (`figure*`) | 0 | 22 (+ 5 emojis Type3 fora do form) | "Fig. 1: Overview…" |
| USGS fs20243057 | 1/0 (mapa) | tag `Figure` (form + moldura) | 4 | 4 (legenda do mapa) | "Figure 1. The 2024…" |
| kitchen-sink (4), two-columns (5), hard-tables (5), ACM | 0/0 | – | 0 | 0 | – |

Não renderizadas, de propósito: as figuras de uma imagem só (fotos USGS Fig. 2 e 3, ACM, Word Fig. 1, as imagens do documento `images`) continuam exportadas pelos pixels nativos (achado 016); o logotipo vetorial USGS (35 paths, tag `Figure`, nenhum texto); os sombreados atrás das colunas da p. 2 do USGS (form com 1 path + 1 shading); o fundo de coluna do Word p. 2 (path 237×599 com o texto por cima); a tabela do Word p. 3 (220 réguas + fundo com texto + realces de linha).

Diff do Markdown antes/depois (`-o`, mesma versão sem a mudança): zero linhas nos 15 PDFs sem figura. Nos 8 com figura, só muda o que se espera: os rótulos (parágrafos soltos no Chrome/LibreOffice/Typst, comentário `figure text` no LaTeX/Word/ICASSP/USGS) viram uma linha `![…](pNNN-MM.png)`; as 4 imagens do mapa USGS viram uma; no ICASSP, os 5 comentários `figure text: ❄️` (glifos Type3 do form desenhados fora dele, achado 010) somem e **três parágrafos que eles partiam voltam a se juntar** (um deles através da quebra de página).

## Algoritmo

1. **Desenhos** (`page_drawings`): cada objeto de topo da página com caixa (topo em cima), MCIDs (o próprio e, num form, os dos descendentes), `/Artifact` e, para forms, quantas imagens, paths e textos com área ele contém (recursivo, profundidade ≤ 64). A caixa de um form é a união dos descendentes com área, levada à página pela matriz do form e recortada pela caixa que o PDFium dá ao form. Observado: o PDFium dá a caixa dos filhos **no espaço do form** (no LaTeX, os rótulos aparecem 195 pt abaixo do form) e a do form já transformada; o form vazio do mapa USGS esticava a caixa até o canto (achado 015, item 5). Objetos de texto sem área (os espaços do Chrome/Typst) não contam.
2. **Fontes de figura**, nesta ordem; um desenho usado por uma não entra nas seguintes:
   1. **tag `Figure`**: objetos cujo MCID pertence ao `Figure` mais interno (`figure_tags`); um `Caption` dentro do `Figure` fica de fora (Chrome: `Figure > (Figure, Caption)`). Alt = `/Alt` do `Figure` interno, senão do externo.
   2. **form de figura**: form de topo, fora de `/Artifact`, com menos de metade da página (`FIGURE_MAX_PAGE_SHARE`, achado 012).
   3. **aglomerado vetorial**: paths de topo restantes, ligados quando as caixas, crescidas de `CLUSTER_GAP`, se tocam. Precisa de `MIN_INK_SHAPES` formas (os dois lados ≥ `SHAPE_MIN`) que **não contêm** o centro de nenhuma palavra: barras. Fundo de tabela, faixas zebradas, realce de linha e caixa de código contêm texto e contam 0.
3. **Teste de conteúdo** (todas as fontes, `content_is_figure`): ≥ 2 imagens, ou texto + (uma imagem ou ≥ `MIN_VECTOR_PATHS` paths). Uma imagem com moldura continua imagem; paths sem texto não viram figura.
4. **Guarda de prosa**: descarta a candidata se tiver ≥ `PROSE_MAX_LINES` linhas com ≥ `PROSE_LINE_WORDS` palavras centradas nela e tamanho ≥ `PROSE_SIZE` × corpo. Sem o critério de tamanho, a Fig. 2 do Word era recusada: rótulos como `k=3, s=1, g 1 =g 2 =C out /2` (3,9 pt numa página de 9 pt) dão 11 "palavras" por causa dos índices separados.
5. Candidatas que se sobrepõem são unidas (USGS: o form do mapa e a moldura com o mesmo MCID).
6. **Rótulos**: blocos com ≥ `LABEL_OVERLAP` da área dentro da região (a região cresce para contê-los) ou cujas palavras estão todas no form da figura (os emojis Type3 fora do form no ICASSP). Região final com margem `PAD`, recortada à página.
7. **Imagens fundidas**: imagens cujo objeto de topo está na figura ou cuja caixa cabe na região (± `INSIDE_TOL`) não são exportadas sozinhas.
8. **Renderização** (`render_region_png`): bitmap BGRA do tamanho da região, página desenhada no tamanho de 150 dpi com origem deslocada (`set_origin`), fundo branco, sem anotações; PNG pelo mesmo codificador das imagens. Lado máximo `MAX_RENDER_SIDE` (escala reduzida acima disso). Nome `pNNN-MM.png`, numeração compartilhada com as imagens da página na ordem de leitura.
9. **Saída**: a figura entra como `markdown::Image` na posição de leitura (`place_images`), então a legenda geométrica vira o alt (0.2.0-f) e o `/Alt` só fica como título quando diz mais. Os blocos-rótulo **sempre** saem do fluxo, para que os parágrafos em volta se juntem igual com e sem imagens. Com o PNG gravado, os rótulos são descartados (economia de tokens: o leitor os vê na imagem; ICASSP eram ~1000 caracteres de rótulos sem ordem útil). Sem PNG (`--no-images`, limite de imagens, falha de renderização), vira `\[image: alt\]` seguido de um único `<!-- figure text: … -->`.

## Tolerâncias

| Constante | Valor | Motivo |
|---|---|---|
| `MIN_VECTOR_PATHS` | 6 | figuras do corpus: 9 (LaTeX), 10 (Chrome, Typst, LibreOffice), 117 (Word), 425 (ICASSP); caixa de texto com 4 réguas: 4; sombreado USGS: 1 |
| `PROSE_LINE_WORDS` / `PROSE_MAX_LINES` | 8 / 2 | rótulos do corpus ≤ 6 palavras; linhas de corpo 10–17 |
| `PROSE_SIZE` | 0,95 × corpo | rótulos de gráfico 0,53–0,93 do corpo; Word 0,43 |
| `CLUSTER_GAP` | 0,5 em | marcas de eixo encostam no eixo, barras ficam sobre ele |
| `SHAPE_MIN` | 2 em | barras 2,7–8,3 em; réguas, marcas e realces de linha ≤ 1,1 em |
| `MIN_INK_SHAPES` | 3 | 4 barras nos gráficos; fundos e faixas com texto contam 0 |
| `LABEL_OVERLAP` | 50 % | rótulos inteiros dentro; legenda e parágrafos fora |
| `PAD` | 0,2 em | traços na borda da região |
| `INSIDE_TOL` | 1 pt | imagem dentro da região |
| `RENDER_DPI` / `MAX_RENDER_SIDE` | 150 / 2000 px | o mesmo dpi das páginas escaneadas (achado 017); limite contra página hostil |

## Falhas conhecidas e limites

- **Recorte retangular**: a região do mapa USGS (x 139–575, y 506–758) inclui texto do corpo que contorna a inserção do Alasca e o fim da coluna do meio ("At its peak (2021–23)…"). O texto continua no Markdown (fica só repetido na imagem). Renderizar só os objetos da figura exigiria esconder os outros (o PDFium não tem isso pronto).
- **Figura vetorial sem texto** não é renderizada (logotipo USGS). Um diagrama só de formas, sem rótulo, se perderia; nenhum no corpo.
- **Aglomerado vetorial** só olha paths de topo: um gráfico desenhado dentro de um form sem rótulos, ou com barras que contêm o valor escrito dentro, não passa. Pizza com rótulos dentro das fatias também não (não visto).
- A guarda de prosa por número de palavras falharia num diagrama com frases longas em tamanho de corpo dentro de caixas (não visto).
- Página com rotação ou CropBox deslocado: não tratado (como no resto do layout).
- `--image-stats` conta a figura em `png=` e `placed=`; `found=` continua contando só objetos imagem.

## Não verificado

- Gráficos do matplotlib/Excel/PowerPoint colados em PDFs reais; tabelas zebradas e caixas de destaque reais (no corpus só há o Word p. 3, que passa).
- Desempenho em páginas com milhares de paths (o agrupamento é O(n²) nos paths de topo livres).
- Renderização em Linux/macOS (só Windows; o PNG depende do build do PDFium, como nas páginas escaneadas).
