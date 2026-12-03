# Achado 042: revisão das mensagens (0.7.0-c)

**Estado:** aplicado no branch `agent/mensagens`. Mensagens revisadas e fixadas por um snapshot (`tests/messages/catalogue.txt`, `tests/messages/help.txt`). Códigos de saída e formato do JSON inalterados.

Data: 2026-12-02. Ferramenta: pdfsift 0.6.0 (worktree). Critério: um agente que lê a mensagem sabe o próximo passo (visao.md: avisos honestos e acionáveis, economia de tokens).

## 1. Inventário

Fontes de texto voltado ao usuário e onde cada uma é emitida:

| Origem | Arquivo | Canal | Saída |
|---|---|---|---|
| `error:` dos `PdfError` (não encontrado, diretório, ilegível, não é PDF, danificado, criptografado, senha errada, segurança não suportada, uso, sem texto) | `engine.rs`, `convert.rs`, `main.rs` | stderr | 1, 2, 3, 4 |
| `--pages` inválido | `dump::parse_pages`, `main::pages` | stderr | 2 |
| PDFium ausente / não carrega | `engine.rs` | stderr | 1 |
| erros de escrita (`-o`, diretório de imagens, stdout) | `convert.rs`, `assets.rs` | stderr | 1 |
| watchdog (achado 035) | `watchdog.rs` | stderr | 1 |
| `warning:` (permissão, senha desnecessária, páginas sem camada de texto, OCR, imagens, figuras, limite de imagens) | `engine.rs`, `markdown.rs`, `convert.rs` | stderr e `warnings` do JSON (mesmas strings) | 0 |
| comentários `<!-- pdfsift: ... -->` de página | `markdown.rs` | stdout / itens `note` do JSON | 0 |
| `info`: linha `encrypted:` e linhas `next:` | `info.rs` | stdout / `next` do JSON | 0 |
| MCP: erros de ferramenta, bloco `pdfsift warnings:`, truncamento, aviso de TTY, erros JSON-RPC | `mcp.rs` | resultado da ferramenta / stderr | n/a |
| erros do clap (argumento desconhecido, conflito) | clap | stderr | 2 |
| `--help` (raiz, `info`, `toc`, `mcp`, `dump`, `blocks`) | `main.rs` | stdout | 0 |

O catálogo completo e atual (id, onde, saída, quando, texto exato) é gerado por `src/catalogue.rs` e fica em `tests/messages/catalogue.txt` (77 entradas). A seção "Avisos e erros" de `uso.md` pode copiá-lo por grupos.

## 2. Problemas encontrados e mudanças

Regra adotada: mensagens sobre um arquivo começam com o caminho **como foi dado** (`doc.pdf: ...`); mensagens sobre uma página começam com `page N:`; depois o que aconteceu, depois `;` e o que fazer. Um prefixo (`error:` ou `warning:`), uma frase.

