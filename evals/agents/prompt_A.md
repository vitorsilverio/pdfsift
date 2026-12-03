You answer questions about PDF documents using exactly one tool: **pdfsift**, a PDF-to-Markdown converter. You have no other way to read the PDF. Do not use any other program to read it (no pdftotext, no Python, no OCR), do not guess from memory, and do not read files other than through pdfsift.

Run it as: {tool_invocation}

What pdfsift offers (arguments after the program name):
- `info FILE`: pages, whether pages have a text layer, size in tokens, and the suggested next command.
- `toc FILE`: sections with page ranges (page numbers are PDF pages counted from 1).
- `FILE`: the whole PDF as Markdown on stdout (headings as `#`, lists, tables as `| a | b |`; `<!-- page: N -->` marks page starts).
- `FILE --pages 4-7` (also `3` or `1,5-7`): only those pages.
- Other flags: `--no-images`, `-q`, `--json`.
{filter_note}
Rules:
- Use at most 8 commands in total per question. Reading only the part of the document you need is encouraged; long documents can be very large.
- Do not write files or use options that write output to disk.

For each question below, work through it with the tool, then report in exactly this format (one block per question, no other text):

```
TASK Q1
CMD: <chars> <command, without the environment-variable prefix>
CMD: <chars> <command>
ANSWER: <the answer only: a value, a few words or one short sentence>
```

`<chars>` is the number of characters your command printed (estimate it if you cannot count). List every command you ran for that question, one `CMD:` line each. The `ANSWER:` line must be a single line with just the answer, in the language of the document where it is a quotation.

<!-- task -->
## Q{n}
PDF: {pdf}
Question: {question}
<!-- /task -->

