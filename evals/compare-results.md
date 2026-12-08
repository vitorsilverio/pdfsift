# pdfsift vs pdftotext: comparação determinística por tarefa

Gerado por `evals/compare.py` (29 tarefas de `evals/agents/tasks.json`). Sem LLM. `grep` simulado com o formato do GNU grep (`-i -n`, e `-C2`); custo = caracteres devolvidos; "acerto" = o gabarito (ou o título, nas tarefas de número de página) está dentro das linhas devolvidas, no mesmo bloco contíguo da palavra-chave. Custo da tarefa = menor custo entre as palavras-chave que acertam.

## Agregado

| Medida | pdfsift | pdftotext | pdftotext -layout |
|---|---:|---:|---:|
| Recall (gabarito no texto) | 28/29 | 29/29 | 28/29 |
| Acerto `grep -n` (gabarito nas linhas) | 18/29 | 13/29 | 17/29 |
| Acerto `grep -n -C2` | 20/29 | 20/29 | 20/29 |
| Custo `grep -n`: mediana (só acertos) | 919 | 2264 | 1016 |
| Custo `grep -n`: média (só acertos) | 2386 | 6959 | 1527 |
| Custo `grep -n -C2`: mediana (só acertos) | 958 | 5767 | 2136 |
| Custo `grep -n -C2`: média (só acertos) | 4840 | 14282 | 5231 |
| Custo `grep -n`: soma nas 10 tarefas em que os três acertam | 29 208 | 40 768 | 18 212 |
| Custo `grep -n -C2`: soma nas 15 tarefas em que os três acertam | 68 397 | 213 961 | 66 966 |
| Tamanho total da saída: mediana (caracteres) | 34 821 | 34 220 | 35 482 |
| Tamanho total, soma dos 15 PDFs distintos | 678 077 | 612 740 | 895 980 |
| Linha: média (das médias por PDF, caracteres) | 151 | 129 | 89 |
| Linha: maior (máximo entre PDFs) | 5 007 | 4 818 | 246 |

## Por tarefa

Custos em caracteres; `X` = o gabarito não aparece nas linhas devolvidas (nenhuma palavra-chave acerta). R = recall (gabarito no texto, sem contar quebras de linha).

