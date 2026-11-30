# Achado 023: texto rico no corpus gerado (documento `rich-text`)

## Estado
- **Feito:** documento `tests/corpus/generated/rich-text/` (microtarefa 0.4.0-b): ênfase (negrito, itálico, os dois, trecho que atravessa a quebra de linha, parágrafo inteiro em negrito, código em linha, ênfase em itens de lista e em células), links (rótulo curto, URL nua curta, URL longa que quebra no meio, rótulo de duas linhas, dois links internos para seções), 7 notas de rodapé em 3+ páginas (duas no mesmo parágrafo, uma com dois parágrafos, chamada depois de palavra e depois de pontuação, uma dentro de item de lista), citações (um parágrafo, três parágrafos com linha de autoria, aninhada), listas (com marcadores aninhada e numerada de 24 itens, as duas atravessando a quebra de página em todos os produtores; parágrafo logo depois da lista; itens com dois parágrafos), hifenização e hífens reais no fim da linha. A5, coluna única, 5 produtores.
- **Não feito:** reinício da numeração das notas por seção fora do LaTeX (Typst e LibreOffice parecem permitir, não testado); nota que continua na página seguinte; ênfase em título.
- **Próximo sugerido:** usar este documento como gabarito das tarefas 0.4.0 (ênfase, links, notas, citações). A tabela "Saída atual do pdfsift" abaixo é a linha de base.

Data: 2026-11-30. Arquivos: `tests/corpus/generated/rich-text/out/*.pdf` (5 PDFs, 0,83 MB no total). Ferramentas: pdfsift `dump` (`--paths`), `blocks --words` e a conversão (commit 05d6dea), PDFium chromium/8179, pandoc 3.14, LuaTeX 1.24 (MiKTeX), Typst 0.15.1, LibreOffice 7.2, HeadlessChrome 158.

## Como o documento foi feito

- Página A5 com margens de 1,5 cm em todos os produtores (coluna única), para o texto ocupar 6–8 páginas e as listas atravessarem quebras sem um documento longo. Opções em `pandoc-lualatex.yaml`, `pandoc-typst.yaml` (10 pt), `chrome.yaml` + `chrome.css` (`@page` A5, justificado, `document-css: true`), `libreoffice.yaml` + `libreoffice-reference.odt` (de `make-libreoffice-reference.py`: A5, pt-BR, **hifenização ligada**, corpo justificado) e `libreoffice-tagged.xcu` (cópia do de `two-columns`). O `gen-corpus.sh` não mudou.
- **Notas numeradas por seção só no LaTeX:** `\AddToHook{cmd/section/before}{\setcounter{footnote}{0}}` no `header-includes`. O `\counterwithin*{footnote}{section}` não serviria: as seções do pandoc não são numeradas, então o contador `section` não avança. Resultado conferido: notas 1–2 na seção 2, 1 na seção 3, 1 na seção 4, 1–3 na seção 6. Typst (`show heading: it => { counter(footnote).update(0); it }`) e LibreOffice (`text:start-numbering-at="chapter"` no estilo de notas) parecem permitir o mesmo, mas **não foram testados**; no Chrome as notas são notas de fim (seção no final do HTML), então não se aplica.
- As posições das quebras de página foram ajustadas iterando o texto (lista numerada com 24 itens, parágrafo entre as duas listas, frase extra de palavras compostas para o LaTeX ter hífens reais no fim da linha). Mudanças no texto mudam essas posições: conferir de novo depois de editar o `source.md`.

## Resumo

Recurso × produtor (o que o PDF de fato contém, conferido no `dump`/`blocks`):

