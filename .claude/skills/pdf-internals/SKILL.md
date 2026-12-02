---
name: pdf-internals
description: PDF internals and PDFium/pdfium-render knowledge for pdfsift. Use whenever investigating what is inside a PDF, writing or changing extraction heuristics (text grouping, headings, lists, tables, images, headers/footers, reading order), using `pdfsift dump`, or interpreting PDFium output.
---

# PDF internals for pdfsift

pdfsift rebuilds document structure (headings, paragraphs, lists, tables, images) from a PDF **without ML**. A PDF has no paragraphs: it is drawing instructions that place glyphs at positions. Structure must be reconstructed from geometry and typography, or read from optional structure (tags, outline) when present.

Background reading in the repo: `docs/arquitetura.md` (part 1: PDF internals; part 2: pipeline) and `docs/achados/` (findings from real PDFs). Read the relevant findings before designing a heuristic.

## Signal priority

Use the most reliable signal available and fall back:

1. **Tagged PDF structure tree** (`H1..H6`, `P`, `L/LI/Lbl/LBody`, `Table/TR/TH/TD`, `Figure`, `Code`, `Link`, `Note`), linked to content by MCID.
2. **Outline** (bookmarks): headings plus hierarchy plus page. It never contains the document title.
3. **Typography and geometry**: font size relative to the body text, font name, position, spacing, alignment.

## Facts established from real PDFs (see docs/achados/001-kitchen-sink.md)

