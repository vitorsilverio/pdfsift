# 048 — Agentes de verdade: kit do experimento pdfsift contra pdftotext (1.0-a, fase 1)

## Estado

- **Kit pronto, rodada com agentes pendente.** Em `evals/agents/`: 29 tarefas com gabarito verificado, prompts das duas condições, corretor, gerador de lotes, executor para modelos gratuitos do OpenRouter e README de como rodar. Passos 2 e 3 de `docs/adocao.md` ("Validação") ainda não foram executados com agentes Haiku.
- **Dry run:** 3 tarefas por condição respondidas por mim (Claude) com as ferramentas, só para provar o encanamento (ver abaixo). **Não é resultado**: não mede nada sobre a qualidade do pdfsift.
- **Modelos gratuitos do OpenRouter:** o executor (`run_openrouter.py`) funciona de ponta a ponta, mas o dry run **não produziu resultado utilizável** (limite diário de 50 requisições dos modelos gratuitos esgotado; detalhes no fim). Nenhum JSONL de OpenRouter foi guardado.
- **Data:** 2026-12-03. pdfsift 0.7.0 (release), `pdftotext` 4.00 (Xpdf).

## O que o experimento mede

Cada tarefa é um PDF mais uma pergunta cuja resposta depende da estrutura. Um agente responde sob uma de duas condições: **A**, só `pdfsift` (`info`, `toc`, `--pages`, conversão); **B**, só `pdftotext` (com e sem `-layout`, `-f/-l`, `-enc UTF-8`). Por execução:

| Medida | Como |
|---|---|
| Acerto | `score.py` compara com o gabarito: `number` (com tolerância, aceita `1,234.5` e `1.234,5`), `contains` (todos os trechos, sem acento e caixa) ou `regex`. Sem juiz de LLM. |
| Tokens lidos | soma dos caracteres que a saída dos comandos mostrou ao agente, dividida por 4 (as linhas `CMD: <chars> <comando>` do agente; nas execuções do OpenRouter o executor mede de verdade e `calls` tem prioridade). |
| Chamadas | número de comandos. |
| Leitura parcial | usou `--pages` (A) ou `-f/-l` (B); em A também `info`/`toc`. Para B registra-se o uso de `-layout`. |

### As 29 tarefas

25 em PDFs de terceiros (corpus do achado 041 e `evals/questions.json`), 4 em PDFs gerados do corpus (as de `questions.json`, que já foram vistas no desenvolvimento; ficam como controle). 13 tarefas estão em documentos longos (16 páginas ou mais): 5 no relatório do Census (62 págs.), 5 no artigo do Zenodo sobre arborização (31 págs., tabela de 143 linhas em 4 páginas), 1 no artigo de manutenção (16) e 2 no Form 1040-ES (16).

| Estrutura testada | Tarefas |
|---|---:|
| item de lista (n-ésimo item, item numerado, marcador) | 8 |
| célula de tabela | 7 |
| página de um título (número de página do PDF, não o impresso) | 5 |
| célula de tabela que cruza páginas (arborização) | 3 |
| nota de rodapé / nota final | 2 |
| título associado a um trecho (slide) | 1 |
| tabela com células mescladas | 1 |
| valor que cruza colunas (parágrafo em duas colunas) | 1 |
| prosa (controle: não depende de estrutura) | 1 |

`verify_gold.py` confere que cada gabarito está de fato na camada de texto, na página indicada (`pdftotext -enc UTF-8`, só para validar o kit). Na primeira passada ele pegou 4 erros meus de página/hífen, já corrigidos.

### Justiça da comparação

- Mesmo orçamento (8 comandos por pergunta), mesmo texto de tarefa, mesmo conjunto de filtros (`grep`, `head`, `tail`, `sed -n`, `wc -c`) nas duas condições: o baseline **não** fica reduzido a "despejar tudo"; pode ler só as páginas com `-f/-l` e filtrar com `grep`.
- O prompt de B ensina `-layout`, `-f/-l` e `-enc UTF-8` (sem o último, o `pdftotext` no Windows imprime `?` no lugar de letras acentuadas). O prompt de A traz o resumo do `--help` do pdfsift. Nenhum dos dois traz dica do gabarito.
- Os lotes de 5 tarefas são embaralhados com semente fixa; as duas condições usam os mesmos lotes.

