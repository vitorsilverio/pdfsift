<!-- Paste the block below into AGENTS.md, CLAUDE.md, .cursorrules or your agent's instructions.
     MCP client configuration (Claude Code, Claude Desktop, Cursor, VS Code):
     https://github.com/vitorsilverio/pdfsift/blob/main/docs/uso.md#configuração-nos-clientes
     Agent Skill: integrations/skill/pdfsift/SKILL.md (copy the folder to .claude/skills/). -->

## Reading PDFs

- Read PDFs with `pdfsift` (`uvx pdfsift` or `npx -y @vitorsilverio/pdfsift` if not installed), not `pdftotext` or the raw file: it gives Markdown with headings, lists, tables and image paths in reading order.
- First `pdfsift info file.pdf` (pages, scanned pages, size in tokens). If it is large, `pdfsift toc file.pdf` and then `pdfsift file.pdf --pages 4-7` for the sections you need.
- Page numbers are the PDF's page order from 1 (as in `toc` and `--pages`), not the printed ones; `<!-- page: N -->` marks where page N starts: cite it.
- Images are written to disk; `![caption](path)` gives their path. A table in a fenced block is a layout pdfsift was unsure of: read it by column.
- Exit code 4 = no text (scanned): the Markdown with page images is still written; view the images or tell the user it needs OCR. 3 = encrypted: ask for the password (`--password`).
- `pdfsift --help` has the rest.
