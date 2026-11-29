---
name: layout-pipeline
description: The pdfsift layout module (src/layout) — chars → words → lines → blocks — its types, tolerances, debug commands and how to build the next stages (reading order, header/footer removal, classification, Markdown emission) on top of it. Use whenever working on or after the grouping stages.
---

# pdfsift layout pipeline

Implemented in `src/layout/` (finding: `docs/achados/004-agrupamento-linhas-blocos.md`). Read that finding before changing tolerances.

## Stages and where they live

| Stage (docs/arquitetura.md) | Code | Status |
|---|---|---|
| 2. Primitives | `layout/extract.rs`: `page_chars()`, `page_path_marks()`, `style_from_font()`, `strip_subset()` | done |
| 3. Group | `layout/group.rs`: `words()`, `lines()`, `attach_path_markers()`, `blocks()`, `blocks_from_chars()` | done |
| 4. Reading order | (blocks are currently sorted by the top of their first line, so **two columns interleave**) | todo |
| 5. Clean headers/footers | | todo |
| 6. Classify | | todo |
| 7–8. Hierarchy, emit | | todo |

Entry point: `layout::analyze_page(&PdfPage, number) -> Page`. Types (`layout/mod.rs`): `Rect` (top-origin), `Style {bold, italic, mono}`, `Char`, `Word {glued, …}`, `Line`, `Block`, `Page`.

**Design rule:** extraction is the only stage that touches PDFium. Every later stage is a pure function over these types and is unit-tested with synthetic data (see the tests in `group.rs`). New stages follow the same split.

## Tolerances (all in em, i.e. × font size)

| Constant | Value | Motivation |
|---|---|---|
| `WORD_GAP` | 0.15 | intra-word ≤ 0.05; narrowest word space 0.17–0.25 (findings 002, 004) |
| `BACKTRACK` | 0.1 | measured from the previous char's **left** edge: ligature pairs share one box |
| `BASELINE_TOL` | 0.15 | baseline clustering |
| `SIZE_TOL` | 5% | same-size test |
| `CORE` / `SCRIPT_OVERLAP` / `SCRIPT_MAX_RATIO` | 0.6 / 30% / 0.9 | superscripts merge into their line; loose boxes (1.41 em tall) cannot be used |
| `LINE_SPLIT_GAP` | 0.9 (mono 3.0) | prose gaps ≤ 0.60, table columns ≥ 1.00. **Fails on two-column text**: the LaTeX A5 gutter is ≈ 0.8 em, so lines get merged across columns |
| `MAX_LEADING` / `LEADING_GROWTH` | 1.45 / 1.3× | Chrome line with a superscript grows 1.12 → 1.40 |
| `ALIGN_TOL` / `MAX_FIRST_INDENT` | 0.5 / 3.0 | block alignment, first-line indent |
| `PATH_MARKER_MIN/MAX/GAP` | 0.15 / 0.6 / 1.5 | Chrome draws bullets as small vector paths, not glyphs |

When you change a tolerance: rerun `cargo test` (the corpus integration test checks key structures for all 4 producers) and record the reason in a finding.

## Decisions already made

- **One block per list item** (grouping into lists is done later, in classification).
- PDFium-generated spaces are trusted as word breaks (LaTeX has no real spaces).
- A font change without a gap creates a `glued` word, so text is rebuilt without an invented space.
- Table detection must work on **lines and words**, not on blocks. LibreOffice's right-aligned number column sits only 0.35 em from the next column, and wrapped cells merge into neighbouring blocks. Use the shared-empty-x-range rule from finding 002.

## Known gaps (as of finding 004)

- **Columns are not detected yet.** Lines can cross a column gutter (see "Validação posterior" in finding 004). Fix: detect column gutters (vertical white stripes continuous over many lines) per page **before** `lines()`, and forbid lines from crossing them. Do not just tune `LINE_SPLIT_GAP`: justified word gaps (20–31 pt) exceed real gutters (8–15 pt). Validate on `tests/corpus/generated/two-columns/`.

- Typst footnote markers have body size and baseline, so geometry cannot detect them (`frase.1`). Use the `Note` tag from the structure tree.
- Bullet paths inside form XObjects are not scanned.
- Rotation and CropBox offsets are not handled.
- `blocks` panics on a broken pipe (known issue).

## Debugging

```sh
cargo run -q -- blocks <file.pdf> [--pages N] [--words] [--chars] > out.txt
```

Each block shows its bbox, line count, dominant size and style, and its text with ` ⏎ ` at line breaks. `--words` adds per-line words, x, the baseline step and the largest gap in em. Compare against `source.md` of the generated corpus document, for **every** producer.
