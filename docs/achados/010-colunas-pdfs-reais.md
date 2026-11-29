# Achado 010: detecção de colunas em PDFs reais (arXiv e USGS)

- **Data:** 2026-11-29
- **Fontes (camada 2, `tests/corpus/third-party/`):**
  - `arxiv/2509.23299v2.pdf`: LaTeX, modelo ICASSP, 5 p., sem tags (CC BY 4.0)
  - `arxiv/2502.12447v3.pdf`: LaTeX, ACM `acmart` sigconf, 6 p., sem tags (CC BY 4.0)
  - `arxiv/2509.09931v1.pdf`: Microsoft Word 365, 3 p., com tags (CC BY 4.0)
  - `usgs/fs20243057.pdf`: Adobe InDesign 19.5, 3 colunas, 2 p., com tags (domínio público)
- **Ferramenta:** `pdfsift blocks [--words|--chars]` e `pdfsift dump [--paths]` no commit `605c58b` (PDFium chromium/8179 via pdfium-render 0.9.6). Larguras de medianiz medidas por um script descartável sobre o `blocks --chars` (intervalos de x vazios em todas as linhas de baseline de uma faixa de y). Os motivos de rejeição vieram de uma **cópia descartável** do crate, fora do repositório, com um `eprintln!` em `columns::gutters` (candidatos, limites dos vizinhos, largura e preenchimento das colunas). Renderização das páginas para conferência: PDFium via `ctypes` (script descartável), nunca outro leitor.
- **Gabarito:** conferido à mão (renderização + `dump`) e registrado no campo `expected` de `tests/corpus/MANIFEST.toml`.

Motivação: o achado 005 só tinha PDFs A5 gerados, com duas colunas de largura igual. Faltavam artigos reais, três colunas, barras laterais e produtores fora de LaTeX/Typst/LibreOffice/Chrome.

## Resumo

"Certo" = regiões e ordem de leitura batem com o gabarito do manifesto (cabeçalhos correntes à parte, que são da etapa 5).

| PDF | Produtor | Página | Esperado | Detectado | Resultado |
|---|---|---|---|---|---|
| 2509.23299 | LaTeX ICASSP | 1 | título/autores + 2 col. | banda total + 2 col. | certo |
| | | 2 | figura total + 2 col. | banda total (rótulos + legenda) + 2 col. | certo (mas 5 glifos ❄ perdidos no texto, achado 6) |
| | | 3 | 2 col. | 2 col. | certo |
| | | 4 | tabela total (`table*`) + 2 col. | só a **legenda** na banda total; a tabela é **cortada na medianiz** | **errado** (achado 1) |
| | | 5 | 2 col. | 2 col. | certo |
| 2502.12447 | LaTeX ACM | 1 | título, grade 2 × 2 de autores, 2 col. | título; autores dentro das colunas | ordem dos autores por coluna (Singh, Guan, Taneja, Ghosh) |
| | | 2–6 | 2 col. | 2 col. | certo |
| 2509.09931 | Word | 1 | cabeçalho/título + 2 col. | banda total + 2 col. | certo |
| | | 2 | 2 col. (diagrama com rótulos na col. 1) | **1 região** | **errado** (achado 2): col. 2 intercalada com rótulos e legendas da col. 1 |
| | | 3 | tabelas totais + texto só na col. 1 | 1 região | certo |
| fs20243057 | InDesign, 3 col. | 1 | título, abertura (col. 1–2) ao lado da col. 3, depois col. 1, 2, 3 | 3 bandas: (abertura + topo da col. 3), (col. 1 \| col. 2+3 juntas), (3 col.) | **errado** (achados 3 e 4): col. 3 partida em 3 bandas e intercalada |
| | | 2 | caixa no topo, 3 col. | banda (caixa) + 3 col. | certo |

Medianizes medidas (faixa vazia em todas as linhas da banda de colunas; em do tamanho dominante da página):

