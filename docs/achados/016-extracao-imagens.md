# Achado 016: extração de imagens (0.2.0-c)

## Estado

- **Feito:** `src/assets.rs` (diretório da ADR 0004, gravação segura e deduplicada, destino Markdown), `src/images.rs` (objetos imagem pela API crua, JPEG copiado ou PNG dos pixels nativos), `markdown::place_images` (posição na ordem de leitura), flags `--assets`, `--no-images` e `--image-stats` (oculta), comentário `images=` no topo. Mesclado com a 0.2.0-d (páginas escaneadas usam o mesmo `Assets` via `scanned::AssetSink`; um só codificador PNG) e com as regras do achado 015. Testes: unitários (assets, images, markdown) e `tests/images.rs` (corpus + PDF sintético).
- **Não feito:** filtro de decorativas medido (achado 015, regra 5), legenda como alt (2ª leva), renderizar o form de figura inteiro (mapa USGS, figuras vetoriais), máscara (`/SMask`) aplicada.
- **Próximo sugerido:** rodar no documento `images` do corpus (0.2.0-a) quando existir: repetidas, decorativas, RGBA com fundo preto sob a máscara.

Data: 2026-11-29. Arquivos: os 14 PDFs de `tests/corpus/generated/*/out/` e os 4 de `tests/corpus/third-party/`. Ferramenta: `pdfsift --image-stats -o` (PDFium chromium/8179, pdfium-render 0.9.6 sem features padrão, crate `png` 0.18).

## Resultado por PDF

| PDF | achadas | colocadas | gravadas | reaproveitadas | puladas (pequenas) | formato | tamanho nativo |
|---|---|---|---|---|---|---|---|
| kitchen-sink Chrome | 1 | 1 | 1 | 0 | 0 | PNG RGB | 480×280 |
| kitchen-sink LibreOffice | 1 | 1 | 1 | 0 | 0 | PNG RGB | 480×280 |
| kitchen-sink LaTeX | 1 | 1 | 1 | 0 | 0 | PNG RGB | 480×280 |
| kitchen-sink Typst | 1 | 1 | 1 | 0 | 0 | PNG RGB | 480×280 |
| two-columns, hard-tables (10 PDFs) | 0 | 0 | 0 | 0 | 0 | – | – |
| arXiv ACM 2502.12447 | 1 | 1 | 1 | 0 | 0 | PNG RGB (SMask ignorada) | 817×606 |
| arXiv Word 2509.09931 | 1 | 1 | 1 | 0 | 0 | **JPEG copiado** (27 073 B) | 652×219 |
| arXiv ICASSP 2509.23299 | 0 | 0 | 0 | 0 | 0 | – (figura vetorial) | – |
| USGS fs20243057 | 6 | 6 | 6 | 0 | 0 | PNG RGB (4 Indexed/CMYK, 2 JPX) | 741×431, 167×150, 154×46, 103×75; 355×241, 558×417 |

Texto: em todos os 18 PDFs, a saída com imagens é **igual** à de antes, removidas as linhas `![…](…)`, uma linha em branco em volta de cada uma e o `images=` do cabeçalho (diff por PDF; o teste `corpus_images_are_written_and_the_text_is_unchanged` confere contra `--no-images`). Nenhuma junção de parágrafo mudou: uma imagem entre um parágrafo e a sua continuação (topo da coluna seguinte) é saltada pela regra de continuação e fica depois do parágrafo juntado.

PDF sintético (`tests/images.rs`): imagem A desenhada 3 vezes em 2 páginas, B uma vez, uma 8×8: 5 achadas, 4 colocadas, 2 arquivos (`p001-01.png` referenciado 3 vezes, `p002-01.png`), 1 pulada.

## Algoritmo

