# Achado 037: páginas giradas, caixas deslocadas e texto girado

## Estado

- **Feito (0.6.0-d):** quadro de leitura por página (`layout::frame`: caixa da página do PDFium + `/Rotate` + giro extra quando a maior parte do texto lê de lado); tamanho da fonte pela matriz do texto; texto fora da caixa visível descartado; texto girado deitado no lugar (`layout::turned`) ou separado como mobília `turned` (carimbo do arXiv); imagens, links, desenhos, réguas, marcadores vetoriais, formulários de figura e o `dump` no mesmo quadro; documento `rotation` (feito à mão, 10 páginas) e `tests/rotation.rs`.
- **Não feito:** tabela com cabeçalhos girados sai como bloco de layout (cercado), não como tabela GFM; figura renderizada (achado 020) numa página com giro extra (sem `/Rotate`) recorta no lugar errado; carimbo do arXiv não vai para os metadados nem para o JSON.
- **Próximo:** nada pendente nesta microtarefa; ver "Próximos passos".

- **Data:** 2026-12-02
- **Fontes:** `tests/corpus/generated/rotation/out/handmade.pdf` (novo, gerado por `make-handmade.py`), `tests/corpus/generated/*/out/*.pdf`, `tests/corpus/third-party/**` (ACM 2502.12447v3, Word 2509.09931v1, ICASSP 2509.23299v2, USGS fs20243057).
- **Ferramenta:** `pdfsift dump`/`blocks`, PDFium chromium/8179 via pdfium-render 0.9.6; `pdftotext` 4.00 (Git for Windows) para comparação.

## Resumo

Nenhum produtor do corpus emite `/Rotate` 180/270, MediaBox fora da origem ou CropBox menor que a MediaBox, então o documento de teste é escrito à mão (Python só com a biblioteca padrão, determinístico; `scripts/gen-corpus.sh` roda `make-handmade.py` no lugar dos produtores quando ele existe, e `source.md` é só a verdade de referência).

| Página de `handmade.pdf` | O que exercita | Antes (855082c) | Depois |
|---|---|---|---|
| 1 | carimbo girado 90° na margem esquerda (Times 20 pt, como o do arXiv), rótulo girado 270° na direita | texto certo; os dois rótulos somem por acaso (tamanho 0) | igual; rótulos viram mobília `turned`, inteiros |
| 2 | `/Rotate 90`, conteúdo desenhado para ler em pé (pdflscape) | "page 2 has no text" | título, parágrafo e tabela GFM 4×5 iguais ao `source.md` |
| 3 | `/Rotate 180` | "no text" | igual ao `source.md` |
| 4 | `/Rotate 270` | "no text" | igual ao `source.md` |
| 5 | `/Rotate 90` sobre conteúdo comum (página girada num visualizador e salva) | texto certo | igual (o texto lê de lado na tela; sai em pé) |
| 6 | MediaBox `[100 50 695 892]` | texto certo | igual |
| 7 | CropBox `[60 120 535 722]`, três textos fora dela | texto certo **mais** "GRÁFICA: prova 3…", "fora", "Rodapé fora da área…" | só o texto visível |
| 8 | tabela com cabeçalhos girados 90° (`\rotatebox`) | tabela GFM **sem cabeçalho** (a 1ª linha de dados vira cabeçalho); "Método" solto | bloco de layout cercado com a linha de cabeçalho completa, na ordem |
| 9 | MediaBox deslocada + CropBox + `/Rotate 270` | "no text" | igual ao `source.md` |
| 10 | sem `/Rotate`, conteúdo girado por um `cm` (lscape) | (página nova) | tabela GFM igual ao `source.md` |

Resto do corpus (35 PDFs: todos os gerados e os 4 de terceiros): Markdown e `--json` **idênticos byte a byte** antes × depois. Tempo: +4 % (2502.12447, 41 mil chars, build de depuração: 0,79–0,83 s → 0,83–0,86 s), da segunda passada pelos chars para contar direções.

## 1. O que o PDFium entrega numa página girada

Observado com `pdfsift dump` antes da mudança:

- **Posições em espaço do usuário, tamanho da página em espaço de exibição.** `FPDFText_GetCharBox`, `FPDFPageObj_GetBounds` e as anotações dão coordenadas sem `/Rotate` e sem descontar a origem da caixa; `FPDF_GetPageWidthF`/`HeightF` dão o tamanho já girado e recortado (p. 2: 842 × 595; p. 7: 475 × 602; p. 9: 802 × 555). O código fazia `y = altura − y`, misturando os dois: na p. 2 apareciam y = −12,2 e x de 60 a 222 numa página de 842 de largura.
- **Tamanho da fonte 0 ou negativo.** `scaled_font_size` do pdfium-render é `FPDFText_GetFontSize × d` da matriz do char. Com o texto girado um quarto, `d = 0` (carimbo do arXiv, achado 010 item 7; toda a p. 2); de cabeça para baixo, `d = −1` (p. 3: −16 e −11 pt). O agrupamento descartava chars com tamanho ≤ 0: daí as páginas "sem texto" e o carimbo que "sumia sozinho".
- **A matriz do char inclui a CTM.** Na p. 10 o texto tem `Tm` em pé e só o `cm` gira; `FPDFText_GetMatrix` devolve a matriz girada (`a = 0, b = 1`). O ângulo de `FPDFText_GetCharAngle` também (270 no carimbo do arXiv, sentido horário em espaço do usuário).
- **A caixa da página.** `FPDF_GetPageBoundingBox` (apesar do nome, e do comentário do pdfium-render) devolve a caixa da página do PDFium: CropBox recortada pela MediaBox. É ela que define o tamanho de exibição; usamos ela, com a MediaBox como reserva.

