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
- [x] O `pdfium-render` expõe o que precisamos? **Quase tudo** (ver [achado 001](../achados/001-kitchen-sink.md)): tamanho efetivo, nome e flags da fonte, render mode, filtros e metadados de imagem, caminhos, links e outline. **A árvore de tags e os MCIDs não**, mas são acessíveis pela API C bruta exposta pela própria crate (`src/tags.rs`).
- [ ] Qual o tamanho do binário final?
- [ ] O desempenho é aceitável num PDF de 500 páginas?

### Notas do spike (2026-11-29)

- `bblanchon/pdfium-binaries` (chromium/8179) publica builds **apenas dinâmicos** (`pdfium.dll`, `libpdfium.so`, `libpdfium.dylib`), mas para todos os nossos alvos, inclusive `linux-musl-x64/arm64` e `win-arm64`. Os builds têm attestation de proveniência verificável com `gh attestation verify`.
- Portanto, para ter um **binário único estático** será preciso compilar o PDFium como biblioteca estática nós mesmos, ou achar outra fonte de builds estáticos. Até lá, o plano B (binário + biblioteca dinâmica ao lado) é o caminho da fase de alfa.
- O peso de fonte reportado pelo PDFium não é confiável entre produtores (achado 001, item 2).

**Plano B:** binário dinâmico com `libpdfium` empacotada ao lado (mais arquivos por pacote, mas viável em npm e PyPI). Se o PDFium se mostrar inadequado, reavaliar o `hayro`.