| Tarefa | Palavras-chave | R (ps/pt/pl) | grep -n ps | pt | pl | -C2 ps | pt | pl | Tam. ps | pt | pl |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| census-a4a-p90-2015 | 4a, 2015, 90th | S/S/S | 6 966 | 3 249 | 3 953 | 19 551 | 5 590 | 15 911 | 344 122 | 274 444 | 467 349 |
| census-a4b-gini-1996 | 4b, 1996, Dispersion | S/S/S | 1 958 | X | 2 266 | 9 824 | X | 9 237 | 344 122 | 274 444 | 467 349 |
| census-heading-income-inequality | INCOME INEQUALITY | S/S/S | 14 337 | 10 055 | 3 134 | 26 168 | 19 044 | 12 903 | 344 122 | 274 444 | 467 349 |
| census-nativity-second | naturalized, Native-born | S/S/S | 1 941 | 2 189 | 1 200 | 5 664 | 5 801 | 4 786 | 344 122 | 274 444 | 467 349 |
| census-endnote-native | endnotes, native-born, householders | S/S/S | 2 140 | 2 264 | 5 768 | 5 664 | 6 808 | 16 134 | 344 122 | 274 444 | 467 349 |
| arbor-dypsis-decaryi | Dypsis, Tabela, Florestal | S/S/S | 122 | 27 587 | X | 576 | 56 393 | 353 | 57 393 | 73 015 | 81 139 |
| arbor-dracaena-freq | Dracaena, Tabela, Florestal | S/S/S | 51 | X | 67 | 290 | X | 287 | 57 393 | 73 015 | 81 139 |
| arbor-roystonea | Roystonea, Tabela, Florestal | S/S/S | 65 | X | 67 | 201 | 56 393 | 218 | 57 393 | 73 015 | 81 139 |
| arbor-heading-conclusoes | CONCLUS | S/S/S | 96 | 17 993 | 2 635 | 1 190 | 49 583 | 10 283 | 57 393 | 73 015 | 81 139 |
| arbor-footnote-doi | zenodo, TCC | N/S/S | X | 18 584 | 1 748 | X | 49 262 | 11 381 | 57 393 | 73 015 | 81 139 |
| elec-barrier-6 | Barriers | S/S/S | X | 3 528 | X | X | 6 553 | X | 27 623 | 28 990 | 32 599 |
| elec-objective-3 | Objectives | S/S/S | X | X | X | X | 8 940 | X | 27 623 | 28 990 | 32 599 |
| elec-heading-barriers | 2.2 | S/S/S | 33 | 279 | 31 | 107 | 2 081 | 245 | 27 623 | 28 990 | 32 599 |
| manut-heading-33 | aplicada, estrutural | S/S/S | 1 902 | 1 838 | 316 | 4 118 | 5 734 | 1 281 | 34 821 | 34 220 | 35 482 |
| fw9-cert-item-3 | Certification | S/S/S | X | X | X | X | X | X | 38 577 | 37 773 | 53 656 |
| f1040es-3rd-payment | 3rd, 1040-ES, Form | S/S/S | 105 | X | 123 | 400 | 284 | 516 | 67 238 | 59 660 | 82 406 |
| f1040es-std-deduction | 65, 1040-ES, ES | S/S/S | 1 716 | 1 701 | 1 016 | 2 823 | 3 502 | 2 992 | 67 238 | 59 660 | 82 406 |
| slides-en-94pct | 94% | S/S/S | X | X | X | 390 | 369 | 219 | 2 976 | 2 656 | 3 893 |
| slides-es-apoyo-2 | Apoyo psicosocial | S/S/S | X | X | X | X | X | X | 5 990 | 5 563 | 5 833 |
| slides-es-centros | Centros comunitarios | S/S/S | 26 | 191 | 27 | 377 | 493 | 213 | 5 990 | 5 563 | 5 833 |
| arxiv-meanflowse-wer | MeanFlowSE | S/S/S | 7 508 | X | 3 400 | 10 960 | X | 11 454 | 23 683 | 22 635 | 31 914 |
| arxiv-dewey-third | prerequisite | S/S/S | X | X | X | X | 6 304 | X | 40 205 | 40 358 | 52 365 |
| arxiv-dcase-park | Device, Park | S/S/S | 3 842 | X | X | 6 620 | X | 5 298 | 11 241 | 10 897 | 18 841 |
| arxiv-dcase-constraint | constraint, MACs | S/S/S | 51 | 1 009 | 132 | 702 | 1 419 | 524 | 11 241 | 10 897 | 18 841 |
| usgs-criterion-3 | criteri, Climate Response Network | S/S/S | X | X | X | X | 631 | X | 8 353 | 8 163 | 11 283 |
| gen-ks-step-3 | Listas | S/S/S | X | X | X | X | X | X | 3 530 | 3 207 | 3 887 |
| gen-recife-july | Recife | S/S/S | 98 | X | 80 | 466 | 467 | 388 | 5 425 | 4 406 | 6 554 |
| gen-margem-s2-2024 | margem | S/S/S | X | X | X | 726 | X | X | 5 425 | 4 406 | 6 554 |
| gen-two-col-continuation | Ordem de leitura | S/S/N | X | X | X | X | X | X | 6 900 | 6 753 | 8 779 |

## Onde o pdftotext ganha

Critérios: (a) recall: só o pdftotext (qualquer variante) tem o gabarito no texto; (b) acerto no grep: só o pdftotext devolve o gabarito nas linhas; (c) custo: o pdfsift custa mais de 1.5x o menor custo do pdftotext (`-n` ou `-C2`) com os dois acertando. `Δ` = diferença em caracteres.

