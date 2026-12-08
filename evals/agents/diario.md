# Diário do experimento com agentes

Registro corrido de cada rodada que compara agentes lendo PDFs **com** e **sem** o pdfsift. Não é um benchmark fixo: entre uma rodada e outra o pdfsift muda (é esse o ponto, corrigir o que a rodada anterior mostrou). Cada entrada diz o commit testado, o método, os números e as ameaças à validade, para que o artigo do blog possa contar a história inteira, inclusive o que não deu certo.

**Critério de sucesso** (decidido em 2026-12-07): um agente com pdfsift tem de ser **mais certeiro e mais barato** que o fluxo padrão dele, sem pdfsift. Não precisa ser perfeito, mas as duas metas juntas.

Resultados brutos em `evals/agents/results/`; tarefas e gabaritos em `tasks.json`; corretor em `score.py` (sem juiz de LLM: número com tolerância, `contains` ou regex).

---

## Rodada 1 — 2026-12-07: pdfsift contra pdftotext, ferramenta imposta

- **Quem rodou:** o agente que escreve os artigos do blog, com Haiku e com modelos gratuitos do OpenRouter (planilha `pdfsift-experimento-agentes-2026-12-07.xlsx`, fora do repositório).
- **Versão:** pdfsift 1.0.0.
- **Método:** kit do achado 048. Condição A só podia usar pdfsift; condição B só pdftotext. Tokens estimados por caracteres das saídas / 4.
- **Resultado (Haiku):** acerto empatado (83/87 nas duas). O pdfsift **gastou mais** tokens.
- **Por quê** (achados 050, 052): tabelas marcadas do Census repetiam a legenda e as notas em todas as células (saída 44% maior que o necessário); linhas longas e comentários de figura deixavam o `grep` caro; o agente lia documentos inteiros em vez de procurar.
- **O que mudou depois:** tabelas sem linhas de largura total (050), rodapé com DOI preservado (054), `pdfsift find` / `pdf_search` (055), `--line-breaks sentence` opcional (053), dicas de rota no `info`, nas descrições MCP, no Skill e no trecho para `AGENTS.md`.
- **Limitação:** a condição B proibia o que o agente faria sozinho (Read do PDF, Python); comparava ferramentas, não o fluxo real.

## Rodada 2 — 2026-12-08: fluxo padrão livre contra pdfsift com instruções (Haiku)

- **Versão:** commit `f2c612b` (1.0.0 + mudanças da 1.1 ainda não publicadas), binário release.
- **Modelo:** Claude Haiku, um subagente por pergunta e condição (40 agentes).
- **Tarefas:** 20 das 57 de `tasks.json`, sorteadas com semente fixa (`random.Random(1)`): 5 itens de lista, 4 células de tabela, 3 páginas de título, 3 de prosa, 2 em OCR, 1 tabela multipágina, 1 nota de rodapé, 1 caixa lateral. Gerador: `round2.py`.
- **Condições:**
  - **C (padrão):** só o PDF e a pergunta, todas as ferramentas liberadas, nenhuma menção ao pdfsift.
  - **S (pdfsift):** o mesmo, mais o trecho de `integrations/AGENTS-snippet.md` como instruções do projeto e o pdfsift instalado. Nada proibido: o agente escolhe.
  - Os PDFs foram copiados para fora do repositório, para C não achar as saídas convertidas em `tests/snapshots`.
- **Custo:** total de tokens que o harness reporta por subagente (entrada + saída, incluindo o contexto fixo do harness, ~34k). É custo real, não estimativa.

| Condição | Acertos | Tokens, média | Tokens, mediana | Usou pdfsift |
|---|---:|---:|---:|---:|
| C, padrão | 19/20 | 37.162 | 36.472 | 0 |
| S, pdfsift | 20/20 | 36.854 (−0,8%) | 36.504 | 20 |

S saiu mais barato em 11 das 20 perguntas. Chamadas de ferramenta: 35 (C) e 37 (S).

**Leitura:**
- **Adoção:** os 20 agentes com instruções usaram o pdfsift por conta própria, quase sempre `find` e às vezes `--pages N`.
- **Acerto:** a única diferença é a Tabela I do artigo do arXiv: o `pdftotext -layout` desalinhou as colunas e C respondeu 72.03 em vez de 72.75. É o tipo de erro que o pdfsift existe para evitar, mas uma pergunta não tem significância.
- **Custo, empatado:** a leitura propriamente dita custa 1k a 6k tokens sobre os ~34k fixos. Nessas perguntas de um fato só, em documentos curtos, o padrão do Haiku (`pdftotext | grep`, 1 ou 2 chamadas) já é barato.
  - S ganhou muito onde C se perdeu: renderizou a página como imagem (arborização, −7,6k) ou despejou o texto inteiro (econi, −4,5k).
  - S perdeu onde fez um passo a mais sem precisar: `find` seguido de `--pages` com a resposta já no hit (1040-ES, +4,9k; barreiras, +2,9k).
  - O trecho de instruções (~400 tokens) entra em cada pergunta deste teste. Numa sessão real ele é lido uma vez; descontado, a vantagem sobe para cerca de −1,8%.
- **Veredito honesto:** o critério não foi demonstrado. Acerto melhor por uma pergunta, custo praticamente igual.

**Falhas achadas e corrigidas:**
- Corretor: a normalização troca `_` por espaço e a regex do e-mail (`climate_change@nps.gov`) exigia `_`; as duas condições tinham sido marcadas erradas. Regex corrigida.
- pdfsift: `toc` do relatório FEDS aponta "Conclusion" na página 24, mas ela começa na 25 (o `find` acerta). A investigar.

**Ameaças à validade:** uma repetição por pergunta; perguntas fáceis (um fato, documentos curtos); só um modelo; o mesmo autor escreveu as tarefas e o pdfsift; custo inclui o contexto fixo do harness, que dilui as diferenças.

**Próximos passos:** (1) cortar o passo extra depois do `find`; (2) rodada com as tarefas longas e multipágina; (3) a mesma comparação com um modelo gratuito pelo OpenCode.