| PDF | Medianiz | Largura | Em | Linhas por coluna | Largura da coluna | Preenchimento mediano |
|---|---|---|---|---|---|---|
| 2509.23299 (10 pt) | x = 298,2…315,1 | 16,9 pt | **1,69** (1,88 na p. 5, 9 pt) | 39–60 | 24,4 em | 0,93–1,00 (0,44–0,71 com equações, achado 5) |
| 2509.23299 p. 4, através da tabela | x = 304,0…315,2 | 11,2 pt | **1,12** | 50/43 | 25,0 / 24,4 em | 0,93 / 0,98 |
| 2502.12447 (9 pt) | x = 295,4…317,6 | 22,2 pt | **2,47** (3,20 nas p. 5–6, corpo de 7 pt) | 51–57 | 26,9 em | 0,91–0,99 |
| 2509.09931 (9 pt) | x = 299,3…321,0 (p. 1); 291,0…313,8 (p. 2) | 21,7 / 22,8 pt | **2,42 / 2,54** | 37–60 | 26,4 em | 0,98–1,00 |
| fs20243057 (9,5 pt), col. 1\|2 | x = 199,7…221,9 | 20,1–22,2 pt | **2,12–2,34** | 29–65 | 16,6–17,9 em | 0,72–0,96 |
| fs20243057, col. 2\|3 | x = 388,4…408,0 | 18,1–19,6 pt | **1,91–2,06** | 37–67 | 16,7–17,7 em | 0,79–0,87 |

Comparação com o corpus gerado (achado 005): lá as medianizes iam de 0,75 em (LaTeX A5) a 1,42 em (Chrome), e as colunas tinham 13–16,5 em. Os PDFs reais têm medianizes **1,7–2,5 em** e colunas de **17–27 em**. `MIN_GUTTER`, `MIN_ROWS` e `MIN_COLUMN_WIDTH` sobram com folga nas colunas de prosa. Os quatro erros vêm de **outra coisa**: o que está ao redor da medianiz (tabela larga, diagrama, lista, layout aninhado).

## Achados

### 1. Tabela de largura total cujo vão entre colunas cai na medianiz (`table*`, LaTeX)
- **Observado:** 2509.23299, p. 4. A Tabela 1 ocupa x = 59…554, em 14 linhas de texto (y = 111…288). O vão entre `OVRL ↑` (termina em 304,0) e `SIG ↑` (começa em 315,9) cai **exatamente** sobre a medianiz da página. A faixa vazia x = 304,0…315,2 (1,12 em) continua da tabela até o pé da página (linhas 2…68, 50 linhas com texto à esquerda e 43 à direita), e vira medianiz. Só a legenda (acima da tabela, que cruza a medianiz) ficou na banda de largura total. A tabela foi para as colunas: `System`, `Type` e o grupo `With Reverb` na coluna 1; `Without Reverb` e `Real Recording` na coluna 2. Lidos assim, a coluna 1 inteira (com a Tabela 2 e dois parágrafos) vem antes das 6 colunas numéricas da direita.
- As faixas internas da tabela têm 1,20–2,07 em (bem acima de `MIN_GUTTER`), mas cobrem só as linhas 2…20, ou seja, ≈ 25 % das 67 linhas da medianiz. Ficam abaixo de `NEIGHBOR_OVERLAP` (0,5) e não estreitam as colunas. A guarda de vizinhos, que segura as tabelas do kitchen-sink (achado 005, item 5), não funciona quando a tabela é uma fração pequena da altura da coluna.
- **Sinais que existiam:**
  - Na tabela, a medianiz **encolhe**: nas linhas de prosa a coluna 1 termina em 298,2 (borda justificada, alinhada em ±0,1 pt), e nas linhas da tabela o texto avança até 304,0, 5,8 pt (0,58 em) **dentro** da medianiz. Prosa justificada nunca passa da sua borda direita.
  - Réguas vetoriais: `\toprule`/`\midrule`/`\bottomrule` em y = 105,4, 139,8, 156,8, 185,7, 238,5 e 291,1, todas de x = 59 a 554, **atravessando a medianiz** (`dump --paths`). As réguas da Tabela 2 (x = 54…299) ficam dentro da coluna 1.
