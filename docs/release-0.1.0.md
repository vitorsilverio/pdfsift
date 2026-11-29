# Release 0.1.0 (alfa): checklist

Preparação da primeira release **sem publicar nada**. Atualizado a cada commit da branch `agent/empacotamento`, para que o trabalho possa ser retomado.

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

## Pendente (agente)

- [ ] README em inglês; `llms.txt`
- [ ] `THIRD_PARTY_LICENSES` com o PDFium

## O que o usuário precisa fazer para publicar

(preenchido ao longo do trabalho)
