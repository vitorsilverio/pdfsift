# Achado 034: testes de snapshot da saída (Markdown e `--json`) do corpus inteiro

## Estado
- **Feito (0.6.0-a):** `tests/snapshots.rs` converte os 34 PDFs do corpus (30 gerados em `tests/corpus/generated/*/out/` e 4 de terceiros em `tests/corpus/third-party/*/`) para Markdown e para `--json` e compara com os arquivos versionados em `tests/snapshots/`. Modo de atualização explícito: `PDFSIFT_UPDATE_SNAPSHOTS=1`. Snapshots gravados com o código da 0.5.0 (commit 855082c), 68 arquivos, 900 KB. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test` passam.
- **Não feito:** comparação dos bytes das imagens extraídas; snapshot de `--pages`, `--no-images`, `--no-page-markers` (só a invocação padrão).
- **Próximo:** nas fusões das microtarefas 0.6.0-c/d/e, regravar os snapshots e revisar o `git diff tests/snapshots` como parte da revisão.

Data: 2026-12-02. Ferramentas: pdfsift 0.5.0 (855082c), PDFium chromium/8179, `cargo test` (perfil de desenvolvimento, Windows 11).

## Uso

```sh
cargo test --test snapshots                                   # compara
PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --test snapshots        # regrava e apaga órfãos
git diff --stat tests/snapshots                                # revisar cada arquivo mudado
```

Mapeamento: `tests/corpus/generated/<doc>/out/<produtor>.pdf` → `tests/snapshots/<doc>/<produtor>.{md,json}`; `tests/corpus/third-party/<fonte>/<arquivo>.pdf` → `tests/snapshots/third-party/<fonte>/<arquivo>.{md,json}`. Um PDF novo no corpus sem snapshot falha ("snapshot missing"); um snapshot sem PDF também ("snapshot without a corpus PDF"). Sem PDFium o teste imprime `SKIPPED` e passa, como os outros testes de corpus.

## Decisões e observações

1. **Sem dependência nova (não usei `insta`).** A skill rust-conventions previa `insta` "quando a saída estabilizar". O que o `insta` daria aqui: arquivos `.snap` com cabeçalho YAML, `cargo insta review` interativo (exige instalar `cargo-insta`) e diffs coloridos. O que custaria: uma dependência de desenvolvimento com várias transitivas, um formato de arquivo que não é Markdown puro (o snapshot deixa de ser legível/renderizável como `.md`) e um segundo binário para o fluxo de revisão. O fluxo do projeto já é `git diff` (as microtarefas seguintes mudam a saída e o coordenador regrava na fusão), então o harness próprio (~300 linhas, só `std`) basta: os snapshots são exatamente o arquivo que o usuário receberia, e a revisão é `git diff`.
2. **Executável, não biblioteca.** O teste roda o binário (`CARGO_BIN_EXE_pdfsift`) com `-o <tmp>/<produtor>.md` e `-o <tmp>/<produtor>.json --json`, ou seja, o mesmo caminho de código que o usuário usa, incluindo cabeçalho, marcadores de página, avisos e escrita de imagens. Código de saída 4 (nenhum texto na seleção, decisão 0007) é aceito: a saída é escrita mesmo assim.
3. **Determinismo e independência da máquina.** Com `-o`, os links de imagem e o `images=`/`images_dir` são relativos (`chrome_assets/p001-01.jpg`, ADR 0004), e `source=` é só o nome do arquivo. Nenhum caminho absoluto, data ou hash de diretório temporário apareceu nos 68 arquivos (verificado com `grep` por `Users`, `Temp`, `X:/`, `/tmp`: só "Temperatura" casou). Por precaução, `normalize` troca o diretório temporário por `<tmp>` se um dia vazar, e converte CRLF em LF; o `.gitattributes` (`* text=auto eol=lf`) já mantém os snapshots em LF. Duas execuções seguidas dão os mesmos bytes (a segunda passou sem diferenças).
4. **Imagens.** As imagens são escritas (não `--no-images`) para que nomes, posição e alt fiquem cobertos; os bytes das imagens **não** são comparados (PNG reencodado poderia variar com a versão do encoder sem mudança de conteúdo; deixado de fora de propósito).
5. **Tempo.** As conversões rodam em paralelo (um processo por tarefa, tantas threads quanto núcleos): 34 PDFs × 2 saídas em 5,5–10 s no perfil de desenvolvimento. O teste mais lento da suíte continua sendo outro (23 s).
6. **Mensagem de falha legível.** Para cada arquivo diferente: a primeira linha diferente e até 6 linhas de cada lado do trecho alterado (prefixo e sufixo comuns removidos, então uma linha inserida aparece como uma mudança, não "tudo abaixo mudou"). A saída nova completa fica em `target/tmp/snapshots-new/<doc>/<produtor>.{md,json}` para `git diff --no-index`. Verificado alterando uma linha de `kitchen-sink/chrome.md` e criando um órfão: as duas falhas aparecem com a instrução de atualização.

## Limitações

- O teste é um só (`corpus_output_matches_snapshots`): uma mudança de saída mostra todos os arquivos afetados de uma vez, mas não dá para rodar um PDF isolado pelo filtro do `cargo test`.
- Os snapshots dos 4 PDFs de terceiros contêm o texto desses artigos; os PDFs já estão no repositório com a licença registrada em `tests/corpus/MANIFEST.toml`, então o texto extraído não muda a situação de redistribuição.
- Só a invocação padrão é coberta; opções como `--pages` e `--no-images` continuam testadas pelos testes de integração específicos.