**Consequência:** um quadro de leitura único por página (`Frame`), aplicado a toda posição lida do PDFium. `/Rotate` gira a página no sentido horário para exibição; o mapeamento de um ponto do usuário `(x, y)` para o quadro (origem no canto superior esquerdo, y para baixo), com a caixa `[l b r t]`:

| `/Rotate` | X | Y |
|---|---|---|
| 0 | x − l | t − y |
| 90 | y − b | x − l |
| 180 | r − x | y − b |
| 270 | t − y | r − x |

O tamanho do glifo passa a ser `tamanho × |ad − bc| / |(a, b)|` (altura do paralelogramo da matriz, `frame::across_scale`): igual a `d` para texto em pé, inclusive com cisalhamento (itálico sintético), e independente do giro.

## 2. Direção do texto e giro da página

Cada char recebe uma direção no quadro de exibição a partir do vetor da linha de base `(a, b)`: em pé, para cima (lê de baixo para cima), de cabeça para baixo, para baixo, ou outra (diagonal), com tolerância de 10° (`DIRECTION_TOL_DEG`).

Contagem no corpus inteiro (chars com ângulo ≠ 0 no `dump --chars`): só `handmade.pdf` (354 a 90°, 240 a 180°, 681 a 270°, de 2 589) e os carimbos do arXiv em 2502.12447 e 2509.23299 (38 chars cada, de 40 916 e 22 980). Os outros 33 PDFs não têm nenhum char girado; as figuras dos artigos de terceiros não têm rótulos girados como texto.

**Giro extra:** se mais da metade dos chars visíveis de uma página lê numa mesma direção girada (`TURN_SHARE` = 0,5), a página inteira é lida girada de modo a pôr essa direção em pé. Medido: páginas desenhadas de lado têm 100 % do texto girado (p. 5 e p. 10); a página em pé com mais texto girado é a p. 8 (29 de 140 chars, 21 %); o carimbo do arXiv é < 2 % da página. É o caso da página girada num visualizador (p. 5, `/Rotate` sem mudar o conteúdo) e da tabela larga girada por `cm` numa página retrato (p. 10, `lscape`, `\rotatebox` em torno da tabela): para um LLM, o texto em pé importa mais que a orientação de exibição.

## 3. Texto fora da caixa visível

P. 7: "GRÁFICA: prova 3 - não imprimir" (centro 63 pt acima da caixa), "Rodapé fora da área: lote 42" (55 pt abaixo) e "fora" (42 pt à esquerda) saíam no Markdown; `pdftotext` 4.00 já os omite. Regra: um char cujo centro fica fora da caixa por mais de `OUTSIDE_SLACK` = 1 pt é descartado na extração (chars gerados pelo PDFium passam: são separadores). Nenhum char do resto do corpus foi descartado (saída idêntica).

## 4. Texto girado dentro de uma página em pé

`layout::turned` (puro, testado com chars sintéticos) agrupa os chars girados em ordem de extração em **trechos** (uma linha girada): mesma direção, centro a até `ACROSS_TOL` = 0,3 em do anterior no eixo transversal (as caixas de uma linha do carimbo coincidem: todas em x = 14,18, largura 22,12), lacuna ao longo da leitura até `ALONG_GAP` = 1,5 em (o espaço duplo do carimbo deixa 0,25 em; os cabeçalhos girados da p. 8 estão a 5 em uns dos outros no eixo transversal). Espaços entre dois chars de um trecho pertencem a ele.

Cada trecho é **deitado no lugar**: seus chars, na ordem de leitura, dividem a largura da caixa do trecho e ficam na borda inferior dela como linha de base (um cabeçalho girado termina, ou começa, na linha de base da linha de cabeçalho). Viram chars em pé, e o agrupamento normal os lê como palavras.

Um trecho fica **na margem** quando está inteiro à esquerda ou à direita da extensão horizontal do texto em pé da página, ou quando a direção é diagonal. Esses vão para a mobília com o motivo `turned` (`furniture::Reason::Turned`), antes da detecção de mobília e de colunas: não abrem coluna nem entram no texto. Medido: carimbo do arXiv em x = 14,2–36,3 (2502.12447) e 14,2–36,3 (2509.23299), com o corpo começando em x = 53,5 e 54,4; no `handmade.pdf`, x = 18,2–40,3 contra o corpo em 72.

