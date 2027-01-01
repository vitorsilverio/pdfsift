# Changelog

All notable changes to pdfsift are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/) (since 1.0.0 the output format in `docs/usage.md` changes only in a major version; before 1.0, minor versions could change it).

## [Unreleased]

## [1.4.1] - 2027-01-01

### Added
- `SECURITY.md`: how to report a vulnerability, verifiable statements about what pdfsift does and does not do (network, processes, the PDFium library, the MCP server, release verification) and the explanation of the scanner finding on 1.3.0.

### Fixed
- The first or last row of a table is no longer lost when the table reaches the top or the bottom of the page. In a table with padded rows every row is as isolated as a running head, so a row that another page repeats at the same place (a header, or a data row that differs only in its digits) was taken for a page header or footer. An edge row that steps like the rows next to it now stays when it is on their columns, or when its numbers change from page to page and do not follow the page number. Running heads and feet with a page number are left out as before, also one row away from a table.
- Tables: a column with a header and no value on the page (`Visto` left blank, a wide report whose `LACRE` applies to a few rows only) no longer turns the whole table into a code block: it comes out as a grid with that column empty. Before, its boundaries had no row with text on both sides and were rejected. Accepted only when the first row has a label in every column but the first, a cell gap away from the labels beside it, and the columns with values around it pass the usual test.
- Tables with a filled rectangle per cell (JasperReports) and three empty cells or more were taken for a vector figure, so the page's table came out as a picture and its text was lost from the Markdown (kept as a comment with `--no-images`). Empty cells of a row that has three cells with text or more no longer count as shapes of a drawing. A row of totals drawn that way comes out as text too.

## [1.4.0] - 2026-12-21

