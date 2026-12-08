# Achado 051: corpus de terceiros ampliado (10 PDFs) para achar onde o pdftotext ganha do pdfsift

## Estado

- **Feito:** 10 PDFs públicos entram em `tests/corpus/third-party/` (de 12 para 22), todos pequenos (0,14 a 2,2 MB) e com licença registrada no `MANIFEST.toml` e em `THIRD_PARTY_LICENSES`. Cobrem tabelas sem tags, tabelas com tags, texto jurídico, manual Word com tabelas chave-valor, prosa longa com notas de rodapé, rodapé com DOI em toda página, newsletter em colunas, scan com camada OCR (inglês e espanhol).
- **Feito:** 28 tarefas novas em `evals/agents/tasks.json` (de 29 para 57; `verify_gold.py`: 0 problemas), 6 arquivos de verificação novos em `evals/third_party/` (rodam em `evals/third_party.py`), 20 snapshots novos (os 12 anteriores não mudaram). `cargo test` passa.
- **Não feito:** dois itens do pedido não foram encontrados: um **artigo científico em duas colunas feito no Word, fora do arXiv** (o `arxiv/2509.09931v1.pdf` já cobre o caso; o Zenodo bloqueia `curl` com 403 e o único registro baixado por outro caminho tinha 7 MB e uma página só) e um **datasheet** de uma ou duas páginas (o certificado NIST SRM deu 403, e não contornei). O manual NOAA KLM (Word, 79 páginas) cobre a parte de tabelas chave-valor densas.
- **Não verificado:** os números do pdfsift abaixo vêm de uma única execução do binário `release` deste ramo (HEAD `c8836ff`, que já inclui a correção do achado 050). Presença de texto não é ordem nem estrutura: a coluna "pdftotext" mede só se a evidência aparece.

Data: 2026-12-07. Ferramentas: `pdfsift` deste ramo, `pdftotext` (Xpdf 4.00), `pdfinfo`, `evals/third_party.py`, `evals/agents/verify_gold.py`.

## 1. Os arquivos

Todos baixados do publicador original, salvos sem abrir nem executar nada, redistribuídos sem modificação. "PD" = obra do governo dos EUA (17 U.S.C. 105).

| Arquivo | Origem | Licença | Páginas / MB | Produtor | O que exercita |
|---|---|---|---|---|---|
| `census/acsbr-023.pdf` | `www2.census.gov/library/publications/2024/demo/acsbr-023.pdf` | PD | 9 / 1,3 | InDesign 19.4, **com tags** | Tabela 1 (52 estados × 13 colunas, pontilhado) com tags, legenda longa na primeira linha do cabeçalho |
| `gpo/econi-2025-01.pdf` | `govinfo.gov/content/pkg/ECONI-2025-01/pdf/ECONI-2025-01.pdf` | PD | 40 / 0,9 | InDesign 20.1, **sem tags** | gráficos alternados com tabelas largas, cabeçalhos de 2 a 3 níveis, 8 a 14 colunas numéricas |
| `govinfo/PLAW-118publ5.pdf` | `govinfo.gov/content/pkg/PLAW-118publ5/pdf/PLAW-118publ5.pdf` | PD | 41 / 0,3 | GPO / Distiller 23, sem tags | DIVISION/TITLE/SEC., subseções (a)/(1)/(A) aninhadas, coluna de notas laterais, cabeçalho corrido |
| `noaa/klm-users-guide-sec3.pdf` | `ncei.noaa.gov/pub/data/cdo/documentation/podguides/N-15 thru N-19/pdf/2.0 Section 3.0 …pdf` | PD | 79 / 2,2 | PDFMaker para **Word**, com tags | tabelas chave-valor de 2 colunas, tabelas pequenas com legenda, títulos numerados (3.1.2…) |
| `noaa/noaa-n-booklet.pdf` | `cpc.ncep.noaa.gov/products/stratosphere/strat_a_f/NOAA-N.pdf` | PD | 40 / 1,5 | PageMaker 6.5, sem tags | caixas laterais chave-valor (NOAA-N CHARACTERISTICS), texto hifenizado, rótulo `NOAA-N/n` no pé |
| `fed/feds-2024036.pdf` | `federalreserve.gov/econres/feds/files/2024036pap.pdf` | PD (autores são funcionários do Board) | 37 / 0,6 | LaTeX + pdfTeX, sem tags | prosa longa de uma coluna, 29 notas de rodapé no pé da página, seções numeradas, referências |
| `plos/journal.pone.0250887.pdf` | `journals.plos.org/plosone/article/file?type=printable&id=10.1371/journal.pone.0250887` | **CC BY 4.0** | 11 / 0,5 | Arbortext + PDFlib, sem tags | rodapé `PLOS ONE \| https://doi.org/… May 13, 2021 n / 11` e cabeçalho corrido em toda página, texto da licença na página 1, tabelas |
| `nasa/tn-d-4349.pdf` | `ntrs.nasa.gov/api/citations/19680008785/downloads/19680008785.pdf` | PD | 28 / 1,5 | digitalização AFRL, **scan com OCR** | 1968, datilografado, camada OCR com erros (`Resewch`, `CZeveZmd`, `lNTRODUCTlON`), equações e circuitos |
| `usgs/fs107-01-spanish-ocr.pdf` | `pubs.usgs.gov/fs/2001/0107/report.pdf` | PD (USGS) | 2 / 1,4 | SAFER Create (scan de 2010, JPEG 2000 a 400 ppi) | **espanhol** com OCR **sem acentos** (`Introduccion`, `Mahana`, `talenlo`) |
| `nps/ccrp-newsletter-2025-01.pdf` | `home.nps.gov/orgs/ccrp/upload/2025-01-CCRP-Newsletter.pdf` | PD (fotos creditadas "NPS Image") | 2 / 1,7 | InDesign 20.0, com tags | newsletter: faixa de 4 palavras, letra capitular, barra lateral, legenda, citação destacada |

