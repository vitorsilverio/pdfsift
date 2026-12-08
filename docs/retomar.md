# Retomar o trabalho

Estado atual para retomar uma sessão interrompida. Atualize ao fim de cada rodada.

## Prioridade (definida pelo usuário em 2026-11-29)
Não precisamos ser perfeitos: **bom o bastante para ser a melhor opção**. Primeiro, ser claramente melhor que `pdftotext` e publicar rápido (alfa 0.1.0); depois, subir versões com melhorias.

## Rodada atual (2026-12-08): 1.1.2 publicada; experimento com agentes continua
A 1.1.2 está em todos os canais (1.1.0, 1.1.1 e 1.1.2 no mesmo dia). Rodada 5 com o Haiku feita (20/20, custo igual ao da rodada 3 depois das correções da 1.1.2). Publicação: disparar PyPI e crates.io com `--ref main` (o ambiente de deploy recusa a tag); o runner macOS arm64 costuma ficar sem máquina, e aí é só repetir. Critério do usuário: agentes com pdfsift devem ser **mais certeiros e mais baratos** que o fluxo padrão. O registro completo está em `evals/agents/diario.md`. Até aqui:
- **Mais barato:** confirmado nas tarefas difíceis e nas armadilhas (rodada 4: −8% de tokens na média, −54% de chamadas).
- **Mais certeiro:** o Haiku desconfia das armadilhas do pdftotext e se recupera pagando tokens. Só o Nemotron (gratuito) errou pelo caminho padrão (1 caso, rodada 4b).

Próximos passos:
1. Rodada 5 com o Nemotron nas 12 tarefas de `tasks-round4.json` (`opencode_sandbox.py`). A cota do OpenRouter (50 requisições/dia) renova às 00:00 UTC; cabem cerca de 5 tarefas por dia, nas duas condições.
2. Blocos de layout entre páginas: ainda saem inteiros na primeira página.
3. Custo do cabeçalho repetido nas tabelas do Census (a cada página onde o PDF o repete).
4. Fontes não embutidas: a saída difere entre plataformas (`docs/questoes-abertas.md`).

## Rodada anterior (2026-12-03): 1.0.0
A 0.7.0 foi publicada em 2026-12-03. A 0.7.1 foi preparada e não publicada: virou a 1.0.0, com o formato congelado (decisão do usuário, sem nova rodada dos colegas). Depois da 1.0: rodada do experimento com agentes (kit no achado 048), registro MCP e listas (`docs/divulgacao/listas-e-registros.md`), posts de divulgação. Três agentes:

| Branch | Tarefa | Achado | Modelo |
|---|---|---|---|
| `agent/agentes-reais` | 1.0-a: kit do experimento com agentes (depois, rodada com Haiku) | 048 | Sonnet |
| ~~`agent/gdocs-mobilia`~~ | 1.0-b: Google Docs (merge 2026-12-03) | 049 | Sonnet |
| ~~`agent/registro-mcp`~~ | 1.0-c: registros (merge 2026-12-03; envio é do usuário: `docs/divulgacao/listas-e-registros.md`) | — | Sonnet |

Congelar o formato só depois do retorno dos colegas.

## Rodada anterior (2026-12-02): 0.7.0, 1.0 candidata. Integrada inteira; 0.7.0-z (README, CHANGELOG, versão) feita, publicação em seguida
A 0.6.0 foi publicada em 2026-12-02 (a tag foi movida para d4d1977 depois de uma falha de build no Unix). Seis agentes em worktrees manuais (`.worktrees/<nome>`, branch `agent/<nome>`), com o modelo escolhido pela complexidade:

| Branch | Microtarefa | Achado | Modelo |
|---|---|---|---|
| ~~`agent/contrato`~~ | 0.7.0-a: contrato (merge 2026-12-02) | 040 | Sonnet |
| ~~`agent/corpus-terceiros`~~ | 0.7.0-b: corpus de terceiros (merge 2026-12-02) | 041 | Sonnet |
| ~~`agent/mensagens`~~ | 0.7.0-c: mensagens (merge 2026-12-02) | 042 | Sonnet |
| ~~`agent/tabelas-paginas`~~ | 0.7.0-d: tabelas entre páginas (merge 2026-12-02) | 043 | Sonnet |
| ~~`agent/json-paginas`~~ | 0.7.0-g: JSON entre páginas (merge 2026-12-02) | 046 | Sonnet |
| ~~`agent/determinismo`~~ | 0.7.0-h: determinismo (merge 2026-12-02) | 047 | Sonnet |
| ~~`agent/ci`~~ | 0.7.0-e: CI (merge 2026-12-02; MSRV subiu para 1.88) | 044 | Sonnet |
| ~~`agent/benchmark`~~ | 0.7.0-f: velocidade (merge 2026-12-02; 29 ms/página, 3,1× o pdftotext) | 045 | Haiku |

No merge: d muda a saída (regravar e revisar os snapshots); a e c se cruzam em uso.md ("Avisos e erros"), por isso c não edita uso.md e o coordenador integra.

## Estado (2026-11-29)

Alfa 0.1.0 publicada em todos os canais ([release-0.1.0.md](release-0.1.0.md)); trusted publishing configurado no npm e no crates.io; `CHANGELOG.md` criado. O roadmap agora é por versão (0.1.1 → 1.0.0), com milestones de mesmo nome no GitHub (sem issues: a fonte da verdade é `docs/roadmap.md`). 0.2.0 (imagens) publicada em 2026-11-30. 0.3.0 (interface para agentes), 0.4.0 (texto rico) e 0.5.0 (tabelas II) publicadas em 2026-11-30. Próxima: 0.6.0 (rodada atual). Documentação para usuários: só README e `llms.txt` (decisão do usuário).

## Como retomar
1. `git worktree list` e `git log --oneline main..agent/<nome>` para ver o que cada branch já tem.
2. Ler o "Estado" no topo do achado de cada branch.
3. Se a branch estiver utilizável (fmt, clippy e testes passam), fazer o merge; senão, relançar o agente na mesma worktree pedindo para continuar de onde parou.
4. Integrar no roadmap, nas questões abertas e nas skills; remover worktrees e branches; atualizar este arquivo.

## Depois desta rodada
Alfa 0.1.0: reservar o nome no crates.io, npm e PyPI com um binário que já funcione (`dist`), README com comparação contra `pdftotext`.
