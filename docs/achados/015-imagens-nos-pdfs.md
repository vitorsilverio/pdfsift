# Achado 015: como os PDFs do corpus guardam imagens

## Estado
- **Feito:** `pdfsift dump --images` (commit `f71dcef`): para cada objeto imagem (também dentro de forms) mostra pixels nativos, dpi, bpp, espaço de cor, filtros, tamanho e hash (FNV-1a 64) dos dados guardados, tamanho decodificado, matriz, bitmap cru e bitmap renderizado (com contagem de alfa), marcas, MCID e o elemento de estrutura dono do MCID (com `/Alt`); no fim, as imagens com os mesmos bytes desenhadas mais de uma vez. Medidas nos 18 PDFs do corpus (9 com imagem). Regras propostas abaixo (§ Regras propostas).
- **Não feito:** nenhuma imagem repetida, decorativa raster, inline, JPEG CMYK, 16 bits, JBIG2 ou CCITT no corpus: essas partes são **inferência ou documentação**, não medida. O documento `images` do corpus (0.2.0-a, em paralelo) deve cobrir; os limiares de decorativas precisam ser conferidos nele.
- **Próximo sugerido:** rodar `dump --images` no documento `images` assim que existir e preencher a tabela de decorativas/repetidas; testar a renderização de um form de figura (mapa USGS) como uma imagem só.

Data: 2026-11-29. Arquivos: `tests/corpus/generated/{kitchen-sink,two-columns,hard-tables}/out/*.pdf` (14 PDFs; só o kitchen-sink tem imagem: a `figura.png`, PNG RGB 8 bits 480×280, IDAT de 1767 B) e `tests/corpus/third-party/**` (arXiv ACM 2502.12447, arXiv Word 2509.09931, arXiv ICASSP 2509.23299, USGS fs20243057). Ferramentas: `pdfsift dump --images` (PDFium chromium/8179 via pdfium-render 0.9.6); para o que o PDFium não expõe (número do objeto, `/SMask`, `/DecodeParms`, `/Decode`, base do `/Indexed`, imagens inline), um script Python descartável que lê os dicionários das imagens direto dos bytes do arquivo (expande object streams) e procura `BI … ID` nos content streams; para conferir decodificação e alfa, um exemplo Rust descartável com `get_processed_bitmap`/`get_raw_bitmap` cujos bitmaps foram convertidos em PNG e olhados. Nada disso foi commitado.

## Resumo

| PDF (produtor) | imagens na página | filtro | cor (dicionário → PDFium) | máscara | dpi exibido | onde | ligação com estrutura |
|---|---|---|---|---|---|---|---|
| kitchen-sink LaTeX (pandoc-lualatex) | 1 | Flate + `/DecodeParms /Predictor 10` | DeviceRGB → DeviceRGB, 24 bpp | não | 127 | página | sem tags |
| kitchen-sink Typst | 1 | Flate | `ICCBased` (obj. ref.) → ICCBased | não | 139 | página | BDC `Span(Alt=…)`; `Div > Figure alt=` + `Caption` |
| kitchen-sink LibreOffice | 1 | Flate | DeviceRGB → DeviceRGB | não | 123 | página | sem tags |
| kitchen-sink Chrome | 1 | Flate | `[/ICCBased n]` → ICCBased | não | 155 | página | BDC `Figure`; `Figure > Figure alt=`; legenda **sem marca** |
| ACM 2502.12447 (pdfTeX) | 1 | Flate | DeviceRGB | **`/SMask`** (Gray 8 bits, Flate) | 245 | página | sem tags |
| Word 2509.09931 | 1 | **DCT** (JFIF, 3 comp.) | DeviceRGB | não | 200 | página | BDC `Span`; `P > Sect` sem `/Alt` |
| USGS (InDesign) p. 2 | 2 | **JPX** (JP2) | DeviceRGB → **Unknown**, 24 bpp | não (ver 6) | 135–150 | página | BDC `Figure`; `Art > Figure alt=` |
| USGS (InDesign) p. 1 | 4 | Flate | `[/Indexed /DeviceCMYK n]` → Indexed, 8 bpp | 3 com `/SMask` (JPX gray) | 150 | **form** (PDF colocado) com 4 imagens + 8 objetos de texto | form com BDC `Figure`; filhos com `PlacedPDF` |
| ICASSP 2509.23299, two-columns, hard-tables | 0 | – | – | – | – | – | – |