Descartados na seleção: `usgs/fs20223003_Spanish.pdf` (mapas base da Esri nas capturas de tela, crédito de terceiro dentro de um documento PD); o boletim da UNAM no Zenodo (7 MB, uma página de 612 × 879 pt); `acsbr-022` (14 páginas, mesma família do `acsbr-023`). O CFR de 225 páginas e o `CDOC-110hdoc50` (4 MB) foram baixados e apagados antes de entrar: grandes demais.

Nenhum dos 10 contém "courtesy", "copyright", "©" nem "permission" no texto (`pdftotext | grep`). **A licença das figuras não foi auditada uma a uma**; o `NOAA-N` e o `KLM` trazem diagramas de instrumentos de contratados (Lockheed Martin, ITT) sem crédito explícito. Tratei como obra do governo porque o documento é do NOAA/NASA.

## 2. Primeira comparação: pdfsift contra pdftotext (3 modos do `evals/third_party.py`)

Colunas: pdfsift / pdftotext / pdftotext -layout. Linhas = linhas de tabela com as células na ordem. Caracteres = tamanho da saída.

| Documento | Títulos achados | Linhas de tabela | Rodapé/cabeçalho deixado | Caracteres |
|---|---|---|---|---|
| `census-acsbr-023` | 1/1 / 1/1 / 0/1 | 2/2 / **0/2** / 2/2 | n/a | 47.877 / 33.230 / 56.179 |
| `gpo-econi-2025-01` | n/a | 3/3 / **0/3** / 3/3 | n/a | 382.103 / 211.470 / 502.658 |
| `noaa-klm-users-guide-sec3` | n/a | 5/5 / **0/5** / 5/5 | n/a | 140.141 / 136.583 / 158.466 |
| `plos-journal-pone-0250887` | 6/6 / 5/6 / 5/6 | 2/2 / 0/2 / 0/2 | **0 / 11 / 11** | 42.529 / 41.574 / 55.350 |
| `fed-feds-2024036` | 5/5 / 5/5 / 5/5 | n/a | 0 / 0 / 0 | 108.299 / 98.979 / 117.682 |
| `govinfo-plaw-118publ5` | 3/3 / 3/3 / 3/3 | n/a (1 parágrafo: 1/1 / 1/1 / 0/1) | 0 / 0 / 0 | 112.235 / 117.457 / 240.822 |

Todas as 28 evidências das tarefas aparecem no texto do pdfsift, exceto uma (ver 3.1): o pdfsift entrega o conteúdo, o problema está na forma.

