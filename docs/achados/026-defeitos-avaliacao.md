# Achado 026: defeitos da avaliação de respondibilidade (0.4.0-e)

## Estado

- **Feito:** URL partida no fim da linha colada sem espaço; convenção de hífens do Word (objeto próprio = hífen real); pistas lexicais novas (fragmento com hífen, URL, maiúscula depois de minúscula, dia da semana em português, sufixos e compostos ingleses); idioma pelo `/Lang` do catálogo; rótulo de célula mesclada verticalmente levado para a primeira linha que ele cobre no bloco de layout.
- **Não feito:** tabela cortada por quebra de página continua em dois blocos (o LaTeX perde a ligação `21,0` → `18,4`); `/Lang` de elementos de estrutura e de spans (`Span Lang="en-US"`) não é lido; LaTeX ainda erra `ex-presidente`; inglês: `mel-spectrograms` ainda vira `melspectrograms`.
- **Próximo sugerido:** juntar a continuação de uma tabela na página seguinte (cabeçalho repetido) na emissão; ler `Lang` por elemento quando um documento misturar idiomas.

Data: 2026-11-30. Ferramentas: `pdfsift` (branch `agent/defeitos-021`), PDFium chromium/8179, `evals/answerability.py` com `pdftotext` 4.00. PDFs: os 19 de `tests/corpus/generated/*/out/` e os 4 de terceiros (`arxiv/*`, `usgs/fs20243057.pdf`).

## Resumo

| Medida | antes | depois |
|---|---:|---:|
| Avaliação de respondibilidade, pdfsift intactas (44 pares) | 42 (95%) | **43 (97%)** |
| `usgs-url-mapa` | partida | intacta |
| `ht-margem-liquida` (LaTeX) | partida | partida (quebra de página, ver 3) |
| Erros de desifenização, two-columns LaTeX (64 candidatos, `source.md`) | 5 | **1** |
| Erros, two-columns Typst / LibreOffice / LibreOffice marcado / Chrome | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 |
| Hífens mantidos por engano, arXiv 2509.09931 (Word) | 33 de 33 | 0 |
| Saída total dos 18 PDFs da avaliação (chars) | 159 166 | 158 961 |

Diferença de Markdown no corpus inteiro (23 PDFs): mudaram 7 arquivos, todas as mudanças listadas abaixo; os outros 16 saem byte a byte iguais.

| PDF | mudanças | todas corretas? |
|---|---|---|
| two-columns LaTeX | `des-en-vol-vi-men-to`, `res-pon-sa-bi-li-da-de`, `pas-sa-gem`, `segunda-feira` (antes `desen-vol…`, `res-pon-sa-bi-li-dade`, `passa-gem`, `segundafeira`) | sim (o `source.md` tem essas formas) |
| hard-tables LaTeX | `Indicador` e `Margem` sobem para a linha que abrem (págs. 1 e 2) | sim |
| hard-tables Chrome | `Indicador`, `Margem` idem; tabela de etapas: a linha do meio da descrição da etapa 1 sobe para junto de `Coordenação 15` | sim, ver 3 |
| arXiv 2502.12447 (LaTeX) | 5 URLs com hífen no fim da linha (`…-embraced-faster-…`, antes `embracedfaster`); `computer-based` | sim |
| arXiv 2509.09931 (Word) | 33 hífens tipográficos desfeitos (`classification`, `submissions`, `Gerhard`, `Singapore`…); `CNN-GRU` (2×), `squeeze-and-excite`, `MOE-T2EP20221-0014` mantidos | sim |
| arXiv 2509.23299 (LaTeX) | `state-of-the-art`, `fine-grained`, `self-critic`, `Woon-Seng`, URL do GitHub colada; `ad-Table` (antes `adTable`) | sim, exceto `ad-Table` (as duas formas erradas; causa: ordem de leitura, `ad-`/`vantage` com uma tabela no meio) |
| USGS (InDesign) | 9 URLs coladas (`https://rconnect.usgs.gov/crnmap/CRNmap.html`, `https://doi.org/10.1175/BAMS-D-23-0236.1`…), 2 hífens de URL mantidos (`streamflow-information`, `systems-division`) | sim |

## 1. URL partida no fim da linha

**Observado.** USGS p. 2: `https://rconnect.usgs.` / `gov/crnmap/CRNmap.html`, `https://` / `dashboard.waterdata.usgs.gov/`, `https://doi.org/10.1175/` / `BAMS-D-23-0236.1.`; arXiv 2509.23299: `https://github.com/` / `Hello3orld/MeanFlowSE.`. Nenhum desses quebra tem hífen; a junção de linhas punha espaço.