Imagens inline (`BI … ID … EI`): **0** em todos os 18 PDFs. Imagens repetidas (mesmos bytes, desenhadas mais de uma vez): **0** como objetos de página; mas o InDesign grava streams **duplicados** com números de objeto diferentes (6).

## Achados

### 1. Todo produtor guarda a mesma PNG de um jeito diferente

Observado (`figura.png`, 480×280, RGB 8 bits, IDAT 1767 B):

| produtor | stream | bytes guardados | decodificado (PDFium) |
|---|---|---|---|
| LaTeX (luatex) | Flate + Predictor 10, `/Colors 3 /Columns 480` | 1767 B: **o IDAT da PNG, byte a byte** (achado no PDF por busca) | 403 200 B = 480·280·3 |
| Typst | Flate, ICCBased | 2696 B (recomprimido) | 403 200 B |
| LibreOffice | Flate, DeviceRGB | 2693 B | 403 200 B |
| Chrome | Flate, ICCBased (perfil embutido) | 2692 B | 403 200 B |

Os quatro hashes dos dados guardados são diferentes (`a4810e…`, `08acee…`, `4d77a3…`, `591a63…`).

Consequência: só o LaTeX permitiria remontar a PNG original sem recomprimir (IHDR + o stream), e para isso seria preciso ler `/DecodeParms`, que o PDFium não expõe. Não vale a pena: recodificar em PNG os pixels decodificados é o caminho único. O hash serve para deduplicar **dentro** de um PDF, não para reconhecer a mesma imagem entre produtores.

### 2. O que o PDFium dá, e o que não dá

Medido em todas as 9 imagens:

- `FPDFImageObj_GetImageDataRaw`: os bytes do stream como estão no arquivo. Para DCT (Word) começa com `ffd8ffe0…JFIF`; para JPX (USGS) com `0000000c6a502020` (caixa JP2). **Copiar o stream DCT para um `.jpg` deu um JPEG válido** (aberto e conferido: 652×219, o espectrograma da Fig. 1 do Word).
- `FPDFImageObj_GetImageDataDecoded`: aplica só os filtros "de stream" (Flate, com predictor). **Não decodifica DCT nem JPX**: para os dois, decodificado = cru (27 073 B e 33 479/48 386 B). Para `Indexed` devolve os índices da paleta (319 371 B = 741·431·1), sem a paleta.
- `FPDFImageObj_GetBitmap` (`get_raw_bitmap`): pixels **no tamanho nativo exato** (480×280, 817×606, 741×431…), sempre `BGR` nos 9 casos: converte Indexed-sobre-CMYK, ICCBased, JPX e DCT para RGB. **Ignora a máscara** (`/SMask`). Conferido visualmente: mapa USGS (Indexed CMYK) e foto JPX saem com as cores certas.
- `FPDFImageObj_GetRenderedBitmap`: aplica máscara e matriz, sempre `BGRA`, mas **no tamanho exibido em pontos, ou seja, a 72 dpi**: 480×280 vira 224×131 (Chrome), 817×606 vira 241×179 (ACM). O `get_processed_bitmap` do pdfium-render contorna isso mudando a matriz do objeto e renderizando de novo, mas o resultado **não tem o tamanho nativo exato** (815×604 para 817×606; 740×431 para 741×431; 652×217 para 652×219) e vem reamostrado. Ele também altera e restaura a matriz do objeto (mutação de estado, precisa de `&mut`).
- `FPDFImageObj_GetImageMetadata`: dpi (pixels ÷ polegadas exibidas), bpp e espaço de cor. **JPX com `/ColorSpace /DeviceRGB` no dicionário volta `Unknown`** (bpp 24 correto). ICCBased volta `ICCBased` (o pdfium-render chama de `CalibratedICCProfile`), Indexed volta `Indexed` sem a base.
- `FPDFPageObj_HasTransparency`: **não vê `/SMask` de imagem**. ACM (SMask real, 60 % dos pixels transparentes) dá `false`; as 3 imagens USGS com SMask dão `true`, provavelmente pelo ExtGState em volta (não verificado).
- Não expostos: número do objeto, `/SMask`, `/Mask`, `/Decode`, `/DecodeParms`, `/Interpolate`, base e paleta do `/Indexed`, se a imagem é inline ou XObject.

