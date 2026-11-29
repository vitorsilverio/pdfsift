# 016: Extração de imagens (0.2.0-c)

- **Data:** 2026-11-29
- **Decisão seguida:** ADR 0004 (caminhos das imagens)

## Estado

- [x] `src/assets.rs`: diretório (ADR 0004), gravação com deduplicação, formatação do destino Markdown.
- [ ] `src/images.rs`: objetos de imagem por página (inclusive dentro de form XObjects), JPEG/PNG.
- [ ] Posição na ordem de leitura e item de imagem em `markdown.rs`.
- [ ] Flags `--assets`, `--no-images`; comentário `images=`.
- [ ] Validação no corpus e teste de integração.
