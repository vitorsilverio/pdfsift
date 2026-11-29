# 0002: Motor de PDF: PDFium via `pdfium-render`

- **Status:** proposta, a validar no spike (fase 1)
- **Data:** 2026-11-29

## Contexto

A parte mais difícil e menos interessante do problema é **decodificar o texto corretamente**: codificações de fonte, CMaps, ToUnicode, fontes CID e Type3, ligaduras, xref quebrada. O valor do projeto está nas heurísticas de estrutura, não em reescrever um leitor de PDF.

## Opções

| Opção | Licença | Prós | Contras |
|---|---|---|---|
| **PDFium** (`pdfium-render`) | BSD/Apache | Motor do Chrome, muito robusto; expõe glifos com fonte, tamanho, peso e bbox, além de imagens, caminhos, links, renderização e tags | Dependência C++; o link estático precisa de builds prontos |
| `lopdf` / `pdf` (Rust puro) | MIT | Compilação cruzada trivial | Parsers de baixo nível; seria preciso implementar toda a decodificação de texto |
| `hayro` (Rust puro) | MIT/Apache | Ativo, promissor | Maturidade para extração de texto com metadados ainda incerta |
| MuPDF (`mupdf-rs`) | AGPL | Excelente | AGPL restringe a adoção (ver 0003) |
| Poppler | GPL | Ubíquo | GPL, e bindings Rust limitados |

## Decisão proposta

PDFium via `pdfium-render`, **linkado estaticamente**, usando os builds de `bblanchon/pdfium-binaries` (ou similares).

## A verificar no spike

- [ ] O build estático funciona em linux-musl x86_64/aarch64, macOS e Windows x86_64/arm64?
- [ ] O `pdfium-render` expõe tudo o que precisamos: tamanho efetivo, flags e peso da fonte, render mode, bytes brutos da imagem com filtro, caminhos vetoriais e a árvore de tags?
- [ ] Qual o tamanho do binário final?
- [ ] O desempenho é aceitável num PDF de 500 páginas?

**Plano B:** binário dinâmico com `libpdfium` empacotada ao lado (mais arquivos por pacote, mas viável em npm e PyPI). Se o PDFium se mostrar inadequado, reavaliar o `hayro`.