## 3. Observações (fato observado, depois consequência)

### 3.1 O rodapé com conteúdo único some (`plos-footer-page6`): 0 de 11 no pdfsift, 11 de 11 no pdftotext

**Observado:** o rodapé do PLOS ONE (`PLOS ONE | https://doi.org/10.1371/journal.pone.0250887  May 13, 2021  6 / 11`) é removido de todas as 11 páginas como rodapé corrido, e junto vai o contador `n / 11`. A tarefa nova `plos-footer-page6` ("o que diz o contador no pé da página 6?", ouro `6 / 11`) é a única das 28 em que a evidência não está na saída do pdfsift. É a mesma classe do DOI do Zenodo (`arbor-footnote-doi`, achado 050, seção 4). Aqui o DOI também aparece na página 1 como citação, então a perda de informação é só o contador de páginas e a data; no Zenodo o DOI estava só no rodapé.

**Consequência:** o corpus agora tem um segundo caso para a regra "manter a primeira ocorrência de um rodapé corrido com conteúdo único" (proposta do achado 050). Não mexi em `src/layout/`.

### 3.2 Tabela com tags: a legenda de largura total continua repetida (ACS Table 1)

**Observado:** na `snapshots/third-party/census/acsbr-023.md` há uma linha de 3.849 caracteres: a legenda de Table 1 (≈ 296 caracteres) repetida nas 13 colunas da primeira linha do cabeçalho. O achado 050 elevou linhas de largura total, mas aqui a linha ficou na grade (a Table 1 tem 3 linhas de cabeçalho; a das legendas é a primeira). Ver `lift_full_width`: a condição "fica sempre ao menos uma linha de cabeçalho e uma de corpo" não explica sozinha, porque restam duas linhas de cabeçalho depois dela. **Hipótese não verificada:** as 13 cópias não têm exatamente as mesmas caixas de palavras.

**Consequência:** caso reproduzível em um PDF de 1,3 MB (o Census p60-279 tem 62 páginas). Vale um teste unitário a partir daqui.

### 3.3 Manual Word com tags: rótulos de grupo viram `#` e se separam das linhas (KLM, página 4)

**Observado:** em `noaa/klm-users-guide-sec3.pdf` página 3 a 4, os rótulos de grupo da tabela chave-valor (`Calibration Accuracy`, `Power`, `Radiated EMI`, `Commands`, `A/D Conversion`, `Uncompensated Momentum`, `Data Sample Pulse from MIRP`, `Electronic Calibration`) saem como `# título` (H1) soltos, e as linhas `| Duration | 1.0 microsecond |`, `| Rate | 39.936 kpps |`, `| Amplitude | 5.0V |` ficam sem o rótulo do grupo, ao lado de `| Duration | 0.5 to 2.0 seconds |` do grupo Commands. A pergunta `klm-mirp-rate` tem resposta no texto, mas quem lê só a tabela não sabe a que `Rate` se refere. Os títulos reais ("3.1 ADVANCED VERY HIGH RESOLUTION RADIOMETER/3", "3.1.1 INSTRUMENT OPERATION") saem como parágrafos em negrito (`**3.0**`), sem `#`. Total de `#` no arquivo: 18 em 79 páginas, a maioria rótulos de tabela e legendas de figura.

**Consequência:** com tags, o título tem tag `P` ou `Span` (não `H1`), e o rótulo de grupo tem tag de título. O pdfsift confia nas tags. Caso para o achado de classificação: com tags, mas sem `H*`, ou com `H*` dentro de tabela, voltar à tipografia.

### 3.4 Caixa lateral chave-valor misturada com o parágrafo vizinho (NOAA-N, página 6)

**Observado:** "NOAA-N CHARACTERISTICS" (Main body, Solar array, Weight, Lifetime, Load Power Requirements) é uma caixa estreita ao lado de um parágrafo. Na saída (`noaa-n-booklet.md` linhas 96 a 135) o texto do parágrafo é partido em três pedaços entre os rótulos ("- (2) measurement of proton and / electron flux at orbit altitude; (3) …") e `Load Power Requirements` perde o espaço (`**Requirements**` em negrito, separado de `Load Power`). O `pdftotext` sem `-layout` também intercala (`ozone, aerosol distribution, sea Main body: 4.19 m …`). As duas respostas (`1419.8 kg`, `750 W`) estão no texto. O rótulo `NOAA-N/n` do pé da página não foi reconhecido como rodapé: 21 ocorrências na saída (e `Suitland,NOAA-N/1Maryland` colado na capa).

