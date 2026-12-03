**Estado:** concluído

# Achado 045: velocidade do pdfsift contra pdftotext

## O que foi medido

- Script `evals/bench.py` (só biblioteca padrão, rodado com `python -I`), sobre 36 PDFs: `tests/corpus/generated/*/out/` (32) e `tests/corpus/third-party/` (4). `tests/corpus/encrypted/` fica de fora.
- Para cada PDF e cada ferramenta, 5 execuções com a saída descartada: `pdfsift <pdf> --no-images` e `pdftotext <pdf> -`. Vale a mediana do tempo de parede do processo inteiro (inicialização, carga do PDFium, extração, saída). Sem execução de aquecimento. O número de páginas vem de `pdfsift info <pdf> --json`.
- Máquina: Intel64 família 6 modelo 158 (Windows 11). pdfsift 0.6.0 em build `release` (a versão do `Cargo.toml` ainda é 0.6.0). pdftotext 4.00 (Xpdf, Git for Windows).
- Dados completos em `evals/bench-results.md`.

## Resultados

Razão = pdfsift ms / pdftotext ms (quantas vezes mais lento).

| document | pages | pdfsift ms | pdftotext ms | pdfsift ms/page | ratio |
|---|--:|--:|--:|--:|--:|
| tests/corpus/generated/hard-tables/out/chrome.pdf | 3 | 106 | 28 | 35.2 | 3.8x |
| tests/corpus/generated/hard-tables/out/libreoffice-tagged.pdf | 3 | 127 | 44 | 42.5 | 2.9x |
| tests/corpus/generated/hard-tables/out/libreoffice.pdf | 3 | 178 | 76 | 59.4 | 2.4x |
| tests/corpus/generated/hard-tables/out/pandoc-lualatex.pdf | 3 | 129 | 71 | 43.0 | 1.8x |
| tests/corpus/generated/hard-tables/out/pandoc-typst.pdf | 3 | 151 | 41 | 50.3 | 3.7x |
| tests/corpus/generated/images/out/chrome.pdf | 4 | 127 | 60 | 31.7 | 2.1x |
| tests/corpus/generated/images/out/libreoffice-tagged.pdf | 4 | 196 | 24 | 49.0 | 8.1x |
| tests/corpus/generated/images/out/libreoffice.pdf | 4 | 80 | 35 | 19.9 | 2.3x |
| tests/corpus/generated/images/out/pandoc-lualatex.pdf | 5 | 106 | 33 | 21.2 | 3.3x |
| tests/corpus/generated/images/out/pandoc-typst.pdf | 4 | 119 | 28 | 29.7 | 4.2x |
| tests/corpus/generated/kitchen-sink/out/chrome.pdf | 3 | 116 | 40 | 38.6 | 2.9x |
| tests/corpus/generated/kitchen-sink/out/libreoffice.pdf | 3 | 116 | 46 | 38.5 | 2.5x |
| tests/corpus/generated/kitchen-sink/out/pandoc-lualatex.pdf | 2 | 102 | 33 | 51.1 | 3.1x |
| tests/corpus/generated/kitchen-sink/out/pandoc-typst.pdf | 3 | 90 | 24 | 29.8 | 3.8x |
| tests/corpus/generated/loose-layout/out/chrome.pdf | 1 | 53 | 22 | 52.9 | 2.4x |
| tests/corpus/generated/rich-text/out/chrome.pdf | 6 | 328 | 55 | 54.6 | 6.0x |
| tests/corpus/generated/rich-text/out/libreoffice-tagged.pdf | 8 | 169 | 45 | 21.1 | 3.7x |
| tests/corpus/generated/rich-text/out/libreoffice.pdf | 8 | 108 | 44 | 13.5 | 2.5x |
| tests/corpus/generated/rich-text/out/pandoc-lualatex.pdf | 6 | 99 | 34 | 16.5 | 2.9x |
| tests/corpus/generated/rich-text/out/pandoc-typst.pdf | 6 | 99 | 31 | 16.6 | 3.2x |
| tests/corpus/generated/right-intrusion/out/pandoc-lualatex.pdf | 3 | 80 | 24 | 26.7 | 3.3x |
| tests/corpus/generated/rotation/out/handmade.pdf | 10 | 44 | 17 | 4.4 | 2.6x |
| tests/corpus/generated/tables-ii/out/chrome.pdf | 6 | 136 | 36 | 22.7 | 3.7x |
| tests/corpus/generated/tables-ii/out/libreoffice-tagged.pdf | 4 | 123 | 34 | 30.8 | 3.6x |
| tests/corpus/generated/tables-ii/out/libreoffice.pdf | 4 | 91 | 32 | 22.7 | 2.8x |
| tests/corpus/generated/tables-ii/out/pandoc-lualatex.pdf | 4 | 97 | 33 | 24.2 | 3.0x |
| tests/corpus/generated/tables-ii/out/pandoc-typst.pdf | 6 | 97 | 28 | 16.2 | 3.5x |
| tests/corpus/generated/two-columns/out/chrome.pdf | 3 | 152 | 26 | 50.7 | 6.0x |
| tests/corpus/generated/two-columns/out/libreoffice-tagged.pdf | 5 | 75 | 26 | 15.0 | 2.9x |
| tests/corpus/generated/two-columns/out/libreoffice.pdf | 5 | 71 | 26 | 14.1 | 2.8x |
| tests/corpus/generated/two-columns/out/pandoc-lualatex.pdf | 3 | 73 | 27 | 24.4 | 2.7x |
| tests/corpus/generated/two-columns/out/pandoc-typst.pdf | 3 | 71 | 24 | 23.7 | 3.0x |
| tests/corpus/third-party/arxiv/2502.12447v3.pdf | 6 | 269 | 140 | 44.8 | 1.9x |
| tests/corpus/third-party/arxiv/2509.09931v1.pdf | 3 | 190 | 44 | 63.3 | 4.3x |
| tests/corpus/third-party/arxiv/2509.23299v2.pdf | 5 | 206 | 85 | 41.1 | 2.4x |
| tests/corpus/third-party/usgs/fs20243057.pdf | 2 | 152 | 40 | 75.8 | 3.8x |
| **total** (36 documents) | 154 | 4,524 | 1,456 | 29.4 | 3.1x |
| **median** per document | 4 | 112 | 34 | 30.3 | 3.0x |

