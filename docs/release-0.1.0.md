# Release 0.1.0 (alfa)

**Publicada em 2026-11-29.** Este arquivo foi o checklist da preparação; abaixo do resumo fica o registro do que foi feito, útil como roteiro das próximas versões.

## Publicado

| Canal | Nome | Verificado depois de publicar |
|---|---|---|
| GitHub Release | [`v0.1.0`](https://github.com/vitorsilverio/pdfsift/releases/tag/v0.1.0): 6 arquivos com PDFium, `.sha256`, attestations, `install.sh`, `install.ps1` | zip Windows x64 e `.tar.xz` Linux x64 (no ensaio, mesmos builds) |
| crates.io | `pdfsift` 0.1.0 (só o código; PDFium à parte) | página da crate |
| PyPI | `pdfsift` 0.1.0, 6 wheels, por trusted publishing | wheel manylinux x64 em Docker (no ensaio) |
| npm | **`@vitorsilverio/pdfsift`** 0.1.0 | `npx @vitorsilverio/pdfsift` no Windows x64 |
| Homebrew | `vitorsilverio/tap/pdfsift` (fórmula gravada pelo workflow) | não testado (sem macOS) |

- **Nome no npm:** o registro recusou `pdfsift` ("too similar to existing package pdfkit"). As próximas releases já publicam com escopo (`npm-scope = "@vitorsilverio"` no `dist-workspace.toml`); a 0.1.0 foi publicada pelo workflow avulso `npm-republish.yml`, que baixa o pacote npm da release e troca o nome. O npm mostrou `0.0.0-stage` por alguns minutos antes de liberar a `0.1.0`.
- **Não testados em máquina real:** macOS (arquivos, Homebrew, wheels), Linux arm64, Windows arm64, `uvx`.
- **Trusted publishing** (2026-11-29): npm pelo job `publish-npm` do `release.yml` (edição manual, `allow-dirty = ["ci"]`), crates.io pelo `crates.yml` (environment `crates-io`, só `main`). O `NPM_TOKEN` fica como reserva até a 0.1.1 publicar sem ele; depois, apagar o segredo e o token no npm, e revogar o token local do crates.io (`cargo logout`).
- **Pendências:** `cargo binstall`; atribuições das crates Rust. `CHANGELOG.md` criado.

## 0.1.1 (2026-11-29)

Primeira release sem tokens: npm e crates.io por trusted publishing, PyPI idem. Dois tropeços registrados:
- **npm `E403 OIDC permission denied for this action`:** trusted publishers criados depois de 03/09/2026 só permitem `npm stage publish` por padrão; foi preciso marcar **Allow npm publish** em *Allowed actions*. O usuário também ativou "Require two-factor authentication and disallow bypass 2FA tokens". `NPM_TOKEN` apagado do repositório.
- **Build local desatualizado:** depois do merge, o `cargo` considerou o binário da `main` atualizado e o teste novo falhou; `cargo clean -p pdfsift` resolveu. Antes de publicar, rodar os testes depois de um build limpo.

## Como publicar a próxima versão

0. **CI verde** no último commit da `main` (workflow "CI": `test` nos três sistemas e `msrv`; ver `docs/distribuicao.md`). Sem isso, não taguear. A CI cobre o que o passo 0b aproximava localmente.
0b. Opcional, antes de empurrar: conferir que compila fora do Windows (a máquina de desenvolvimento só testa Windows; a 0.6.0 quebrou na CI por um `c_ulong`, que tem 32 bits no Windows e 64 no Unix): `rustup target add x86_64-unknown-linux-gnu aarch64-apple-darwin` uma vez, depois `cargo clippy --all-targets --target <alvo> -- -D warnings` para cada um (não precisa de linker).
1. Subir a versão em `Cargo.toml`, `Cargo.lock`, `README.md`, `llms.txt` e `server.json` (as três ocorrências), atualizar o `CHANGELOG.md`, commit na `main`.
2. Ensaio opcional: PR com `pr-run-mode = "upload"` (+ `dist generate`), fechado sem merge.
3. `git tag vX.Y.Z && git push origin vX.Y.Z`: GitHub Release, Homebrew e npm.
4. Workflow "PyPI" manual na `main`, com `publish` marcado.
5. Workflow "crates.io" manual na `main`, com `publish` marcado (trusted publishing).
   Disparar os dois com `--ref main`, **não com a tag**: o environment `crates-io` só aceita a `main`, e disparar na tag falhou na 1.3.0 e na 1.4.0 ("not allowed to deploy to crates-io due to environment protection rules"). A `main` precisa estar no commit da tag.
   `gh workflow run crates.yml --ref main -f publish=true && gh workflow run pypi.yml --ref main -f publish=true`
6. Conferir cada canal. Se o "Release" falhar com um job `cancelled` e a anotação "The job was not acquired by Runner of type hosted" (falta de runner macOS arm64 no GitHub, aconteceu na 1.4.0), `gh run rerun <id> --failed` resolve: o npm e o Homebrew só publicam depois que todos os builds passam.
7. Registro MCP: `mcp-publisher publish` na raiz (`C:\Users\user\tools\mcp-publisher\mcp-publisher.exe`), só depois de a versão estar no npm e no PyPI. Se der 401 `token_expired`: `mcp-publisher login github` (fluxo de dispositivo, interativo).

## Registro da preparação

## Feito

- [x] **Broken pipe** em `dump` e `blocks`: `outln!` (em `main.rs`) chama `convert::print_line`, que encerra com status 0 quando o pipe fecha. Teste: `tests/broken_pipe.rs` (falhava antes da correção).

- [x] **Busca do PDFium** (`src/engine.rs`): ao lado do executável (também com symlink resolvido: Homebrew/npm), `../lib`, `../share/pdfsift` (onde o Homebrew põe arquivos extras do arquivo). O `.pdfium/` do diretório atual só em build debug, e sem fallback de sistema no Windows: carregar uma biblioteca é executar código, e o `LoadLibrary` procura no diretório atual (risco de DLL planting com PDFs não confiáveis). Erro "PDFium library not found" agora diz de onde baixar (build `chromium/8179`, plataforma) e lista os caminhos procurados.
- [x] **Cargo.toml**: `include` só com `src/`, licenças, README e lockfile. `cargo package` verificado: crate de 98 KB (sem os PDFs de teste nem os docs).

- [x] **dist 0.34.0** (`dist-workspace.toml`, `.github/workflows/release.yml` gerado, **nunca executado**):
  - Alvos: `x86_64`/`aarch64` Linux gnu, `x86_64`/`aarch64` macOS, `x86_64`/`aarch64` Windows MSVC. Runners escolhidos pelo dist: macos-15, macos-15-intel, ubuntu-22.04, ubuntu-22.04-arm, windows-2022; o Windows arm64 é compilado em cruz no ubuntu-22.04 dentro do container `messense/cargo-xwin`.
  - **Sem musl**: o PDFium tem build musl, mas um executável musl estático não consegue fazer `dlopen()`. Só depois de um PDFium estático (ou de um build musl dinâmico, que exige o loader do musl instalado).
  - **PDFium no arquivo**: `.github/build-setup.yml` (inserido pelo dist antes do `dist build`) roda `scripts/bundle-pdfium.sh <target> pdfium`, que baixa o `chromium/8179` da plataforma, confere o sha256 fixado no script (tirado de downloads cuja attestation foi verificada) e, com `gh` autenticado, a attestation de novo. `include = ["pdfium/", "THIRD_PARTY_LICENSES"]` põe no arquivo `pdfium/` (biblioteca, `LICENSE`, `licenses/`, `VERSION`) ao lado do executável; o `engine.rs` procura em `<exe>/pdfium/`.
  - **Instaladores**: `homebrew` (tap placeholder `vitorsilverio/homebrew-tap`; o Homebrew joga os arquivos extras em `share/pdfsift/`, que o `engine.rs` procura) e `npm` (o pacote do dist baixa o arquivo inteiro do GitHub no `postinstall`, então o `pdfium/` vai junto). **Os instaladores shell/powershell do dist foram descartados**: eles copiam só o executável, sem o `pdfium/`. No lugar, `scripts/install.sh` e `scripts/install.ps1` (publicados como arquivos extras da release) baixam o arquivo, conferem o `.sha256`, desempacotam tudo em `~/.local/share/pdfsift` (link em `~/.local/bin`) ou `%LOCALAPPDATA%\pdfsift` (no PATH do usuário).
  - Attestations do GitHub para todos os arquivos; sem auto-updater.
- [x] **Verificado localmente**: `dist plan`; `dist build` do `x86_64-pc-windows-msvc` (zip com `pdfium/`); `install.ps1` contra um servidor HTTP local, e o `pdfsift.exe` instalado converte um PDF sem `PDFSIFT_PDFIUM`. Linux x86_64 em Docker (`rust:1.93-bookworm`): binário + `bundle-pdfium.sh` num `.tar.xz` com o layout do dist, `install.sh` (via `file://`), conversão e `dump | head` funcionam; sem o `pdfium/`, aparece o erro acionável. O binário Linux exige glibc ≥ 2.34 (Ubuntu 22.04+, Debian 12+, RHEL 9+); o PDFium em si só pede 2.16.

- [x] **PyPI** (`pyproject.toml`, maturin `bindings = "bin"`): o PDFium vai em `pdfsift-0.1.0.data/data/share/pdfsift/pdfium/`, que o instalador do wheel põe em `<prefix>/share/pdfsift/pdfium/` (o executável fica em `<prefix>/bin` ou `Scripts\`; o `engine.rs` procura `../share/pdfsift/pdfium`). Funciona igual em venv, `--user` e instalação de sistema, sem pôr uma `.so` no `bin/`. Workflow `.github/workflows/pypi.yml`, **só manual** (`workflow_dispatch`, com `publish` desmarcado por padrão), wheels para os 6 alvos, manylinux 2_17, publicação por trusted publishing. Sem sdist (não teria o PDFium). Verificado: `maturin build --release` no Windows gera `pdfsift-0.1.0-py3-none-win_amd64.whl` (4,9 MB); instalado num venv, o `pdfsift.exe` converte um PDF sem `PDFSIFT_PDFIUM`.

- [x] **README** em inglês (canais marcados "coming with 0.1.0", uso, comparação com o `pdftotext` dos achados 011 e 013, limitações, segurança) e **`llms.txt`**.
- [x] **`THIRD_PARTY_LICENSES`** com a seção do PDFium: lista de componentes e os textos de `LICENSE` e `licenses/` do arquivo do pdfium-binaries (freetype.txt convertido de Latin-1). O mesmo `licenses/` vai em `pdfium/` dentro de cada pacote.
- [x] **`pdfium/README.txt` versionado**: o pacote npm do dist é um artefato *global* (feito sem o passo de bundle) e também copia o `include`; sem a pasta, o `dist build --artifacts=global` falha. `dist build --artifacts=global` verificado: `install.sh`, `install.ps1`, `pdfsift.rb`, `pdfsift-npm-package.tar.gz`, `sha256.sum`.
- [x] `cargo publish --dry-run` passa. Merge do `main` (tabelas, achado 013) feito; README atualizado.

## Pendente (opcional, antes ou depois da 0.1.0)

- [ ] `CHANGELOG.md` (o `docs/distribuicao.md` pede Keep a Changelog).
- [ ] Atribuições das crates Rust (`cargo-about`) no `THIRD_PARTY_LICENSES`; hoje há só a frase remetendo ao `Cargo.lock`.
- [ ] `cargo binstall pdfsift` acharia o arquivo do dist mas instalaria só o executável (sem `pdfium/`), e o usuário veria o erro "PDFium library not found". Dá para configurar `[package.metadata.binstall]` depois, ou embutir o PDFium no executável (decisão de projeto: exigiria extrair a biblioteca para um cache no disco).
- [ ] npm: o pacote do dist baixa o arquivo do GitHub no `postinstall` (rede na instalação, quebra com `--ignore-scripts`). O padrão esbuild (pacotes `@pdfsift/<plataforma>` em `optionalDependencies`) não é suportado pelo dist; fica para a fase 2.

- [ ] **npm trusted publishing** logo após a 0.1.0 (o `NPM_TOKEN` granular expira em 90 dias, criado em 2026-11-29 → vence ~2027-02-27): o usuário cadastra o trusted publisher em npmjs.com → pacote `pdfsift` → Settings (repositório `vitorsilverio/pdfsift`, workflow `release.yml`); o Claude adapta o job de npm do workflow (`id-token: write`, npm ≥ 11.5.1, sem `NODE_AUTH_TOKEN`) e depois o segredo é apagado.

## Não verificado (só a CI vai dizer)

- O workflow `release.yml` e o `pypi.yml` **nunca rodaram**. Em particular: macOS (carregar `libpdfium.dylib` de `pdfium/`, assinatura ad hoc no arm64; o Homebrew mexe em dylibs dentro do keg), Linux aarch64, o Windows arm64 compilado em cruz no container `messense/cargo-xwin` (o passo de bundle precisa de `curl` e `sha256sum` lá dentro), e os containers manylinux do maturin.
- `install.sh` no macOS (testado só no Linux), o fluxo do npm (`postinstall`), `uvx` (testado só `pip install` do wheel num venv no Windows).

## Contas configuradas (2026-11-29)

- [x] Nomes livres em crates.io, npm e PyPI (conferidos pelo usuário e pela API)
- [x] Tap `vitorsilverio/homebrew-tap` criado (público)
- [x] Segredos `HOMEBREW_TAP_TOKEN` (fine-grained, só o tap) e `NPM_TOKEN` (granular, 90 dias)
- [x] PyPI: pending trusted publisher (`pypi.yml`, environment `pypi`); environment `pypi` criado, só a branch `main`
- [x] crates.io: token de 30 dias (publish-new/update, só `pdfsift`) no `cargo login` local
- [x] Ensaio na CI sem publicar (PR #1, fechado sem merge; `pypi.yml` com `publish` desmarcado): os 6 arquivos do dist e os 6 wheels compilaram, todos com o PDFium dentro (3,3–5,0 MB). Testados: zip Windows x64 (aqui, sem `PDFSIFT_PDFIUM`), `.tar.xz` Linux x64 e wheel manylinux x64 em Docker (`python:3.12-slim-bookworm`), inclusive `dump | head` com saída 0. Não testados em máquina real: macOS, Linux arm64, Windows arm64, `npx` e `uvx`.

## Passos usados na 0.1.0

1. **Nomes** (não reservei nada): conferir se `pdfsift` está livre no crates.io (`cargo search pdfsift`), no npm (`npm view pdfsift`) e no PyPI (`pip index versions pdfsift` ou a página do projeto). Se algum estiver tomado, trocar `name` no `Cargo.toml`/`pyproject.toml` (o npm usa o nome da crate) e rodar `dist generate`.
2. **Tap do Homebrew**: confirmar o nome (placeholder `vitorsilverio/homebrew-tap`, em `dist-workspace.toml` e no README como `vitorsilverio/tap/pdfsift`), criar o repositório, e rodar `dist generate` se mudar.
3. **Segredos no repositório `vitorsilverio/pdfsift`**: `HOMEBREW_TAP_TOKEN` (token com escrita no tap) e `NPM_TOKEN` (token de automação do npm).
4. **PyPI**: criar o environment `pypi` no GitHub e cadastrar no pypi.org um *pending trusted publisher* (projeto `pdfsift`, workflow `pypi.yml`, environment `pypi`).
5. **Revisar e fazer merge** de `agent/empacotamento` no `main`, e dar push. Num PR, o `release.yml` roda só o `dist plan`. Para ver os 6 builds sem publicar, dá para pôr temporariamente `pr-run-mode = "upload"` no `dist-workspace.toml` (+ `dist generate`) e baixar os artefatos do PR; e rodar o `pypi.yml` manualmente com `publish` desmarcado.
6. **Release**: `git tag v0.1.0 && git push origin v0.1.0`. O dist compila, cria a GitHub Release (arquivos, `.sha256`, attestations, `install.sh`, `install.ps1`) e publica o Homebrew e o npm.
7. **PyPI**: rodar o workflow "PyPI" manualmente com `publish` marcado.
8. **crates.io**: `cargo publish` (a crate não inclui PDFium; o README explica como obtê-lo).
9. Testar cada canal: `npx pdfsift x.pdf`, `uvx pdfsift x.pdf`, `brew install vitorsilverio/tap/pdfsift`, o `curl … install.sh | sh` e o `irm … install.ps1 | iex`.