1. **Objetos** (`RawDoc::page_image_objects`, o mesmo percurso do `dump --images` sem a rasterização de depuração): imagens da página e de dentro de forms (profundidade ≤ 64), com caminho, bounds, pixels nativos, filtros, espaço de cor, bpp, tamanho e hash FNV-1a 64 dos dados guardados, MCID (o do objeto ou do form em volta) e, para filhos de um form de topo, os **bounds de conteúdo do form** (união dos descendentes com área, achado 015 item 5: o form vazio do mapa USGS esticava o bbox até o canto da página).
2. **Retângulo:** bounds do objeto; se cair fora dos bounds do form (± `FORM_RECT_TOL` = 1 pt), usa os do form (coordenadas locais do form, como os glifos Type3 do achado 010; não visto em imagens).
3. **Pequenas:** pula se algum lado nativo < `MIN_PIXELS` (16 px) ou a área exibida < `MIN_PAGE_SHARE` (0,25 % da página, ~33×33 pt numa Carta). Conservador: a menor imagem de conteúdo do corpus (inserção do mapa USGS, 49×36 pt = 0,36 %) passa; o achado 015 (regra 5) mostra que tamanho sozinho não basta para decorativas; o filtro medido fica para outra microtarefa.
4. **Figura:** imagem dentro de um form de topo menor que metade da página (`FIGURE_MAX_PAGE_SHARE`, achado 012) pertence a uma figura. As imagens de uma figura são colocadas juntas, na posição do form, e o alt só vai na primeira (o `/Alt` está no form; achado 015 item 7). Mapa USGS: 4 imagens seguidas, uma com alt.
5. **Posição** (`markdown::place_images`, pura), pelo centro da imagem:
   1. região que se sobrepõe horizontalmente e contém o y do centro: antes do primeiro bloco da região cujo centro está abaixo;
   2. senão, entre as regiões com sobreposição horizontal, a mais próxima acima (depois do último bloco das regiões daquela faixa que ela cobre: uma imagem larga vem depois de todas as colunas) ou abaixo (antes do primeiro bloco);
   3. senão, antes do primeiro bloco cujo topo está abaixo do centro; ou no fim da página.
   Mesma posição: de cima para baixo, da esquerda para a direita.
6. **Nomes:** `p<página:03>-<n:02>.<ext>`, `n` contando os arquivos gravados na página na ordem de leitura. Mesma chave `(tamanho dos dados, hash, largura, altura)` (achado 015 regra 4) já gravada: reaproveita o link e não decodifica de novo. Segunda camada em `Assets`: bytes iguais nunca são gravados duas vezes.
7. **Formato:** JPEG copiado sem recodificar quando filtros = exatamente `[DCTDecode]`, espaço de cor Gray/CalGray a 8 bpp, RGB/CalRGB a 24, ICC a 8 ou 24, e os bytes começam com `FF D8 FF` (achado 015 regra 3; o hash dos bytes relidos tem de bater). Senão PNG dos pixels de `FPDFImageObj_GetBitmap` (tamanho nativo exato; o bitmap renderizado sai a 72 dpi): RGB, ou cinza quando todo pixel tem R = G = B, alfa só quando há pixel não opaco (o `GetBitmap` não traz máscara, então na prática nunca).
8. **Alt:** `/Alt` (senão `/ActualText`) do elemento de estrutura dono do MCID, ou do ancestral mais próximo que tenha. Nunca inventado. Typst, Chrome e USGS dão alt; LaTeX, LibreOffice, ACM e Word não.

## Saída

- `![alt](destino)` com o alt escapado como texto inline e espaços colapsados; destino com barras normais, em `<…>` quando tem espaço ou parênteses (`<` e `>` viram `%3C`/`%3E`).
- `--no-images`: nada é gravado (nem as páginas escaneadas, que ficam `Scanned { image: None }`), e cada imagem vira `\[image: alt\]`, ou nada quando não há alt. Escolha minha: a ADR só diz "emite só o texto alternativo"; o prefixo `image:` diz ao leitor que ali havia uma figura.
- Cabeçalho: `images=<dir>/` só quando algum arquivo foi gravado (inclusive página escaneada). Sem imagens, nenhum diretório é criado.
- Determinismo: duas execuções dão Markdown e arquivos byte a byte iguais (teste). No stdout, o caminho depende da máquina (ADR 0004).

## API de `src/assets.rs` (para a 0.2.0-d e o que vier)

```rust
pub enum Target<'a> { Stdout, File(&'a Path) }
Assets::resolve(pdf: &Path, target: Target, override_dir: Option<&Path>) -> Result<Assets>
assets.write(name: &str, bytes: &[u8]) -> Result<String>   // link (prefixo + nome), cria o dir na 1ª escrita
assets.link(name) -> String; assets.display_dir() -> &str; assets.dir() -> &Path; assets.written() -> usize
impl scanned::AssetSink for Assets
assets::md_destination(link) -> String     // <…> quando precisa
assets::safe_name(name) -> bool; assets::sanitize_stem(stem) -> String
```

- stdout: `<tmp>/pdfsift/<stem saneado>-<8 hex do FNV-1a 64 do PDF>/`, links absolutos. `-o x.md`: `x_assets/` ao lado, links relativos. `--assets DIR`: links relativos se DIR está dentro da pasta do `.md`, absolutos senão.
- `write` recusa nomes fora de `[A-Za-z0-9._-]`, começando com `.` ou com mais de 64 caracteres: nada escapa do diretório. Bytes iguais sob outro nome devolvem o link do primeiro. Arquivo existente com os mesmos bytes não é regravado (rodar de novo reaproveita o diretório).
- `sanitize_stem`: letras e dígitos (qualquer escrita), `-`, `_`, `.`; o resto vira `_`; até 48 caracteres; `document` se nada sobrar. Consequência: `only scan.pdf` vai para `only_scan-…/` (ajustei `tests/scanned_pages.rs`, que esperava o espaço).
- PNG: `images::png_from_pixels` e `images::png_from_bgra` (crate `png`); `scanned::png` foi removido.