- **Font weight from PDFium is unreliable.** LaTeX mono reports weight 840, and LibreOffice reports 400 for everything, Arial-Bold included. Detect bold and italic from the **font name** (strip the `ABCDEF+` subset prefix; look for `Bold`, `Italic`, `Oblique`, `BoldItalic`) and the descriptor flags. Use weight only as a weak, relative signal.
- **Monospace**: `is_fixed_pitch()` and/or the name (`Mono`, `Courier`, `Consolas`, `Code`).
- **Text objects are not words or lines.** One object can be a whole table row (LaTeX: `"LaTeX LuaTeX 4 Tipografia clássica"`), a word fragment (Chrome: `"Intr"` + `"odução"`), a single char (Chrome code spans and headers), or empty. **Work at the character level** (`PdfPageText::chars()`, per-char bounds) and group by geometry.
- **H3 can have the same size as the body text** (LaTeX, Typst). Only bold plus a short isolated line plus space above distinguish it. The document title and H1 can share a size (Chrome).
- **List markers are separate text objects** to the left. Marker glyphs vary by producer and level: `• – ∗ ‣ ◦ ▪`, digits plus `.` or `)`. A marker can be in a Bold font (LaTeX `–`), so never treat a marker as emphasis.
- **Running headers can change per page** (the LaTeX section name in the header). Detect them by position band plus style consistency, not only by repeated text.
- **Spaces are mostly synthesized** (finding 002). LaTeX emits no space glyphs at all; every space is PDFium-generated (`is_generated()`), zero-width, at the next char's origin. Other producers emit real spaces inside runs and generated ones at object boundaries. So "generated vs real" is not a word or column signal: **use geometric gaps**.
- **Word split**: across all 4 producers, intra-word gaps are ≤ 0.05·size and inter-word gaps ≥ 0.17·size. Split at `gap > 0.1·size`.
- **Column gaps cannot be found from a single line** (justified word gaps reach 0.6–0.9·size, while LibreOffice's numeric→text column gap is only 0.35·size). Find columns as **x-ranges empty in every line of a block** (see the rule in finding 002). Edges align within ~0.05pt across rows. Table rules (vector paths) are optional confirmation only; LibreOffice draws none.
- **Ligatures**: no producer emitted U+FB01/FB02. LaTeX and Typst draw one ligature glyph that PDFium splits into **two chars with identical boxes** (the second has gap = −width). Never drop or merge "overlapping duplicate" chars blindly.
- **Group lines by baseline**, not by box overlap: LaTeX loose boxes are taller (14.1pt for 10pt text) than the line pitch (11.95pt).
- Chrome's mid-word object splits are kerning seams (no generated space). They vanish at char level.
- Chrome **does** emit table tags (`Table > TR > TH/TD`).
- **Hyphens (finding 003).** PDFium turns *every* line-final hyphen after a letter into **U+0002** (`FPDFText_IsHyphen`), whatever the producer wrote. That includes real compound hyphens (`segunda-feira`, `disse-lhe`), but not hyphens after a digit. Deleting every U+0002 is wrong. Producer evidence that survives: LibreOffice-tagged wraps typesetter hyphens in `Span` with ActualText U+00AD; Typst repeats the hyphen at the start of the next line for compound words (PDFium drops it: empty text object); untagged LibreOffice puts typesetter hyphens in separate text objects. LaTeX gives no signal. The de-hyphenation rule is in finding 003 and runs **after** reading order and header/footer removal. Finding 009 carries every signal per char (`CharSource`) and validates the decision order: 0 errors on two-columns except LaTeX (5/64, lexical only).
- **Ligatures in text**: Chrome maps fi/fl/ff/ffi/ffl to U+FB00–FB04 plus ActualText, so always NFKC-normalize U+FB00–FB06. Carlito (LibreOffice/Chrome) also ligates `ti`, `tí`, `ft`, `fí`, which have no Unicode form; PDFium returns separate letters with the same origin.
- **ActualText (finding 007).** PDFium's text layer already applies marked-content ActualText when it has letters (Chrome ligatures → `f`+`i`; Typst `-`; Typst letter+U+00AD), so never re-apply it. It **drops** ActualText that is a lone U+00AD or U+00A0 on an invisible glyph (Chrome soft hyphens, LibreOffice NBSP), Typst's repeated line-start hyphen (empty object, ActualText `-`), and line-final `-` becomes U+0002 anyway. Those survive only at object level, so hyphen signals must come from marks: Typst line-final U+0002 with ActualText `-` = real hyphen (3/3), without = typesetter hyphen (44/44); Chrome: empty object with ActualText U+00AD right before the hyphen object = soft hyphen; LibreOffice-tagged: ActualText U+00AD is on the **struct element** `Span` linked by MCID, not on the BDC (99/99). Each BDC ActualText covered exactly one object in the corpus, but the spec allows several.
- **Artifacts**: Chrome marks running header/footer as `/Artifact <</Type /Pagination /Subtype /Header|/Footer>>`, Typst its footer as `/Subtype /Footer`; LibreOffice-tagged uses bare `/Artifact BMC`. Useful for header/footer removal.
- **Two columns**: all producers wrote column 1 fully, then column 2, in the content stream. Gutters are 8–15 pt, smaller than justified word gaps (20–31 pt). Detect columns as continuous vertical white stripes, never by a gap threshold. Words hyphenate across column and page boundaries, and tagged `P` elements can span pages.
- **Content-stream order happened to match reading order** in the 4 generated PDFs. Do not rely on it in general.
- Images seen so far are `FlateDecode` raw pixels (they need re-encoding to PNG). JPEG (`DCTDecode`) can be copied as is.

- Real third-party PDFs (finding 010): bold may lack "Bold" in the name (`NimbusRomNo9L-Medi`, `LinLibertineTB`/`TBO`), so use name suffixes and relative weight; Word tag order matches reading order but InDesign's does not; Type3 glyphs (emojis) inside form XObjects arrived in form-local coordinates (cause unverified); the rotated arXiv side stamp is reported with font size 0. Hard layouts seen: `table*` whose inner column gap sits on the page gutter, figures with many text labels, hanging-indent lists with a 0.70 em marker gap, nested 3-column layouts.

## Coordinates

PDF user space has its origin at the **bottom-left**, in points (1/72 in). `pdfsift dump` prints `y` measured **from the top** (`page_height - top`). Keep this convention in anything you print. PDFium gives char positions in unrotated user space but the page size already rotated and cropped: map through `Page::frame` (finding 037). pdfium-render `scaled_font_size` multiplies by the matrix `d`, so it is 0 for quarter-turned text and negative upside down; use font size × |ad − bc| / |(a, b)| instead.

## pdfium-render 0.9.6 notes

- Bind: `src/engine.rs` (`engine::load()`). The library is located through `PDFSIFT_PDFIUM`, the executable's directory, or `.pdfium/<platform>/bin`.
- `PdfBookmark::iter_siblings()` **excludes the node itself**.
- `PdfPage::structure_tree()` is an opaque stub, and object MCIDs are not exposed. Page/text handles are `pub(crate)`, so the raw handle must be a second `FPDF_LoadDocument` on the same path. PDFium has no API for the raw content stream (so no fallback for unreadable name params). Use `src/tags.rs` (raw C API through `doc.bindings()` on a second raw document handle). Keep all `unsafe` code there.
- **`FPDFPageObjMark_GetParamStringValue` decodes the raw bytes as UTF-8** (PDFium chromium/8179): `<FEFF00AD>` comes back as `"\0"`. Read string params with `FPDFPageObjMark_GetParamBlobValue` and decode as a PDF text string (`tags::decode_text_string`). Name-typed params (`/Type /Pagination`) are readable by neither call.
- `FPDFText_GetTextObject` maps a char to its page object (`tags::RawPage::char_objects`). Generated line breaks (`\r\n`) and spaces generated between two objects have no object; a space PDFium generates *inside* one object (LaTeX: 918 of 1182 generated chars on two-columns) has that object (finding 009).
- Structure **attributes** are readable (unlike mark params): `FPDF_StructElement_Attr_GetValue` / `GetStringValue` / `GetNumberValue`, including name values (`/Scope /Column`, owner `/O /Table`) and `/ColSpan`/`/RowSpan` (finding 029). The per-page structure tree **omits empty `TD`s** (Typst, LibreOffice tagged); Chrome never writes them.
- `PdfPageTextChars` iterator **stops at the first unreadable char**. Iterate by index (`chars().get(i)`) and skip failures.
- `PdfPageTextChar::has_unicode_map_error()` is **inverted** in 0.9.6 (it reports true for every good char). Negate it, with a comment.
- Char boxes: `loose_bounds()` (advance box, touches neighbours, includes line ascent/descent) for gaps and adjacency; `tight_bounds()` for ink extent.
- **Encryption (finding 036)**: PDFium opens every standard handler revision (RC4 40/128, AES-128, AES-256 R5/R6) and tries the empty user password itself, but a *given* wrong password never falls back to the empty one (`engine::open` retries). `PdfPermissions` in 0.9.6 errors on R5/R6: read revision and `/P` through `tags::RawDoc::security`. The owner password grants every permission (`0xFFFFFFFC`). Copy restriction (bit 5 off) only warns. Tests: `tests/corpus/encrypted/` (`make.sh`, qpdf); corpus-walking tests skip that directory.
- Prefer reading the crate source under `~/.cargo/registry/src/*/pdfium-render-0.9.6/src` over guessing the API.

## Investigating a PDF

```sh
cargo run -q -- dump <file.pdf> [--pages 2-3] [--paths] [--no-tags]
cargo run -q -- dump <file.pdf> --pages 2 --chars [--region x,y,w,h]   # character level, top-origin region
cargo run -q -- dump <file.pdf> --marks [--chars]   # marked-content marks (MCID, ActualText, Alt, E) per object; with --chars, obj= and ActualText per char
```

The `--chars` columns are: `g` = PDFium-generated char; loose box; tight x-extent; origin and baseline; `gapL`/`gapT` = gap to the previous visible char on the same baseline (loose/tight); `gapL/size`.

Redirect the output to a file in the scratchpad and read it. Do not pipe into `head` (broken pipe currently panics).

## Validating a heuristic

- Run it on **every** PDF in `tests/corpus/generated/*/out/` (all producers). Report the results as a per-producer table.
- Compare against the known source (`source.md`). Count misses and false positives.
- If a rule is needed only for one producer, say so explicitly and record it. Never hide a producer-specific hack.
- When unsure, be conservative: emit a paragraph instead of inventing a table or heading.
