# Achado 011: primeira saída Markdown

## Estado
- **Feito:** `pdfsift <arquivo.pdf>` emite Markdown (`src/markdown.rs`, puro; `src/convert.rs`, lado PDFium). Parágrafos, desifenização ligada (`hyphen::decide` sobre as linhas na ordem de leitura, `Word::chars`), títulos (outline > tags > tipografia), título do documento, listas simples com aninhamento, blocos de código mono, continuação de parágrafo entre colunas/páginas, escape, comentário de metadados e marcadores de página, pipe quebrado sem pânico.
- **Em andamento:** validação por produtor e testes.
- **Próximo:** testes unitários, teste de integração, comparação com `pdftotext`, texto completo deste achado.
