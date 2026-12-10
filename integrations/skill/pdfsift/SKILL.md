---
name: pdfsift
description: Find facts in PDF files and read them as structured Markdown (headings, lists, tables, images, page numbers) with the pdfsift CLI. Use whenever you need to answer a question from a PDF, find a value or table cell, read, summarize, quote or extract text, tables or figures from a PDF, or check whether a PDF is scanned. Works offline, no install needed (uvx or npx).
---

# Reading PDFs with pdfsift

`pdfsift` converts a PDF into Markdown in reading order: headings, paragraphs, lists,
tables and image links, without running headers, footers, page numbers or line-end
hyphens. Prefer it over `pdftotext`, `cat` or reading the binary: tables keep their rows,
two-column papers are read in order, and every page is marked so you can cite it.

## Run it

Use whichever is available (the first run downloads a prebuilt binary; no PDFium setup):

```sh
pdfsift doc.pdf                        # if installed
uvx pdfsift doc.pdf                    # Python/uv
npx -y @vitorsilverio/pdfsift doc.pdf  # Node
```

Below, `pdfsift` means any of the three. It takes a local path: download a URL first
(`curl -L -o doc.pdf <url>`). `pdfsift --help` (~55 lines) has everything.

## Workflow

Pick the route by what you need. The cheapest route that answers is the right one.

1. **Looking for a fact** (a value, a name, a date, a table cell, which page something
   is on): search first, convert nothing.
   `pdfsift find doc.pdf Gini 1996` → each hit with its page, its section and, for a
   table row, the caption and header row:

   ```
   p.40 (printed 34) · Table A-4b. Selected Measures of Household Income Dispersion: 1967 to 2022
   | Year | Summary measures / Gini index of income inequality |
   | --- | --- |
   | 1996 | 0.455 |
   ```

   Terms ignore case and accents (`regulacao` finds `regulação`) and are OR-ed; hits
   with more of them come first. Use 1-3 distinctive words or numbers from the
   question, not whole sentences. No hit: try a synonym or a number from the question,
   then `pdfsift toc doc.pdf`. **If a hit states the answer, answer and stop**: the hit
   already carries its page and section to cite.
2. **Only when no hit holds the answer** (the 6th item of a list whose items lack your
   term, a value the row does not show): read just its page, `pdfsift doc.pdf --pages 40`
   (`--pages` takes `3`, `2-4` or `1,5-7`), or pipe it through `grep -n -C 3`.
3. **Summarizing or reading the whole document**: `pdfsift info doc.pdf` first
   (pages, scanned pages, `markdown: ~12.3k tokens`, and `next:` lines). Small: convert
   it all, `pdfsift doc.pdf`. Big: `pdfsift toc doc.pdf` prints
   `- 3 Methods (pp. 4-7)`, then `pdfsift doc.pdf --pages 4-7`.
4. **Need to keep it**: `pdfsift doc.pdf -o doc.md` (images go to `doc_assets/`).
5. **Want data, not prose**: `pdfsift doc.pdf --json` gives
   `{schema: 1, source, pages, warnings, items: [{type, page, ...}]}` with `type` in
   `heading`, `paragraph`, `list`, `table` (`header`, `rows`), `table_layout`, `image`…
   Ignore fields and item types you do not know (they are additive; `schema` changes
   only on a breaking change). `pdfsift find … --json` gives the hits as data.
   Schema: `docs/schema/pdfsift.schema.json` in the repository.

Page numbers are the PDF's own page order starting at 1 (the same in `info`, `toc`,
`--pages` and the page markers), **not** the numbers printed on the pages. A book whose
"page 1" is the 15th sheet is `--pages 15`.

## Reading the output

```markdown
<!-- pdfsift: source=doc.pdf pages=4-7/30 images=/tmp/pdfsift/doc-1a2b3c4d/ -->
<!-- page: 4 -->
## 3 Methods
Paragraph text, hyphenation already undone.

| Model | Accuracy |
|---|---:|
| A | 91.2 |

![Figure 2: Training loss](/tmp/pdfsift/doc-1a2b3c4d/p004-01.png)
<!-- page: 5 -->
```

- `<!-- page: N -->` starts page N. Cite answers with it ("page 5"). `--no-page-markers`
  removes them when you only want the text.
- **Images** are real files on disk. On stdout the path is absolute (in the system temp
  directory); with `-o` it is relative to the `.md`. If you can view images, open the
  path; the alt text is the caption when one was found. `--no-images` writes no files:
  an image with alt text becomes `\[image: alt\]`, one without leaves nothing.
- **Tables**: simple tables are pipe tables. A table pdfsift is unsure about (merged
  cells, no clear grid) is a fenced code block laid out by column: read it by column
  position. A merged row label can sit on the line above or below its values, and a
  table cut by a page break goes on after `<!-- page: N -->` with its header repeated.
- A caption like `Table 3: …` comes right before or after its table or figure.
- **Footnotes** are GFM footnotes: the call `[^3]` in the text, the note `[^3]: Note text`
  at the end of the same page (`[^p12-3]` when numbers restart). Endnotes stay where
  they are. A superscript with no matching note stays a superscript (`x²`, `Tan¹`).
- `<!-- figure text: … -->` holds the labels found inside a figure.

## Scanned PDFs and exit codes

| Code | Meaning | What to do |
|---|---|---|
| 0 | Success (warnings on stderr are normal) | read stdout |
| 1 | Missing, unreadable, not a PDF, damaged | check the path / file |
| 2 | Bad arguments (e.g. `--pages` past the end; the message says how many pages) | fix the arguments |
| 3 | Encrypted | ask the user for the password, rerun with `--password` |
| 4 | No text in the selected pages (scans) | see below |

Scanned pages have no text layer. pdfsift saves each one as an image and writes
`<!-- pdfsift: page 5 has no text layer (scanned); … -->` followed by
`![page 5 (scanned)](…/p005-page.png)`. If **no** selected page has text the exit code
is 4, but the Markdown is still written: look at the page images if you can view
images, otherwise tell the user the PDF needs OCR (e.g. `ocrmypdf in.pdf out.pdf`, then
run pdfsift on `out.pdf`). `pdfsift info` shows `scanned: …` before you convert.

## Pitfalls

- Do not pipe a big PDF straight into your context: `find` the fact, or check `info`
  and use `--pages`.
- Exit code 4 is not a crash; don't retry, and don't chain `pdfsift x.pdf && …` on scans.
- Every warning or error is one stderr line that ends with the fix; read it.
- Headings come from the PDF outline, tags or font sizes; on unusual layouts a heading
  may be a bold paragraph. Trust the page markers and the text more than the levels.
- A URL broken across lines in the PDF may keep a stray space (`https://site. org/x`);
  remove it before using the link. A list's last item can absorb the paragraph after it.
- Math is extracted as text (symbols may be missing or out of order); check equations
  against the page image if they matter.
- Output is deterministic: the same PDF gives the same Markdown, so you can rerun safely.
- pdfsift never uses the network and never runs anything in the PDF.

## MCP alternative

If the client supports MCP, `pdfsift mcp` exposes the same steps as tools
(`pdf_search` first for a fact, `pdf_info`, `pdf_toc`, `pdf_to_markdown` with `pages`), e.g.
`claude mcp add pdfsift -- npx -y @vitorsilverio/pdfsift mcp`.
