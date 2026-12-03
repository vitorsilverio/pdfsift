# Achado 041: corpus de terceiros maior e comparação automática com o pdftotext (0.7.0-b)

## Estado

- **Feito:** 8 PDFs reais de terceiros em `tests/corpus/third-party/{irs,census,zenodo,commons}/` (licenças confirmadas, entradas no `MANIFEST.toml` e em `THIRD_PARTY_LICENSES`, snapshots novos, os existentes intactos); `evals/third_party.py` com gabaritos pequenos em `evals/third_party/*.json` (36 parágrafos, 55 títulos, 22 linhas de tabela, probes de hífen, cabeçalhos/rodapés); resultados abaixo.
- **Resultado em uma frase:** nos 8 documentos o pdfsift é claramente melhor que o `pdftotext` (padrão e `-layout`) em parágrafos inteiros (33/36 contra 21/36 e 19/36), linhas de tabela (18/22 contra 8/22 e 15/22) e títulos (52/55 contra 42/55 e 35/55), **mas perde em tamanho** (884 mil caracteres contra 516 mil: +71%, quase todo no relatório do Census) e em um caso de títulos (Census, 6/7 contra 7/7). Em cabeçalho/rodapé fica melhor no total (74 contra 139 ocorrências), mas **não remove nada** no PDF do Google Docs.
- **Não feito (de propósito):** nenhuma heurística foi alterada. Os piores defeitos estão na seção própria; são a entrada das próximas rodadas.
- **Não verificado:** o `pdftotext` do Poppler (só o Xpdf 4.00); o texto de cada gabarito foi conferido por mim contra o texto da camada de texto e renderizações de poucas páginas, não contra todas.

Data: 2026-12-02. Ferramentas: `pdfsift` deste ramo (`cargo build --release`, `-q --no-images`), `pdftotext` 4.00 do Xpdf (MSYS2 `/mingw64/bin`) nos modos padrão e `-layout`. Reproduzir: `python evals/third_party.py --details` (PDFium visível para o pdfsift; `--only NOME` roda um documento; `--out ARQ` grava o relatório).

## Os documentos

| Arquivo | Págs. | Licença | Produtor | Por que está aqui |
|---|---:|---|---|---|
| `irs/fw9-2024-03.pdf` (Form W-9, IRS) | 6 | domínio público (obra do governo dos EUA) | Designer 6.5, com tags | **formulário**: caixas numeradas, TIN, assinatura; instruções em 2 colunas; tabelas SE/ENTÃO |
| `irs/f1040es-2026.pdf` (Form 1040-ES, IRS) | 16 | domínio público | Antenna House (AH XSL Formatter), sem tags | instruções com caixas TIP/CAUTION, tabelas de pontilhados, vales de pagamento |
| `census/p60-279.pdf` (Census P60-279) | 62 | domínio público | Adobe InDesign 18.2, com tags | **relatório do governo, tabelas que cruzam páginas**: prosa em 3 colunas, apêndice de tabelas de 6 a 20 colunas continuadas (`--Con.`), sumário com pontilhados |
| `zenodo/18749492-manutencao-estrategica.pdf` | 16 | CC BY 4.0 | **Microsoft Word 2019** | português, texto justificado com **espaçamento 1,5** (passo de linha 21 pt para Arial 12; não é duplo, ver abaixo) |
| `zenodo/18880565-arborizacao-florestal.pdf` | 31 | CC BY 4.0 | **Microsoft Word 365** | português, tabela de 143 linhas que cruza 4 páginas, legendas bilíngues, nota repetida em toda página |
| `zenodo/19543243-electricity-policy-nigeria.pdf` | 13 | CC BY 4.0 (registro do Zenodo) | **Google Docs** (Skia/PDF m148) | inglês, cabeçalho e rodapé com número em toda página |
| `commons/training-of-trainers-slides.pdf` | 8 | CC0 | **Google Slides** | apresentação 16:9, marcadores aninhados |
| `commons/material-didactico-16-diapositivas.pdf` | 13 | CC BY 4.0 (Min. de Salud, Argentina) | **Microsoft PowerPoint** | **apresentação em espanhol**, um título e uma lista por slide |