| Tarefa | Critério | pdfsift | melhor pdftotext | razão | Δ | Causa |
|---|---|---:|---:|---:|---:|---|
| census-a4a-p90-2015 | custo grep -n | 6 966 | 3 249 | 2.1x | 3 717 | figura em comentário HTML (linha única) + pontilhado |
| census-a4a-p90-2015 | custo grep -n -C2 | 19 551 | 5 590 | 3.5x | 13 961 | figura em comentário HTML (linha única) + pontilhado |
| census-heading-income-inequality | custo grep -n | 14 337 | 3 134 | 4.6x | 11 203 | linhas longas (parágrafo por linha) |
| census-heading-income-inequality | custo grep -n -C2 | 26 168 | 12 903 | 2.0x | 13 265 | linhas longas (parágrafo por linha) |
| census-nativity-second | custo grep -n | 1 941 | 1 200 | 1.6x | 741 | linhas longas (parágrafo por linha) |
| arbor-dypsis-decaryi | custo grep -n -C2 | 576 | 353 | 1.6x | 223 | sintaxe de tabela (diferença pequena) |
| arbor-footnote-doi | recall | ausente | presente | - | - | rodapé corrido removido (conteúdo perdido) |
| arbor-footnote-doi | acerto grep -n | X | 1 748 | - | - | rodapé corrido removido (conteúdo perdido) |
| arbor-footnote-doi | acerto grep -n -C2 | X | 11 381 | - | - | rodapé corrido removido (conteúdo perdido) |
| elec-barrier-6 | acerto grep -n | X | 3 528 | - | - | alcance do contexto: lista longe do título |
| elec-barrier-6 | acerto grep -n -C2 | X | 6 553 | - | - | alcance do contexto: lista longe do título |
| elec-objective-3 | acerto grep -n -C2 | X | 8 940 | - | - | alcance do contexto: lista longe do título |
| manut-heading-33 | custo grep -n | 1 902 | 316 | 6.0x | 1 586 | linhas longas (parágrafo por linha) |
| manut-heading-33 | custo grep -n -C2 | 4 118 | 1 281 | 3.2x | 2 837 | linhas longas (parágrafo por linha) |
| f1040es-std-deduction | custo grep -n | 1 716 | 1 016 | 1.7x | 700 | tabela com pontilhado (células vazias) |
| slides-en-94pct | custo grep -n -C2 | 390 | 219 | 1.8x | 171 | linhas longas (parágrafo por linha) |
| slides-es-centros | custo grep -n -C2 | 377 | 213 | 1.8x | 164 | linhas longas (parágrafo por linha) |
| arxiv-meanflowse-wer | custo grep -n | 7 508 | 3 400 | 2.2x | 4 108 | linhas longas (parágrafo por linha) |
| arxiv-dewey-third | acerto grep -n -C2 | X | 6 304 | - | - | alcance do contexto: lista longe do título |
| usgs-criterion-3 | acerto grep -n -C2 | X | 631 | - | - | alcance do contexto: lista longe do título |

Tarefas em que o pdftotext ganha em algum critério: 14/29.

### Causas ordenadas pelo excesso de custo (soma de Δ em `-n` e `-C2`; perdas de acerto não entram)

| Causa | Tarefas | Δ caracteres |
|---|---:|---:|
| linhas longas (parágrafo por linha) | 6 | 34 075 |
| figura em comentário HTML (linha única) + pontilhado | 1 | 17 678 |
| tabela com pontilhado (células vazias) | 1 | 700 |
| sintaxe de tabela (diferença pequena) | 1 | 223 |
| rodapé corrido removido (conteúdo perdido) | 1 | 0 |
| alcance do contexto: lista longe do título | 4 | 0 |

## Onde o pdfsift ganha

| Tarefa | Critério | pdfsift | melhor pdftotext | razão |
|---|---|---:|---:|---:|
| arbor-dypsis-decaryi | custo grep -n | 122 | 27 587 | 226.1x |
| arbor-heading-conclusoes | custo grep -n | 96 | 2 635 | 27.4x |
| arbor-heading-conclusoes | custo grep -n -C2 | 1 190 | 10 283 | 8.6x |
| elec-heading-barriers | custo grep -n -C2 | 107 | 245 | 2.3x |
| arxiv-dcase-park | acerto grep -n | 3 842 | X | - |
| arxiv-dcase-constraint | custo grep -n | 51 | 132 | 2.6x |
| gen-margem-s2-2024 | acerto grep -n -C2 | 726 | X | - |

