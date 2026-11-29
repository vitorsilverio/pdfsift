# Release 0.1.0 (alfa): checklist

Preparação da primeira release **sem publicar nada**. Atualizado a cada commit da branch `agent/empacotamento`, para que o trabalho possa ser retomado.

## Feito

- [x] **Broken pipe** em `dump` e `blocks`: `outln!` (em `main.rs`) chama `convert::print_line`, que encerra com status 0 quando o pipe fecha. Teste: `tests/broken_pipe.rs` (falhava antes da correção).

## Pendente (agente)

- [ ] dist (cargo-dist): alvos, instaladores, PDFium dentro de cada arquivo
- [ ] PyPI (maturin `bindings = "bin"`)
- [ ] Metadados do Cargo.toml para o crates.io; erro "PDFium not found" acionável
- [ ] README em inglês; `llms.txt`
- [ ] `THIRD_PARTY_LICENSES` com o PDFium

## O que o usuário precisa fazer para publicar

(preenchido ao longo do trabalho)
