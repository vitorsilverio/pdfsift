# Retomar o trabalho

Estado atual para retomar uma sessão interrompida. Atualize ao fim de cada rodada.

## Prioridade (definida pelo usuário em 2026-11-29)
Não precisamos ser perfeitos: **bom o bastante para ser a melhor opção**. Primeiro, ser claramente melhor que `pdftotext` e publicar rápido (alfa 0.1.0); depois, subir versões com melhorias.

## Rodada atual (2026-11-30, em andamento): 0.5.0 tabelas II
Cinco agentes em worktrees manuais (`.worktrees/<nome>`, branch `agent/<nome>`):

| Branch | Microtarefa | Achado |
|---|---|---|
| `agent/tabela-tags` | 0.5.0-a: spans pelas tags `TD`/`/ColSpan`/`/RowSpan`, emissão achatada | 029 |
| ~~`agent/tabela-fios`~~ | Feito: merge em main. 0.5.0-b: fios vetoriais; colspan geométrico só no cabeçalho | 030 |
| ~~`agent/legenda-tabela`~~ | Feito: merge em main. 0.5.0-c: legenda ligada à tabela, `caption` no JSON | 031 |
| ~~`agent/intrusao-direita`~~ | Feito: merge em main. 0.5.0-d: tabela que entra na medianiz pela coluna da direita | 032 |
| ~~`agent/corpus-tabelas`~~ | Feito: merge em main. 0.5.0-e: documento `tables-ii` no corpus e linha de base | 033 |

`agent/tabela-tags` (a) está integrando com a b (que já está no main): uma função de achatamento só (`SpanCell`/`flatten`/`header_text` da a), um campo de cabeçalho só em `Body::Grid`, e a medição no `tables-ii` contra o achado 033. Depois: 0.5.0-f (validar no `tables-ii`) e 0.5.0-z (release). Decisões da rodada: 0006 e 0007 aceitas, 0009 nova.

## Estado (2026-11-29)

Alfa 0.1.0 publicada em todos os canais ([release-0.1.0.md](release-0.1.0.md)); trusted publishing configurado no npm e no crates.io; `CHANGELOG.md` criado. O roadmap agora é por versão (0.1.1 → 1.0.0), com milestones de mesmo nome no GitHub (sem issues: a fonte da verdade é `docs/roadmap.md`). 0.2.0 (imagens) publicada em 2026-11-30. 0.3.0 (interface para agentes) publicada em 2026-11-30; 0.4.0 (texto rico) em 2026-12-01. Próxima: **0.5.0 (tabelas II)**, a dividir em microtarefas. Documentação para usuários: só README e `llms.txt` (decisão do usuário).

## Como retomar
1. `git worktree list` e `git log --oneline main..agent/<nome>` para ver o que cada branch já tem.
2. Ler o "Estado" no topo do achado de cada branch.
3. Se a branch estiver utilizável (fmt, clippy e testes passam), fazer o merge; senão, relançar o agente na mesma worktree pedindo para continuar de onde parou.
4. Integrar no roadmap, nas questões abertas e nas skills; remover worktrees e branches; atualizar este arquivo.

## Depois desta rodada
Alfa 0.1.0: reservar o nome no crates.io, npm e PyPI com um binário que já funcione (`dist`), README com comparação contra `pdftotext`.
