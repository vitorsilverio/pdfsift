# Retomar o trabalho

Estado atual para retomar uma sessão interrompida. Atualize ao fim de cada rodada.

## Prioridade (definida pelo usuário em 2026-11-29)
Não precisamos ser perfeitos: **bom o bastante para ser a melhor opção**. Primeiro, ser claramente melhor que `pdftotext` e publicar rápido (alfa 0.1.0); depois, subir versões com melhorias.

## Rodada atual (2026-12-01): 0.6.0 robustez e contrato. 1ª leva integrada em 2026-12-02; falta a 0.6.0-z (CHANGELOG, versão, release)
Cinco agentes em worktrees manuais (`.worktrees/<nome>`, branch `agent/<nome>`):

| Branch | Microtarefa | Achado |
|---|---|---|
| ~~`agent/snapshots`~~ | 0.6.0-a: snapshots (merge 2026-12-02) | 034 |
| ~~`agent/fuzz`~~ | 0.6.0-b: fuzzing e watchdog (merge 2026-12-02) | 035 |
| ~~`agent/criptografados`~~ | 0.6.0-c: criptografados (merge 2026-12-02) | 036 |
| ~~`agent/rotacao`~~ | 0.6.0-d: rotação (merge 2026-12-02) | 037 |
| ~~`agent/schema-json`~~ | 0.6.0-e: schema (merge 2026-12-02) | 038 |

Em andamento (2026-12-02): `agent/gdocs` (achado 039), tabela e parágrafos de PDF exportado do Google Docs, relatado por um colega. O PDF é da empresa: fica fora do repositório (`../problema-relatado/`). Entra na 0.6.0 antes da 0.6.0-z.

Retomada em 2026-12-02 após o rename da pasta `pdf2md` → `pdfsift` (worktrees reparados com `git worktree repair`); os cinco agentes foram relançados nas mesmas worktrees.

Caminho combinado: 0.6.0 (robustez e contrato) → 0.7.0 (contrato escrito em uso.md, benchmarks) → 1.0.0 (formato congelado, divulgação). Decisão 0010 fecha as questões de formato 2, 4, 5 e 9l. Os snapshots (a) vão mudar quando c, d e e entrarem: no merge, regravar e revisar o diff.

## Estado (2026-11-29)

Alfa 0.1.0 publicada em todos os canais ([release-0.1.0.md](release-0.1.0.md)); trusted publishing configurado no npm e no crates.io; `CHANGELOG.md` criado. O roadmap agora é por versão (0.1.1 → 1.0.0), com milestones de mesmo nome no GitHub (sem issues: a fonte da verdade é `docs/roadmap.md`). 0.2.0 (imagens) publicada em 2026-11-30. 0.3.0 (interface para agentes), 0.4.0 (texto rico) e 0.5.0 (tabelas II) publicadas em 2026-11-30. Próxima: 0.6.0 (rodada atual). Documentação para usuários: só README e `llms.txt` (decisão do usuário).

## Como retomar
1. `git worktree list` e `git log --oneline main..agent/<nome>` para ver o que cada branch já tem.
2. Ler o "Estado" no topo do achado de cada branch.
3. Se a branch estiver utilizável (fmt, clippy e testes passam), fazer o merge; senão, relançar o agente na mesma worktree pedindo para continuar de onde parou.
4. Integrar no roadmap, nas questões abertas e nas skills; remover worktrees e branches; atualizar este arquivo.

## Depois desta rodada
Alfa 0.1.0: reservar o nome no crates.io, npm e PyPI com um binário que já funcione (`dist`), README com comparação contra `pdftotext`.