- **Consequência:** a medianiz precisa de uma regra de "intrusão". Uma linha cujo texto entra na faixa além da borda dominante da coluna (mais que `ALIGN_TOL`) não pertence à banda de colunas e corta a faixa ali. Réguas horizontais que cruzam a faixa são uma confirmação barata, mas opcional (o LibreOffice e tabelas sem bordas não as desenham).

### 2. Diagrama com rótulos de texto dentro de uma coluna derruba a medianiz (Word)
- **Observado:** 2509.09931, p. 2. A coluna 1 tem a Figura 1 (JPEG), a Figura 2 (form XObject de 197,8 × 452,4 pt com 253 objetos, uns 60 rótulos de 3,9–6,2 pt: `2D Conv`, `ConvT`, `C out = 72`…) e só 6 linhas de prosa no pé. A medianiz real (x = 291,0…313,8, 2,54 em, linhas 0…99) foi **rejeitada**, porque a faixa vazia **dentro do diagrama**, x = 218,8…247,7 (entre as duas colunas de blocos do diagrama), cobre as linhas 36…93, ≥ 50 % das linhas da medianiz. Ela vira vizinha e limita a coluna 1 a x = 247,7…291,0: **4,8 em** (< `MIN_COLUMN_WIDTH`) com preenchimento **0,31** (< `MIN_FILL`).
- Resultado: uma região só. Os blocos da coluna 2 saem intercalados por y com a legenda da Figura 1, os ~45 rótulos do diagrama e a legenda da Figura 2.
- As tags do Word dão a ordem certa nessa página (P da col. 1 → legendas → H2 `2.3` e o texto da col. 2), e os rótulos do diagrama não estão nas tags.
- **Consequência:** palavras dentro de figuras não devem participar da detecção de colunas. O PDFium expõe o retângulo do form XObject (e das imagens), e os rótulos vêm de dentro dele. Proposta: tirar das linhas da página as palavras contidas num form XObject ou numa área de imagem/caminhos que **não** cubra a maior parte da página (pdfTeX `\includepdf` e várias ferramentas embrulham a página inteira num form), calcular as medianizes sem elas e depois atribuí-las à região que contém o centro da figura. O mesmo vale para a figura do 2509.23299, p. 2, que deu certo por sorte: era de largura total.

### 3. Lista com recuo pendente como vizinha falsa: o risco do achado 005 aconteceu (InDesign)
- **Observado:** fs20243057, p. 1. A medianiz col. 2|col. 3 (x = 388,4…408,0, 2,06 em, linhas 3…83, 67 linhas à esquerda e 30 à direita) foi **rejeitada**. A coluna 3 tem dois itens com marcador `•` em x = 408,0…411,3 e o texto em 418,0. A faixa marcador → texto, x = 411,3…418,0, mede **0,70 em, exatamente `MIN_GUTTER`**, e (junto com o recuo de 1ª linha dos parágrafos, em 418) cobre as linhas 19…83, ≥ 50 %. Ela limita a coluna 3 a x = 408,0…411,3: **0,4 em**.
- Na p. 2 os itens da lista estão em outra coluna, e as três colunas foram achadas.
- É o cenário marcado como "não observado" no achado 005 (item 5: "uma lista longa com marcador a ≥ 0,7 em do texto… derrubaria a medianiz da página"). O vão marcador → texto do InDesign (0,70 em) passa o limite do achado 004 (≤ 0,59 em) por 0,11 em.
- **Consequência:** uma vizinha que deixa entre ela e a medianiz uma fatia mais estreita que ~1,5 em, cujas palavras são todas marcadores de lista (`• – ∗ ◦ ▪`, dígitos com `.` ou `)`), não é uma coluna: é o recuo pendente de uma lista, e não deve limitar a coluna. Subir `MIN_GUTTER` não resolve (o LaTeX A5 tem medianiz de 0,75 em).

