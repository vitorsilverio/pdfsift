# Retomar o trabalho

Estado atual para retomar uma sessão interrompida. Atualize ao fim de cada rodada.

## Prioridade (definida pelo usuário em 2026-11-29)
Não precisamos ser perfeitos: **bom o bastante para ser a melhor opção**. Primeiro, ser claramente melhor que `pdftotext` e publicar rápido (alfa 0.1.0); depois, subir versões com melhorias.

## Última rodada (2026-11-29, concluída)
Dois agentes `heuristic-implementer` em worktrees manuais (`.worktrees/<nome>`, branch `agent/<nome>`; o isolamento de worktree do harness não funciona nesta máquina):

| Branch | Tarefa | Achado |
|---|---|---|
| ~~`agent/markdown`~~ | Feito: merge em main (achado 011). Primeira saída Markdown: `pdfsift <arquivo.pdf>` → títulos, parágrafos (fusão entre colunas/páginas), desifenização ligada, listas simples; comparação com `pdftotext` | 011 |
| ~~`agent/colunas2`~~ | Feito: merge em main ([achado 012](achados/012-colunas-robustas.md)) | 012 |

Os agentes fazem commits pequenos e frequentes e mantêm `docs/achados/<n>-*.md` atualizado com o progresso ("Estado" no topo).

## Estado (2026-11-29)

Alfa 0.1.0 publicada em todos os canais ([release-0.1.0.md](release-0.1.0.md)); trusted publishing configurado no npm e no crates.io; `CHANGELOG.md` criado. O roadmap agora é por versão (0.1.1 → 1.0.0), com milestones de mesmo nome no GitHub (sem issues: a fonte da verdade é `docs/roadmap.md`). 0.2.0 (imagens) publicada em 2026-11-30. 0.3.0 (interface para agentes) publicada em 2026-11-30. Em andamento: **0.4.0, 1ª leva** (0.4.0-a a 0.4.0-e no roadmap, worktrees `.worktrees/<nome>`). Pendente do usuário: aprovar a decisão 0007 (código 4). Documentação para usuários: só README e `llms.txt` (decisão do usuário).

## Como retomar
1. `git worktree list` e `git log --oneline main..agent/<nome>` para ver o que cada branch já tem.
2. Ler o "Estado" no topo do achado de cada branch.
3. Se a branch estiver utilizável (fmt, clippy e testes passam), fazer o merge; senão, relançar o agente na mesma worktree pedindo para continuar de onde parou.
4. Integrar no roadmap, nas questões abertas e nas skills; remover worktrees e branches; atualizar este arquivo.

## Depois desta rodada
Alfa 0.1.0: reservar o nome no crates.io, npm e PyPI com um binário que já funcione (`dist`), README com comparação contra `pdftotext`.