## Segurança e limites

- Até `MAX_IMAGES` (2000) arquivos por documento, `MAX_PIXELS` (50 MP) por imagem decodificada (checado com o tamanho nativo antes do `GetBitmap`), `MAX_JPEG_BYTES` (64 MiB) para cópia. Acima: pulada com aviso.
- Imagem que o PDFium não decodifica: pulada com aviso `page N: an image could not be decoded`. Nenhum `unwrap` sobre dado do PDF; buffers do bitmap conferidos contra largura × altura × stride antes de copiar.
- Os dados crus vêm de `FPDFImageObj_GetImageDataRaw` pelo `tags.rs` (sem o `assert_eq!` do `get_raw_image_data` do pdfium-render, achado 015).

## Dependências

`pdfium-render` passou a `default-features = false, features = ["pdfium_latest", "thread_safe"]`: sai o `image` 0.25 (e `zune-jpeg`, `moxcms`), que só o `get_raw_image`/`get_processed_image` usavam. Entra `png` 0.18 (MIT/Apache; puxa `fdeflate`, `flate2`/`miniz_oxide`, `crc32fast`, MIT/Apache/Zlib). Saldo: menos crates, e um codificador PNG mantido em vez do escrito à mão da 0.2.0-d.

## Falhas conhecidas e limites

- **SMask ignorada** (ACM 2502.12447): o PNG sai com fundo branco sob a área transparente, legível (achado 015 item 3). Uma imagem RGBA com cor preta sob a máscara sairia com fundo preto: não medido.
- **Mapa USGS em 4 pedaços**: as quatro imagens saem juntas e na ordem certa, mas a legenda em texto do mapa (`EXPLANATION…`) continua num comentário `figure text` separado; o certo é renderizar o form inteiro (2ª leva, achado 015 item 5).
- **Figuras vetoriais** (ICASSP, Word Fig. 2) não geram imagem.
- **Alt duplica a legenda** quando o `/Alt` é a própria legenda (Typst, Chrome, USGS Fig. 2 e 3): a legenda também sai como parágrafo. Legenda como alt e supressão do parágrafo ficam para a 2ª leva.
- **Página com OCR** (`OcrLayer`) e escaneada: as imagens da página não são exportadas (a página inteira já é a imagem, ou o texto já está lá).
- Imagens dentro de `/Artifact` não são filtradas ainda (nenhuma no corpus).
- Posição: imagem ao lado do texto, sem região própria, entra antes do primeiro bloco abaixo do seu centro; não verificado em layouts com imagem flutuante ao lado de parágrafo.
- `JPEG` com `/Decode [1 0]` seria copiado invertido (invisível ao PDFium; não visto).

## Não verificado

- Tamanho mínimo e deduplicação em PDFs reais com logos repetidos (só no sintético).
- JPEG CMYK, 16 bits, JBIG2, CCITT, imagens inline, estêncil (`/ImageMask`): nenhum no corpus; caem no caminho PNG, cuja qualidade não foi conferida.
- Diretório temporário em Linux/macOS (só Windows testado aqui).

## Máscara e alfa (0.2.0-i)

Microtarefa 0.2.0-i, 2026-11-30, branch `agent/alfa-scan-jpeg`. Fontes: os 5 PDFs de `tests/corpus/generated/images/out/` (o `selo.png`: disco vermelho com furo transparente e anel translúcido, achado 014), os 14 PDFs antigos e os 4 de terceiros. Resolve a questão aberta 9k.

### Como obter a máscara com o PDFium

O PDFium não expõe o `/SMask` (achado 015, item 2) e `FPDFPageObj_HasTransparency` não o vê. O único caminho é **renderizar**. `FPDFImageObj_GetRenderedBitmap` aplica `/SMask`/`/Mask`, mas dimensiona a saída pela matriz do objeto (1 px por ponto). Truque (`RawDoc::image_rendered_native`, em `tags.rs`): trocar a matriz por `[w 0 0 h 0 0]` (w × h = pixels nativos), chamar, restaurar. O bitmap sai exatamente w × h e a imagem é desenhada 1:1.

**Observado:**