### 4. Layout aninhado: a coluna 3 atravessa duas "bandas" (InDesign)
- **Observado:** fs20243057, p. 1. Abaixo do título, a página tem duas partes lado a lado: à esquerda, um parágrafo de abertura de 13 pt sobre as colunas 1–2 e, embaixo dele, as colunas 1 e 2; à direita, a coluna 3, do alto (y = 165,7) ao pé. Mesmo se o achado 3 fosse corrigido, o modelo de bandas (linhas cobertas pelo mesmo conjunto de medianizes, achado 005, passo 6) daria: banda A (y 175…240, medianiz só em 388) = [abertura | topo da col. 3]; banda B (y 240…774, medianizes em 199 e 388) = [col. 1 | col. 2 | resto da col. 3]. A ordem seria abertura → topo da col. 3 → col. 1 → col. 2 → resto da col. 3, com a coluna 3 partida em duas.
- Hoje sai pior: banda 0 = abertura intercalada por y com o título e as 4 primeiras linhas da col. 3; banda 1 = col. 1 | (col. 2 e col. 3 intercaladas, região de 355,7 pt); banda 2 = 3 colunas a partir de y = 441 (a medianiz 2|3 reaparece quando a lista acaba). A col. 3 sai em **3 pedaços**: 2 blocos na banda 0 (intercalados com a abertura) e 3 na banda 1 (intercalados com os 4 da col. 2).
- A faixa 388…408 começa logo abaixo do título e vai até o pé. Um corte recursivo do tipo XY-cut (corta primeiro pela faixa mais longa, depois trata cada lado separadamente) daria a ordem certa: título → [abertura → col. 1 → col. 2] → col. 3 → legenda da figura.
- As tags do InDesign **não** ajudam aqui. A ordem da árvore é a das "stories": col. 2, col. 3, título + abertura, col. 1. Só P/L/LI/Lbl, nenhum H (títulos são P). Ao contrário do Word (achado 2), aqui a ordem das tags não é a de leitura.
- **Consequência:** trocar as bandas globais por uma decomposição recursiva: depois de achar as medianizes, cortar a página pela medianiz que cobre mais linhas e recomeçar de cada lado (de cima para baixo, da esquerda para a direita). Sem dados sintéticos e o A5 isso não aparece. Nas páginas de duas colunas dos arXiv, o resultado seria o mesmo de hoje.

### 5. `MIN_FILL` está na margem em colunas com equações e figuras
- **Observado:** 2509.23299, p. 2: o preenchimento mediano da coluna 1 vai de **0,71** (linhas 13…72) a **0,44** (linhas 41…72, com as equações 1 e 2 e seus números à direita). O candidato que começa na linha 41 foi rejeitado, mas um mais longo aceito antes o cobre e eles se fundem, então a página saiu certa. fs20243057, p. 1, banda de baixo: a coluna com a legenda do mapa (`EXPLANATION`, rótulos de 5 pt) mede **0,51–0,63**.
- Prosa pura nos 4 PDFs: 0,79–1,00.
- **Consequência:** uma coluna inteira de equações curtas (comum em artigos de matemática) vai abaixo de 0,5. Medir o preenchimento só nas linhas de prosa (tamanho igual ao corpo, mais de N palavras) seria mais robusto que baixar o limite. Tirar o texto de figuras (achado 2) também tira os rótulos de legenda do mapa.