### 3. Máscara (alfa)

Observado: ACM tem `/SMask` (Gray 8 bits). O bitmap renderizado tem 73,8 % dos pixels com alfa < 255 e 60,3 % com alfa 0 (a 72 dpi); na versão "processed" do crate, 73,0 %. O bitmap cru (sem máscara) tem **fundo branco** sob a área transparente e as bordas das setas ficam serrilhadas, mas a figura é perfeitamente legível. Nas 3 inserções do mapa USGS com SMask, a máscara é toda opaca (alfa 0/0 no renderizado).

Falso alfa: as fotos JPX do USGS renderizadas têm 1,6–5,7 % de pixels com alfa < 255, concentrados numa moldura de 2–3 px e nos cantos (em 354×241: colunas 0–2 e 351–353 inteiras, depois 6–8 por coluna). Causa não verificada: reamostragem na borda ou canal de opacidade dentro do JP2. Qualquer teste de "tem alfa" precisa descontar a borda.

Consequência: na 0.2.0, exportar o `GetBitmap` (exato, sem alfa) é seguro para o corpus. Fica um risco **não medido**: imagens RGBA cuja cor sob a área transparente é preta (comum em PNG com fundo transparente) sairiam com fundo preto. Se aparecer no documento `images`, a saída é renderizar com máscara (bitmap renderizado com escala) só para imagens cuja máscara não é toda opaca.

### 4. Tamanho exibido × nativo

dpi exibido: 123 (LibreOffice), 127 (LaTeX), 139 (Typst), 155 (Chrome) para a mesma PNG com largura 60 %; 200 (Word, JPEG), 245 (ACM), 135–150 (USGS). Nenhuma imagem é exibida abaixo de 120 dpi. Matrizes todas sem rotação nem espelhamento (`b = c = 0`, `a, d > 0`).

Consequência: exportar sempre no tamanho nativo; nunca pelo renderizado (72 dpi perderia metade da resolução ou mais).

### 5. Imagens dentro de forms: o mapa USGS

Observado: o mapa (Figura 1 do USGS, p. 1) é um PDF colocado no InDesign: form `134` com BDC `Figure` (MCID 4, `/Alt` "Map showing…") contendo 4 imagens Indexed/CMYK (mapa principal 741×431 px e 3 inserções 154×46, 103×75, 167×150), 8 objetos de texto (legenda "EXPLANATION", "Climate divisions"…), 3 paths e um form vazio. O form vazio fica em `x=0 y=792 w=0 h=0` e **estica o bbox do form** para `x=0 y=508 w=573 h=284`; a união dos filhos não vazios é `x=141–569, y=508–757`.

Consequência: exportar as 4 imagens separadas perde a legenda do mapa (que está em texto) e põe pedaços soltos na saída. A unidade certa é o form (uma figura = um form que tem `Figure` ou mistura imagens e texto): renderizar a região dele como uma imagem só. Ao calcular a região, ignorar filhos com área zero. O `/Alt` do `Figure` vale para o form, não para cada imagem (o MCID está no form, os filhos só têm `PlacedPDF`).

### 6. Repetição e deduplicação