7 ocorrências.

## Comprimento de linha por PDF (caracteres, linhas não vazias)

| PDF | pdfsift média / p95 / máx | pdftotext | pdftotext -layout |
|---|---|---|---|
| libreoffice.pdf | 76 / 229 / 509 | 57 / 229 / 509 | 68 / 97 / 99 |
| libreoffice.pdf | 62 / 247 / 408 | 79 / 272 / 408 | 53 / 95 / 109 |
| libreoffice.pdf | 236 / 538 / 1 290 | 191 / 410 / 879 | 64 / 74 / 80 |
| 2502.12447v3.pdf | 305 / 1166 / 1 677 | 231 / 918 / 1 667 | 135 / 178 / 185 |
| 2509.09931v1.pdf | 195 / 678 / 855 | 76 / 389 / 1 005 | 116 / 178 / 183 |
| 2509.23299v2.pdf | 175 / 579 / 1 145 | 112 / 487 / 1 140 | 115 / 165 / 169 |
| p60-279.pdf | 166 / 426 / 5 007 | 34 / 88 / 4 818 | 137 / 237 / 246 |
| material-didactico-16-diapositivas.pdf | 71 / 203 / 270 | 90 / 203 / 327 | 59 / 85 / 120 |
| training-of-trainers-slides.pdf | 73 / 183 / 305 | 101 / 180 / 354 | 61 / 106 / 110 |
| f1040es-2026.pdf | 97 / 355 / 728 | 103 / 360 / 724 | 99 / 149 / 173 |
| fw9-2024-03.pdf | 124 / 458 / 1 338 | 137 / 549 / 1 338 | 122 / 180 / 206 |
| fs20243057.pdf | 140 / 461 / 578 | 172 / 461 / 578 | 99 / 135 / 157 |
| 18749492-manutencao-estrategica.pdf | 237 / 865 / 2 014 | 231 / 853 / 1 707 | 68 / 80 / 93 |
| 18880565-arborizacao-florestal.pdf | 126 / 551 / 2 006 | 66 / 470 / 1 609 | 69 / 88 / 108 |
| 19543243-electricity-policy-nigeria.pdf | 189 / 713 / 2 380 | 255 / 1371 / 1 682 | 75 / 106 / 119 |

## Composição da saída por PDF

`vazias` = parcela das linhas que são vazias (cada uma gasta uma das duas linhas de contexto do `-C2`); `>500` = parcela dos caracteres em linhas com mais de 500 caracteres (uma linha de `grep` devolve a linha inteira). Só pdfsift: `fig` = caracteres em linhas `<!-- figure text`; `tab` = caracteres em linhas de tabela (`|`); `md` = caracteres de sintaxe Markdown (`|`, `**`, `#`, barras de escape, `- `).

| PDF | vazias ps/pt/pl | >500 ps/pt/pl | fig ps | tab ps | md ps | md/total |
|---|---|---|---:|---:|---:|---:|
| libreoffice.pdf | 29%/46%/25% | 9%/12%/0% | 0 | 2 073 | 254 | 4.7% |
| libreoffice.pdf | 36%/29%/32% | 0%/0%/0% | 0 | 255 | 67 | 1.9% |
| libreoffice.pdf | 45%/31%/6% | 34%/13%/0% | 0 | 0 | 14 | 0.2% |
| 2502.12447v3.pdf | 47%/19%/9% | 59%/56%/0% | 0 | 0 | 78 | 0.2% |
| 2509.09931v1.pdf | 45%/39%/13% | 48%/41%/0% | 799 | 725 | 178 | 1.6% |
| 2509.23299v2.pdf | 43%/38%/9% | 33%/32%/0% | 214 | 1 939 | 413 | 1.7% |
| p60-279.pdf | 23%/47%/19% | 22%/32%/0% | 5 843 | 88 341 | 10 164 | 3.0% |
| material-didactico-16-diapositivas.pdf | 33%/22%/34% | 0%/0%/0% | 0 | 0 | 130 | 2.2% |
| training-of-trainers-slides.pdf | 37%/26%/23% | 0%/0%/0% | 0 | 0 | 126 | 4.2% |
| f1040es-2026.pdf | 41%/32%/16% | 8%/6%/0% | 192 | 1 368 | 762 | 1.1% |
| fw9-2024-03.pdf | 43%/23%/11% | 29%/29%/0% | 0 | 547 | 202 | 0.5% |
| fs20243057.pdf | 46%/23%/10% | 20%/20%/0% | 123 | 0 | 47 | 0.6% |
| 18749492-manutencao-estrategica.pdf | 46%/37%/16% | 56%/52%/0% | 0 | 559 | 138 | 0.4% |
| 18880565-arborizacao-florestal.pdf | 36%/46%/26% | 46%/57%/0% | 183 | 5 873 | 716 | 1.2% |
| 19543243-electricity-policy-nigeria.pdf | 34%/19%/19% | 48%/61%/0% | 0 | 0 | 162 | 0.6% |