**Consequência:** barra lateral estreita (< 10 em) é rejeitada como coluna por `MIN_COLUMN_WIDTH`, como já documentava a skill (`sidebars narrower than 10 em`). O corpus agora tem um exemplo real.

### 3.5 Notas de rodapé: a chamada e a definição ficam em páginas diferentes (FEDS p. 5 a 6)

**Observado:** o parágrafo da página 5 continua na página 6, e a nota 6 mora no pé da página 6. O pdfsift cola o parágrafo e o deixa na página 5 (a chamada `[^6]` está na página 5, a definição na 6). `tests/footnotes.rs` exigia chamada e definição na mesma página; abri uma exceção com comentário para `feds-2024036.pdf`. Total: 31 chamadas e 29 definições (2 chamadas sem definição na mesma página, uma delas a `[^6]`).

**Consequência:** a regra "a definição está na página da chamada" é falsa para parágrafos que atravessam a página. Alternativa: aceitar a definição na página seguinte quando o parágrafo da chamada atravessa a página.

### 3.6 Tabelas sem tags: o pdfsift acerta onde o pdftotext sem `-layout` erra, a um custo de tamanho

**Observado:** no `econi-2025-01` e no KLM, 3/3 e 5/5 linhas saem em uma linha `|` (o `pdftotext` simples: 0/3 e 0/5; com `-layout`: 3/3 e 5/5). Mas o `econi` sai com 382.103 caracteres contra 211.470 (1,8×): são 331 linhas de tabela mais 73 títulos (a maioria `######` de título de gráfico), e os cabeçalhos de 2 a 3 níveis viram linhas com células repetidas. `foot notes` detectadas: 107 chamadas e 86 definições em 40 páginas, quase todas **provavelmente falsas** (marcas de nota de tabela como `p`, `r`, `1`, `2`); a contagem foi fixada em `tests/footnotes.rs` como comportamento atual, não como correto.

**Consequência:** esta é a melhor candidata a medir "tokens por pergunta" em tabela sem tags: o ganho de estrutura custa quase o dobro de caracteres.

### 3.7 Letra capitular desloca uma letra (NPS)

**Observado:** `nps-newsletter`, artigo "NEW CLIMATE CHANGE QUICK GUIDE…": a letra capitular `I` de "In recent decades" sai como `n recent decades, … have shown I renewed interest` (a letra vai para o meio da frase). O `pdftotext` sem `-layout` escreve `I n recent decades` (a letra no lugar certo, com espaço sobrando). A tarefa `nps-community-email` pega outro defeito: `climate_change@ nps.gov` (espaço depois do `@`, quebra de linha dentro do e-mail); o ouro usa regex tolerante, mas um agente que copiar o e-mail da saída do pdfsift errará se não notar.

**Consequência:** letra capitular é caso para o agrupamento de linhas (glifo maior, baseline mais baixa, 2 linhas de altura) e para a junção de URLs/e-mails quebrados.

### 3.8 OCR: o aviso aparece, os títulos vêm com níveis arbitrários

**Observado:** os dois scans disparam o aviso `pages 1-28 are scans: their text comes from an OCR layer…` (NASA) e a nota por página (USGS). No NASA, a saída tem títulos de `#` a `######` na mesma página (`## OPERATIONAL AMPLIFIERS…`, `###### NATIONAL AERONAUTICS…`, `# lo4F`, `##### l1llll11 111I1111l Ill II II I111 I1 I I I II`): o OCR transforma ruído de bordas e carimbos em "títulos". No USGS em espanhol, os 7 títulos (`Ciencia para Hoy y Mahana`, `Oficinas del USGS`, `Enfoque Cientifico`…) saem certos, porque a página é limpa. Todas as 6 tarefas dos dois scans têm a evidência no texto.

**Consequência:** títulos de OCR precisam de um filtro de "texto plausível" (proporção de letras, tamanho). Não medi quantos dos 15 títulos do NASA são falsos.

