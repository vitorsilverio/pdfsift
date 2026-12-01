# Achado 030: fios vetoriais e cabeçalhos com grupos de colunas

## Estado
- **Feito:** `Page::rules` (as réguas horizontais do `extract::page_rules`, antes só usadas pelas colunas) chega ao `table.rs`; fronteiras de coluna confirmadas ou negadas pelas réguas partidas (Chrome, Word); cabeçalho em dois níveis com rótulo centrado sobre um grupo de colunas (decisão 0009) vira grade com o cabeçalho juntado por ` / ` (0006); `table::flatten` e `table::join_header` (puras); Table 1 do ICASSP sai em grade.
- **Feito (2):** testes unitários (flatten, join_header, cabeçalho centrado, rótulo fora do centro com e sem `idrule`, réguas que confirmam e negam fronteira) e de integração (`tests/tables.rs`: ICASSP em grade, JSON, ícones do `images` no Chrome).
- **Não feito:** medidas completas por produtor; comparação com `pdftotext -layout`.
- **Próximo:** medição por produtor e texto deste achado.

Data: 2026-11-30. Em andamento.
