# pdfsift

**PDF → structured Markdown, built for LLM agents.** Headings, paragraphs, lists, tables and images — extracted with plain heuristics, no AI model, no network, one static binary.

> **Status: design phase.** Nothing to install yet. The design lives in [`docs/`](docs/).

## Why

When an agent is asked to "read this PDF", it usually reaches for `pdftotext`. That gives a flat stream of text: headings, lists and tables blur together, and images vanish. The alternatives are sending pages to a vision model (slow, expensive, can hallucinate) or installing a heavy Python/ML stack.

`pdfsift` sits in between: it reads the information already inside the PDF (font sizes and weights, positions, the outline, structure tags, embedded images) and turns it into the Markdown structures an LLM works well with.

```console
$ pdfsift report.pdf
<!-- page: 1 -->
# Annual Report 2025

## 1. Summary

Revenue grew 12% year over year, driven by…

- Expansion into three new markets
- Launch of the subscription tier

| Quarter | Revenue | Growth |
|---------|---------|--------|
| Q1      | 1.2M    | 8%     |

![Figure 1](report_assets/p001-img01.png)
```

## Planned usage

```sh
npx pdfsift file.pdf            # no install, via npm
uvx pdfsift file.pdf            # no install, via PyPI
pdfsift file.pdf -o out.md      # images go to out_assets/
pdfsift toc file.pdf            # just the outline, to navigate big files
pdfsift file.pdf --pages 10-20  # a slice, to fit a context window
pdfsift mcp                     # run as an MCP server
```

## What it is not

- Not OCR. Pages without a text layer are exported as images and flagged, so the agent can decide what to do.
- Not a layout-faithful renderer. Columns and positioning are dropped on purpose; the content and its structure are what matter.

## Documentation

| Doc | Content |
|---|---|
| [Vision & audience](docs/visao.md) | Problem, target audience, principles, non-goals |
| [Usage](docs/uso.md) | CLI interface, output format, exit codes, MCP |
| [Architecture](docs/arquitetura.md) | How PDFs work inside, the pipeline, the heuristics |
| [Distribution](docs/distribuicao.md) | Build targets, packaging channels, release process |
| [Adoption](docs/adocao.md) | How agents discover and choose a tool |
| [Test corpus](docs/corpus.md) | Where test PDFs come from, and their licenses |
| [Roadmap](docs/roadmap.md) | Phases and milestones |
| [Open questions](docs/questoes-abertas.md) | Undecided points |
| [Decisions](docs/decisoes/) | Architecture decision records |

Design docs are in Portuguese for now; user-facing docs will be in English.

## Development

```sh
scripts/fetch-pdfium.sh            # downloads PDFium into .pdfium/ (needs gh)
cargo run -- dump file.pdf         # inspect what the PDF engine sees
scripts/gen-corpus.sh              # regenerate test PDFs (pandoc, lualatex, typst, LibreOffice, Chrome)
```

PDFium is loaded at runtime from `PDFSIFT_PDFIUM`, next to the executable, from `.pdfium/<platform>/`, or from the system library path.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
