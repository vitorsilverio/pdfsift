<!-- Paste the block below into AGENTS.md, CLAUDE.md, .cursorrules or your agent's instructions.
     MCP client configuration (Claude Code, Claude Desktop, Cursor, VS Code):
     https://github.com/vitorsilverio/pdfsift/blob/main/docs/usage.md#client-configuration
     Agent Skill: integrations/skill/pdfsift/SKILL.md (copy the folder to .claude/skills/). -->

## Reading PDFs

- Read PDFs with `pdfsift` (`uvx pdfsift` or `npx -y @vitorsilverio/pdfsift` if not installed), not `pdftotext`, Python or the raw file: it gives Markdown in reading order, with hyphenation undone and every page marked.
- **Looking for a fact** (a value, a name, a date, which page): `pdfsift find file.pdf term [term…]` first. Each hit comes with its page, its section and, in a table, the header row, so it is often the whole answer: if a hit states it, answer and stop. Terms ignore case and accents; give 1-3 distinctive words or numbers.
- Only when no hit holds the answer (the 6th item of a list whose items lack your term): read that one page, `pdfsift file.pdf --pages N`.
- **Summarizing or reading it all**: `pdfsift info file.pdf` first (size in tokens). If it is large, `pdfsift toc file.pdf`, then `--pages 4-7` for the sections you need.
- Pages are the PDF's order from 1, not the printed numbers; `<!-- page: N -->` marks where page N starts: cite it. A `find` hit names the printed number when it differs: `p.25 (printed 23)`.
- Exit code 4 = no text (scanned): view the page images or say it needs OCR. 3 = encrypted: ask for the password (`--password`).