## Ameaças à validade

1. **Os agentes são modelos Claude** (e eu, no dry run). Podem ter familiaridade com Markdown e com ferramentas de linha de comando que não vale para outros modelos. Mitigação: o executor do OpenRouter roda modelos não Claude (Gemma, Nemotron).
2. **As tarefas foram escritas por nós**, sabendo o que o pdfsift faz bem (listas, tabelas, títulos). A escolha é enviesada para estrutura; no uso real muita pergunta é de prosa. Por isso há uma tarefa de prosa de controle e a proporção deve ser lida como "quando a estrutura importa".
3. **Parte das tarefas vem de `questions.json`** (finding 021), de onde as heurísticas do pdfsift foram afinadas; as de terceiros do achado 041 não, mas nós as escolhemos conhecendo as saídas.
4. **Tokens lidos auto-relatados** (Claude via shell): o agente pode contar errado. Mitigar conferindo algumas execuções com a transcrição; no OpenRouter a medida é objetiva.
5. **Amostra pequena**: 29 tarefas, uma repetição = 29 respostas por condição; recomendo 3 repetições. Diferenças de poucos pontos não são significativas.
6. **Filtros no shell** (`grep`) favorecem quem tem saída com uma linha por registro (as tabelas do pdfsift); no `pdftotext` padrão uma linha de tabela se parte em colunas separadas, e o filtro encontra só um pedaço. Isso é uma propriedade real das duas saídas, mas depende do hábito do agente em pedir contexto (`-A`, `-B`).
7. **Um ponto fraco real do pdfsift apareceu na preparação**: nas tabelas do Census (`A-4a`, `A-4b`) a primeira linha da tabela GFM repete a legenda inteira (~600 caracteres) em cada célula do cabeçalho, 9 mil caracteres por página de tabela; o `pdftotext -layout` deixa o cabeçalho enxuto mas separado das linhas. Não foi alterado (fora do escopo); é candidato a achado/decisão.
8. O PDF gerado (`libreoffice.pdf`) e o produtor único limitam a generalização dos 4 casos de corpus.

## Dry run (eu, Claude, como agente de teste)

Três tarefas por condição, usando só a ferramenta da condição, com filtros. **Eu já conhecia as páginas** (tinha examinado os documentos para escrever as tarefas), então as contagens de comandos e tokens são um limite inferior. O objetivo era só provar que `score.py` lê o formato.

| Condição | Execuções | Acerto | Tokens lidos (média) | Chamadas (média) | Usou `--pages` / `-f -l` | Usou `info`/`toc` |
|---|---:|---:|---:|---:|---:|---:|
| A (pdfsift) | 3 | 3/3 | 256 | 2,0 | 100% | 100% |
| B (pdftotext) | 3 | 3/3 | 448 | 1,7 | 100% | n/a |

Por tarefa (tokens A / B): `census-a4a-p90-2015` 259 / 536; `arbor-dypsis-decaryi` 366 / 26 (B achou com `grep -A2` em duas chamadas); `elec-objective-3` 145 / 782. Observações que valem para o desenho:

- Em B, a tabela do Zenodo sai do `pdftotext -layout` com o nome científico numa linha e o resto da linha na seguinte (`Dypsis decaryi` / `Palmeira-triângulo 31 1,33% E`); sem `-A` o `grep` acha só o nome. Em A a linha vem inteira.
- No artigo da Nigéria a lista de marcadores sai do `pdftotext` colada numa linha só (`● Define ... ● Identify ...`); a resposta continua ali, mas o agente precisa contar marcadores.
- O `toc` do artigo de arborização vem sujo (parágrafos viram títulos); `info`+`--pages` bastou porque a tabela era fácil de achar. Em tarefas de título, quem depende do `toc` herda esse erro.

Todos os 6 gabaritos pontuaram como esperado; o corretor lê tanto linhas `CMD:` quanto o log objetivo.

