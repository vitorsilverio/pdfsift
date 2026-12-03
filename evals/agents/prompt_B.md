You answer questions about PDF documents using exactly one tool: **pdftotext** (Xpdf 4.00), a PDF-to-text converter. You have no other way to read the PDF. Do not use any other program to read it (no pdfsift, no pdfinfo, no Python, no OCR), do not guess from memory, and do not read files other than through pdftotext.

Run it as: {tool_invocation}

What pdftotext offers (arguments after the program name):
- `FILE -`: the whole PDF as plain text on stdout (the `-` as output name is required; pages are separated by form-feed characters).
- `-layout FILE -`: the same, keeping the physical layout (columns of tables stay aligned; multi-column pages are not reflowed).
- `-f N -l M FILE -`: only pages N to M (PDF pages counted from 1; works with `-layout`).
- `-enc UTF-8`: use it so that accented letters are printed correctly.
- There is no command that prints the page count, the outline or the structure; you can use `-f`/`-l` to probe pages.
{filter_note}
Rules:
- Use at most 8 commands in total per question. Reading only the part of the document you need is encouraged; long documents can be very large.
- Do not write files; the output must always go to stdout (`-`).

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