### 6. Glifos de figura fora do lugar: emojis Type3 dentro de um form XObject (LaTeX)
- **Observado:** 2509.23299, p. 2. A Figura 1 é um form XObject (PDF incluído) com rótulos em Arial, que caem no lugar certo (y = 77…212), e com emojis `🔥` e `❄️` em uma fonte sem nome (provavelmente Type3, **não verificado**). O `dump` mostra esses objetos em **coordenadas do form** (ex.: `❄️` em y = 736,0, 735,2, 651,1, 577,0, 717,3), e o `blocks` os põe no meio do texto das colunas, a 4,9 pt: 5 blocos `❄️` dentro das colunas 1 e 2, e um deles quebra a linha `This formulation❄️ … enables direct`.
- **Consequência:** caracteres de fontes Type3 dentro de forms podem chegar com a matriz do form não aplicada. Verificar no PDFium (`FPDFText_GetCharBox` × `FPDFPageObj_GetBounds`) antes de confiar nas posições. Guarda simples: um caractere cujo objeto pertence a um form e cai fora do retângulo do form é suspeito. Uma questão aberta para a etapa de extração.

### 7. O carimbo do arXiv some por acaso
- **Observado:** os dois PDFs LaTeX do arXiv têm o carimbo girado na margem esquerda (`arXiv:2509.23299v2 [cs.SD] 30 Sep 2025`, x = 18, y = 224…569). O PDFium relata a fonte com **0,0 pt**, e `group.rs` descarta caracteres de tamanho ≤ 0. Ele não aparece no `blocks`. O PDF do Word (enviado como PDF) não tem carimbo.
- **Consequência:** hoje isso está certo, mas por acidente. A etapa 5 (cabeçalhos e rodapés) deve tratar texto girado nas margens de forma explícita, porque outros carimbos (ex.: "Preprint", números de linha de revisão) têm tamanho normal.

### 8. Outras coisas que o pipeline vai encontrar nesses PDFs
- **Negrito sem "Bold" no nome:** `NimbusRomNo9L-Medi` (títulos `1. INTRODUCTION`, w700), `LinLibertineTB` (títulos ACM, w650), `LinBiolinumTBO` (títulos em linha ACM, w660). O `dump` não marca `[bold]` em nenhum deles. O peso do PDFium aqui é **coerente** (texto normal: 395–425). No Word, `TimesNewRomanPS-BoldMT` é reconhecido. A lista de sufixos do achado 001 precisa de `Medi`/`Medium`, `Semibold`/`Demi` e os códigos do Libertine (`TB`, `TBO`, `TBI`, `TI`), com o peso como sinal relativo ao corpo.
- **Cabeçalhos correntes nos dois lados da medianiz** (ACM p. 2–6, Word p. 1–3) caem dentro das colunas ou da banda de cima, como o achado 005 (item 7) previa.
- **Grade de autores** (ACM p. 1): a faixa da medianiz começa logo abaixo do título (y = 119,4) e engole a grade 2 × 2. Os autores saem por coluna (Singh, Guan, Taneja, Ghosh), não por linha.
- **Linhas justificadas cortadas que não são colunas:** `Baseline Systems.` (título em linha, primeira linha de um parágrafo com recuo de 15 pt) tem vão de 1,34 em depois do ponto, e o resto da linha (`We compare MeanFlowSE with`) vira um bloco **depois** do parágrafo. A regra do achado 005 (item 6) exige que a linha encoste nas duas bordas, e uma primeira linha recuada nunca encosta. Nas referências do IEEE, o vão antes do título entre aspas (8,3 pt = 0,92 em, contra 3,6–4,1 pt entre os outros) quebra 10 linhas da p. 5 (`“Tf-gridnet:`, `“Mp-senet: A`…). O espaçamento do `\newblock` estica mais que o espaço entre palavras (inferido, não conferido no `.bst`). Na ACM p. 6, a ref. [66] (linhas frouxas antes de uma URL) vira 13 blocos.
- **Lista seguida de parágrafo** (Word p. 1): `• Maximum number of MACs…` e o parágrafo seguinte, sem recuo, saem num bloco só. As tags separam os dois (`LI` e `P`).
- **Notas de rodapé** no pé da coluna 1 (ICASSP p. 1: `† Equal contribution.`; p. 3: URLs dos modelos) e o aviso de conferência do ACM ficam como blocos de 7–8 pt no fim da coluna: candidatos para a etapa 5/classificação.
- **Hifenização:** Word e InDesign hifenizam (`classifi\u{2}cation`, `fol\u{2}lows`), e o LaTeX também. O U+0002 do achado 003 aparece em todos.

