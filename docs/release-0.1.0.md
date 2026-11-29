# Release 0.1.0 (alfa): checklist

Preparação da primeira release **sem publicar nada**. Atualizado a cada commit da branch `agent/empacotamento`, para que o trabalho possa ser retomado.

## Feito

- [x] **Broken pipe** em `dump` e `blocks`: `outln!` (em `main.rs`) chama `convert::print_line`, que encerra com status 0 quando o pipe fecha. Teste: `tests/broken_pipe.rs` (falhava antes da correção).

- [x] **Busca do PDFium** (`src/engine.rs`): ao lado do executável (também com symlink resolvido: Homebrew/npm), `../lib`, `../share/pdfsift` (onde o Homebrew põe arquivos extras do arquivo). O `.pdfium/` do diretório atual só em build debug, e sem fallback de sistema no Windows: carregar uma biblioteca é executar código, e o `LoadLibrary` procura no diretório atual (risco de DLL planting com PDFs não confiáveis). Erro "PDFium library not found" agora diz de onde baixar (build `chromium/8179`, plataforma) e lista os caminhos procurados.
- [x] **Cargo.toml**: `include` só com `src/`, licenças, README e lockfile. `cargo package` verificado: crate de 98 KB (sem os PDFs de teste nem os docs).

## Pendente (agente)

- [ ] dist (cargo-dist): alvos, instaladores, PDFium dentro de cada arquivo
- [ ] PyPI (maturin `bindings = "bin"`)
- [ ] README em inglês; `llms.txt`
- [ ] `THIRD_PARTY_LICENSES` com o PDFium

## O que o usuário precisa fazer para publicar

(preenchido ao longo do trabalho)