Sintaxe Markdown no total dos 15 PDFs: 13 451 de 678 077 caracteres (2.0%).

## Detalhe: custo por palavra-chave

- **census-a4a-p90-2015** (agulha `196,300`):
  - pdfsift -n: `4a` 2 519; `2015` 6 966*; `90th` 10 218
  - pdfsift -C2: `4a` 6 132; `2015` 19 551*; `90th` 19 984
  - pdftotext -n: `4a` 3 705; `2015` 3 249*; `90th` 4 678
  - pdftotext -C2: `4a` 7 773; `2015` 5 590*; `90th` 13 801
  - pdftotext -layout -n: `4a` 401; `2015` 3 953*; `90th` 4 136
  - pdftotext -layout -C2: `4a` 2 568; `2015` 15 911*; `90th` 13 517
- **census-a4b-gini-1996** (agulha `0.455`):
  - pdfsift -n: `4b` 2 617; `1996` 1 958*; `Dispersion` 10 121
  - pdfsift -C2: `4b` 7 166; `1996` 9 824*; `Dispersion` 12 119
  - pdftotext -n: `4b` 4 106; `1996` 1 704; `Dispersion` 5 440
  - pdftotext -C2: `4b` 8 993; `1996` 2 554; `Dispersion` 7 968
  - pdftotext -layout -n: `4b` 491; `1996` 2 266*; `Dispersion` 1 665
  - pdftotext -layout -C2: `4b` 3 108; `1996` 9 237*; `Dispersion` 6 637
- **census-heading-income-inequality** (agulha `INCOME INEQUALITY`):
  - pdfsift -n: `INCOME INEQUALITY` 14 337*
  - pdfsift -C2: `INCOME INEQUALITY` 26 168*
  - pdftotext -n: `INCOME INEQUALITY` 10 055*
  - pdftotext -C2: `INCOME INEQUALITY` 19 044*
  - pdftotext -layout -n: `INCOME INEQUALITY` 3 134*
  - pdftotext -layout -C2: `INCOME INEQUALITY` 12 903*
- **census-nativity-second** (agulha `native + 75,210`):
  - pdfsift -n: `naturalized` 1 941*; `Native-born` 2 140*
  - pdfsift -C2: `naturalized` 6 400*; `Native-born` 5 664*
  - pdftotext -n: `naturalized` 2 189*; `Native-born` 2 264*
  - pdftotext -C2: `naturalized` 5 801*; `Native-born` 6 808*
  - pdftotext -layout -n: `naturalized` 849; `Native-born` 1 200*
  - pdftotext -layout -C2: `naturalized` 3 499; `Native-born` 4 786*
- **census-endnote-native** (agulha `83.9 percent`):
  - pdfsift -n: `endnotes` 66; `native-born` 2 140*; `householders` 8 998*
  - pdfsift -C2: `endnotes` 2 624; `native-born` 5 664*; `householders` 16 692*
  - pdftotext -n: `endnotes` 58; `native-born` 2 264*; `householders` 10 028*
  - pdftotext -C2: `endnotes` 4 792; `native-born` 6 808*; `householders` 25 743*
  - pdftotext -layout -n: `endnotes` 501; `native-born` 1 200; `householders` 5 768*
  - pdftotext -layout -C2: `endnotes` 1 920; `native-born` 4 786; `householders` 16 134*
