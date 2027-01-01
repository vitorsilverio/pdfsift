---
name: layout-pipeline
description: The pdfsift layout module (src/layout) — chars → words → page furniture removal → column regions → lines → blocks — its types, tolerances, debug commands and how to build the next stages (classification, Markdown emission) on top of it. Use whenever working on or after the grouping stages.
---

# pdfsift layout pipeline

Implemented in `src/layout/`. Findings: `docs/achados/004-agrupamento-linhas-blocos.md` (grouping) `docs/achados/005-colunas-ordem-de-leitura.md` (columns, reading order) and `docs/achados/008-cabecalhos-rodapes.md` (headers, footers, page numbers). Read them before changing tolerances.

## Stages and where they live

| Stage (docs/arquitetura.md) | Code | Status |
|---|---|---|
| 2. Primitives | `layout/extract.rs`: `page_chars(page, raw)`, `PageSignals`, `classify()`, `split_ligature()`, `page_path_marks()`, `style_from_font()`, `strip_subset()` | done (signals: finding 009) |
| 3. Group | `layout/group.rs`: `words()`, `lines_in()`, `attach_path_markers()`, `blocks()`, `layout_from_chars()` | done |
| 4. Reading order | `layout/columns.rs`: `rows()`, `gutters()`, `split()`. It runs on **words, before line formation**, and returns regions in reading order | done (finding 005) |
| 5. Clean headers/footers | `layout/furniture.rs`: `detect()`. It runs on the **words of all pages, before column detection** | done (finding 008) |
| 6. Classify | | todo |
| 7–8. Hierarchy, emit | | todo |

Pipeline (`group::layout_document`): `words_with_hints(chars)` per page → `furniture::detect` over all pages (furniture words go to `Page::furniture`) → per page, on the body words (`group::layout_from_words`): `columns::split(words)` → for each region: `lines_in(words, Some((left, right)))` → `attach_path_markers` → `blocks`. Blocks come out region by region, top to bottom inside a region.

Entry point: `layout::analyze_document(&PdfDocument, Option<&tags::RawDoc>) -> Vec<Page>` (the raw handle, opened on the same file, gives the marked-content signals; without it chars carry none) (furniture needs every page, so `blocks --pages N` still analyses the whole document). Types (`layout/mod.rs`): `Rect` (top-origin), `Style {bold, italic, mono}`, `Char`, `Word {glued, …}`, `Line`, `Block {region, …}`, `Region {rect, band, column, columns}`, `Page {regions, blocks, furniture}`, `furniture::Furniture {block, reason}`. `Block::region` indexes `Page::regions`, and both vectors are in reading order.

## Extraction signals (stage 2, finding 009)

Each `Char` has `kind: CharKind` and `source: CharSource`:

- `CharKind::LineEndHyphen`: PDFium's U+0002 (`FPDFText_IsHyphen`), stored as `-`, **never deleted** (it is a real compound hyphen in 3–7 cases per hyphenating producer and 4/5 in Chrome). `SoftHyphen`: U+00AD left in the text (Typst). Before finding 009 the U+0002 was silently dropped by `words()` as a control char.
- U+FB00–FB06 are split into their letters with the box divided equally (same baseline): `ch` stays one char and the letters stay in one word.
- `CharSource { object, mcid, actual_text, struct_actual_text, artifact, hidden_text_before }`: flat depth-first object index (None for generated line breaks and for spaces generated between objects; a space PDFium generates inside one object, as in LaTeX, has that object), innermost MCID and ActualText, ActualText of the structure element owning the MCID, `/Artifact` (subtype unreadable with PDFium chromium/8179), and the ActualText of an empty object right before the char's object (Chrome's invisible U+00AD, Typst's repeated `-`).
- Signals are dropped (all None) if the raw text page has a different char count. Never re-apply ActualText: PDFium already did where it could.
- `layout::hyphen::decide` (pure, not wired) decides join/keep for a candidate: structure U+00AD > hidden U+00AD > repeated `-` > ActualText `-` > document conventions > object granularity > lexical (finding 003). 0 errors on two-columns for Typst, LibreOffice (both) and Chrome; LaTeX 5/64.