Cobertura do pedido: Word (2 arquivos), Google Docs, relatório do governo com tabelas que cruzam páginas, apresentação (Google Slides e PowerPoint), formulário (W-9; o 1040-ES é meio formulário), documento fora do inglês (3 em português, 1 em espanhol). **Não achei Word com espaçamento duplo**: dos 5 PDFs do Word/Google que medi, todos têm passo de 1,5 a 1,75 do corpo (fator 1,75 = 1,15 de linha simples do Arial × 1,5); espaçamento duplo de verdade daria ~2,3. Fica registrado como lacuna.

Seleção e descartes (o que importa para a próxima rodada de corpus):

- **Google Docs:** o campo `Producer` é `Skia/PDF m1xx Google Docs Renderer`. Não achei nenhum em sites do governo; os que achei estão no **Zenodo** (busca da API por licença `cc-by-4.0` e varredura do Producer). Na mesma revista (JCARM) todos os outros PDFs trazem no rodapé "Creative Commons Attribution (CC BY) license" **com o link de `by-nc-sa/4.0`**: contraditório, então só usei um deles, aquele cujo PDF não traz declaração de licença e cujo registro do Zenodo diz CC BY 4.0. A decisão está no `MANIFEST.toml`.
- **Descartei** um deck CC0 do Commons ("Introduction to Quantum Computing", Google Slides) porque as imagens dentro dele são CC BY-SA creditadas no próprio slide: licença mista. Descartei também CC BY-SA em geral (o pedido era CC BY, CC0 ou domínio público).
- **NASA NTRS:** decks de 8 a 13 MB e o registro diz `belongsToUsGov: false`; não usei. NIST SP 800-63-3 (Word, domínio público, 1,6 MB, 76 páginas) baixei e deixei de fora por tamanho/redundância.
- `pdfinfo`/`pdftotext` do MiKTeX (Poppler 24.04) estão no PATH antes do Xpdf em alguns shells; o script usa `shutil.which("pdftotext")`, então confira com `pdftotext -v` (precisa dizer 4.00).

## Método

Um arquivo `evals/third_party/<doc>.json` por documento, escrito à mão (um `note` diz de onde veio). Itens:

- `paragraphs`: `start` e `end` de parágrafos inteiros (poucas palavras de cada ponta). **Intacto** quando um bloco da saída (separado por linha em branco, linhas juntadas por espaço, ênfases e marcadores de lista removidos; para o `pdftotext` padrão vale também uma linha sozinha, porque o Xpdf separa parágrafos só por quebra de linha) começa com `start` e termina com `end`. Hífens de fim de linha **não** são consertados pelo avaliador.
- `headings`: o título aparece como linha `#` (pdfsift) ou como linha sozinha com exatamente esse texto (`pdftotext`). Conta também os **títulos falsos** do pdfsift (linha `#` com mais de 100 caracteres, ou longa terminada em ponto).
- `rows`: as células da linha aparecem em ordem na mesma linha.
- `hyphenated`: primeira metade de uma palavra partida no fim de linha (`thou-` de "thou-sands"); conta quantas ainda estão seguidas de espaço ou quebra: **hífens deixados**. `compound`: palavra composta de verdade partida no fim de linha (`native-born`, `Castanheira-do-maranhão`) que precisa **manter** o hífen.
- `furniture`: cabeçalhos/rodapés repetidos; conta as ocorrências que sobram na saída.
- Também: tamanho em caracteres e *pontilhados* (`. . . . . .`, ou `| . | . |` em células) deixados.

Viés conhecido: parte dos parágrafos foi escolhida entre linhas inteiras que o próprio `pdftotext` produz (era o jeito de ter texto exato sem digitar). Isso **favorece o pdftotext** no item parágrafos. Os números do pdfsift são, mesmo assim, melhores.