| # | Antes | Depois | Motivo |
|---|---|---|---|
| 1 | `nope.pdf: no such file; check the path` mas `X is not a PDF...`, `X is encrypted...`, `wrong password for X`, `cannot read X: it is a directory` | `X: no such file`, `X: not a PDF (it starts with "..."); pass a PDF file`, `X: empty file, not a PDF`, `X: encrypted; rerun with --password <password>`, `X: wrong password; rerun with the right --password`, `X: is a directory; pass a PDF file` | caminho em posições diferentes; agora sempre primeiro. Diretório virou variante própria `PdfError::Directory` (saída 1, como antes) |
| 2 | `cannot read X: <texto do SO>` sem próximo passo | `X: cannot read it (<motivo>); check that you may read the file` | faltava o que fazer |
| 3 | `damaged PDF ... (format error)`, `(page error)`, e `{e:?}` (Debug do Rust) para outros casos | `(its structure is corrupted)`, `(a page cannot be read)`, `(unknown error)` | jargão do PDFium e string de Debug |
| 4 | `invalid --pages "abc" (invalid digit found in string); ...`, `(invalid page range: 0)` | `invalid --pages: "abc" is not a page number or a range like 2-4; use ...`, `"0": pages start at 1`, `"3-1": the range runs backwards (write 1-3)` | texto do parser interno do Rust; agora diz qual parte está errada. O MCP usa a mesma razão: `invalid "pages": ...` |
| 5 | `--pages asks for page 99, but X has 3 pages; ...` | `X: --pages asks for page 99, but it has 3 pages; choose pages within 1-3` | caminho primeiro, como as demais |
| 6 | `no extractable text in X: the selected page is ...` | `X: no extractable text: the selected page is ...` | mesma regra; lógica extraída para `convert::no_text_error` (testável) |
| 7 | Permissão (achado 036): `X: its permissions forbid copying text; converted anyway, so make sure you may use its content` | `X: its owner forbids copying text; converted anyway, so check that you may use the content` | "permissions" era jargão; diz quem proíbe e o que verificar. Mesma redação na linha `encrypted:` do `info` |
| 8 | Senha desnecessária: `the --password given is wrong, but X opens without one; omit --password` | `X: the --password given is wrong, but the file opens without one; omit --password` | caminho primeiro |
| 9 | Watchdog (achado 035): `gave up on bomb.pdf: ...` com só o **nome base** do arquivo; para o MCP `gave up on the MCP request` (o servidor morre e a mensagem não dizia) | CLI: `X: no progress for 60 s on page 7; the PDF is damaged or built to hang readers (...). Print it to a new PDF from a viewer and convert that, or convert the other pages with --pages`. MCP: `no progress for 60 s on an MCP request (page 7); ... the pdfsift server has stopped. Restart it, then ask for other pages ... with "pages", or use another copy` | caminho como dado (igual às outras); no MCP o cliente precisa saber que o servidor parou e o que fazer. Função pura `watchdog::stall_message` |
| 10 | Escrita de `-o`: `cannot write X: <SO>` | `X: cannot write the output; check that the folder exists and is writable` | próximo passo |
| 11 | Diretório de imagens: `cannot resolve the assets directory X`, `cannot create X`, `cannot write X`, `refusing to write an asset named "..."` (Debug) | `X: cannot use it as the assets directory; pass --assets <dir> with another folder, or --no-images`, `X: cannot create the folder`, `X: cannot write the file`, `NAME: not a plain file name, so it was not written` | próximo passo nos fatais; sem Debug |
| 12 | Falhas de renderização: `PDFium cannot render the page/figure`, `cannot allocate the figure bitmap` | `the PDF engine cannot draw the page/figure`, `not enough memory for the figure image`, `... cannot be encoded as PNG` | jargão interno nos avisos |
| 13 | Avisos de imagem/figura/página escaneada terminavam em `view the PDF if needed` | `view the PDF to see it` / `to see them` | "if needed" não diz nada acionável |
| 14 | PDFium ausente: `system library path: Err(...)` (Debug) e `failed to load PDFium from X (...)` | `system library path: not found`; `X: cannot load this PDFium library; pdfsift needs the PDFium <build> build for this platform from ...` | sem Debug; caminho primeiro |
| 15 | MCP: `file not found: X (relative paths ...)`, `X is a directory: pass ...`, `"path" is empty: pass ...` (dois estilos de separador) | `X: no such file; relative paths are resolved against the server's working directory (CWD), so pass an absolute path`, `X: is a directory; pass the path of a PDF file`, `"path" is empty; pass ...` | mesma forma da CLI; `;` antes do próximo passo em todos |
| 16 | MCP: `"password" must be a string`, `"pages" must be ...`, `"images" must be true or false` sem o que fazer; `unknown tool: x`, `missing tool "name"` | acrescentam o que passar (`pass false to skip the image files`; `use pdf_info, pdf_toc or pdf_to_markdown`) | o agente corrige a chamada num passo |
| 17 | MCP: `pdfsift crashed on this file (a bug: please report ...)` | `... (a bug); try other pages with "pages", and report it with the PDF at <issues>` | dá uma saída imediata ao agente |
| 18 | Ajuda: `Warnings and errors go to stderr, one line each` (falso: o erro de PDFium ausente lista os caminhos); saída 1 sem PDFium; saída 4 só "(scans)" | `... as warning: ... / error: ..., ending with what to do`; saída 1 inclui "PDFium library not found"; saída 4 "(scans or blank)" | o texto precisa ser verdadeiro |

