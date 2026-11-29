# Empacotamento e distribuição

Objetivo: **onde houver um agente, o pdfsift deve estar a um comando de distância**, de preferência sem instalação, sem sudo e sem compilar.

## Alvos de build

| SO | Arquiteturas | Observação |
|---|---|---|
| Linux | x86_64, aarch64 | musl estático: roda em qualquer distro, inclusive Alpine e containers mínimos |
| macOS | x86_64, arm64 | |
| Windows | x86_64, arm64 | MSVC |
| FreeBSD | x86_64 | Depois, se houver demanda |

**Ponto crítico:** o PDFium precisa estar linkado estaticamente para gerar um binário único. A disponibilidade de builds estáticos do PDFium para cada alvo (sobretudo musl e Windows arm64) precisa ser **verificada no spike** (ver [decisão 0002](decisoes/0002-motor-pdfium.md)). O plano B é distribuir o binário junto com `libpdfium` ao lado, carregada dinamicamente.

**Estado na 0.1.0 (alfa):** plano B. Cada pacote leva `pdfium/` (biblioteca `chromium/8179`, sha256 fixado em `scripts/bundle-pdfium.sh`, e suas licenças) ao lado do executável. Linux só glibc: um executável musl estático não faz `dlopen()`, então musl espera um PDFium estático. Os instaladores shell/powershell do dist copiam só o executável, por isso o projeto tem `scripts/install.sh` e `scripts/install.ps1` próprios; Homebrew e npm (do dist) e os wheels do PyPI (maturin, `.data/data/share/pdfsift/pdfium`) mantêm a biblioteca. Detalhes e passos de publicação: [release-0.1.0.md](release-0.1.0.md).

## Canais

### Fase 1: base (automatizada com `dist`)

[`dist`](https://opensource.axo.dev/cargo-dist/) (antigo cargo-dist) gera o workflow do GitHub Actions que compila todos os alvos e publica:

- **GitHub Releases:** binários `.tar.gz`/`.zip`, checksums SHA-256 e attestations de build (`gh attestation`).
- **Instaladores:** `curl -LsSf …/install.sh | sh` e `irm …/install.ps1 | iex`.
- **crates.io:** permite `cargo install pdfsift` e `cargo binstall pdfsift` (que baixa o binário pronto).

### Fase 2: canais "sem instalação" (os mais importantes para agentes)

Agentes quase sempre têm Node ou Python disponíveis.

- **npm:** permite `npx @vitorsilverio/pdfsift arquivo.pdf`. Segue o padrão usado por esbuild e biome: um pacote principal com `optionalDependencies` por plataforma (`@pdfsift/linux-x64`, `@pdfsift/darwin-arm64`…), cada uma contendo só o binário. Sem `postinstall`, sem download em tempo de instalação.
- **PyPI:** permite `uvx pdfsift` e `pipx run pdfsift`. Com `maturin` em `bindings = "bin"`, o binário é publicado em wheels por plataforma.

O escopo `@pdfsift` no npm precisa ser reservado (é uma organização gratuita).

### Fase 3: gerenciadores de pacotes

| Canal | Como | Dificuldade |
|---|---|---|
| Homebrew | Tap próprio (`dist` gera); depois o homebrew-core | Baixa; o core exige alguma popularidade |
| Scoop | Bucket próprio, depois o `extras` | Baixa |
| winget | PR no `microsoft/winget-pkgs` (automatizável) | Baixa |
| AUR | `pdfsift-bin` | Baixa |
| Nix | PR no nixpkgs | Média |
| conda-forge | Feedstock | Média |
| Docker | `ghcr.io/<owner>/pdfsift` (imagem `scratch` com o binário musl) | Baixa |
| Fedora | COPR, depois o repositório oficial | Média/alta |
| Alpine | aports | Média |
| Debian/Ubuntu | `.deb` nas releases (`cargo-deb`); empacotamento oficial é longo | Alta (o Debian exige empacotar todas as crates) |

### Fase 4: ecossistema de agentes

- **Registro MCP** e diretórios de servidores MCP.
- **Plugin/skill** para Claude Code e para outros clientes que adotarem o formato de Agent Skills.
- **Dev Container Feature**, para que o pdfsift já esteja nos ambientes de desenvolvimento.

## Processo de release

- **SemVer.** Até a 1.0, mudanças no formato de saída podem acontecer em versões *minor*. Depois da 1.0, o formato de saída é contrato.
- **Changelog** em `CHANGELOG.md` (Keep a Changelog).
- Uma tag `vX.Y.Z` dispara o pipeline: build → testes → GitHub Release → crates.io → npm → PyPI → atualização de tap e bucket.
- **MSRV** (versão mínima do Rust) documentada.

## Confiança e segurança

Pessoas que configuram agentes vão perguntar "isso é seguro?". As respostas precisam estar no README:
- Nenhum acesso à rede, nunca.
- Só lê o PDF de entrada e só escreve nos caminhos de saída indicados.
- Binários com checksums e attestations de proveniência.
- Licença permissiva.
- Fuzzing contra PDFs maliciosos.