## Resultados

Cada célula: pdfsift / pdftotext / pdftotext -layout. Mais é melhor em parágrafos, títulos e linhas; menos é melhor nos demais.

| Documento | Págs. | Parágrafos inteiros | Títulos achados | Linhas de tabela | Hífens deixados ; reais perdidos | Cabeçalho/rodapé que sobrou | Pontilhados | Caracteres |
|---|---:|---|---|---|---|---|---|---|
| `census-p60-279` | 62 | 5/5 / 4/5 / 0/5 | 6/7 (+1 falso) / **7/7** / 2/7 | 4/4 / 4/4 / 4/4 | 21 / 22 / 34 ; 0/2 / 0/2 / 0/2 | 45 / 62 / 62 | 773 / 832 / 832 | 647 472 / **274 444** / 467 349 |
| `commons-material-es` | 13 | **5/5** / 0/5 / 2/5 | 5/5 / 5/5 / 4/5 | n/a | n/a | n/a | 0 / 0 / 0 | 5 990 / 5 563 / 5 833 |
| `commons-training-slides-en` | 8 | **4/4** / 1/4 / 4/4 | 5/5 / 5/5 / 4/5 | n/a | n/a | n/a | 0 / 0 / 0 | 2 976 / 2 656 / 3 893 |
| `irs-f1040es` | 16 | 4/5 / 4/5 / 0/5 | 7/7 / 7/7 / 1/7 | **5/5** / 2/5 / 5/5 | n/a | **3** / 15 / 15 | 52 / 52 / 52 | 67 253 / 59 660 / 82 406 |
| `irs-fw9` | 6 | **6/6** / 2/6 / 3/6 | 9/9 / 9/9 / 2/9 | 2/6 / 2/6 / 0/6 | n/a | **1** / 6 / 6 | 1 / 1 / 1 | 38 577 / 37 773 / 53 656 |
| `zenodo-arborizacao-pt` | 31 | 2/2 / 2/2 / 2/2 | 6/8 (+3 falsos) / 5/8 / **8/8** | **7/7** / 0/7 / 6/7 | 1/1 perdido nos 3 | **0** / 31 / 31 | 0 / 0 / 0 | **57 393** / 73 015 / 81 139 |
| `zenodo-electricity-en` | 13 | 3/4 / **4/4** / **4/4** | 6/6 / 0/6 / 6/6 | n/a | n/a | 25 / 25 / 25 | 0 / 0 / 0 | 29 403 / 28 990 / 32 599 |
| `zenodo-manutencao-pt` | 16 | 4/5 / 4/5 / 4/5 | **8/8** / 4/8 / **8/8** | n/a | n/a | n/a | 0 / 0 / 0 | 34 821 / 34 220 / 35 482 |

Total (8 documentos):

| Ferramenta | Parágrafos | Títulos | Linhas de tabela | Hífens deixados | Hífens reais perdidos | Cabeçalho/rodapé | Pontilhados | Caracteres |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| pdfsift | **33/36** | **52/55** (+4 falsos) | **18/22** | 21 | 1/3 | 74 | 826 | 883 885 (≈221 mil tokens) |
| pdftotext | 21/36 | 42/55 | 8/22 | 22 | 1/3 | 139 | 885 | **516 321** (≈129 mil) |
| pdftotext -layout | 19/36 | 35/55 | 15/22 | 34 | 1/3 | 139 | 885 | 762 357 (≈191 mil) |

Leitura honesta:

- **Onde o pdfsift ganha claramente:** apresentações (9/9 parágrafos contra 1/9, porque o `pdftotext` junta os marcadores de um slide numa linha só: `• Sentir "que solo a ella le pasó". • Presentar confusión… • Expresar disociación…`), tabelas largas que cruzam páginas (a de 143 linhas do arborização: 7/7 contra 0/7; o Xpdf desalinha as colunas e põe a "frequência" 1 numa linha própria), tabelas de pontilhados do 1040-ES, formulário (W-9: 6/6 parágrafos, o `-layout` intercala as duas colunas) e prosa em 3 colunas do Census (5/5 contra 0/5 do `-layout`). Títulos: o Xpdf cola o número ao parágrafo seguinte (`1 INTRODUÇÃO O crescimento das fontes…`), então os títulos numerados do Word e do Google Docs saem 0/6 e 4/8.
- **Onde o pdftotext ganha ou empata:** tamanho (menos 41% de caracteres no total, 2,4× menos no Census), títulos do Census (7/7 contra 6/7), parágrafos do Google Docs (4/4 contra 3/4), o parágrafo do 1040-ES é um empate de 4/5 (os dois falham na caixa TIP). Os dois documentos de Word em português dão praticamente empate em parágrafos (4/5 nos dois) porque o Word emite cada parágrafo numa linha longa e o Xpdf a mantém.
- **Hífens:** o pdfsift removeu os hífens de fim de linha da prosa em 3 colunas do Census (`catego-ries`, `sig-nificantly`, `dif-ferent`: 0 sobrando, contra 34 do `-layout`) e manteve `native-born`, mas deixa os **21** `thou- sands` dos cabeçalhos de coluna das tabelas, como o pdftotext (22). Só o Census hifeniza; os outros 7 documentos não têm hífen de fim de linha (Word e Google Docs não hifenizam por padrão), então o teste de hífen é pobre neste lote.
- O `Castanheira-do-maranhão` (célula de tabela quebrada no hífen composto) se perde nos três.

## Os piores defeitos do pdfsift

Em ordem de custo para um agente de LLM.

### 1. Relatório do Census: a saída é 2,4× maior que o texto cru (`census-p60-279`)

647 472 caracteres contra 274 444. Observado no `.md`:

- **A legenda de cada tabela continuada vira uma linha de tabela** (17 linhas de legenda, `| Table A-2. **Households by Total Money Income, Race, and Hispanic Origin of Householder: 1967 to 2022**—Con. (Income in 2022 dollars, adjusted using the C-CPI-U … |` seguida de células vazias): 136 788 caracteres, 21% da saída, para repetir 17 vezes uma nota de rodapé que o leitor já viu.
- **27 blocos cercados (``` ```)** somam 121 939 caracteres: texto com espaços de alinhamento (o sumário com pontilhados e tabelas que o detector de tabelas recusou).
- **773 pontilhados** deixados (`| 2022 . . . . | 16,120 | 43,850 |`, `| . | . | . |`): o rótulo da linha leva o pontilhado inteiro, e no sumário cada pontilhado é uma célula.
- **Notas de rodapé:** só 3 chamadas e 1 definição reconhecidas, num relatório com ~40 marcadores numéricos colados às palavras (`Region19`, `Residence22`, `(Figure 1 and Table A-1).20`). O `tests/footnotes.rs` agora fixa (3, 1) como o estado atual.
- **Título perdido:** `Highlights` sai como parágrafo, e o primeiro marcador da lista é cortado em um `>` solto (`- Real median household income was $74,580 in 2022, a 2.3 percent decline from the 2021` / `> estimate of $76,330 (Figure 1 and Table A-1).`).
- Cabeçalhos de tabela partidos em pedaços de título (`#### AMERICAN INDIAN` / `#### AND ALASKA` / `#### NATIVE ALONE OR`…): 20 linhas `####` seguidas no apêndice.

Consequência: a regra de custo ("estrutura custa ~4% a mais", achado 021) não vale para tabelas largas com pontilhados: 2,4×. Pontilhado precisa virar nada (ou um traço no rótulo), a legenda `--Con.` deve ser tratada como legenda, não como linha, e o detector de tabelas precisa aceitar o apêndice inteiro em vez de 27 fenceds.

### 2. Google Docs: cabeçalho e rodapé não são removidos (`zenodo-electricity-en`)