Observado: nenhuma imagem de página aparece duas vezes no corpus. Mas no USGS os dados das máscaras aparecem duplicados: os objetos 574/583, 576/585 e 578/587 têm **bytes idênticos** (SHA-1 `3f8c51…`, `5477fc…`, `1ad3c1…`) e números de objeto diferentes (um é a máscara de luminosidade de um ExtGState `/SMask /S /Luminosity /G`, o outro o `/SMask` da imagem). Esses objetos não aparecem como objetos de página (o PDFium não lista máscaras nem os forms `/G` de máscaras de luminosidade, o que é correto).

Consequência: deduplicar por **conteúdo**, não por número de objeto. De qualquer modo o PDFium não dá o número do objeto. Chave proposta: `(tamanho, hash)` dos bytes de `GetImageDataRaw`, mais os pixels nativos. A mesma imagem desenhada com máscaras diferentes teria a mesma chave (não visto; aceitável).

### 7. Ligação com a estrutura (`/Alt`, MCID)

| produtor | marca no objeto | elemento dono do MCID | `/Alt` | legenda na estrutura |
|---|---|---|---|---|
| Typst | `Span(Alt="Gráfico…" MCID=79)` | `Div > Figure` | sim, = texto da legenda | `Div > Caption` (MCID 80), irmã do `Figure` |
| Chrome | `Figure(MCID=2)` | `Figure > Figure` | sim, no `Figure` interno, = legenda | **não**: o texto da legenda não tem marca nenhuma |
| Word | `Span(MCID=1)` | `P > Sect` | não | não (legenda é um `P` comum) |
| USGS | `Figure(MCID=127/128)`; mapa: no form | `Art > Figure`; mapa: `Figure` | sim: Fig. 2 e 3 = texto da legenda (sem o "Figure N."); Fig. 1 parafraseia ("Map showing the 2024 federally funded…" × legenda "The 2024 federally funded…") | não (legenda é `P`) |
| LaTeX, LibreOffice (sem tags), ACM | – | – | – | – |

Observado ainda: o USGS marca o logotipo, **vetorial** (35 paths, MCID 126), como `Figure alt="U.S. Geological Survey logo."`. Não há imagem para exportar.

Consequência: `/Alt` está no `Figure` dono do MCID do objeto (ou do form que o contém); o Typst também o repete na marca BDC. Em 4 das 5 figuras com `/Alt` (3 produtores) ele **repete a legenda** (a 5ª a parafraseia): emitir `![alt](…)` e a legenda como parágrafo duplica o texto. Preferir: alt = legenda quando houver legenda; `/Alt` só quando não houver legenda geométrica. Um `Figure` sem imagem (logo vetorial) não gera imagem.

### 8. Legenda × imagem (geometria)

Vão entre a base da imagem (ou do form da figura vetorial) e o topo do primeiro objeto de texto da legenda:

| PDF | figura | vão | vão/tamanho da fonte | alinhamento | prefixo |
|---|---|---|---|---|---|
| kitchen-sink LaTeX | raster | 11,3 pt | 1,13 em | centralizada (Δ centro 0,0) | "Figura 1:" |
| kitchen-sink Typst | raster | 6,7 pt | 0,61 em | centralizada (Δ 0,25) | "Figura 1:" (NBSP) |
| kitchen-sink LibreOffice | raster | 8,9 pt | 0,74 em | esquerda (Δx 0,9), itálico | nenhum |
| kitchen-sink Chrome | raster | 5,1 pt | 0,43 em | esquerda (Δx 0,4) | nenhum |
| ACM | raster | 13,4 pt | 1,49 em | largura da imagem | "Figure 1:" (negrito `LinLibertineTB`) |
| ICASSP | vetorial (form, 425 paths + 31 textos) | 12,4 pt | 1,24 em | largura da página (`figure*`) | "Fig. 1" (negrito `-Medi`) |
| Word Fig. 1 | raster | 1,9 pt | 0,24 em | esquerda (Δx 0,1) | "Fig. " |
| Word Fig. 2 | vetorial (form, 117 paths + 136 textos) | 3,2 pt | 0,40 em | esquerda | "Fig. " |
| USGS Fig. 2 | raster | 5,6 pt | 0,59 em | esquerda (Δx 1,6) | "Figure 2." (negrito) |
| USGS Fig. 3 | raster | 5,3 pt | 0,56 em | dentro do x da imagem (só na coluna 3) | "Figure 3." |
| USGS Fig. 1 | mapa (form) | – | – | **ao lado**, à esquerda do mapa, alinhada pela base | "Figure 1." |

