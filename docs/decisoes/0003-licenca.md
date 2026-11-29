# 0003: Licença

- **Status:** proposta
- **Data:** 2026-11-29

## Contexto

O objetivo é a máxima adoção: ser usado por agentes, embutido em plataformas, pré-instalado em imagens e empacotado em distros. O projeto não tem fins comerciais.

As licenças copyleft fortes (AGPL, GPL) não impedem nada disso legalmente, mas:
- muitas empresas proíbem AGPL internamente, e assim seus engenheiros e agentes não podem usar a ferramenta;
- projetos com licença permissiva evitam embutir ou distribuir binários AGPL;
- a cláusula de rede da AGPL afasta plataformas que rodariam a ferramenta como serviço.

## Decisão proposta

**`MIT OR Apache-2.0`**, a licença dupla padrão do ecossistema Rust. A MIT é simples; a Apache-2.0 acrescenta a concessão explícita de patentes.

O PDFium (BSD/Apache) é compatível.

## Consequências

- Arquivos `LICENSE-MIT` e `LICENSE-APACHE` na raiz.
- Atribuições de terceiros (PDFium e suas dependências: FreeType, libjpeg-turbo, OpenJPEG, zlib…) em `THIRD_PARTY_LICENSES`, que pode ser gerado com `cargo-about` e complementado manualmente para o PDFium.
- PDFs do corpus de testes precisam ter licença que permita redistribuí-los.
