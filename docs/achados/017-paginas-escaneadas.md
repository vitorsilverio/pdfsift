# Achado 017: páginas escaneadas

- **Data:** 2026-11-29
- **Microtarefa:** 0.2.0-d (marco 0.2.0, imagens)
- **Ferramentas:** pdfsift (branch `agent/paginas-escaneadas`), PDFium chromium/8179 via pdfium-render 0.9.6
- **Fontes:** os 18 PDFs do corpus (`tests/corpus/generated/*/out/*.pdf`, `tests/corpus/third-party/**`, 66 páginas) e PDFs sintéticos escritos em tempo de teste por `tests/scanned_pages.rs` (nenhum arquivo novo no corpus).

## Estado

- [x] Classificador puro (`src/scanned.rs`: `PageFacts`, `classify`), testes unitários.
- [x] Sinal de texto invisível na extração (`CharSource::invisible`, modos 3 e 7).
- [x] Renderização da página em PNG (`render_page_png`, codificador PNG próprio).
- [x] Saída Markdown e avisos (`markdown::ScanNote`, itens `Scanned`, `OcrLayer`, `Blank`).
- [x] Gravação temporária atrás de `AssetSink` (`TempAssets`, caminhos da ADR 0004).
- [x] Testes de integração com PDFs sintéticos; corpus inteiro sem falso alarme.
- [ ] Trocar `TempAssets` pelo módulo `assets.rs` (0.2.0-c) no merge.
- [ ] Validar num scan real (o corpus `images/` com página escaneada está sendo criado em paralelo).

## Resumo

| Tipo de página | Regra | Saída |
|---|---|---|
| `Text` | cobertura de imagens < 0,85 | normal; página vazia vira `<!-- pdfsift: page N has no text -->`, sem aviso |
| `Scanned` | cobertura ≥ 0,85, nenhum caractere não branco | comentário + `![page N (scanned)](caminho)` + aviso no stderr |
| `ScannedWithOcr` | cobertura ≥ 0,85, todo texto em modo de renderização invisível | o texto OCR vira texto normal, precedido de `<!-- pdfsift: page N is a scan; its text comes from an OCR layer -->` e um aviso; sem imagem |
| `Mixed` | cobertura ≥ 0,85 e texto visível | tratado como texto; **se todo texto visível foi mobília** (nenhum bloco de corpo), tratado como `Scanned` |

## Tabela 1: cobertura de imagens no corpus

Cobertura = área da união dos retângulos das imagens (recortados à página) ÷ área da página. Medida com um gancho temporário em `convert.rs`, depois removido.

| PDF | páginas | maior cobertura | menor nº de caracteres visíveis numa página | invisíveis |
|---|---|---|---|---|
| hard-tables (5 produtores) | 3 cada | 0 (sem imagens) | 33 (LibreOffice p. 3) | 0 |
| kitchen-sink chrome | 3 | 0,060 (p. 3) | 558 | 0 |
| kitchen-sink libreoffice | 3 | 0,095 (p. 3) | 267 | 0 |
| kitchen-sink pandoc-lualatex | 2 | 0,086 (p. 2) | 866 | 0 |
| kitchen-sink pandoc-typst | 3 | 0,072 (p. 2) | 179 | 0 |
| two-columns (5 produtores) | 3–5 | 0 | 26 (LibreOffice p. 5) | 0 |
| arxiv 2502.12447v3 | 6 | 0,088 (p. 3) | 3480 | 0 |
| arxiv 2509.09931v1 | 3 | 0,038 (p. 2) | 1754 | 0 |
| arxiv 2509.23299v2 | 5 | 0 | 2648 | 0 |
| usgs fs20243057 | 2 | **0,177** (p. 2; p. 1: 0,164 com 4 imagens) | 3278 | 0 |

Nenhuma página do corpus tem texto invisível. O mapa e a foto grande da USGS cobrem no máximo 17,7 % da página (o mapa é em parte vetorial).

Resultado do classificador: 66/66 páginas `Text`, zero falso positivo. Verificado automaticamente por `no_false_alarm_on_the_corpus` (nenhuma saída nem aviso menciona `(scanned`, `OCR layer` ou `has no text`).

## Achados

### 1. Uma página escaneada é uma imagem do tamanho da página, sem texto

Um scanner ou `img2pdf` desenha uma imagem com `cm` igual à MediaBox (cobertura 1,00). Alguns scanners emitem a página em faixas horizontais; por isso a cobertura é a **união** das imagens, não a maior imagem (teste `strips_are_united_and_overlaps_counted_once`). Imagens dentro de um form XObject (embrulho de alguns scanners) entram com o retângulo recortado ao do form, um nível só.

**Limiar `MIN_COVERAGE` = 0,85.** O maior valor fora de scan é 0,177; um scan com margem de 2 % em cada lado cobre 0,92. Há folga dos dois lados; o valor não foi medido em scans reais.

Contam como texto apenas caracteres **do fluxo de conteúdo** (não `generated`), não brancos e não de controle: os espaços e quebras sintetizados pelo PDFium não dizem nada.

### 2. A camada OCR é texto em modo de renderização 3 e já chega aos blocos

ocrmypdf, Acrobat e softwares de scanner põem o texto reconhecido com `3 Tr` (invisível) por baixo da imagem. O pdfium-render expõe o modo por caractere (`PdfPageTextChar::render_mode()`, via `FPDFText_GetTextObject`); a extração grava `CharSource::invisible` para os modos `Invisible` (3) e `InvisibleClipping` (7). Caracteres gerados não têm objeto: a chamada falha e contam como visíveis (e são ignorados na contagem de qualquer forma).