Consequência: legenda **abaixo** em 10/11, com vão de 0,24–1,49 em; ao lado em 1/11. Nenhuma acima no corpus (tabelas têm legenda acima, achado 013). Regra: o primeiro bloco abaixo da figura, a ≤ 2 em, cujo x se sobrepõe ao da figura; com prefixo `Fig.|Figure|Figura|Figuur|Abbildung` + número, a confiança é alta (9/11 têm prefixo). Sem prefixo (Chrome, LibreOffice do pandoc), só a proximidade decide, e "o parágrafo seguinte" também está perto: exigir vão menor que o espaço entre parágrafos daquela página ou o estilo diferente (itálico do LibreOffice).

### 9. Figuras vetoriais

Observado: ICASSP Fig. 1 (form de 456 objetos: 425 paths, 31 textos), Word Fig. 2 (form de 253: 117 paths, 136 textos, 1 form), logo USGS (35 paths soltos na página, marcados `Figure`), faixa de cabeçalho USGS (form `Artifact` com um sombreamento). Nenhuma tem objeto imagem.

Consequência: a extração de imagens por objeto não vê figuras vetoriais. Os rótulos delas entram no texto (o "texto de figura" da questão 6b, já detectado por `Word::figure` quando estão num form). Para exportá-las seria preciso renderizar a região (mesma rotina do mapa USGS, item 5); decidir junto com a questão 6b.

### 10. Decorativas

Observado: **nenhuma imagem raster decorativa** no corpus. As decorações são vetoriais: réguas (paths finos), a faixa do cabeçalho USGS (form `Artifact` + sombreamento), o logo USGS (paths), marcadores de lista do Chrome (paths pequenos, achado 004). A menor imagem raster é uma inserção do mapa USGS, 49×36 pt (103×75 px), e faz parte de uma figura.

Consequência: limiares de decorativas abaixo são propostas a conferir no documento `images`.

## Regras propostas (para a 0.2.0-c e a 2ª leva)

