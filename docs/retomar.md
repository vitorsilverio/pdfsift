# Retomar o trabalho

Estado atual para retomar uma sessão interrompida. Atualize ao fim de cada rodada.

## Prioridade (definida pelo usuário em 2026-11-29)
Não precisamos ser perfeitos: **bom o bastante para ser a melhor opção**. Primeiro, ser claramente melhor que `pdftotext` e publicar rápido (alfa 0.1.0); depois, subir versões com melhorias.

## Rodada atual (2026-12-11): 1.3.0 publicada; artigo fechado com o corte da rodada 6, filas seguem para o diário
A 1.2.0 está em todos os canais: o `find` diz o número impresso da página (`p.25 (printed 23)`, JSON `printed_page`). Publicação: disparar PyPI e crates.io com `--ref main` (o ambiente de deploy recusa a tag); o runner macOS arm64 costuma ficar sem máquina, e aí é só repetir. Critério do usuário: agentes com pdfsift devem ser **mais certeiros e mais baratos** que o fluxo padrão, **nas perguntas comuns e nas armadilhas**. O registro completo está em `evals/agents/diario.md` (rodadas 5c e 6).

Corte para o artigo (2026-12-11; rodada 6, binário 1.1.2, 4 modelos gratuitos, só pares completos):
- **Perguntas comuns:** 27 pares, acerto igual (27 contra 27), −62% de tokens, pdfsift mais barato em 26 de 27.
- **Armadilhas:** 34 pares, 33 acertos contra 28, −58% de tokens, pdfsift mais barato em 29 de 34.
- **1.3.0, tarefas de página (DeepSeek):** folio 54,0k → 18,9k; página do PDF da Tabela 5 18,7k contra 53,9k do padrão; tudo certo.

Como rodar:
- `python -I evals/agents/opencode_sandbox.py run --out DIR --model M TAREFAS…`, com DIR no scratchpad: `zen-<modelo>` para as armadilhas, `zc-<modelo>` para as comuns, e `oc5`/`oc5c` para o Nemotron 3 Ultra.
- O executor retoma de onde parou, para quando a cota acaba (lê o log do OpenCode) e limpa a caixa de areia a cada execução.
- Modelos do OpenCode Zen, gratuitos e sem credencial: `opencode/deepseek-v4.1-flash-free`, `opencode/mimo-v2.6-flash-free`, `opencode/nemotron-3.5-super-vl-free`. A cota é por modelo e não renova às 00:00 UTC. A do OpenRouter renova.

Próximos passos (atualizado em 2026-12-11):
1. **O artigo do blog está fechado com o corte acima** (decisão do usuário, 2026-12-11). Os resultados que vierem depois **não** entram no artigo. O usuário pede ao agente do blog para regerar o post a partir do `.md`.
2. **As filas continuam** (`scratchpad/round6-rest.sh <mimo|nemotron|ultra>`, tentativa a cada 30 min). Faltam: MiMo 10 armadilhas e 18 comuns, Nemotron 3.5 1 e 18, Nemotron 3 Ultra 3 e 17. A cota do Zen parece diária: só liberou perto das 00:00 UTC. Pontuar com `scratchpad/score6.py <scratchpad>` e registrar no diário **só se mostrar algo a melhorar**.
3. **Testar a dica de diretório** (`--cwd-hint`) com o Nemotron 3.5 (`hint-nemo`), que roda depois do lote dele, em 5 tarefas em que ele teve chamadas negadas. O comando `denials --out DIR` lista as execuções com chamadas recusadas fora da caixa de areia.
4. ~~Medir o número impresso com a 1.3.0~~: feito (diário, 2026-12-11).
5. ~~Blocos de layout entre páginas~~: 1.3.0 (achado 056). ~~Cabeçalho repetido do Census~~: fica como está (achado 057). ~~Fontes não embutidas~~: 1.3.0, fontes do PDFium em todos os sistemas (achado 058).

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