**Regra** (`hyphen::url_continues`, chamada por `markdown::line_join` só quando a linha não termina em hífen): a última palavra começa com `http://`, `https://`, `ftp://` ou `www.` (depois de `(`, `[`, `<`, aspas) e não termina em `,` `;` `:` `)` `]` `>` (a não ser `://`); a primeira palavra da linha seguinte, sem pontuação final, ainda contém um caractere de URL (`/ . - _ ? = # % & ~`). Depois de um `.` final (que pode fechar a frase), a próxima palavra precisa começar com minúscula ou dígito. O critério é a palavra *seguinte* ter cara de pedaço de URL, não ela começar com minúscula: `BAMS-D-23-0236.1` começa com maiúscula e é continuação, `Accessed:`, `The`, `Fig.` não são.

**Falsas junções:** 0 no corpus (todas as 11 junções novas são URLs reais). Não visto, mas possível: URL que termina em `/` seguida de uma palavra com ponto interno (`e.g.`).

## 2. Hífens não desfeitos (Word) e compostos ingleses

**Causa no arXiv 2509.09931.** Não era falta de U+0002 nem de idioma: a regra 2.c do achado 009 (`OwnObject`/`InsideRun`, medida só no LibreOffice sem marcação) decidiu ao contrário. O Word escreve **todo hífen real como um objeto de texto próprio** (`"CNN"` `"\u{2}"`, `"squeeze"` `"-"` `"and"`) e o hífen tipográfico **dentro** do objeto da palavra (`"classifi\u{2}"`, `"submis\u{2}"`). O LibreOffice sem marcação faz o oposto. Como o documento tinha 4 hífens de fim de linha em objeto próprio, `separates_hyphen_objects` ligou e os 33 hífens tipográficos foram mantidos como `InsideRun`.

**Medida:** hífens no meio da linha entre duas letras, por documento (objeto próprio / dentro do objeto da letra):

| PDF | próprio | no run |
|---|---:|---:|
| arXiv 2509.09931 (Word) | 35 | 0 |
| two-columns LibreOffice, LibreOffice marcado | 0 | 36 |
| two-columns LaTeX | 0 | 37 |
| two-columns Typst, Chrome | 40 | 0 |
| arXiv 2502.12447, 2509.23299 (LaTeX); USGS (InDesign) | 0 | 114 / 120 / 34 |
| hard-tables (todos) | 0 | 0–1 |

Bimodal, sem caso intermediário. Typst e Chrome têm hífens próprios por outro motivo (span de ActualText; um objeto por fragmento) e são decididos antes, pelas marcas (regras 1 e 2.a/2.b).

**Regra 2.c nova:** quando os hífens do meio da linha são objetos próprios (`midline_own ≥ 3` e `≥ 4 × midline_in_run`), um hífen de fim de linha em objeto próprio é real (`ObjectLikeRealHyphens`, manter) e um dentro do run, havendo os dois tipos no documento, é tipográfico (`RunUnlikeRealHyphens`, juntar). Senão, a regra do LibreOffice continua como estava. É uma convenção de produtor inferida de **um** documento Word; o limiar de 3 e a razão 4× só impedem que um hífen solto afastado por kerning vire a regra.

**Pistas lexicais novas** (depois de `SeenJoined`/`SeenHyphenated`, só alcançadas por LaTeX, InDesign e produtores desconhecidos):

| Regra | Decisão | Motivo e evidência |
|---|---|---|
| `UrlLike`: o fragmento anterior é URL (`://`, `www.`, ou `/` e `.`) | manter | URLs são quebradas depois dos próprios hífens (arXiv 2502.12447: 5/5) |
| `HyphenInFragment`: um dos fragmentos já tem hífen | manter | o TeX nunca hifeniza uma palavra com hífen explícito (`state-of-the-`/`art`; two-columns LaTeX: 3/3; USGS 2/2) |
| `CapitalAfter`: minúscula antes, maiúscula depois | manter | `Woon-Seng`, `Centro-Oeste`; `La-TeX` só é unido se `latex` aparecer no documento |
| `PtWeekday`: `segunda`…`sexta` + `feira` | manter | LaTeX two-columns |
| `EnSuffix` (inglês): o 2º fragmento é sufixo (`tion`, `ing`, `ity`…) | juntar | protege das duas regras seguintes |
| `EnCompoundHead` (inglês, 1º fragmento ≥ 3 letras): `a-…` aparece como composto no documento | manter | `self-critic` com `self-supervised` |
| `EnCompoundTail` (inglês): o 2º fragmento é `based`, `driven`, `oriented`, `specific`, `aware`, `grained`, `related`, `level`, `scale`, `agnostic` | manter | `computer-based`, `fine-grained`. Fora de propósito: `wise`, `free`, `wide`, `time`, `like` (comuns em compostos fechados) |

