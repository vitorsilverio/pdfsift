# Agent integrations

Ready-made ways to tell an LLM agent that `pdfsift` exists and how to use it.

| What | File | How to use |
|---|---|---|
| Agent Skill | [`skill/pdfsift/SKILL.md`](skill/pdfsift/SKILL.md) | Copy the `skill/pdfsift/` folder to `~/.claude/skills/` (all projects) or `.claude/skills/` (one project), or to your client's skills directory |
| Instructions snippet | [`AGENTS-snippet.md`](AGENTS-snippet.md) | Paste the block into `AGENTS.md`, `CLAUDE.md` or your agent's instructions |
| MCP server | `pdfsift mcp` | `claude mcp add pdfsift -- npx -y @vitorsilverio/pdfsift mcp`; other clients: [docs/usage.md](../docs/usage.md#client-configuration) |

All three teach the same routes: to answer a question, `pdfsift find file.pdf term` → `pdfsift file.pdf --pages N` if the hit is not enough; to read or summarize, `pdfsift info` → `pdfsift toc` → `pdfsift file.pdf --pages N-M`.
The skill and the snippet run pdfsift without installing it (`uvx pdfsift` or `npx -y @vitorsilverio/pdfsift`).