## Constantes do achado 005 nos PDFs reais

| Constante | Valor | Nos PDFs reais | Na margem? |
|---|---|---|---|
| `MIN_GUTTER` | 0,7 em | medianizes 1,12–3,20 em; mas o vão marcador → texto do InDesign mede **0,70 em** e vira faixa (achado 3) | sim, pelo lado das listas |
| `MIN_ROWS` | 6 | colunas reais com 29–67 linhas; tabela larga com 13–14 linhas | não |
| `MIN_COLUMN_WIDTH` | 10 em | colunas reais 16,6–27,2 em; as rejeições (4,8 e 0,4 em) vieram de vizinhas falsas | não (a causa está nas vizinhas) |
| `MIN_FILL` | 0,5 | prosa 0,79–1,00; com equações **0,44–0,71**; com legenda de mapa 0,51–0,63 | **sim** (achado 5) |
| `NEIGHBOR_OVERLAP` | 0,5 | faixas da `table*` cobrem ≈ 25 % (não seguram, achado 1); diagrama 58 % e lista 80 % (seguram quando não deviam, achados 2 e 3) | **sim, nos dois sentidos** |

## Propostas (não implementadas; `src/` não foi alterado)

1. **Intrusão na medianiz** (achado 1): calcular a borda dominante de cada coluna nas linhas de prosa e cortar a faixa nas linhas cujo texto passa dessa borda em mais de `ALIGN_TOL`. Opcional: réguas horizontais que cruzam a faixa também a cortam.
2. **Texto de figura fora das linhas** (achados 2, 5 e 6): excluir da detecção de colunas as palavras dentro de forms e imagens que não cobrem a página inteira, e reatribuí-las depois.
3. **Vizinhas que são recuo de lista não limitam colunas** (achado 3): ignorar a vizinha quando a fatia entre ela e a medianiz tem menos de ~1,5 em e só contém marcadores.
4. **Decomposição recursiva em vez de bandas globais** (achado 4): cortar pela medianiz mais longa e repetir de cada lado. Testar que as páginas de duas colunas (geradas e reais) não mudam.
5. **Preenchimento só sobre linhas de prosa** (achado 5).
6. **Usar as tags quando confiáveis:** no Word, a ordem das tags é a de leitura; no InDesign, não. Comparar a ordem das tags com a geométrica antes de preferir uma delas (a questão do achado 005, próximo passo 3, agora com um contraexemplo).
7. **Negrito por peso relativo e sufixos `Medi`/`TB`** (achado 8), para a etapa de classificação.
8. Regra de linha justificada aceitando primeira linha recuada (até `MAX_FIRST_INDENT`) e um vão maior isolado antes de aspas (achado 8). A cobrar na etapa 4, depois dos itens acima.

## Ferramentas: bugs e limitações

- `dump` imprime objetos de forms em coordenadas locais do form (ex.: `0.1 T x=120.3 y=739.1` para um rótulo que está em y ≈ 212 na página). Os caracteres (`blocks --chars`) vêm na posição certa, salvo o caso Type3 do achado 6. Convém o `dump` aplicar a matriz do form ou dizer que as coordenadas são locais.
- usgs.gov e cdc.gov recusam downloads por `curl` (403). O PDF do USGS veio de `pubs.usgs.gov`, que aceita.

## O que não foi verificado

- Se os emojis do achado 6 estão de fato em fonte Type3 e por que a matriz do form não é aplicada (PDFium ou pdfium-render).
- O motivo exato do vão de 0,92 em antes das aspas nas referências do IEEE (`\newblock` é inferência).
- Nenhuma das propostas foi implementada nem testada contra o corpus gerado.
- Só 4 PDFs reais: faltam PDFs girados ou com CropBox deslocado, colunas de larguras diferentes com barra lateral estreita (< 10 em), e um artigo de matemática com colunas cheias de equações.