## Modelos gratuitos do OpenRouter como agentes extras

`run_openrouter.py` (só biblioteca padrão) faz o laço de chamada de ferramentas contra `https://openrouter.ai/api/v1/chat/completions`, com uma função `run(args, grep?, context?, head?)` cujo executável é fixo pela condição (pdfsift em A, pdftotext em B) e sem shell. Segurança: argumentos validados por lista permitida (A: `info`, `toc`, conversão com `--pages/--json/--no-images/-q`, e `--no-images` sempre acrescentado para nada gravar em disco; B: `-layout -raw -nopgbrk -f -l -enc` e saída obrigatória `-`), rejeição de `..`, de caminhos que não sejam o PDF da tarefa e de `-o`/`--assets`; só PDFs de `tests/corpus/`; chave lida do ambiente e nunca impressa nem gravada (as mensagens de erro passam por um filtro que a remove; as ferramentas rodam sem a chave no ambiente); saídas acima de 60 mil caracteres são cortadas com aviso nas duas condições e marcadas no JSONL; 429 com recuo exponencial, parada limpa em limite diário, três falhas seguidas e o executor encerra mantendo o que terminou. Cada registro guarda `calls` (argumentos, caracteres realmente devolvidos, corte, rejeição), `usage` da API, `stop`, `used_layout`. `score.py` usa `calls` quando existe e quebra o resultado por modelo.

Validação offline: os validadores de argumentos foram exercitados com 13 casos (aceitos e recusados, inclusive `-o`, `--assets`, `..`, outro caminho, saída que não seja `-`).

O que aconteceu no dry run ao vivo, sem maquiagem:

1. `google/gemma-4-31b-it:free`: **429 do provedor** ("temporarily rate-limited upstream", pool compartilhado) em todas as tentativas; a primeira versão do executor repetia por mais de 30 minutos sem aviso, então foi reescrita (tentativas limitadas, mensagem a cada recuo, parada após 3 falhas seguidas). Os outros quatro modelos da lista responderam a uma requisição de teste (1 s, sem recuo).
2. `nvidia/nemotron-3-ultra-550b-a55b:free` com 2 tarefas (`elec-heading-barriers`, `usgs-criterion-3`) nas duas condições: **nenhuma resposta**. O modelo achou o trecho certo (em A: `toc`, `--pages 10-12`, `info`, `--pages 11` ...), mas **repetiu as mesmas chamadas até esgotar as 8** e, quando pedi a resposta final, devolveu mensagem **vazia** (`finish_reason=stop`, `content` vazio, só campo `reasoning`). Em B, a primeira chamada despejou o documento inteiro (32 598 caracteres) e a história se repetiu. Contagem observada: 8 chamadas por execução, 9 requisições à API, ~27 mil tokens de prompt em A e ~93 mil em B para a mesma tarefa. Esses números estão neste texto e não em JSONL, porque apaguei o arquivo ao trocar o formato (o campo `last_response`) e o limite diário impediu repetir.
3. Correção feita depois: se a resposta final vier vazia, o executor pede uma vez mais em texto simples e registra `empty_reply_nudges` e o final do raciocínio. **Não foi testada ao vivo**: logo depois a API respondeu `Rate limit exceeded: free-models-per-day` (limite 50 requisições por dia nos modelos gratuitos, que o dry run e a primeira versão do executor consumiram). A parada limpa por limite diário foi exercitada de verdade e funcionou.

Consequências práticas: com ~9 requisições por execução e 50 por dia, **os modelos gratuitos dão cerca de 5 execuções por dia por conta** (ou 1000 por dia com 10 créditos); uma rodada de 29 tarefas × 2 condições × 2 modelos (116 execuções, ~1000 requisições) só cabe com créditos. Recomendo usar o OpenRouter como **verificação menor**: 8 a 10 tarefas, 1 modelo, em vários dias (o executor retoma de onde parou), ou pagar os 10 créditos. Os modelos de raciocínio podem falhar por motivo alheio às ferramentas (resposta vazia, repetição de chamadas); isso contamina a comparação A/B e deve ser lido como ruído do modelo, não do pdfsift.