`Journal of Contemporary Academic Research and Methodologies (JCARM)` / `Volume 1 | Issue 2 | March 2026` aparece em **12 de 13 páginas** (como dois parágrafos) e `Copyright © 2026 by the authors` + número de página em **13 de 13**, no meio do texto, 25 ocorrências do par cabeçalho/rodapé (igual ao pdftotext). No W-9 e no 1040-ES a remoção funcionou (1 e 3 ocorrências sobraram de 6 e ~11), então não é falta da heurística em geral: o PDF do Google Docs é **tagged** e o cabeçalho tem `Producer` Skia; a hipótese (não verificada) é que o número da página variável (`990`, `991`…) e a fonte maior do texto do cabeçalho quebram a regra "mesma banda, mesmo estilo". Falta investigar com `dump --marks` se o Skia marca `/Artifact`.

Junto, no mesmo arquivo:

- **Itens de lista numerada viram títulos com numeração duplicada**: `# 1. 1. Policy and regulatory barriers`, `# 2. 2. Financing…` (8 itens). São parágrafos curtos numerados em negrito, não títulos.
- **Parágrafo cortado depois da primeira frase** (`The Energy and Power quest in Nigeria was never quite an accomplished objective.` / linha em branco / `Neither could it…`): um parágrafo virou dois.

### 3. Primeira letra do parágrafo vira "marcador" e a linha sai fora de ordem (`zenodo-manutencao-pt`, p. 11)

No PDF: `A adoção dessas tecnologias também depende de condições institucionais e de políticas de incentivo…`. Saída do pdfsift:

```
A institucionais e de políticas de incentivo à inovação. Negri (2018) ressalta que…

adoção dessas tecnologias também depende de condições
```

O `A` isolado no início do parágrafo (recuo de primeira linha, Word) foi tomado por marcador/rótulo de recuo pendente, e o resto da primeira linha foi parar depois da segunda. Em um texto qualquer, "A", "O", "E" no início de um parágrafo são palavras comuns; só 1 dos 5 parágrafos do gabarito foi atingido, mas o defeito troca a ordem das palavras da frase, que é pior que perder um parágrafo inteiro.

### 4. Tabelas SE/ENTÃO do formulário viram lista de marcadores + coluna solta (`irs-fw9`)

Na p. 4 a tabela `IF the payment is for . . . | THEN the payment is exempt for . . .` sai como

```
IF the payment is for . . .

- Interest and dividend payments
- Broker transactions
- Barter exchange transactions and patronage dividends
…
THEN the payment is exempt for . . .

All exempt payees except for 7.
```

e a tabela "What Name and Number To Give the Requester" (duas metades em páginas diferentes) sai como linhas soltas: linhas de tabela 2/6, contra 2/6 do `pdftotext` e 0/6 do `-layout`: aqui o pdfsift não é melhor. Os pontilhados dos cabeçalhos (`. . .`) são texto. Além disso, as notas 1 e 2 dessa tabela viram 2 chamadas `[^1]` com uma definição (`tests/footnotes.rs` fixa (2, 1)). A primeira página (a parte de formulário: caixas numeradas, TIN) sai em um bloco cercado com espaços de alinhamento.

### 5. Caixa TIP no meio do parágrafo (`irs-f1040es`)

`If your name or SSN isn't correct, make the [TIP] necessary changes…`: o rótulo "TIP" é um objeto de texto no meio da frase; o pdfsift emite o parágrafo como citação (`>`) partida e coloca `<!-- figure text: TIP -->` no meio, com a última palavra (`spouse.`) depois. Também é o único parágrafo que falha nos três de pdftotext/pdfsift (4/5 em todos). Pontilhados: 52 `| . |` em duas tabelas (`| 1st payment | . | . | . | … | April 15, 2026 |`); as linhas passam no teste (a célula certa está na ordem), mas gastam ~40 caracteres por linha.

### 6. Título e corpo na mesma linha; parágrafos promovidos a título (`zenodo-arborizacao-pt`)