**Verificado:** o texto invisível já passava por todo o pipeline (palavras, linhas, blocos) como texto comum. No PDF sintético, a página com `3 Tr` produz exatamente o parágrafo esperado. Por isso `ScannedWithOcr` não muda o texto: só acrescenta o comentário e um aviso ("may contain recognition errors"), e não renderiza a imagem (o texto já é utilizável; renderizar custaria ~100 ms e ~2 MB por página).

Consequência não tratada: em páginas `Text`, texto invisível (marcas d'água ocultas, texto escondido de propósito) também chega à saída. Sem dado no corpus para decidir.

### 3. Carimbo visível sobre o scan (Bates, contador de páginas)

Um scan com o número da página carimbado como texto visível é `Mixed`. Se a regra parasse aí, o agente receberia só "3" e perderia a página inteira. Como a mobília (achado 008) já tira os números de página repetidos, a regra é: `Mixed` **sem nenhum bloco de corpo** é tratado como `Scanned`. Teste: `scan_with_only_a_stamped_page_number_is_a_scan` (3 páginas, números 1–3 em 9 pt no rodapé, detectados como `page-number`).

Fora isso `Mixed` é texto: capa ou slide com imagem de fundo sob texto real não pode virar "escaneado" (teste `blank_page_and_image_under_text_are_not_scans`).

### 4. Página vazia não é necessariamente escaneada

Antes, toda página sem blocos gerava `page N has no text layer (scanned?)`. Uma página em branco (verso de capítulo do LaTeX) era alarme falso. Agora, com a classificação disponível, página vazia e não escaneada gera só `<!-- pdfsift: page N has no text -->`, sem aviso. Sem classificação (chamadas a `markdown::render` sem `scans`, como nos testes unitários antigos), o comportamento antigo é mantido.

### 5. Renderização e PNG

- 150 dpi (`RENDER_DPI`): A4 dá 1240 × 1754 px, corpo de 10 pt com ~21 px de altura. Lado maior limitado a 2400 px (`MAX_RENDER_SIDE`), contra páginas gigantes vindas de entrada hostil. Fundo branco, anotações incluídas, BGRA.
- Não há codificador PNG na árvore de dependências (o pdfium-render puxa `image` só com JPEG) e a tarefa não podia mexer no `Cargo.toml`. Foi escrito um mínimo em `scanned::png`: filtros None/Sub/Up por linha (menor soma de |byte com sinal|), deflate com Huffman fixo e LZ77 guloso (cadeias de hash, profundidade 16), CRC32 e Adler-32. Tons de cinza quando todo pixel tem R = G = B. Determinístico; testado com um inflate de teste (round-trip) e validado à parte com `zlib` do Python (CRCs e tamanho do fluxo descompactado conferem).
- Tamanhos: página sintética limpa (barras pretas em branco) 17,7 KB; página sintética com ruído de ±6 níveis (grão de papel) **1,95 MB** (0,90 do bruto), 100 ms em release. O Huffman fixo não comprime ruído. Um scan real costuma estar no PDF como JPEG de 200–500 KB.
- Nome `p007-page.png`; caminhos como na ADR 0004 (stdout: absoluto em `<tmp>/pdfsift/<stem>-<fnv32 hex>/`; `-o x.md`: relativo `x_assets/`). `<…>` quando o caminho tem espaço ou parênteses. O diretório só é criado (e o PDF só é lido para o hash) quando uma página é gravada. Com `--pages`, só as páginas selecionadas são renderizadas.

## Saída

```markdown
<!-- page: 2 -->
<!-- pdfsift: page 2 has no text layer (scanned); run OCR if its text is needed -->
![page 2 (scanned)](mixed-doc_assets/p002-page.png)

<!-- page: 3 -->
<!-- pdfsift: page 3 is a scan; its text comes from an OCR layer -->
This page has a paragraph …
```

stderr:

```
warning: page 2 has no text layer (scanned?): rendered to mixed-doc_assets/p002-page.png; run OCR if its text is needed
warning: page 3 is a scan: its text comes from an OCR layer and may contain recognition errors
```

Se a renderização ou a gravação falhar: `warning: cannot render scanned page N: …`, e a página fica só com o comentário e o aviso antigo.

## Limitações e não verificado

- Nenhum scan real testado: limiar, scans em faixas e imagem dentro de form vêm de raciocínio e de PDFs sintéticos.
- Imagens dentro de forms aninhados (mais de um nível) ou com matriz do form que não seja identidade: os retângulos dos filhos são só recortados ao do form, não transformados.
- Página rotacionada (`/Rotate`): o PDFium renderiza com a rotação aplicada; não testado.
- O PNG de um scan com ruído é grande (~2 MB por página A4 em cinza). Copiar o JPEG original quando a página é uma única imagem DCT seria muito menor e sem perda; é trabalho do módulo de imagens.
- Uma página `Mixed` com pouco texto de corpo (um título visível sobre um scan sem OCR) é tratada como texto: o agente recebe o título e não é avisado de que o resto está só nos pixels.
- Texto invisível em páginas `Text` não é filtrado.

## Próximos passos

1. No merge com 0.2.0-c: implementar `AssetSink` sobre `assets.rs` (respeitando `--assets` e `--no-images`; com `--no-images`, `ScanNote::Scanned { image: None }`), apagar `TempAssets`, e trocar `scanned::png` pelo codificador do módulo de imagens se ele trouxer um.
2. Para scans de uma única imagem JPEG, considerar copiar o JPEG (com a cobertura ~1,0 ele é a página) em vez de renderizar.
3. Validar com o PDF escaneado de `tests/corpus/generated/images/` assim que existir.