- As cores renderizadas são **iguais byte a byte** às do `GetBitmap` em todas as imagens do corpus, inclusive nos pixels translúcidos (diferença máxima 0; o BGRA do PDFium não vem pré-multiplicado). Então a cor vem do `GetBitmap` (exata, do decodificador) e só o alfa vem do render (`images::with_alpha`).
- **O render aplica o recorte (clip path) do objeto.** Nas duas fotos JPX da USGS p. 2 (sem máscara no dicionário, JP2 com 3 componentes), o render dava uma borda transparente de ~2 px (2378 e 3471 pixels com alfa 0): o InDesign recorta com `re`/curvas `W n` de cantos arredondados 1 pt para dentro da imagem (inset medido 2,14–2,23 px a 150 dpi). Isso é geometria da página, não dado da imagem, e transformaria toda foto recortada (comum no Word e no InDesign) em PNG. Durante a chamada, o clip é escalado `CLIP_NEUTRAL_SCALE` = 10⁴ vezes em torno do centro do seu retângulo envolvente (`FPDFPageObj_TransformClipPath`) e depois volta (erro ~1e-4 pt). Com isso as duas fotos ficam 100 % opacas. O `dump --images` (72 dpi, sem o truque) continua contando o clip no `alpha=`.
- `SetMatrix` não move o clip (fica em coordenadas da página: `[31, 439.35, 199, 552.75]` antes e depois), e mesmo assim o recorte aparecia alinhado à imagem. Como o PDFium mapeia o clip nessa chamada não foi entendido; a neutralização funciona nas duas leituras.

### Regra

Toda imagem exportada passa por um render nativo (um decode a mais; sem diferença de tempo mensurável no corpus). Se algum pixel tem alfa < 255: PNG RGBA (ou cinza + alfa) com a cor do `GetBitmap` e o alfa do render, **mesmo que a imagem seja DCT copiável** (o LibreOffice guarda o `selo.png` como DCT + SMask). Senão nada muda (JPEG copiado ou PNG sem alfa). Se o render falhar, a imagem segue como antes, sem alfa.

Na cópia de JPEG, também: um JPEG com orientação EXIF ≠ 1 é decodificado para PNG (o PDF ignora o EXIF, mas visualizadores o aplicam, e a cópia abriria girada). Nenhum no corpus; testado com JPEG sintético (`jpeg_rotated`).

### Resultados

| PDF | imagem | antes | depois | alfa 0 / 1–254 / 255 |
|---|---|---|---|---|
| images chrome | `selo` (Flate ICC + SMask) | PNG RGB | PNG RGBA | 8960 / 3424 / 13216 |
| images libreoffice | `selo` (**DCT** + SMask) | **JPEG copiado** (alfa perdido) | PNG RGBA | 8960 / 3424 / 13216 |
| images libreoffice-tagged | idem | JPEG copiado | PNG RGBA | 8960 / 3424 / 13216 |
| images pandoc-lualatex | `selo` (Flate RGB + SMask) | PNG RGB | PNG RGBA | 8960 / 3424 / 13216 |
| images pandoc-typst | `selo` (Flate ICC + SMask) | PNG RGB | PNG RGBA | 8960 / 3424 / 13216 |
| arXiv ACM 2502.12447 | figura (Flate + SMask) | PNG RGB | PNG RGBA | 326 504 / 29 099 / 139 499 |
| USGS p. 1 | 4 inserções do mapa (3 com SMask toda opaca) | PNG RGB | igual, byte a byte | – |
| USGS p. 2 | 2 fotos JPX recortadas | PNG RGB | igual, byte a byte | – (só o clip, neutralizado) |
| todas as outras | kitchen-sink, JPEG do Word, foto e ícones do `images` | | igual, byte a byte | – |

O alfa do `selo` é **idêntico pixel a pixel ao do `selo.png` original** nos 5 produtores (diferença máxima 0; furo central 0, anel 115, disco 255). As cores do JPEG do LibreOffice decodificadas pelo PDFium são iguais às do arquivo antes copiado, decodificado pelo PIL. Diff de toda a saída (Markdown e arquivos) dos 23 PDFs contra a versão anterior: só mudaram as 6 imagens com SMask e o link `.jpg` → `.png` do LibreOffice.

Testes: `soft_masks_become_png_alpha` (`tests/images.rs`: histograma do `selo` nos 5, ACM, USGS sem alfa, foto ainda `.jpg`); unitários `alpha_is_kept_only_when_some_pixel_is_not_opaque` e `exif_orientation_other_than_normal_blocks_the_copy`.

### Limites e não verificado

- `/Matte` (SMask pré-multiplicada): a cor do `GetBitmap` viria misturada com a cor de fundo. Não visto.
- Opacidade constante do ExtGState (`/ca`) provavelmente entra no alfa (o renderizador de imagem a aplica): uma marca d'água a 30 % sairia com alfa 77. Não visto.
- Estêncil (`/ImageMask`) e `/Mask` de chave de cor: o render daria o alfa, mas a cor do `GetBitmap` de um estêncil não é a cor de preenchimento. Nenhum no corpus.
- Clip com furo (regra par-ímpar) escalado pode não cobrir a imagem toda. Não visto.
