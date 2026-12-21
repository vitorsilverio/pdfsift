# Security

## Supported versions

Only the latest 1.x release gets fixes. Check it with `pdfsift --version` against the [releases page](https://github.com/vitorsilverio/pdfsift/releases).

## Reporting a vulnerability

Use GitHub private vulnerability reporting: open the repository's **Security** tab and choose **Report a vulnerability**, or go to <https://github.com/vitorsilverio/pdfsift/security/advisories/new>. Please do not open a public issue for a vulnerability.

## What pdfsift does and does not do

Every statement below can be checked against the source or the release configuration. Commands run from a clone of this repository.

**The program opens no network connections and launches no processes.**
- `grep -rnE "std::net|TcpStream|UdpSocket|Command::new|reqwest|ureq|hyper|curl" src/` finds nothing.
- `grep -rn "std::process" src/` finds only `std::process::exit` and `std::process::id` (the process's own exit code and id).
- `[dependencies]` in `Cargo.toml` are `anyhow`, `clap`, `pdfium-render`, `png`, `serde`, `serde_json` and `pulldown-cmark`. None is an HTTP or socket library. There is no `build.rs`.
- The PDF engine is PDFium, a prebuilt shared library (see next item). This claim is about pdfsift's own source; PDFium is not audited here.

**The one piece of code loaded from outside the executable is the PDFium library.** `src/engine.rs` (`candidates()` and `bind()`) looks for it, in order, at:
1. the path in the `PDFSIFT_PDFIUM` environment variable;
2. next to the executable, in `pdfium/` beside it, and in `../lib` and `../share/pdfsift` relative to it (symlinks resolved);
3. debug builds only: `.pdfium/<platform>/` in the current directory (guarded by `cfg!(debug_assertions)`);
4. the system library search path, except on Windows.

In release builds no lookup depends on the current directory, so running pdfsift in a directory that contains a planted `pdfium.dll` or `libpdfium.so` does not load it. The module comment at the top of `src/engine.rs` states this rule. Anyone who controls `PDFSIFT_PDFIUM` or the install directory can of course choose the library.

**The MCP server (`pdfsift mcp`) speaks JSON-RPC over stdin/stdout only.** `src/mcp.rs`: newline-delimited JSON-RPC 2.0 read from `io::stdin()` and written to `io::stdout()`; diagnostics go to stderr. It exposes four tools: `pdf_info`, `pdf_toc`, `pdf_search`, `pdf_to_markdown`. What it can touch:
- It reads the file whose `path` the client passes (absolute, or relative to the server's working directory). There is no path allow-list or sandbox: the client can name any file the user running the server can read, and a non-PDF is rejected by PDFium, not by a path check. Run the server with the privileges you are willing to give the client.
- `pdf_to_markdown` writes extracted images (PNG) to `<system temp dir>/pdfsift/<pdf name>-<hash>/` (`src/assets.rs`, `Assets::resolve`). The other three tools write nothing. `src/mcp.rs` (`tools()`) says so in a comment.
- It reads nothing else from the client and makes no outgoing request.

The command line writes only to stdout, to the `-o` file, and to the images directory (`<output name>_assets/` next to the `-o` file, `--assets DIR`, or the temp directory above); `--no-images` writes no image files.

**Release integrity.**
- GitHub build attestations are generated for the release archives: `github-attestations = true` in `dist-workspace.toml`, and the `Attest` step (`actions/attest`) in `.github/workflows/release.yml`. Verify a downloaded archive with `gh attestation verify <file> --repo vitorsilverio/pdfsift`.
- npm (`@vitorsilverio/pdfsift`) is published from `.github/workflows/release.yml` (`publish-npm`) through npm trusted publishing (OIDC, `id-token: write`, no stored npm token in that step), which signs a provenance statement linking the package to that workflow run (1.4.0 has one: `dist.attestations` in `npm view @vitorsilverio/pdfsift@1.4.0 --json`). After installing, `npm audit signatures` checks it.
- PyPI (`pdfsift`) is published from `.github/workflows/pypi.yml` with `pypa/gh-action-pypi-publish` and trusted publishing (`id-token: write`, no API token).
- crates.io (`pdfsift`) is published from `.github/workflows/crates.yml` with `rust-lang/crates-io-auth-action` (trusted publishing, no stored token).

**The bundled PDFium is pinned and checked.** `scripts/bundle-pdfium.sh` fixes the build (`TAG="chromium/8179"`, from [bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)) and a SHA-256 for each platform's archive, fails on a mismatch, and additionally runs `gh attestation verify ... --repo bblanchon/pdfium-binaries` when `gh` is installed and authenticated. The same pinned build is what `src/engine.rs` (`PDFIUM_BUILD`) expects.

**The install scripts verify a checksum before unpacking.** `scripts/install.sh` downloads `<archive>.sha256`, compares it with `sha256sum`/`shasum` of the archive and stops on a mismatch before `tar` runs. `scripts/install.ps1` does the same with `Get-FileHash` before `Expand-Archive`. The checksum comes from the same release as the archive, so it detects a corrupted or mismatched download, not a compromised release; for that use the attestation above.

## Scanner findings

A third-party scanner (OX Radar) flagged version 1.3.0 in the MCP Registry with a HIGH finding, "Background loop that runs commands received from a remote server".

- **Cause.** `evals/agents/run_openrouter.py`, a script for evaluating AI agents. It called the OpenRouter API in a loop and ran pdfsift with the arguments the model returned. It existed only in the git repository at tag `v1.3.0`. It was never part of the program, the release archives, or the npm, PyPI, crates.io or Homebrew packages. A second evaluation helper, `evals/agents/opencode_sandbox.py`, was moved with it.
- **Fix.** Both files moved to the separate repository [pdfsift-eval](https://github.com/vitorsilverio/pdfsift-eval) in [PR #2](https://github.com/vitorsilverio/pdfsift/pull/2). Release 1.4.0 is the first version without them; the program and packages are otherwise the same as 1.3.0 (see `CHANGELOG.md`).
- **Check it yourself.**
  - `git ls-tree -r --name-only v1.3.0 evals/agents/ | grep -E "run_openrouter|opencode_sandbox"` lists both files at 1.3.0 (run `git fetch --tags` first).
  - `git ls-tree -r --name-only v1.4.0 evals/ | grep -E "run_openrouter|opencode_sandbox"` prints nothing.
  - `git grep -n -E "subprocess|urlopen|requests\." v1.4.0 -- ':!*.md'` still matches, honestly: the remaining `evals/*.py` scripts (`bench.py`, `compare.py`, `answerability.py`, `linebreaks.py`, `third_party.py`, `agents/verify_gold.py`) use `subprocess` to run `pdfsift` or `pdftotext` on local PDFs and score the output. None imports a network library (`git grep -n -i -E "urllib|socket|http\.client|aiohttp|import requests" v1.4.0 -- 'evals/*.py' 'evals/**/*.py'` finds nothing). `agents/score.py` only mentions `run_openrouter.py` in a docstring. These scripts are in the repository only, not in any package.
  - Shell scripts in `scripts/` use `curl`/`wget` to download releases and PDFium (installers, `bundle-pdfium.sh`); they are not part of the program.