### Changed
- The agent evaluation runners (`evals/agents/run_openrouter.py`, `evals/agents/opencode_sandbox.py`) moved to the separate repository [pdfsift-eval](https://github.com/vitorsilverio/pdfsift-eval). They call model APIs in a loop and run pdfsift for the model, which a security scanner of the MCP Registry entry reported as a remote-command loop; none of it was ever part of the program or its packages. The program, its output and the packages are the same as 1.3.0.

## [1.3.0] - 2026-12-10

### Changed
- A layout block (a table shown as fenced text) that continues across a page break is now printed in one piece per page, each after its own `<!-- page: N -->` marker, with the columns of the whole block; before, it came out whole on its first page, so a citation of the later rows named the wrong page. Same rule as grids since 1.1. JSON: one `table_layout` node per piece, the later ones `continued: true`, as for `table` (additive).
- Same output on every operating system for PDFs whose fonts are referenced by name and not embedded (Arial, Times, Helvetica, Courier): PDFium now draws them with the fonts built into it on every platform, as it already did on Linux, instead of asking the operating system for a substitute whose metrics differ per machine. Output on Linux does not change; on Windows (and macOS) it changes for such PDFs, to what Linux gave. `PDFSIFT_SYSTEM_FONTS=1` restores the old lookup, for diagnosis.

## [1.2.0] - 2026-12-10

### Added
- `find`: a hit names the page number printed on its page when it differs from the position in the file: `p.25 (printed 23) · …`, JSON `printed_page` (additive). It comes from the document's `/PageLabels`, or else from a lone numeral among the page's running headers and footers (which the conversion leaves out). A question about "page 23" of a report usually means the printed number; before, an agent had to re-read the page with another tool to see it.

## [1.1.2] - 2026-12-08

### Changed
- `find` on a wide table (more than 6 columns): when a term names a column in the header, the hit shows the row label and that column, also when another term matched the row label (`find p60-279.pdf Gini 1996` gives `| 1996 | 0.455 |`, not 19 columns to count).
- `find`: a table without a caption takes the sentence ending with a colon right before it as its caption in the hit (`A married individual … and are:`), so look-alike tables can be told apart (JSON: `caption`).

## [1.1.1] - 2026-12-08

### Changed
- `find`: when a phrase has no hits (`"channel 13"` against `Channel No. 13`), the message says how to search its words as separate terms (CLI command, or the MCP `query` array).

### Fixed
- A table caption that the PDF's structure tree puts in one cell of the table's top row (`| | | | Table 3.2.1.4-3. HIRS/3 … |`, NOAA KLM guide) comes out as the caption before the table, and the next row is the header.
- Two label rows with dot leaders and their values (`65 or older or blind . . . . $2,050`) become a table like longer ones; before, the values came out in a paragraph of their own, away from their labels (IRS 1040-ES 2026 p. 2). Tables of three rows or more keep the usual rules.

## [1.1.0] - 2026-12-08

### Added
- JSON: a `table` item that continues a table from the previous page has `"continued": true` (additive, like lists and quotes); `find` uses it to give the continuation its table's caption and header.
- `pdfsift find <file.pdf> <term>... [--pages SPEC] [--max N] [--json]` and the MCP tool `pdf_search`: where a term appears, with its page, section path and the smallest useful unit (the sentence, the list item, or for a table the caption, header row and matched row). Case- and accent-insensitive, several terms OR-ed and ranked by how many they contain, searching the same text as the conversion. `find --json` is described by `#/$defs/find` in the schema.
- `--line-breaks sentence` (MCP: `line_breaks`): opt-in that puts one sentence per line inside paragraphs, list items, quotes and footnotes, so `grep` returns about half the characters. The rendered Markdown is identical and the default (`joined`) output is unchanged byte for byte; JSON is unaffected.

### Changed
- Dot leaders (`INTRODUCTION . . . . . . 1`, `Atlanta, GA . . . . 88,378`, `Satellites........`) are left out of paragraphs and layout tables; columns stay aligned. The layout stages still see them, so tables are detected as before. Census P60-279 is 8.4% fewer tokens, the 1040-ES 9.2%, the corpus 2.4%.
- `find`: a caption hit of a small layout table (1,200 characters or less) prints the table under it, aligned: the caption alone never holds the value asked for.
- `find` in tables: a group label row (`| Data Sample Pulse from MIRP | |`) heads the rows below it in their section path, so `find "Data Sample Pulse" Rate` ranks and shows `Rate | 39.936 kpps` under its group.
- `find` in layout tables (kept as a code block): a term found in the column header (even broken over several lines: `Black` / `or` / `African` / `American`) ranks the rows of that table, and the hit prints the header with the row, aligned, so it shows which column each number is under. A header split from its rows into a separate block is joined back.
- `find`: section levels shared by every hit shown are printed once (`all under: …`) instead of opening each hit line; a query term found only in a hit's section path now helps its rank.
- Agents are steered to the cheapest route: `info` suggests `pdfsift find <file> <term>` first (MCP: `pdf_search`), the MCP descriptions of `pdf_info` and `pdf_to_markdown` say to search for a specific fact before converting, and the Agent Skill and AGENTS.md snippet in `integrations/` teach find → `--pages` for questions and info → toc → `--pages` for reading.

### Fixed
- Known limit: PDFs whose fonts are not embedded are drawn by PDFium with a system font, so their output can differ slightly between Windows, Linux and macOS (still deterministic on each).
- A grid table that continues on the next page keeps each row on its own page: the rows of the next page come after its `<!-- page: N -->` marker, as a table of their own (the header repeated when the source repeated it, otherwise its first row is the header row, as when the page is converted alone), instead of inside the first page's table, so `find` and `--json` cite the right page (NOAA KLM guide: channels 10-20 of the HIRS/3 table are on p. 13, not p. 12). In `--json` that is one `table` item per page. Tables shown as a code block stay whole on their first page.
- A layout table whose column header and data rows were two code blocks (GPO Economic Indicators: the unemployment-rates and balance-of-payments tables) is one block again: a header of words followed, within 3 em, by at least three rows of numbers over the same width is joined.
- Tables: a bold group label between the rows of a key-value table (NOAA KLM guide p. 4: `Commands`, `A/D Conversion`, `Data Sample Pulse from MIRP`) is kept in place as a group row (`| Commands | |`) instead of coming out as a heading after the table, so each row stays under its group.
- `pdfsift toc` (and MCP `pdf_toc`) checks every outline destination against the page text and corrects the ones whose title is elsewhere: a paper whose cover page was prepended after the bookmarks were made (every entry one page early, the appendices pointing into the body) now gets the right pages and ranges. The comment reports `N destinations corrected against the page text`; `toc --json` has the additive `corrected` field when N > 0. Ambiguous or missing titles keep the outline's page.
- Words made only of unmapped glyphs (two or more U+FFFD: leaders drawn with a dot glyph that has no Unicode) are dropped; GPO Economic Indicators loses 1,119 lines of `�` and its tables are detected again.
- De-hyphenation: a single line-end hyphen kerned into its own text object no longer switches the whole document to "hyphens are separate objects". That switch kept every in-run hyphen (`Rep-resentatives`, `addi-tional`, `environ-mental` in a US public law); the document convention now needs a strict majority of line-end hyphens in objects of their own, otherwise the lexical rules decide.
- Table cells: a leader written as one run of four or more dots (`New Construction ........`) is dropped too.
- Leader dots no longer become table columns: the due dates of Form 1040-ES came out as `| 1st payment | . | . | … | April 15, 2026 |` (19 columns) and are now `| 1st payment | April 15, 2026 |`; a run of leader dots at the end of a cell (`Alabama . . . . . .`) is dropped too. A column of `.` under a header label ("not available" in statistics tables) stays.
- A repeated footer that carries real content (a footnote with a data statement and a DOI, repeated on every page of a Zenodo article) is no longer dropped entirely: its first occurrence stays in the output and only the repetitions are removed. Running titles, journal lines, copyright lines and page numbers are still removed.
- Tables whose caption or notes are a cell spanning every column (tagged PDFs such as U.S. Census reports) no longer repeat that text in every cell: the caption comes out as a paragraph before the table, the notes as a paragraph after it, and a section label spanning the row stays in its first column. On the Census income report this cuts the Markdown by 44%. In `--json`, the notes are in the new `notes` field of a table.

## [1.0.0] - 2026-12-03

First stable release: the output format (Markdown, JSON with `"schema": 1`, warnings and exit codes, as written in `docs/usage.md`) is frozen. From now on a change to it needs a new major version; heuristic quality keeps improving in minor and patch releases. Includes the changes prepared as 0.7.1, which was not published.

### Fixed
- Google Docs exports: two-line running headers and footers are removed (each page edge is read as a short stack of lines), bold-free numbered list items that the tags and outline call headings stay list items, and a first-line indent up to 3.5 em no longer splits a paragraph.

### Changed
- The usage guide and output contract are now in English, in `docs/usage.md`.
- The npm package carries `mcpName` and the README the `mcp-name` marker, for the official MCP Registry (`io.github.vitorsilverio/pdfsift`).

## [0.7.0] - 2026-12-02

The 1.0 candidate: the output contract is written down, and quality and speed are measured on real third-party PDFs.

### Added
- The full output contract in `docs/uso.md`: every Markdown construct and JSON field, with what 1.0 freezes and what may still improve.
- JSON: a `list` or `quote` that continues from the previous page has `"continued": true`, and a list item's paragraph that falls on the next page stays in the list instead of becoming a separate `paragraph`. A scanned page's image has `alt: "page N (scanned)"`, as in the Markdown.
- `info` suggests running OCR when there are scanned pages without a text layer.
- Tagged tables that cross a page break are joined from the tag rows: the header comes once and wrapped cells stay whole. Empty tag cells count, so a table with an empty column (a colour key, icons) is a GFM table instead of a laid-out block.
- 8 third-party PDFs (IRS, Census, Word, Google Docs, slide decks) with an automatic comparison against `pdftotext` (`evals/third_party.py`) and a speed benchmark (`evals/bench.py`).
- CI on Linux, macOS and Windows for every push.

### Changed
- Every warning and error follows one form: the file as given, what happened, then what to do (`error: x.pdf: encrypted; rerun with --password <password>`). The 77 messages and the `--help` texts are pinned by a test.
- The minimum supported Rust is 1.88 (1.85 never built).

### Fixed
- The same PDF now gives the same output on every platform: a table with rotated headers depended on the system's substitute font.
- PDFium lists a tag element's content IDs on every page it touches, so a repeated table header took a cell of the next page.

## [0.6.0] - 2026-12-02

Robustness and the output contract on the way to 1.0 (decision 0010).

### Added
- `"schema": 1` as the first key of `--json`, `info --json` and `toc --json`, and a published JSON Schema (`docs/schema/pdfsift.schema.json`). Consumers should ignore fields and item types they do not know.
- Encrypted PDFs (RC4, AES-128, AES-256): a file whose user password is empty opens without `--password`, which is the common case. `--password` works on every command, a wrong password is dropped with a warning when the file opens without one, and a file whose permissions forbid copying text is converted with a warning. `info` reports `password_required` and `copy_restricted`.
- Rotated pages: `/Rotate` 90/180/270, offset MediaBox/CropBox and pages drawn sideways are read upright. Text outside the CropBox is dropped, and turned text in the margins (the arXiv side stamp) is treated as page furniture.
- Google Docs exports and other documents with loose line spacing: paragraphs at 1.5 spacing stay whole (the line pitch is measured from wrapped lines); ruled tables with padded cells become GFM tables, from the tags or from boxed rules; a display fraction comes out in linear form, `X = ((a) / (b)) × 100`.
- Watchdog: a PDF that stalls the PDF engine is stopped after 60 s without progress on a page, with an error (`PDFSIFT_STALL_SECS` changes the limit, 0 turns it off).
- Math letters (bold, italic, sans-serif and monospace letters and digits from the Unicode Mathematical Alphanumeric block) come out as plain letters: `𝑇𝑜𝑡𝑎𝑙` → `Total`. Script, fraktur and double-struck are kept.

### Fixed
- Characters above U+FFFF (math letters, emoji) were dropped: PDFium reports them as UTF-16 surrogate pairs.
- `dump` crashed (stack overflow) on a cyclic outline and recursed without limit through forms that draw themselves.
- Pages with tens of thousands of characters no longer take quadratic time in line grouping, footnote detection and column detection.
- A tagged table whose geometry is uncertain uses the tag grid whenever every row has a cell in every column.

### Internal
- Snapshot tests of the Markdown and `--json` of the whole corpus (`PDFSIFT_UPDATE_SNAPSHOTS=1` to accept a change).
- Fuzzing of the pure stages and of the whole pipeline with mutated and hand-made hostile PDFs.

## [0.5.0] - 2026-11-30

### Added
- Merged cells: tagged tables (`TR`/`TD` with `/ColSpan`, `/RowSpan`) are rebuilt from the tag tree and come out as a flattened GFM table, the merged value repeated in every cell it covers (ADR 0006).
- Multi-level headers are joined top to bottom with ` / ` (`With Reverb / SIG ↑`); without tags, a group label centred over its columns (or underlined by a `\cmidrule`) is detected from the geometry.
- Table captions (`Table 1:`, `TABLE II`, `Tabela 2 –`, or an unnumbered italic/centred line) come out as a paragraph right before their table, also when printed below it; JSON tables carry `caption`.
- Vector rules split per grid column (Chrome, Word) confirm table columns.

### Fixed
- A wide table that enters the column gutter from the right column gets its own full-width band instead of being split between the columns.
- A paragraph interrupted by a captioned table is joined again.
- Number-only header cells no longer get stray bold.

## [0.4.0] - 2026-11-30

### Added
- Inline emphasis (`**bold**`, `*italic*`, `***both***`) and inline code on the exact span; bold and italic also from font-name codes (`Medi`, `TB`, `It`, `Obl`…). Emphasis covering a whole heading, paragraph or quote is dropped.
- Links from `/Link` annotations as `[text](url)` (http, https, mailto, ftp), joined across line breaks; a bare URL comes out whole from its annotation. Internal links stay plain text.
- Footnotes as `[^n]` with `[^n]: text` at the end of the page (ADR 0005, accepted); unique labels `[^p2-1]` when numbering restarts; endnotes keep their place; JSON `footnote` items.
- Block quotes as `>` with nesting (indentation or `BlockQuote` tags); JSON `quote` items.
- Lists continue across page breaks; extra paragraphs of an item stay in the item; numbered markers glued to the text (`10.Remover`) are split.
- A table split across pages is joined into one table (repeated header dropped); monospace cells stay in their table.
- The document language (`/Lang`) is read for hyphenation.

### Fixed
- A URL broken at a line end no longer gets a space.
- Hyphens at line ends in Word PDFs and English text are undone correctly (`classifi-cation`); real compounds kept.
- A merged-cell label stays on its row in laid-out tables.
- A list item no longer swallows the paragraph after it; an em dash at the start of a line is not a list marker.
- A bold run-in heading (`**Baseline Systems.** We compare…`) stays in its paragraph.

## [0.3.0] - 2026-11-30

### Added
- `pdfsift info`: pages, metadata, encryption, tags, outline, page size, scanned/OCR pages, images, estimated Markdown tokens and the next command to run; `--json`.
- `pdfsift toc`: outline (or detected headings) with the page range of each section, ready for `--pages`; `--json`.
- `--json`: the conversion as JSON items (headings, paragraphs, lists, code, tables, images, page notes) with their page, plus warnings; built from the same items as the Markdown.
- `pdfsift mcp`: Model Context Protocol server on stdio with `pdf_info`, `pdf_toc` and `pdf_to_markdown` (output capped at 200k characters with a hint to use `pages`).
- `--password` for encrypted PDFs.
- Agent Skill and AGENTS.md snippet in `integrations/`; answerability evaluation against `pdftotext` in `evals/`.

### Changed
- Exit codes: 3 for encrypted PDFs, 4 when the selection has no text (scans only; output still written). Errors say what to do next; warnings about consecutive pages are merged into ranges.
- `--help` rewritten for LLM agents (examples first, output format, exit codes); `-h` and `--help` print the same text.

### Fixed
- An outline with cycles no longer loops.
- Several conversions in one process (MCP) no longer fail on the second PDFium initialization.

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

[Unreleased]: https://github.com/vitorsilverio/pdfsift/compare/v1.4.1...HEAD
[1.4.1]: https://github.com/vitorsilverio/pdfsift/compare/v1.4.0...v1.4.1
[1.4.0]: https://github.com/vitorsilverio/pdfsift/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/vitorsilverio/pdfsift/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/vitorsilverio/pdfsift/compare/v1.1.2...v1.2.0
[1.1.2]: https://github.com/vitorsilverio/pdfsift/compare/v1.1.1...v1.1.2
[1.1.1]: https://github.com/vitorsilverio/pdfsift/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/vitorsilverio/pdfsift/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/vitorsilverio/pdfsift/compare/v0.7.0...v1.0.0
[0.7.0]: https://github.com/vitorsilverio/pdfsift/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/vitorsilverio/pdfsift/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/vitorsilverio/pdfsift/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/vitorsilverio/pdfsift/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/vitorsilverio/pdfsift/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/vitorsilverio/pdfsift/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/vitorsilverio/pdfsift/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/vitorsilverio/pdfsift/releases/tag/v0.1.0