- **arbor-dypsis-decaryi** (agulha `31`):
  - pdfsift -n: `Dypsis` 122*; `Tabela` 1 042; `Florestal` 9 726*
  - pdfsift -C2: `Dypsis` 576*; `Tabela` 1 195; `Florestal` 16 742*
  - pdftotext -n: `Dypsis` 51; `Tabela` 542; `Florestal` 27 587*
  - pdftotext -C2: `Dypsis` 114; `Tabela` 1 025; `Florestal` 56 393*
  - pdftotext -layout -n: `Dypsis` 81; `Tabela` 325; `Florestal` 8 225
  - pdftotext -layout -C2: `Dypsis` 353*; `Tabela` 782; `Florestal` 26 533
- **arbor-dracaena-freq** (agulha `0,26`):
  - pdfsift -n: `Dracaena` 51*; `Tabela` 1 042; `Florestal` 9 726
  - pdfsift -C2: `Dracaena` 290*; `Tabela` 1 195; `Florestal` 16 742
  - pdftotext -n: `Dracaena` 19; `Tabela` 542; `Florestal` 27 587
  - pdftotext -C2: `Dracaena` 273; `Tabela` 1 025; `Florestal` 56 393
  - pdftotext -layout -n: `Dracaena` 67*; `Tabela` 325; `Florestal` 8 225
  - pdftotext -layout -C2: `Dracaena` 287*; `Tabela` 782; `Florestal` 26 533
- **arbor-roystonea** (agulha `75`):
  - pdfsift -n: `Roystonea` 65*; `Tabela` 1 042; `Florestal` 9 726
  - pdfsift -C2: `Roystonea` 201*; `Tabela` 1 195; `Florestal` 16 742
  - pdftotext -n: `Roystonea` 23; `Tabela` 542; `Florestal` 27 587
  - pdftotext -C2: `Roystonea` 61; `Tabela` 1 025; `Florestal` 56 393*
  - pdftotext -layout -n: `Roystonea` 67*; `Tabela` 325; `Florestal` 8 225
  - pdftotext -layout -C2: `Roystonea` 218*; `Tabela` 782; `Florestal` 26 533
- **arbor-heading-conclusoes** (agulha `5. CONCLUS`):
  - pdfsift -n: `CONCLUS` 96*
  - pdfsift -C2: `CONCLUS` 1 190*
  - pdftotext -n: `CONCLUS` 17 993*
  - pdftotext -C2: `CONCLUS` 49 583*
  - pdftotext -layout -n: `CONCLUS` 2 635*
  - pdftotext -layout -C2: `CONCLUS` 10 283*
- **arbor-footnote-doi** (agulha `10.5281/zenodo.17939557`):
  - pdfsift -n: `zenodo` 0; `TCC` 0
  - pdfsift -C2: `zenodo` 0; `TCC` 0
  - pdftotext -n: `zenodo` 18 584*; `TCC` 0
  - pdftotext -C2: `zenodo` 49 262*; `TCC` 0
  - pdftotext -layout -n: `zenodo` 1 748*; `TCC` 0
  - pdftotext -layout -C2: `zenodo` 11 381*; `TCC` 0
- **elec-barrier-6** (agulha `offtake`):
  - pdfsift -n: `Barriers` 1 863
  - pdfsift -C2: `Barriers` 2 341
  - pdftotext -n: `Barriers` 3 528*
  - pdftotext -C2: `Barriers` 6 553*
  - pdftotext -layout -n: `Barriers` 362
  - pdftotext -layout -C2: `Barriers` 1 521
- **elec-objective-3** (agulha `identify their achievements`):
  - pdfsift -n: `Objectives` 3 947
  - pdfsift -C2: `Objectives` 5 907
  - pdftotext -n: `Objectives` 3 747
  - pdftotext -C2: `Objectives` 8 940*
  - pdftotext -layout -n: `Objectives` 346
  - pdftotext -layout -C2: `Objectives` 1 587
