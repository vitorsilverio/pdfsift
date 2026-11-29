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

## Rodada em andamento (2026-11-29, alfa)

| Branch | Tarefa | Achado |
|---|---|---|
| ~~`agent/tabelas`~~ | Feito, merge em main. Tabelas mínimas no Markdown (pipe table quando confiável, senão bloco alinhado) | 013 |
| ~~`agent/empacotamento`~~ | Feito, merge em main; checklist em [release-0.1.0.md](release-0.1.0.md) | `dist` com PDFium por plataforma, configuração de npm e PyPI (sem publicar), README com comparação, pânico de pipe em `dump`/`blocks` | — |

**Situação:** tudo em main, nada publicado. Nomes livres em crates.io, npm e PyPI em 2026-11-29. Próximo: o usuário verifica e **aprova antes de publicar** (crates.io, npm, PyPI, release no GitHub). Nada é publicado sem essa aprovação.

## Como retomar
1. `git worktree list` e `git log --oneline main..agent/<nome>` para ver o que cada branch já tem.
2. Ler o "Estado" no topo do achado de cada branch.
3. Se a branch estiver utilizável (fmt, clippy e testes passam), fazer o merge; senão, relançar o agente na mesma worktree pedindo para continuar de onde parou.
4. Integrar no roadmap, nas questões abertas e nas skills; remover worktrees e branches; atualizar este arquivo.

## Depois desta rodada
Alfa 0.1.0: reservar o nome no crates.io, npm e PyPI com um binário que já funcione (`dist`), README com comparação contra `pdftotext`.