**Decisão: o carimbo sai do Markdown.** Ele é metadado do repositório, não do artigo, e no meio do corpo atrapalha (o `pdftotext` o põe entre os parágrafos da p. 1, e o rótulo "Preprint" também). A informação não se perde para depuração (`pdfsift blocks` mostra `[furniture: turned]` com o texto inteiro e em ordem), mas um LLM não a recebe: ver "Próximos passos".

## 5. Cabeçalhos girados de tabela

P. 8: antes, os três cabeçalhos girados sumiam (tamanho 0) e a tabela GFM saía com "Lexical | 0,71 | …" como cabeçalho, isto é, **estrutura errada**. Agora a linha de cabeçalho existe ("Método", "Precisão", "Revocação", "Medida F", na linha de base 230 dos dados acima), mas a tabela sai como **bloco de layout** (cercado, palavras dispostas por x), não como grade: a validação de colunas (variante C, achado 006) exige alinhamento à esquerda, à direita ou ao centro com tolerância `ALIGN_MIN_PT` = 0,5 pt, e o cabeçalho deitado ocupa x = 222,9–234,1 (largura da caixa girada) contra os números em 222,0–241,5. É mais conservador e não inventa estrutura; não mexemos na etapa de tabelas.

## 6. Comparação com o `pdftotext` (4.00, modo padrão)

- Parágrafos: o `pdftotext` também lida bem com `/Rotate`, CropBox e `cm` (empate).
- Tabelas das p. 2 e 10: o `pdftotext` lê **coluna por coluna** ("Produtor LaTeX Typst LibreOffice Chrome / Rotação 90 graus nenhuma…"), e na p. 2 põe a última coluna depois do parágrafo seguinte; o pdfsift dá a tabela GFM.
- P. 8: o `pdftotext` emite "Precisão Revocação Medida F", depois "Método", depois cada número numa linha; o pdfsift dá a linha de cabeçalho seguida das linhas de dados.
- Margens: o `pdftotext` emite "Preprint - não revisado" e o carimbo do arXiv no meio da p. 1; o pdfsift não.

## 7. Onde está no código

- `src/layout/frame.rs`: `Frame` (mapeamento, tamanho de exibição, `turned`), `direction`, `page_turn`, `across_scale`. Testes unitários com as caixas das p. 2–9.
- `src/layout/extract.rs`: `page_frame` (caixa + `/Rotate`), `page_text` (quadro de leitura + chars, um único carregamento da camada de texto), `reading_frame` (para o `dump`), `OUTSIDE_SLACK`; `page_path_marks`, `page_rules`, `figure_forms` e `page_drawings` recebem o quadro.
- `src/layout/turned.rs`: trechos, margem, `lay_flat`; `group::layout_document` chama `lay_flat` e põe os trechos da margem na mobília.
- `layout::Page::frame` (e `PagePrimitives::frame`): imagens (`images::candidates`), links (`links::document_links`), desenhos de figura e imagens de página digitalizada usam o quadro da página.
- `pdfsift dump`: o cabeçalho de cada página diz o quadro (`page box from 60,120, read turned 270°`) e todas as posições e o tamanho em `--chars` estão nele.
- `tests/rotation.rs`: parágrafos inteiros, títulos por página, tabelas das p. 2/8/10, nada da margem nem de fora da CropBox (inclusive nos dois artigos do arXiv), carimbos como mobília `turned`, posições do `dump` na p. 7.

## Limitações e bugs

- **Figura renderizada em página com giro extra.** `figures::render_geometry` usa o tamanho de exibição do PDFium e o render aplica só `/Rotate`; numa página lida com giro extra (p. 5, p. 10) o retângulo da figura está noutro quadro. Não há figura assim no corpus; não verificado.
- **Texto girado na margem de cima/de baixo** (dentro da extensão horizontal do texto) não é margem pela regra: seria deitado no lugar. Não visto no corpus.
- **Rótulos girados de eixo em figuras** são deitados no lugar e seguem a regra de texto de figura (achado 020); não há exemplo no corpus.
- O tamanho na lista de **objetos** do `dump` continua sendo o do PDFium (0 para texto girado); a lista de chars (`--chars`) já usa o tamanho pela matriz.
- `FPDF_GetPageBoundingBox` é documentado pelo pdfium-render como "a menor caixa que contém o conteúdo"; o comportamento observado (p. 7: 60,120 → 475 × 602, igual à CropBox) é o da caixa da página. Se uma versão futura do PDFium mudar isso, `page_frame` precisa ler CropBox e MediaBox e intersectar.

## Próximos passos

1. Expor o texto de margem girado (carimbo do arXiv: identificador, área, data) como metadado no JSON ou num comentário `<!-- pdfsift: … -->`, se a decisão 0010 aceitar; hoje ele só aparece no `blocks`.
2. Tabela com cabeçalhos girados como grade GFM: tratar a linha de cabeçalho deitada como cabeçalho na validação de alinhamento (etapa de tabelas).
3. Renderização de figuras no quadro de leitura (girar o bitmap pelo giro extra).
