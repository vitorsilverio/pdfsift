---
name: markdown-output
description: The Markdown output contract of pdfsift. Use when writing or reviewing code that emits Markdown (or the JSON mirror), deciding how a PDF element maps to Markdown, or comparing extracted output against a source document.
---

# pdfsift Markdown output

The authoritative spec is `docs/usage.md`, and open points are in `docs/questoes-abertas.md`. This skill summarizes the rules code must follow.

## Target dialect

CommonMark plus GFM pipe tables. It is consumed by LLMs first and humans second.

| PDF element | Markdown |
|---|---|
| Heading level n | `#`×n plus space plus text (ATX only, never setext). Max level 6. |
| Paragraph | Text lines joined with single spaces; blank line between blocks |
| Bold / italic / both | `**x**` / `*x*` / `***x***`, applied to the span only, never to a whole line out of laziness |
| Inline code (mono span) | `` `x` `` (use longer backtick fences if `x` contains backticks) |
| Code block (mono lines) | fenced ```` ``` ````, indentation preserved, no language guessing |
| Unordered list | `- ` items; a nested item is indented by its parent's content width (2 spaces under `- `, 3 under `1. `) |
| Ordered list | `1. ` items, always with the source's number |
| Table | GFM pipe table: header = first logical row, delimiters `---` / `---:` / `:---:` from the measured column alignment, cell lines joined and de-hyphenated, `\|` escaped, empty cells empty. Uncertain grid (merged cells, a rejected column boundary): fenced block with the words laid out by x, like `pdftotext -layout` (finding 013). Merged cells (ADR 0006, 0009; findings 029, 030): flattened pipe table, value repeated in every covered cell (not repeated down inside the header), header levels joined with ` / ` (`Body::Grid.header` = number of levels); spans come from tags (`TD /ColSpan /RowSpan`, tags win when the column count matches) or, without tags, only header colspans from geometry (label centred over / `\cmidrule` under a column group); body merges without tags stay a layout block; no HTML. Caption (ADR 0009, finding 031): its own paragraph right before the table (grid or layout), moved up if it was below, original text; JSON `caption` on the table, not repeated as a paragraph |
| Image | `![alt](path/p001-01.png)` before the block it precedes in reading order: absolute `<tmp>/pdfsift/<stem>-<hash8>/` path on stdout, relative `<out>_assets/` with `-o`, `--assets DIR` overrides (ADR 0004); forward slashes, `<…>` if the path has spaces or parentheses; alt = the figure caption when there is one (the caption is then not repeated as a paragraph), else the tag `/Alt` of the owning structure element, else empty. `--no-images`: `\[image: alt\]`, or nothing without alt (finding 016) |
| Link | `[text](uri)` from `/Link` annotations overlapping the text |
| Block quote | `> ` |
| Footnote | `[^n]` at the call, `[^n]: text` at the end of the same page (before the next page marker); `[^p12-3]` if numbers repeat (ADR 0005) |

## Metadata and markers (HTML comments: invisible when rendered, visible to LLMs)

```markdown
<!-- pdfsift: source=file.pdf pages=1-12/12 images=file_assets/ -->
<!-- page: 3 -->
<!-- pdfsift: page 7 has no text layer; rendered to file_assets/p007-page.png -->
```

## Hard rules

- **Deterministic**: the same input and version give byte-identical output. Sort with stable keys, never iterate hash maps for output order, and keep timestamps and absolute paths out of the output.
- **Escape** Markdown-significant characters that appear in plain text (`*`, `_`, `` ` ``, `[`, `]`, `<`, and a leading `#`, `>`, `-`, `+`, or `1.` at line start) so source text is never reinterpreted as structure.
- **No invented content.** When unsure about structure, emit a plain paragraph. Report the uncertainty as a warning, not as made-up structure.
- **Token economy**: drop running headers/footers and page numbers, undo end-of-line hyphenation with the rule in `docs/achados/003-colunas-hifenizacao-ligaduras.md` (never by simply deleting U+0002), collapse whitespace, use a single blank line between blocks, and end the file with one trailing newline.
- Normalize ligatures (`ﬁ` → `fi`, `ﬂ` → `fl`, …) and use NFC Unicode.

## Comparing against ground truth

Generated corpus documents have `source.md`. Compare structurally (the heading list with levels, list items with depth, table cells, code blocks, image count), not by raw diff: line wrapping and producer-added text (Chrome header and footer, LaTeX running heads) legitimately differ.

## Implementation (finding 011)

- `src/markdown.rs` is pure: it classifies blocks and emits Markdown.
- `src/convert.rs` is the PDFium side: outline, output and broken pipe.
- The default command is `pdfsift <file.pdf>`, with `-o`, `--pages`, `--no-page-markers` and `-q`. The hidden `--heading-source` flag forces one heading source, for validation.
- Headings come from **one source per document**: outline, then tags, then typography.
- De-hyphenation runs on lines already in reading order, via `hyphen::decide`. Words carry their character range (`Word::chars` into `Page::chars`).
- Text inside figures becomes a `<!-- figure text: … -->` comment.
- Images (finding 016): `src/images.rs` reads image objects through `tags::RawDoc` (JPEG copied when achado 015 rule 3 allows, else PNG of the native `FPDFImageObj_GetBitmap` pixels), `src/assets.rs` resolves the directory and writes files (shared with scanned pages through `scanned::AssetSink`), `markdown::place_images` (pure) gives the block each image precedes. Images of one figure form are placed together and share one alt. Same data (raw length + hash + native size) is written once and referenced again. `images=` appears in the header only when a file was written.
- Tables (finding 013): `src/layout/table.rs` (pure) finds side-by-side blocks (cells are already separate blocks), columns as empty x-stripes, logical rows by pitch mode, and validates boundaries with achado 006 variant C. A grid needs no rejected boundary and no cell hiding a cell gap; otherwise a layout block. Prose with split-off fragments is rejected because its splits do not fall in the empty stripes. Partitioned rules (Chrome, Word: segments per grid column) confirm or deny column stripes (finding 030); tagged tables are rebuilt from `TR`/`TD` in `table/tagged.rs` (finding 029); captions are linked in `captions::find_tables` (finding 031).
- A table split across pages is emitted once, on the page where it starts (repeated header dropped; finding 027). Monospace cells stay in the table as inline code.

The full contract that 1.0 freezes, with an example per construct, is `docs/usage.md` ("Output contract", finding 040).
