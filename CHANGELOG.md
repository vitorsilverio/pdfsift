# Changelog

All notable changes to pdfsift are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/) (before 1.0, minor versions may change the output format).

## [Unreleased]

## [0.2.0] - 2026-11-30

### Added
- Images are exported and referenced as `![caption](path)` in reading order: on stdout to `<tmp>/pdfsift/<name>-<hash>/` with absolute paths (named in the header comment), with `-o out.md` to `out_assets/` with relative paths. `--assets DIR` chooses the directory; `--no-images` writes no files and emits `[image: caption]`.
- JPEGs are copied unchanged; other images become PNG at native size, with an alpha channel when the image has transparency. Each distinct image is written once.
- Figure captions (`Figura 1:`, `Fig. 1.`, `Figure 2.`, or an unlabelled caption hugging the image) become the alt text and are not repeated as paragraphs; a tag `/Alt` that adds information becomes the image title.
- Decorative images (artifacts, tiny images, rules, ornaments repeated across pages) are dropped; content icons are kept.
- Vector figures and figures made of several images and labels are rendered as one PNG; their labels no longer become stray paragraphs.
- Scanned pages are detected (image covering the sheet or the text area, no visible text) and saved as an image (the original JPEG when the page is a single JPEG) with a warning; pages with an invisible OCR layer keep their text, marked as OCR.
- `dump --images` shows how each image is stored.

### Changed
- A blank page is reported as `<!-- pdfsift: page N has no text -->` instead of a "scanned?" warning.
- `pdfium-render` without default features; images are encoded with the `png` crate.

## [0.1.1] - 2026-11-29

### Fixed
- Footnote call marks and other superscript digits come out as Unicode superscripts (`frase.¹`, `¹ Notas…`, `10⁻³`) instead of being glued to the text (`frase.1`, `1Notas`). Typst marks are detected by their raised ink.

### Changed
- npm package is published as `@vitorsilverio/pdfsift`: the registry rejects the unscoped name as too similar to `pdfkit`. The installed command is still `pdfsift`.
- README and `llms.txt` list the published channels (the 0.1.0 README on crates.io, PyPI and npm still said "not released yet").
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

[Unreleased]: https://github.com/vitorsilverio/pdfsift/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/vitorsilverio/pdfsift/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/vitorsilverio/pdfsift/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/vitorsilverio/pdfsift/releases/tag/v0.1.0