**Design rule:** extraction is the only stage that touches PDFium. Every later stage is a pure function over these types and is unit-tested with synthetic data (see the tests in `group.rs` and `columns.rs`). New stages follow the same split.

## Column detection (stage 4, findings 005 and 012)

A gutter is an x-range that stays **empty in every page row** (words clustered by baseline across the whole page) over a run of rows, with text on both sides. A fixed gap threshold cannot work: justified word gaps (up to 3.7 em) exceed real gutters (0.75–1.42 em generated, 1.7–2.5 em in real papers). The steps:

1. Row spans for detection (`columns::occupied`): a word of a **figure** (`Word::figure`: all chars inside one top-level form XObject smaller than half the page, set by extraction) occupies the x-union of its figure's placed words, so diagram-internal gaps never become stripes; figure words outside their form (misplaced Type3 glyphs) occupy nothing.
2. Sweep the rows and keep the free x-intervals as stripes that narrow row by row. Every free interval starts a stripe unless an identical one is alive, so a live page margin does not hide a gutter.
3. A stripe is consistent when it has `MIN_ROWS` rows with text on each side. Leading left-only rows more than `MAX_LEADING` above the first right-side row go to the band above (the short last line of a full-width abstract). Right-only leading rows **stay**: moving them up would read column 2 before column 1.
4. A consistent stripe is a gutter when both of its columns are at least `MIN_COLUMN_WIDTH` wide with median fill of at least `MIN_FILL` (`columns_of`). Columns are bounded by **any** other empty stripe covering `NEIGHBOR_OVERLAP` of the rows **with text on that side** (page rows also hold the other column's baselines), which is what rejects tables. A stripe right of the gutter separated from it by < `LIST_INDENT_MAX` (1.5 em) holding only list markers is a hanging-indent list and bounds nothing (InDesign marker gap 0.70 em).
5. Cuts (`cut_intrusions`): rows whose text passes the justified right edge of the left column (most populated cluster of line ends, `EDGE_TOL` 0.05 em, ≥ `EDGE_SHARE` 30 %) by > `INTRUSION` (0.3 em), and horizontal rules (`extract::page_rules`) reaching `RULE_REACH` (2 em) into both columns, split the gutter; each piece is re-validated. Right column (finding 032): rows that start > `INTRUSION` before the right column's margin also cut; the margin is the leftmost start among lines ending at the right column's justified edge (`right_margin`), so hanging reference labels, markers and headings (which start at the margin) never cut; no justified edge, no cut. Overlapping gutters are merged.
6. Regions: recursive **XY-cut** along the longest gutter first (above, left, right, below). Same result as "bands top to bottom, columns left to right" when gutters share rows; on nested layouts (USGS: column 3 beside a lead paragraph over columns 1–2) the long column is read whole. `Region::columns` = 1 + gutters at the region's middle row; `band` = regions linked by overlapping rows.

`tests/third_party_columns.rs` checks columns per page and page-1 reading order on the 4 real PDFs (known failure: the ACM author grid, read by column).

Be conservative: when unsure, there are no columns (one region). A table must never become page columns: that is the table stage's job.

## Page furniture (stage 5, finding 008)

Candidates are only the **edge rows** of a page (topmost and bottommost page-wide row, `columns::rows`), cut into segments at gaps > `SEGMENT_GAP`. Every rule needs the edge row to be vertically isolated (`ISOLATION`) and not to be a row of the body (`body_rows`: it steps like the rows next to it, and is on their columns or has numbers that do not follow the page; finding 060). A segment is furniture when:

1. **repeated**: same text with digit runs masked (`1/3` = `2/3`, dates), same size, baseline within `POS_TOL`, left/right/centre (or mirrored) within `X_TOL`, on at least half of the pages and on at least 2;
2. **page-number**: a lone number (arabic, roman, `n/N`) whose value − page index equals that of a lone number on another page's edge row (LaTeX: footer on page 1, header later). Single-page document: only an arabic `1` alone in its edge row, `SINGLE_PAGE_ISOLATION` away from the text;
3. **shared-row**: the rest of an isolated edge row that has furniture (LaTeX's changing running title, next to its page number);
4. **artifact**: `furniture::Hint::Pagination` from extraction (`words_with_hints`: every char of the word has `Artifact::pagination`). PDFium cannot read the `/Type` name, so pagination is inferred from the presence of the `/Subtype` key (ISO 32000-1: Subtype only for Pagination). Chrome and Typst set it; LibreOffice's bare `/Artifact BMC` does not (finding 009).

Furniture is removed **before** column detection, so it never opens a column region and never widens a region (which used to block the justified-line rule: hard-tables Chrome p. 3 went from 7 fragments to 1 paragraph). Tolerances: `SEGMENT_GAP` 2.0, `POS_TOL` 0.5, `X_TOL` 0.5, `ISOLATION` 1.8 (edge row's own em; furniture measured 1.96–58), `SINGLE_PAGE_ISOLATION` 2.2 (em of the larger row; lone numbers 2.32–10.2, body block steps ≤ 2.02).

## Tolerances (all in em, i.e. × font size; the column ones use the page's dominant size)

| Constant | Value | Motivation |
|---|---|---|
| `WORD_GAP` | 0.15 | intra-word ≤ 0.05; narrowest word space 0.17–0.25 (findings 002, 004) |
| `BACKTRACK` | 0.1 | measured from the previous char's **left** edge: ligature pairs share one box |
| `BASELINE_TOL` | 0.15 | baseline clustering |
| `SIZE_TOL` | 5% | same-size test |
| `CORE` / `SCRIPT_OVERLAP` / `SCRIPT_MAX_RATIO` | 0.6 / 30% / 0.9 | superscripts merge into their line; loose boxes (1.41 em tall) cannot be used |
| `LINE_SPLIT_GAP` | 0.9 (mono 3.0) | prose gaps ≤ 0.60, table columns ≥ 1.00. Column gutters are handled before this, by `columns` |
| `JUSTIFIED_RATIO` / `SENTENCE_GAP_RATIO` | 1.5 / 3.0 | a row spanning its region, with a same-size neighbour row, and uniform gaps is a justified line and is not split at `LINE_SPLIT_GAP` (Chrome: gaps up to 3.7 em, ratio 1.00). TeX widens sentence spaces (2.32×) |
| `MAX_LEADING` / `LEADING_GROWTH` | 1.45 / 1.3× | Chrome line with a superscript grows 1.12 → 1.40 |
| `ALIGN_TOL` / `MAX_FIRST_INDENT` | 0.5 / 3.0 | block alignment, first-line indent |
| `PATH_MARKER_MIN/MAX/GAP` | 0.15 / 0.6 / 1.5 | Chrome draws bullets as small vector paths, not glyphs |
| `MIN_GUTTER` | 0.7 | gutters: LaTeX 0.75–0.80, Typst 1.12, LibreOffice 1.20, Chrome 1.42. The list marker gap is ≤ 0.59. **Thin margin on LaTeX** |
| `MIN_ROWS` | 6 | Chrome rivers last ≤ 8 page rows (≈ 4 column lines); columns have 20–55 rows |
| `MIN_COLUMN_WIDTH` | 10 | corpus columns 13.3–16.5 em; river halves ≤ 7.5 em |
| `MIN_FILL` | 0.5 | prose 0.97–1.00; lowest 0.59 (LibreOffice p. 1, indented abstract) |
| `NEIGHBOR_OVERLAP` | 0.5 | table cell stripes bound the columns, so tables are rejected; counted on rows with text on the neighbour's side (finding 012) |
| `LIST_INDENT_MAX` / `EDGE_TOL` / `EDGE_SHARE` / `INTRUSION` / `RULE_REACH` / `FIGURE_RECT_TOL` | 1.5 / 0.05 / 30% / 0.3 / 2.0 / 0.5 | finding 012 (list marker slice, justified edge, `table*` intrusion 0.58 em, booktabs rules, Type3 glyphs outside their form) |

When you change a tolerance: rerun `cargo test` (the corpus integration tests check key structures for every producer, two-column reading order against `source.md`, and the column invariant on every corpus document) and record the reason in a finding.

## Decisions already made

- **One block per list item** (grouping into lists is done later, in classification).
- PDFium-generated spaces are trusted as word breaks (LaTeX has no real spaces).
- A font change without a gap creates a `glued` word, so text is rebuilt without an invented space.
- Table detection must work on **lines and words**, not on blocks. LibreOffice's right-aligned number column sits only 0.35 em from the next column, and wrapped cells merge into neighbouring blocks. Use the empty-x-range rule (finding 002, refined by finding 006).
- Columns are found before lines, never by tuning `LINE_SPLIT_GAP`.

## Known gaps (as of finding 008)

- Furniture: only one row per edge is examined (a two-line header keeps its inner line); running heads that change per page without a page number in the same row are kept; furniture on a minority of pages is kept; marks (`/Artifact /Pagination`) are not read yet (finding 008).
- Paragraphs that continue across a column or page boundary are two blocks. Join them after stage 5, together with de-hyphenation (finding 003).
- Not validated: unequal column widths, sidebars narrower than 10 em (they are rejected, so text interleaves), real 3-column pages, real two-column papers (arXiv). A long list whose marker sits ≥ 0.7 em from its text, covering half a column, would cancel the page gutter.
- Typst footnote markers have body size and baseline, but their **ink** is raised: `Char::ink` (PDFium tight bounds) sits ≥ 0.25 em above the baseline with height ≤ 0.5 em (digits are normally 0.62–0.70 em tall). `markdown::mark_superscripts` uses this plus the size/raise rule for other producers, and emits Unicode superscript digits (0.1.1-a, finding 011).
- Bullet paths and rules inside form XObjects are not scanned. Figures drawn without a form XObject still shape gutters (finding 012).
- Rotation: `layout/frame.rs` reads each page in one frame (page box = CropBox ∩ MediaBox, plus `/Rotate`; the whole page is read turned when >50 % of its chars are turned, `TURN_SHARE`). `layout/turned.rs` groups turned chars into runs (`ACROSS_TOL` 0.3 em, `ALONG_GAP` 1.5 em): inside the upright text they are laid flat in place (rotated table headers); in the margins they become furniture (`Reason::Turned`). Chars >1 pt outside the page box are dropped. Rotated-header tables still come out as a laid-out block (column alignment 0.5 pt). Finding 037.
- `blocks` panics on a broken pipe (known issue).

## Debugging

```sh
cargo run -q -- blocks <file.pdf> [--pages N] [--words] [--chars] > out.txt
```

Before the blocks of each region, a line `-- region i: band b, column c/n  x= y= w= h=` is printed. Regions are listed in reading order. After the body blocks of a page, `-- furniture (out of the reading order)` lists the furniture blocks, each with `[furniture: repeated|page-number|shared-row|artifact]`. Each block shows its bbox, line count, dominant size and style, and its text with ` ⏎ ` at line breaks. `--words` adds per-line words, x, the baseline step (restarted at each region) and the largest gap in em. Compare against `source.md` of the generated corpus document, for **every** producer.

- Run-in headings (finding 028): `RUN_IN_MAX_GAP` = 2.0 em in `lines_in`: a bold lead-in followed by a gap > `LINE_SPLIT_GAP` does not split a line that otherwise reaches the column's right edge (LaTeX `\paragraph` leaves 1.34 em).