Rejeitada: "os dois fragmentos são palavras do documento → manter" — manteria `per-form`, `under-standing`, `some-times`.

**Idioma.** `RawDoc::language()` lê o `/Lang` do catálogo (`FPDFCatalog_GetLanguage`): `pt-BR` nos 19 gerados, `en`/`en-US` em 3 dos 4 de terceiros (o 2509.23299 não tem; a contagem de palavras comuns diz inglês). `pt*` → pistas portuguesas, `en*` → inglesas, outro idioma → nenhuma, ausente → contagem de palavras (a de antes). Encanamento: campo `markdown::Options::lang`, preenchido em `convert.rs` e `info.rs`. O `Lang` dos spans (`Span Lang="en-US"` no Word) não é lido.

**Resultado no two-columns contra o `source.md`** (teste `hyphen::corpus`): LaTeX 5 → 1 erro (resta `ex-presidente`: `ex-` também é sílaba, `ex-ten-so`); os demais produtores continuam em 0. Limite do teste apertado para 1 (3 sem as pistas portuguesas).

**Falhas conhecidas:** `mel-spectrograms` (2509.23299) ainda é unido (`mel` só aparece como 2º elemento, `log-mel`); `Glow-wavegan` → `Glowwavegan` (título de referência em minúsculas); `ad-Table` (ordem de leitura).

## 3. Tabela de layout e rótulo mesclado

**Observado.** O rótulo de uma célula mesclada verticalmente é centralizado entre as linhas que cobre, então vira uma linha física própria meia linha abaixo da primeira: LaTeX `Margem` 0,60 em abaixo de `21,0`, `Indicador` 0,60 em; Chrome `Margem` 0,75 em, `Indicador` 0,88 em. O bloco de layout ordena por y e punha o rótulo depois dos valores (Chrome: `21,0…` / `Margem` / `18,4…`). No LaTeX o `longtable` corta a tabela entre as duas linhas da margem: a página 1 termina em `21,0…` / `Margem`, a página 2 repete o cabeçalho e tem `18,4…`. LibreOffice e Typst põem o rótulo na linha de base da primeira linha e não têm o problema.

**Regra** (`table::attach_merged_labels`, só para corpo `Layout`): uma linha física cujas palavras estão todas à esquerda de todas as palavras da linha de cima, no máximo `MERGED_LABEL_STEP` = 0,95 em abaixo dela, e cuja linha de baixo (se houver) também deixa livre a faixa x do rótulo, entra no começo da linha de cima. Passos entre linhas e entre linhas de uma célula são ≥ 1,15 em (LibreOffice), então um rótulo a uma linha inteira de distância fica onde está. Resultado: `Margem  21,0 23,9 20,5 27,8` / `18,4 …` nos dois produtores, e `Indicador  1º semestre  2º semestre`.

Efeito colateral visto (Chrome, tabela de etapas): a linha do meio de uma descrição de 3 linhas, com `Coordenação 15` centralizado meia linha acima, sobe para a linha deste; a leitura melhora (`1 incluindo … e  Coordenação 15` / `correspondências …  de arquivo dias`). Também no arXiv 2509.23299 (Tabela 2): `System Type` sobe para a linha `With Reverb …` do cabeçalho de dois níveis.

**Não resolvido: a quebra de página.** No LaTeX, `18,4 19,2 17,9 22,1` continua na página 2, sem rótulo e longe de `21,0`; a pergunta `ht-margem-liquida` segue "partida" só nesse produtor. Resolver pede juntar a continuação (cabeçalho repetido no topo da página seguinte) ao bloco da página anterior na emissão (`markdown.rs`), o que move linhas para antes do marcador `<!-- page: 2 -->`: decisão de formato, fora do escopo desta tarefa.

## Testes

- `src/layout/hyphen.rs`: testes unitários da convenção do Word, das pistas independentes de idioma, das inglesas e de `url_continues` (casos positivos e negativos); `hyphen::corpus` com limite LaTeX 1.
- `src/layout/table.rs`: `merged_labels_join_the_first_row_they_span` (Chrome, LaTeX, linha inteira abaixo, linha de baixo com primeira célula).
- `tests/line_joins.rs` (novo): URLs coladas no USGS e no arXiv 2502.12447, hífens do Word no 2509.09931, compostos LaTeX no 2509.23299. Pula sem PDFium.
- `tests/tables.rs`: em todo produtor do hard-tables, `Margem` está numa linha com `21,0`.