`3 RESULTADOS` sai bem, mas o subtítulo logo abaixo vira `3.1. Composição da arborização da área amostrada Foram catalogadas 2.335 árvores…` num parágrafo só (2 de 8 títulos). E **3 parágrafos de corpo** saem como `# …` com mais de 100 caracteres (`# Atualmente, a cidade de Florestal conta com 8.045 habitantes…`), mais a linha de afiliações dos autores. Entre os acertos: a tabela de 143 linhas que cruza 4 páginas sai com 7/7 linhas verificadas, inclusive a última (`Total Geral | 2335 | 100,00%`), mas a célula `Castanheira-do-` / `maranhão` perde o hífen (também nos outros dois).

### 7. Slide de título com texto sombreado (`commons-material-es`, p. 1)

O slide 1 do PowerPoint desenha o texto duas vezes (sombra). Saída do pdfsift: `Atención integral de la` / `Atención integral de la salud` / `salud ante situaciones de` / `ante situaciones de violencias`… (cada linha duplicada, parcialmente). O `pdftotext` interleava as letras (`Atención integral de la apAnotetrenmgsvcsaoii…`), então aqui os dois falham; o pdfsift só falha de forma menos grave. Os outros 12 slides: 5/5 parágrafos e 5/5 títulos. O slide 13 (encerramento só com logotipos, texto em curvas) sai com `<!-- pdfsift: page 13 has no text -->`; é correto e inofensivo, mas `tests/scanned_pages.rs` ("nenhum PDF do corpus gera aviso de página sem texto") precisou de uma exceção para ele.

## Limitações

- Gabarito pequeno (36 parágrafos, 55 títulos, 22 linhas): serve para ver diferença grande, não para ranquear por 1 ponto.
- Os mesmos 8 PDFs agora alimentam testes de snapshot; qualquer heurística ajustada a eles perde o valor de validação. Reservar 2 ou 3 documentos futuros como conjunto cego.
- O fator "1,5 de espaçamento" não é o duplo pedido. Idem, nenhum formulário com campos interativos AcroForm (o W-9 tem os campos em `/Annots`; o pdfsift ignora: não medido aqui).
- Não comparei com o `pdftotext` do Poppler (heurísticas de ordem de leitura diferentes).

## Próximos passos sugeridos (para o coordenador)

1. **Tabelas largas e pontilhados (Census, 1040-ES):** descartar pontilhados (células e rótulos), tratar `--Con.` como legenda repetida, aceitar o apêndice inteiro como tabela. Meta mensurável: Census abaixo de 1,3× o tamanho do `pdftotext`.
2. **Cabeçalho/rodapé no Google Docs:** investigar com `dump --marks` e com a banda de posição por que o par cabeçalho/rodapé sobrevive em 13 de 13 páginas.
3. **Recuo de primeira linha com uma letra só (`A`, `O`)** nunca deve ser marcador; só pontuação ou número depois do marcador.
4. **Tabelas SE/ENTÃO de duas colunas curtas** (W-9) e **callouts com rótulo no meio da frase** (1040-ES).
5. **Títulos falsos:** negrito curto e numerado em lista (`1.`, `2.`…) não é título; corpo longo em `#` nunca.
6. Corpus: um Word com espaçamento duplo de verdade e um conjunto cego.

## Arquivos

- `evals/third_party.py`, `evals/third_party/*.json` (8 gabaritos), este achado.
- `tests/corpus/third-party/{irs,census,zenodo,commons}/*.pdf` (8 PDFs, 5,6 MB no total), `tests/corpus/MANIFEST.toml`, `THIRD_PARTY_LICENSES`, `docs/corpus.md`.
- `tests/footnotes.rs`: contagens esperadas (W-9: 2/1; Census: 3/1) com comentário; `tests/scanned_pages.rs`: exceção para o slide 13 do deck em espanhol.
- `tests/snapshots/third-party/{irs,census,zenodo,commons}/*`.
