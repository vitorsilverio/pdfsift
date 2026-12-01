# Achado 031: legendas de tabela

## Estado
- **Feito (0.5.0-c, em andamento):** `captions::find_tables` (puro) acha a legenda de cada tabela; `markdown.rs` a tira do fluxo e a emite como parágrafo logo antes da tabela (grade e layout, também na tabela juntada entre páginas); `--json` ganhou `caption` em `table` e `table_layout`. Legenda `(continued)` repetida permite a junção do achado 027 e não sai de novo.
- **Não feito:** testes unitários de `find_tables`, teste de integração, tabela de resultados final.
- **Próximo:** testes (abaixo, "Table 2 shows…", `TABLE I`, continuação), teste de integração em `tests/tables.rs`.

Data: 2026-11-30. Ferramentas: `pdfsift` (branch `agent/legenda-tabela`), PDFium chromium/8179, `pdfsift blocks`, um `eprintln!` temporário em `markdown::build` (para cada tabela, os blocos acima e abaixo que se sobrepõem a ela em x, com vão em em, estilo, linhas e desvio do centro). PDFs: os 24 de `tests/corpus/generated/*/out/` e os 4 de terceiros.