Mantidos (já bons): avisos de página escaneada e de OCR (três formas), `next:` do `info`, tradução `for_tools` (flags para nomes de argumento), nota de truncamento do MCP, erros JSON-RPC (protocolo: falam com bibliotecas, não com o agente).

O caminho no cabeçalho `source=` do Markdown continua sendo o **nome base** (determinismo: nada absoluto na saída); os erros e avisos usam o caminho dado, que é o que o agente digitou.

## 3. Teste que fixa o catálogo

- `src/catalogue.rs` (teste do binário): monta cada mensagem chamando a **mesma função que a emite** (nenhum texto copiado), com argumentos de exemplo, e compara com `tests/messages/catalogue.txt`. Não precisa de PDFium nem de fixtures. Os textos que antes eram `format!` no meio de funções grandes foram extraídos para funções pequenas (`no_text_error`, `wrong_password_warning`, `scan_not_saved_warning`, `too_many_images_warning`, `page_note`, `assets::msg`, `watchdog::stall_message`, `mcp::warnings_block`...), sem mudar comportamento.
- `tests/help.rs::help_texts_match_the_snapshot`: o `--help` da raiz e de cada subcomando em `tests/messages/help.txt`.
- Depois de uma mudança intencional: `PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --bin pdfsift catalogue` e `PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --test help`; revisar `git diff tests/messages`. É a mesma variável dos snapshots do corpus.
- Não coberto pelo snapshot: o texto do SO dentro dos parênteses (`<os error>`), os erros do clap e os textos de `dump`/`blocks` (debug).

## 4. Recomendações não aplicadas

1. **`info` deveria sugerir OCR** quando há páginas escaneadas: hoje `next:` só tem `toc` e a conversão; o agente descobre pela linha `text:`. Uma linha `next: run OCR on the scanned pages (e.g. ocrmypdf in.pdf out.pdf)` seria acionável (não muda o tipo do JSON, só um item a mais em `next`; o `next_steps_for_tools` do MCP já deixa passar linhas que não começam com `next: pdfsift`). Não apliquei porque altera a saída do `info` que `uso.md` descreve.
2. Os erros do clap (`unexpected argument '--pages' found ... tip:`) são multilinha e seguem o formato do clap, saída 2. Vale conferir se um agente se recupera bem; trocá-los exigiria `error_handler` próprio.
3. `Unreadable(..)` mostra o texto do SO, que pode estar localizado (pt-BR nesta máquina). Aceitável; um `kind()` traduzido para inglês seria mais determinístico.
4. A mensagem de PDFium ausente tem várias linhas por ser acionável (lista de caminhos). Se a promessa "uma linha" voltar ao README, ela precisa dessa exceção.
5. Aviso de cópia restrita: continua `warning` (saída 0), decisão do achado 036; o catálogo agora o deixa explícito.

## 5. Não verificado

- Mensagens em Unix (apenas `cargo clippy --target x86_64-unknown-linux-gnu`; os testes rodaram só no Windows).
- Erros de escrita reais (disco cheio, permissão) além do caminho inexistente de `-o`.
- O watchdog do MCP foi só renderizado pelo catálogo; o teste de integração existente cobre a CLI (`tests/fuzz_pdfs.rs`).
