# Achado 060: linhas de tabela na borda da página tomadas por cabeçalho ou rodapé

## Estado
- **Feito:** uma linha da borda da página que é linha do corpo não é mobília (`body_rows` em `src/layout/furniture.rs`). Corpus: `edge-rows` (feito à mão, dados inventados), com dois PDFs em que a linha deve ficar e dois com cabeçalho e rodapé de verdade, que devem sair; teste `tests/edge_rows.rs`.
- **Não feito:** cabeçalho corrente sem número de página, a um passo de linha de uma tabela folgada e com três ou mais trechos nas colunas dela: não há como separá-lo do cabeçalho da própria tabela, e ele fica no texto.

Data: 2027-01-01. Visto ao montar o documento `blank-columns` (achado 059): duas páginas cheias com a mesma tabela perderam o cabeçalho e a última linha. PDFium chromium/8179.

## Resumo

| PDF (3 páginas de tabela cada, mais uma só de texto) | Linhas | Antes | Depois |
|---|---|---|---|
| `wide`: 5 colunas, cabeçalho da tabela repetido, sem cabeçalho nem rodapé de página | 120 + 3 cabeçalhos | 117, sem nenhum cabeçalho | todas |
| `narrow`: 2 colunas, sem cabeçalho | 120 | 114 | todas |
| `heads`: a tabela entre cabeçalho e rodapé de página | 108 + 3 | todas; cabeçalho e rodapé fora | igual |
| `close`: o mesmo, a um passo de linha da tabela e nas colunas dela | 108 + 3 | todas; cabeçalho e rodapé fora | igual |

## Achados

1. **O isolamento não separa uma linha de tabela folgada.** A regra da mobília (achado 008) pede a linha da borda isolada por 1,8 em (`ISOLATION`), para não levar o cabeçalho de uma tabela (1,2 a 1,6 em). Com respiro nas células o passo passa disso (aqui 18 pt a 8 pt, 2,25 em), e **todas** as linhas da tabela são isoladas. Consequência: o que conta é a distância da borda comparada com o passo das linhas seguintes. Até `PITCH_RATIO` (1,25) vezes o maior passo das `BODY_ROWS` (6) seguintes, o isolamento não diz nada, e é preciso outra prova.
2. **A máscara de dígitos iguala linhas de dados.** `140 | 01/05/2031 | Prensas` e `180 | 01/09/2031 | Prensas` têm a mesma máscara no mesmo lugar. Basta uma célula igual em metade das páginas (`Encerrada`), porque o resto da linha sai junto (`SharedRow`).
3. **Duas provas de que a linha é do corpo**, só para as linhas do item 1:
   - **colunas:** três ou mais trechos (`MIN_COLUMNS`), e dois terços deles, no mesmo x (esquerda, direita ou centro) de um trecho das linhas seguintes. Isso também salva o cabeçalho da tabela, que se repete igual. Não vale quando um trecho é número de página (os números acompanham a página em todas as que repetem a linha): `Oficina | Ordens | Página 3 de 10` logo acima da tabela continua mobília;
   - **números:** mudam de uma página para outra, e em nenhum trecho da linha mudam junto com a página. Serve para uma ou duas colunas. `Art. 12 … 45` continua mobília pelo `45`; `3-12` (capítulo e página), pelas outras páginas do capítulo.
4. **As páginas decidem juntas.** Uma última página com o cabeçalho e uma linha só não mostra o passo da tabela. As linhas que se repetem entre páginas votam, e vale a maioria.

## Efeito no corpus

Os 66 PDFs anteriores, Markdown e `--json`: nenhum muda, inclusive os que têm cabeçalho e rodapé de verdade (Chrome, LaTeX, Typst, LibreOffice, Google Docs, arXiv, NOAA, NASA, Census, GPO, IRS, USGS).