- **elec-heading-barriers** (agulha `Barriers to the Policy`):
  - pdfsift -n: `2.2` 33*
  - pdfsift -C2: `2.2` 107*
  - pdftotext -n: `2.2` 279*
  - pdftotext -C2: `2.2` 2 081*
  - pdftotext -layout -n: `2.2` 31*
  - pdftotext -layout -C2: `2.2` 245*
- **manut-heading-33** (agulha `3.3 Inova`):
  - pdfsift -n: `aplicada` 1 902*; `estrutural` 6 363*
  - pdfsift -C2: `aplicada` 4 118*; `estrutural` 8 925*
  - pdftotext -n: `aplicada` 1 838*; `estrutural` 5 227*
  - pdftotext -C2: `aplicada` 5 734*; `estrutural` 13 578*
  - pdftotext -layout -n: `aplicada` 316*; `estrutural` 830*
  - pdftotext -layout -C2: `aplicada` 1 281*; `estrutural` 3 328*
- **fw9-cert-item-3** (agulha `u.s. citizen or other u.s. person`):
  - pdfsift -n: `Certification` 3 680
  - pdfsift -C2: `Certification` 7 160
  - pdftotext -n: `Certification` 4 442
  - pdftotext -C2: `Certification` 8 035
  - pdftotext -layout -n: `Certification` 2 114
  - pdftotext -layout -C2: `Certification` 8 025
- **f1040es-3rd-payment** (agulha `Sept. 15, 2026`):
  - pdfsift -n: `3rd` 105*; `1040-ES` 2 172; `Form` 18 402
  - pdfsift -C2: `3rd` 400*; `1040-ES` 5 055; `Form` 32 458
  - pdftotext -n: `3rd` 187; `1040-ES` 2 457; `Form` 17 577
  - pdftotext -C2: `3rd` 284*; `1040-ES` 8 765; `Form` 35 202
  - pdftotext -layout -n: `3rd` 123*; `1040-ES` 3 321; `Form` 15 096
  - pdftotext -layout -C2: `3rd` 516*; `1040-ES` 11 916; `Form` 39 256*
- **f1040es-std-deduction** (agulha `$6,600`):
  - pdfsift -n: `65` 1 716*; `1040-ES` 2 172; `ES` 42 306*
  - pdfsift -C2: `65` 2 823*; `1040-ES` 5 055; `ES` 59 328*
  - pdftotext -n: `65` 1 701*; `1040-ES` 2 457; `ES` 41 084*
  - pdftotext -C2: `65` 3 502*; `1040-ES` 8 765; `ES` 56 808*
  - pdftotext -layout -n: `65` 1 016*; `1040-ES` 3 321; `ES` 34 649*
  - pdftotext -layout -C2: `65` 2 992*; `1040-ES` 11 916; `ES` 73 083*
- **slides-en-94pct** (agulha `intent to apply skills`):
  - pdfsift -n: `94%` 167
  - pdfsift -C2: `94%` 390*
  - pdftotext -n: `94%` 155
  - pdftotext -C2: `94%` 369*
  - pdftotext -layout -n: `94%` 75
  - pdftotext -layout -C2: `94%` 219*
- **slides-es-apoyo-2** (agulha `fortalecer su autonomia`):
  - pdfsift -n: `Apoyo psicosocial` 196
  - pdfsift -C2: `Apoyo psicosocial` 1 108
  - pdftotext -n: `Apoyo psicosocial` 272
  - pdftotext -C2: `Apoyo psicosocial` 2 222
  - pdftotext -layout -n: `Apoyo psicosocial` 188
  - pdftotext -layout -C2: `Apoyo psicosocial` 1 162
- **slides-es-centros** (agulha `Centros comunitarios`):
  - pdfsift -n: `Centros comunitarios` 26*
  - pdfsift -C2: `Centros comunitarios` 377*
  - pdftotext -n: `Centros comunitarios` 191*
  - pdftotext -C2: `Centros comunitarios` 493*
  - pdftotext -layout -n: `Centros comunitarios` 27*
  - pdftotext -layout -C2: `Centros comunitarios` 213*
