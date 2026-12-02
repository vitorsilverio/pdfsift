---
name: pdfsift
description: Read PDF files as structured Markdown (headings, lists, tables, images, page numbers) with the pdfsift CLI. Use whenever you need to read, summarize, search, quote or extract text, tables or figures from a PDF, or check whether a PDF is scanned. Works offline, no install needed (uvx or npx).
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

1. **Inspect first** (fast, writes nothing):
   `pdfsift info doc.pdf` → pages, whether pages are scanned, the outline, and
   `markdown: ~12.3k tokens`. Its `next:` lines are the commands to run next.
2. **Small PDF** (a few thousand tokens): convert it all, `pdfsift doc.pdf`.
3. **Big PDF**: get the map, then only the pages you need.
   `pdfsift toc doc.pdf` prints `- 3 Methods (pp. 4-7)`, then
   `pdfsift doc.pdf --pages 4-7`. `--pages` takes `3`, `2-4` or `1,5-7`.
4. **Need to keep it**: `pdfsift doc.pdf -o doc.md` (images go to `doc_assets/`).
5. **Want data, not prose**: `pdfsift doc.pdf --json` gives
   `{schema: 1, source, pages, warnings, items: [{type, page, ...}]}` with `type` in
   `heading`, `paragraph`, `list`, `table` (`header`, `rows`), `table_layout`, `image`…
   Ignore fields and item types you do not know (they are additive; `schema` changes
   only on a breaking change). Schema: `docs/schema/pdfsift.schema.json` in the repository.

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

- Do not pipe a big PDF straight into your context: check `info` and use `--pages`.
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
(`pdf_info`, `pdf_toc`, `pdf_to_markdown` with `pages`), e.g.
`claude mcp add pdfsift -- npx -y @vitorsilverio/pdfsift mcp`.
