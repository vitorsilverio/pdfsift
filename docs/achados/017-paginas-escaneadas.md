# Achado 017: páginas escaneadas

- **Data:** 2026-11-29
- **Microtarefa:** 0.2.0-d (marco 0.2.0, imagens)
- **Ferramentas:** pdfsift (branch `agent/paginas-escaneadas`), PDFium chromium/8179 via pdfium-render 0.9.6
- **Fontes:** os 18 PDFs do corpus (`tests/corpus/generated/*/out/*.pdf`, `tests/corpus/third-party/**`, 66 páginas) e PDFs sintéticos gerados em tempo de teste.

## Estado

- [x] Classificador puro (`src/scanned.rs`: `PageFacts`, `classify`), testes unitários.
- [x] Sinal de texto invisível na extração (`CharSource::invisible`, render mode 3/7).
- [ ] Renderização da página em PNG (`render_page_png`).
- [ ] Saída Markdown e aviso.
- [ ] Teste de integração com PDFs sintéticos e corpus sem falso positivo.