- **arxiv-meanflowse-wer** (agulha `8.5`):
  - pdfsift -n: `MeanFlowSE` 7 508*
  - pdfsift -C2: `MeanFlowSE` 10 960*
  - pdftotext -n: `MeanFlowSE` 6 532
  - pdftotext -C2: `MeanFlowSE` 11 849
  - pdftotext -layout -n: `MeanFlowSE` 3 400*
  - pdftotext -layout -C2: `MeanFlowSE` 11 454*
- **arxiv-dewey-third** (agulha `active, persistent consideration of ideas`):
  - pdfsift -n: `prerequisite` 5 519
  - pdfsift -C2: `prerequisite` 7 552
  - pdftotext -n: `prerequisite` 4 992
  - pdftotext -C2: `prerequisite` 6 304*
  - pdftotext -layout -n: `prerequisite` 993
  - pdftotext -layout -C2: `prerequisite` 4 053
- **arxiv-dcase-park** (agulha `72.75`):
  - pdfsift -n: `Device` 3 842*; `Park` 767
  - pdfsift -C2: `Device` 6 620*; `Park` 1 691
  - pdftotext -n: `Device` 3 853; `Park` 1 143
  - pdftotext -C2: `Device` 6 262; `Park` 2 433
  - pdftotext -layout -n: `Device` 1 364; `Park` 338
  - pdftotext -layout -C2: `Device` 5 298*; `Park` 1 459
- **arxiv-dcase-constraint** (agulha `30 mmac`):
  - pdfsift -n: `constraint` 324; `MACs` 51*
  - pdfsift -C2: `constraint` 391; `MACs` 702*
  - pdftotext -n: `constraint` 1 009*; `MACs` 1 009*
  - pdftotext -C2: `constraint` 1 419*; `MACs` 1 419*
  - pdftotext -layout -n: `constraint` 96; `MACs` 132*
  - pdftotext -layout -C2: `constraint` 524*; `MACs` 531*
- **usgs-criterion-3** (agulha `known well construction`):
  - pdfsift -n: `criteri` 444; `Climate Response Network` 2 135
  - pdfsift -C2: `criteri` 525; `Climate Response Network` 4 941
  - pdftotext -n: `criteri` 489; `Climate Response Network` 2 182
  - pdftotext -C2: `criteri` 631*; `Climate Response Network` 6 356
  - pdftotext -layout -n: `criteri` 104; `Climate Response Network` 796
  - pdftotext -layout -C2: `criteri` 578; `Climate Response Network` 3 819
- **gen-ks-step-3** (agulha `comparar a extracao com o original`):
  - pdfsift -n: `Listas` 381
  - pdfsift -C2: `Listas` 916
  - pdftotext -n: `Listas` 379
  - pdftotext -C2: `Listas` 1 348
  - pdftotext -layout -n: `Listas` 108
  - pdftotext -layout -C2: `Listas` 538
- **gen-recife-july** (agulha `24,8`):
  - pdfsift -n: `Recife` 98*
  - pdfsift -C2: `Recife` 466*
  - pdftotext -n: `Recife` 56
  - pdftotext -C2: `Recife` 467*
  - pdftotext -layout -n: `Recife` 80*
  - pdftotext -layout -C2: `Recife` 388*
- **gen-margem-s2-2024** (agulha `22,1`):
  - pdfsift -n: `margem` 227
  - pdfsift -C2: `margem` 726*
  - pdftotext -n: `margem` 189
  - pdftotext -C2: `margem` 428
  - pdftotext -layout -n: `margem` 149
  - pdftotext -layout -C2: `margem` 606
- **gen-two-col-continuation** (agulha `autentica + autoriza + auditoria`):
  - pdfsift -n: `Ordem de leitura` 1 105
  - pdfsift -C2: `Ordem de leitura` 2 326
  - pdftotext -n: `Ordem de leitura` 921
  - pdftotext -C2: `Ordem de leitura` 2 409
  - pdftotext -layout -n: `Ordem de leitura` 210
  - pdftotext -layout -C2: `Ordem de leitura` 986