## 4. Tarefas novas (28)

Mistura de busca (prosa), célula de tabela, item de lista aninhado, página de título, nota de rodapé, par chave-valor e furniture. `long` = documento com 16 páginas ou mais.

| Documento | Tarefas | Estruturas |
|---|---|---|
| `acsbr-023` | `acs23-wy-income` (72,415), `acs23-al-gini` (0.477), `acs23-sf-metro` (127,792) | célula de tabela × 2, prosa |
| `econi-2025-01` | `econi-unemp-black-2020` (11.4), `econi-newconstr-2023` (2,023.7), `econi-gdp-q4-2024` (2.3) | célula × 2 (tabela sem tags), prosa |
| `PLAW-118publ5` | `plaw-debt-limit-end` (January 1, 2025), `plaw-snap-fy2024-age` (53), `plaw-sec401-page` (40) | subseção aninhada, item (ii)(II), página do título |
| `klm-users-guide-sec3` | `klm-mirp-rate` (39.936 kpps), `klm-roll-momentum` (38 in-oz-sec), `klm-albedo-counts` (501-1023) | chave-valor × 2, célula |
| `noaa-n-booklet` | `noaan-weight-liftoff` (1419.8), `noaan-load-power-80` (750 W) | caixa lateral |
| `feds-2024036` | `feds-fn3-binder` (35), `feds-fn7-easterly` (lower income), `feds-heading-conclusion` (p. 25) | nota de rodapé × 2, página do título |
| `journal.pone.0250887` | `plos-table-mandates` (61.4%), `plos-heading-limitations` (p. 7), `plos-footer-page6` (6 / 11) | célula, título, **rodapé** |
| `tn-d-4349` | `nasa-risetime` (10), `nasa-heading-concluding` (p. 27), `nasa-heading-slewing` (p. 12) | OCR, títulos |
| `fs107-01-spanish-ocr` | `usgs107-offices` (400), `usgs107-founded` (1879), `usgs107-enfoque-page` (p. 2) | OCR em espanhol |
| `ccrp-newsletter-2025-01` | `nps-community-email`, `nps-park-page` (Rock Creek Park) | URL/e-mail quebrado, barra lateral |

Cada resposta foi conferida na camada de texto (`pdftotext`) e na saída do pdfsift; as páginas de evidência passam em `verify_gold.py`. Pergunta e gold ficam em inglês (espanhol nas do USGS), como as existentes. **Não rodei agentes** nessas tarefas.

## 5. Mudanças fora do corpus

- `tests/footnotes.rs`: contagens fixadas para `acsbr-023` (8, 8), `feds-2024036` (31, 29), `econi-2025-01` (107, 86), `noaa-n-booklet` (1, 1), e exceção de "mesma página" para o FEDS. Esse teste percorre `tests/corpus` inteiro; qualquer PDF novo que tenha chamada de nota exige uma linha ali.
- Outros testes que percorrem o corpus e precisaram de exceção documentada: `tests/info.rs` e `tests/scanned_pages.rs` (os dois scans OCR são scans de verdade; o KLM tem as páginas 67 e 70 como diagramas raster de página inteira, só com o rodapé, que saem como `has no text`) e `tests/markdown_output.rs` (a camada OCR do NASA traz dois U+00AD literais em um rótulo de figura, que o invariante "nenhum hífen suave na saída" rejeitava). Isso é um dado: o OCR pode trazer U+00AD que o pdfsift repassa.
- `evals/agents/README.md`: contagem de tarefas 29 para 57.
- Sem mudanças em `src/`.

## 6. Próximos passos

1. Rodar o experimento de agentes (achado 048) nas 57 tarefas: as 28 novas foram escritas para achar onde o `pdftotext` ganha (rodapé único, título de manual Word, caixa lateral, letra capitular).
2. Decidir sobre os 3 defeitos concretos: legenda repetida no ACS (3.2), títulos de grupo de tabela e `H*` ausente no Word (3.3), furniture com conteúdo único (3.1).
3. Procurar de novo: artigo em duas colunas feito no Word e um datasheet de verdade (por exemplo, Wikimedia Commons ou CC BY do Zenodo baixado pelo navegador).