1. **Quais exportar:** todo objeto imagem de página fora de `/Artifact`, que não seja decorativo (regra 5). Imagens dentro de um form que também tem texto ou outras imagens (form `Figure`, PDF colocado): exportar o form inteiro renderizado (2ª leva; na 0.2.0-c, exportar as imagens soltas é aceitável, com o `/Alt` do form só na maior delas).
2. **Pixels:** `FPDFImageObj_GetBitmap` (tamanho nativo exato, BGR) → PNG. Nunca `GetRenderedBitmap` sem escala (72 dpi).
3. **JPEG sem recodificar** quando: filtros = exatamente `[DCTDecode]`; espaço de cor do metadata ∈ {DeviceGray, DeviceRGB, CalGray, CalRGB, ICCBased} com bpp ∈ {8, 24}; bytes começam com `FF D8 FF`. Senão, PNG pelo bitmap. Isso exclui CMYK (bpp 32, risco do CMYK invertido do Adobe/`APP14 transform`), Indexed, Lab, cadeias `[FlateDecode DCTDecode]`. Fica sem defesa um `/Decode [1 0]` num JPEG gray/RGB (invisível ao PDFium; raro, não visto). JPX nunca passa direto (leitores e agentes raramente abrem `.jp2`): vai para PNG.
4. **Deduplicação:** chave `(len, hash)` dos bytes de `GetImageDataRaw` + pixels nativos; a mesma chave reaproveita o arquivo já gravado (`p001-01.png` citado de novo). Não usar número de objeto (indisponível e enganoso: item 6). Hash: FNV-1a 64 basta para deduplicar dentro de um documento junto com o tamanho; ou um hash criptográfico se o crate já estiver na árvore.
5. **Decorativas** (a conferir): descartar se (a) o objeto ou um form em volta tem marca `Artifact`; (b) lado exibido < 0,5 em do texto dominante, ou nativo ≤ 8 px em algum lado (fios, espaçadores, marcadores); (c) razão de aspecto > 20:1 com lado menor < 1 em (réguas raster); (d) mesma chave em ≥ metade das páginas (≥ 2) na mesma posição ±`POS_TOL`, ou dentro da faixa de mobília (achado 008): logo de cabeçalho. Não descartar só por ser pequena: as inserções do mapa (49×36 pt) são conteúdo.
6. **Texto alternativo:** legenda geométrica (item 8) > `/Alt` do `Figure` dono do MCID do objeto ou do form > vazio. Quando a legenda vira o alt, não emitir a legenda de novo como parágrafo.
7. **Dependências:** o pdfium-render, com as features padrão, já puxa `image` 0.25 só com `jpeg` (`zune-jpeg`, `moxcms`), que o pdfsift não usa. Para escrever PNG: `default-features = false, features = ["pdfium_latest", "thread_safe"]` no pdfium-render (tira `image`, `zune-jpeg`, `moxcms`) e o crate `png` (MIT/Apache) para codificar os bytes do `GetBitmap` (trocar BGR → RGB e tirar o padding do stride). Não é preciso a feature `image` do pdfium-render: `get_raw_bitmap`, `get_raw_image_data`, `filters`, `width/height`, `bits_per_pixel`, `color_space` existem sem ela; só `get_raw_image`/`get_processed_image` (que devolvem `DynamicImage`) dependem dela.

## Armadilhas (documentação, não medidas no corpus)

- **JPEG CMYK**: com `APP14 Adobe` os valores costumam estar invertidos; copiar o `.jpg` faz muitos visualizadores mostrarem negativo. Por isso CMYK vai para PNG (o `GetBitmap` converte).
- **JPX**: pode trazer o próprio espaço de cor e canal de opacidade (`/SMaskInData`); o metadata do PDFium dá `Unknown` (item 2).
- **16 bits por componente**: o `GetBitmap` devolve 8 bits; perda aceitável.
- **`/Mask` de chave de cor e `/ImageMask true`** (estêncil, 1 bit, pinta com a cor de preenchimento): o `GetBitmap` de um estêncil não tem a cor; não visto no corpus.
- **JBIG2 e CCITT** (digitalizados): só no documento escaneado da 0.2.0-d.
- `get_raw_image_data` do pdfium-render tem um `assert_eq!` entre as duas chamadas ao PDFium: se o tamanho mudar entre elas (não deveria), entra em pânico. Chamar `FPDFImageObj_GetImageDataRaw` pelo `tags.rs` evita isso.

## Ferramentas

- `pdfsift dump --images` (novo): por imagem, `data: raw= decoded= hash= magic= matrix=`, `bitmap:` (cru) e `rendered:` (com máscara, 72 dpi, contagem de alfa), `marks=` (incluindo as dos forms em volta), `mcid=`, `struct=` (caminho de tipos até o elemento dono do MCID) e `alt=`. No fim, `== images: N objects, M distinct data` e os grupos repetidos.
- Limitação: o dump renderiza cada imagem (uma vez, a 72 dpi): é lento em PDFs com muitas imagens grandes. Só roda com `--images`.

## Próximos passos

1. Rodar `dump --images` no documento `images` (0.2.0-a) e completar os itens 3, 6 e 10 (RGBA com fundo preto, repetição de XObject × stream duplicado, decorativas).
2. 0.2.0-c: regras 2–4 e 7.
3. 2ª leva: renderizar forms de figura (mapa USGS, figuras vetoriais) recortando a página; legenda como alt (regra 6, item 8).