| Recurso | LaTeX | Typst (tags) | LibreOffice | LibreOffice tagged | Chrome (tags) |
|---|---|---|---|---|---|
| Páginas | 6 | 6 | 8 | 8 | 6 |
| Fontes da ênfase | `LMRoman10-Bold/-Italic/-BoldItalic` | `LibertinusSerif-Bold/-Italic/-BoldItalic` | `TimesNewRomanPS-BoldMT/-ItalicMT/-BoldItalicMT` | idem | idem (Chrome) |
| Tags da ênfase | – | `Span` sem atributo (um por trecho, mesmo atravessando linhas) | – | **nenhuma** | `Strong`, `Em` |
| Código em linha | `LMMono10` 10 pt | `DejaVuSansMono` **8 pt** | `CourierNewPSMT` 12 pt | idem, sem tag | `Consolas` 8,5 pt, tag `Code` |
| Links: anotações | 1 retângulo por linha | idem | idem (URL `pandoc.org/` com `/` final) | idem | idem |
| Tag `Link` | – | sim (também nas chamadas de nota, `Lbl > Link`) | sim (chamadas de nota também são links) | sim | sim |
| URL longa quebra em | `-` (`manual-do-`) e `?` | `/` (`capitulo-12/`) e `-` (`pt-`); a URL curta quebra em `www.` | **no meio da palavra**: hífen de composição dentro da URL (`www.e-` `xample`), sem hífen (`&idi` `oma`) e no hífen real (`secao-`) | idem | `-` (`secao-`) |
| Link interno (seção) | `-> page N` | idem | idem | idem | idem |
| Notas | rodapé, 8 pt, régua; numeração **por seção** | rodapé, 8,5 pt; tag `Note` dentro do `P` da chamada | rodapé, 10 pt, número **sem sobrescrito** (`1 Esta nota`) | idem, `Div > Note > P` no fim da página | **notas de fim** na última página, depois de um `<hr>`, como lista `1.` com `↩︎` (`SegoeUISymbol`); sem tag `Note` |
| Citação: recuo | 24,5 pt esq. e dir.; aninhada +21,9 | 10 pt esq. e dir.; aninhada +10 | 28,4 pt esq. e dir.; aninhada **só +7,6** | idem | 28,4 pt esq. + **barra vertical** (caminho de 1,5 pt); aninhada +28,5 com barra própria |
| Citação: corpo | 10 pt (igual ao texto) | 10 pt | 12 pt | idem | 10 pt, cinza |
| Tag `BlockQuote` | – | sim, aninhada; 1 parágrafo → `BlockQuote > Span` | – | **um `BlockQuote` por parágrafo, plano** (sem aninhamento) | sim, aninhada; texto em `NonStruct`, o MCID do `BlockQuote` é a barra |
| Lista numerada cruza página | itens 17→18 | 12→13 | 9→10, **item 9 hifenizado entre páginas** (`so-`/`breposição`) | idem | 14→15 |
| Lista aninhada cruza página | subitem 3.2→3.3 | 2.1→2.2 | grupo 2→3 | idem | 2.2→2.3 |
| Marcadores | texto | texto `•` | `OpenSymbol` | idem | **caminhos** (discos/círculos), não texto |
| Hífen de composição | 1 (`compatibili-`) | 2 (`desenha-`, `ex-`) | ~25 | ~25 | 0 (Chrome não hifeniza) |
| Hífen real no fim da linha | `arco-`, `disse-`, `ex-`, URL | `separá-`, URL `pt-` | `pré-`, `primeiro-`, `entre-` (de `entregar-lhe-ia`) | idem | `pós-`, URL `secao-` |

## Saída atual do pdfsift (linha de base)