## Observações

- **Total:** 154 páginas em 4,5 s com pdfsift contra 1,5 s com pdftotext. Razão de 3,1x no total e 3,0x na mediana por documento. O pdfsift ficou entre 1,8x e 8,1x mais lento que o pdftotext, na maioria dos casos entre 2,5x e 4x.
- **Mais caros por página:** `third-party/usgs/fs20243057.pdf` (76 ms/página), `third-party/arxiv/2509.09931v1.pdf` (63 ms) e `hard-tables/libreoffice.pdf` (59 ms). O mais barato é `rotation/handmade.pdf` (4 ms/página, 10 páginas).
- **Documentos curtos inflam o número por página:** em 1 a 3 páginas, o custo fixo (carregar o PDFium e iniciar o processo) pesa sobre poucas páginas. Esse custo fixo não foi medido separadamente; não é possível dizer quanto dele é inicialização e quanto é trabalho de layout.
- **Maior razão:** `images/libreoffice-tagged.pdf` (8,1x) e `rich-text/chrome.pdf` e `two-columns/chrome.pdf` (6,0x). Onde o pdftotext é muito rápido, a razão sobe; o tempo absoluto do pdfsift nesses casos fica entre 150 e 330 ms.
- **Limite do que foi medido:** os PDFs do corpus têm no máximo 8 páginas, sem `--no-images`, e não cobrem documentos longos (centenas de páginas). O custo por página em documentos longos continua sem medição.

pdfsift faz bem mais trabalho que o pdftotext (layout, estrutura, tabelas, Markdown), então ser mais lento era esperado. O que importa é se o tempo por página é aceitável para um agente, que é menos de cerca de 1 segundo por página: aqui o pior caso ficou em 76 ms por página, com folga grande.
