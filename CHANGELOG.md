# Changelog

All notable changes to pdfsift are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/) (before 1.0, minor versions may change the output format).

## [Unreleased]

### Changed
- npm package is published as `@vitorsilverio/pdfsift`: the registry rejects the unscoped name as too similar to `pdfkit`. The installed command is still `pdfsift`.
- README and `llms.txt` list the published channels; the 0.1.0 README on crates.io, PyPI and npm still says "not released yet".
- Releases publish to npm and crates.io through trusted publishing (no stored tokens).

## [0.1.0] - 2026-11-29

First alpha.

### Added
- `pdfsift <file.pdf>` converts a PDF to Markdown on stdout, with `-o`, `--pages`, `--no-page-markers` and `-q`.
- Reading order with column detection, including nested layouts and full-width tables or figures inside two-column pages.
- Running headers, footers and page numbers removed (repetition across pages, page-number sequence, and `/Artifact` pagination marks).
- Line-end hyphenation undone using producer signals (ActualText, soft hyphens) and word evidence; ligatures normalized.
- Headings with levels from the outline, the structure tags or the typography.
- Paragraphs joined across column and page breaks.
- Bulleted and numbered lists with nesting; monospace blocks as fenced code.
- Simple tables as GFM pipe tables with alignment; merged cells or uncertain grids as a laid-out code block.
- Page markers (`<!-- page: N -->`) and a source comment; deterministic output; no panic on a closed pipe.
- Debug commands `dump` (objects, marks, ActualText, structure tree, characters) and `blocks` (layout regions and blocks).
- Prebuilt binaries for Linux, macOS and Windows (x86_64 and arm64) with PDFium bundled, on GitHub Releases, PyPI, npm and Homebrew; source on crates.io.

[Unreleased]: https://github.com/vitorsilverio/pdfsift/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/vitorsilverio/pdfsift/releases/tag/v0.1.0