| Recurso | LaTeX | Typst | LibreOffice (e tagged, saída idêntica) | Chrome |
|---|---|---|---|---|
| Negrito/itálico/código em linha | **perdidos** (texto puro, sem `**`, `*`, `` ` ``) | idem | idem | idem |
| Parágrafo inteiro em negrito | parágrafo (não vira título) | idem | idem | idem |
| Código numa célula | célula vazia, `cargo test` sai num bloco cercado **depois** da tabela | idem | idem | idem |
| Tabela com ênfase | bloco cercado incerto (colunas) | tabela pipe | tabela pipe | tabela pipe |
| Links | só o rótulo; URL e destino perdidos | idem | idem | idem |
| URL longa | `manual-dousuario` (hífen real removido) e `.html? versao` (espaço) | `capitulo-12/ secao` (espaço) | **correta** | `secaoquatro` (hífen real removido) |
| URL curta quebrada | – | `https://www. example.com` | – | – |
| Chamada de nota | sobrescrito Unicode (`palavra¹`, `frase.²`) | idem | idem | idem |
| Texto da nota | `¹ … ² …` no fim da página, notas da mesma página **num só parágrafo**; com a numeração por seção, `¹` repete | idem, mas os 2 parágrafos de uma nota viram 2 parágrafos soltos | `1 … 2 …` (número sem sobrescrito), também num só parágrafo | lista `1.`–`7.` no fim, com `↩︎`; o 2º parágrafo da nota 3 vira parágrafo solto |
| Citações | parágrafos comuns, sem `>`; aninhamento perdido | idem | idem | idem |
| Linha de autoria `— Autor` | **item de lista** `- Autor Fictício…` (travessão tomado por marcador) | idem | idem | idem |
| Lista aninhada através da página | correta | correta | correta | correta |
| Lista numerada através da página | correta | correta | itens 10–24 **colados num parágrafo** (`10.Remover … 11.Detectar …`) | correta |
| Parágrafo logo depois da lista | separado corretamente | idem | idem | idem |
| Item com dois parágrafos | 2º parágrafo sai na margem, fora do item | idem | idem | idem |
| Hífen de composição | juntado (`compatibilidade`) | juntado | juntado (inclusive `entregar-lhe-ia`, `www.example`) | – |
| Hífen real no fim da linha | **removido** (`arcoíris`, `disselhe`, `exaluno`) | preservado | preservado | **removido** (`pósgraduação`) |

## Achados

### 1. A ênfase está nos nomes das fontes em todos os produtores; tags só no Chrome
Os cinco PDFs usam fontes separadas com `Bold`, `Italic`, `BoldItalic` no nome (tabela). Um trecho em itálico que atravessa a linha vira um objeto de texto por linha (Typst: objetos 21–23 da p. 1, `mcid=21,22,23`), mas na árvore do Typst esses MCIDs ficam num único `Span`, e no Chrome num único `Em`/`Strong`. O LibreOffice tagged não marca ênfase nenhuma.

**Consequência:** a ênfase sai do estilo por palavra (já calculado em `blocks --words`: `"negrito"@42.8[10.0pt bold]`), juntando palavras vizinhas do mesmo estilo através do fim da linha; as tags não são necessárias. Um parágrafo inteiro em negrito com várias linhas e ponto final não pode virar título (hoje não vira). A pontuação logo depois do trecho vem na fonte regular (`", e depois"`), então o fechamento do `**` fica antes dela.

### 2. Código em linha: fonte mono, em tamanho menor no Typst e no Chrome
`LMMono10` (10 pt), `DejaVuSansMono` 8 pt, `CourierNewPSMT` 12 pt, `Consolas` 8,5 pt. Typst e Chrome reduzem o código em linha, o que muda a altura da linha e o tamanho médio da linha. Hoje o pdfsift perde o código em linha (texto puro) e, quando ele está numa célula de tabela, tira o texto da célula e o emite como bloco cercado depois da tabela (todos os produtores).

### 3. Links: um retângulo por linha, tag `Link` em 3 produtores, URL longa quebrada de 4 jeitos
Todo link que atravessa a linha aparece como um retângulo por linha com o mesmo destino (o `dump` não distingue anotações separadas de uma anotação com vários `QuadPoints`; não verificado). Links internos têm destino de página (`-> page 3`), sem posição. As quebras da URL longa (`…/manual-do-usuario/capitulo-12/secao-quatro/…html?versao=2026&idioma=pt-BR`):
- LaTeX: depois de `-` e de `?` (o pacote `url` quebra nesses caracteres);
- Typst: depois de `/` e de `-`, e também a URL curta em `www.`;
- LibreOffice: em qualquer lugar, **inclusive com hífen de composição dentro da URL** (`https://www.e-` / `xample.com`) e sem hífen no meio de uma palavra (`&idi` / `oma`);
- Chrome: só no hífen real (`secao-`); a URL cabe no resto, então o `overflow-wrap` não chegou a agir.

**Consequência:** o texto de um link deve ser reconstruído juntando as linhas **sem espaço** quando o texto da anotação é uma URL (o destino da anotação dá o texto exato: comparar o texto montado com a URI resolve hífen real × de composição e o espaço espúrio). Hoje o pdfsift produz `manual-dousuario`, `html? versao`, `www. example.com` e `secaoquatro`.

### 4. Notas: três formas físicas e um sinal forte nas tags
- LaTeX e Typst: rodapé em corpo menor (8 e 8,5 pt), número sobrescrito também na nota; régua no LaTeX.
- LibreOffice: rodapé em 10 pt (corpo 12 pt), número da nota **em tamanho normal e na linha de base** (`"1 "` 10 pt), régua de separação; a chamada no texto é 7 pt elevada.
- Chrome: notas de fim na última página, depois de uma régua (`<hr>`), como lista ordenada com `↩︎` (fonte `SegoeUISymbol`) e links de volta para as chamadas.
- Tags: Typst põe o `Note` **dentro do `P` da chamada** (`P > Lbl > Link` + `Note`), o que liga chamada e nota sem geometria; LibreOffice tagged põe `Div > Note > P` no fim da página; o Chrome não tem `Note`.
- Chamadas viram links internos em Typst, LibreOffice e Chrome (as notas do LibreOffice e do Chrome também linkam de volta).

**Consequência:** a detecção de notas pode usar (a) corpo menor no fim da página começando por número, (b) a anotação da chamada que aponta para a mesma página, (c) o `Note` quando houver. Com a numeração por seção (LaTeX deste documento) o número sozinho não identifica a nota no documento; a saída precisa de um identificador por página/seção. Hoje as notas de uma página saem num único parágrafo (`¹ … ² …`), e o 2º parágrafo de uma nota vira parágrafo solto (Typst, Chrome).

### 5. Citações: o recuo varia de 10 a 28 pt; só o LaTeX, o Typst e o LibreOffice recuam à direita
Recuos na tabela. O Typst recua só 10 pt (1 em), menos que o recuo do texto de um item de lista no mesmo PDF (16,6 pt). O LibreOffice recua a citação aninhada só 7,6 pt a mais. O Chrome desenha uma barra vertical por citação (caminho de 1,5 × altura do bloco), inclusive para a aninhada, e o texto é cinza. Nenhum produtor muda o corpo da citação. A linha de autoria começa com travessão (`—`), que o pdfsift hoje toma por marcador de lista em todos os produtores.

**Consequência:** citação = bloco com recuo à esquerda **e** à direita em relação ao corpo, sem marcador; o recuo à direita distingue de lista e de item com parágrafo continuado, que só recuam à esquerda (exceto no Chrome, onde a barra vertical é o sinal). Travessão no início de linha seguido de texto não é marcador de lista (pelo menos não sem outros itens iguais).

### 6. Listas atravessando páginas
Todas as listas atravessaram a quebra em todos os produtores, e o pdfsift já as junta corretamente, com uma exceção: no LibreOffice, os números de dois dígitos ocupam toda a largura do rótulo (`"10."` em x=44,0, largura 12,7; texto do item em 56,8), então o vão entre marcador e texto é ~0 e a palavra vira `10.Remover`; os itens 10–24 saem num parágrafo só. O Chrome desenha os marcadores como caminhos (disco no nível 1, círculo no 2), não como texto. No LibreOffice o item 9 é hifenizado através da quebra de página.

**Consequência:** o reconhecimento de marcador numerado não pode exigir vão depois do ponto: `^\d+[.)]` colado a uma letra maiúscula no começo de linha, alinhado com os outros marcadores, é marcador.

### 7. Hífens reais no fim da linha
LaTeX e Chrome não dão sinal que o pdfsift use hoje, e as palavras compostas perdem o hífen (`arcoíris`, `disselhe`, `exaluno`, `pósgraduação`). Typst e LibreOffice ficam corretos (sinais do achado 009). O caso do Chrome era inédito no corpus: o `two-columns` não tinha hífen real no fim da linha no Chrome. Conferido no `dump --marks` (p. 5): o `pós-` é o objeto 1700, `"\u{2}"` em `NonStruct(MCID=33)`, **sem** o objeto vazio com ActualText U+00AD que, segundo o achado 007, o Chrome põe antes de um hífen condicional. O sinal existe; o pdfsift não o usa para o Chrome. Como o Chrome não hifeniza sozinho, num PDF do Chrome todo hífen no fim da linha sem U+00AD é real.

## Limitações e problemas nas ferramentas
- O writer ODT do pandoc gera citação aninhada com recuo só um pouco maior (+7,6 pt), e a linha de autoria (`--- Autor`) fica dentro da citação, com o mesmo recuo, em todos os produtores.
- O LibreOffice 7.2 hifeniza dentro de URL (`www.e-xample`).
- O teste genérico `footnote_marks_are_superscripts` (`tests/markdown_output.rs`) supõe que só o `kitchen-sink` tem notas: ele falha no `rich-text` (sobrescritos que não estão no `source.md`, que usa `[^nota]`). Precisa tratar o `rich-text` como documento com notas. Não foi alterado aqui.

## Próximos passos sugeridos
1. Ênfase a partir do estilo por palavra, com fusão através do fim da linha (achado 1).
2. Links: montar o texto do link pelas anotações e comparar com a URI (achado 3); depois emitir `[rótulo](url)`.
3. Notas: separar a zona de notas do fim da página e emitir cada nota com um identificador estável (achado 4).
4. Citações pelo recuo bilateral / barra vertical; travessão não é marcador (achado 5).
5. Marcador numerado colado ao texto no LibreOffice (achado 6).
6. Chrome: hífen no fim da linha sem objeto U+00AD antes é real (achado 7); o LaTeX continua só com a regra lexical.
