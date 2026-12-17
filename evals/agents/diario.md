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

## Entre as rodadas 2 e 3 — o que mudou (commit `b145b91`)

- **Pontilhado vira coluna** (achado da rodada 2, pergunta do 1040-ES): os pontos de guia (`1st payment . . . . . April 15, 2026`) viravam 17 colunas de `.`. Agora a coluna feita só de pontos sai da tabela, e os pontos no fim de uma célula também (Census p60: −3,5% de caracteres; a tabela de datas do 1040-ES ficou `| 3rd payment | Sept. 15, 2026 |`).
- **Parar no hit:** o trecho para `AGENTS.md`, o Skill, a descrição MCP de `pdf_search` e o rodapé do `find` agora dizem para responder e parar quando um hit já traz a resposta, e abrir a página só quando nenhum traz (`if a hit is not enough, read its page: …`).

## Rodada 3 — 2026-12-08: tarefas difíceis (Haiku)

- **Versão:** commit `b145b91`, binário release.
- **Tarefas:** as 20 tarefas de `tasks.json` marcadas `long` (documentos de 16 a 62 páginas) que a rodada 2 não usou: 9 células de tabela (2 em tabela multipágina), 5 páginas de título, 2 notas de rodapé, 2 itens de lista em lei federal, 2 pares chave-valor em caixa.
- **Método:** o mesmo da rodada 2 (C livre contra S com instruções; um subagente por pergunta; tokens reais do harness).

| Condição | Acertos | Tokens, média | Tokens, mediana | Maior custo | Chamadas | Usou pdfsift |
|---|---:|---:|---:|---:|---:|---:|
| C, padrão | 20/20 | 38.457 | 37.116 | 50.913 | 59 | 0 |
| S, pdfsift | 20/20 | 36.945 (−3,9%) | 35.923 (−3,2%) | 41.408 | 32 (−46%) | 20 |

S saiu mais barato em 15 das 20 perguntas.

**Leitura:**
- **Acerto empatado:** nestas tarefas o Haiku acertou tudo também pelo caminho padrão. O pdftotext com `-layout` alinhou bem as tabelas do Census e do econi, e o agente conferiu a aritmética quando desconfiou.
- **Custo:** o ganho vem das tabelas grandes. Na Gini do Census, C gastou 50,9k em 5 chamadas, contra 36,9k em 1. No 90º percentil, 44,4k contra 41,4k. Na construção nova do econi, 46,4k contra 40,5k: C chegou a renderizar páginas como imagem. Nas perguntas de página de título, S responde com 1 `find` (o hit `[heading]` traz a página) e C pagina o texto com `pdftotext -f/-l`.
- **Chamadas:** quase a metade. Cada chamada é uma volta do modelo, então isso também é latência.

**Falhas do pdfsift achadas nesta rodada:**
- Pontilhado colado numa palavra só (`New Construction ........`) ainda ficava na célula do sumário. **Corrigido** depois da rodada (uma palavra de 4 ou mais pontos no fim da célula sai).
- PLAW-118publ5: a hifenização de fim de linha não é desfeita (`Rep-resentatives`, `addi-tional`, `there-after`). A investigar.
- `find "fiscal year 2024"` na lei tem dezenas de hits; o trecho da Sec. 311 fica fora dos 10 primeiros e o agente teve de ler a página.
- O caminho de seção nos hits do econi repete o título do documento (`Economic Indicators > JANUARY 2025 > Council of Economic Advisers > …`): tokens gastos em toda linha.

## Rodada 3b — 2026-12-08: modelo gratuito pelo OpenCode (Nemotron)

- **Modelo:** `nvidia/nemotron-3-ultra-550b-a55b:free` (OpenRouter), pela CLI do OpenCode 1.19.6 (`opencode_sandbox.py`).
- **Caixa de areia:** uma pasta por condição com `opencode.json`: só leitura, `pdftotext`/`pdfinfo`/`grep`/`head`/`tail`/`sed -n`/`wc` no shell, nada de Python, edição, web ou pastas de fora. Em S, mais `bin/pdfsift` e um `AGENTS.md` com o trecho de `integrations/`, que o OpenCode carrega como instrução do projeto, como faria num projeto real.
- **Custo:** soma dos tokens que o OpenCode reporta por passo (entrada + saída + raciocínio + cache lido).
- **Tarefas:** só 2 (limite de 50 requisições por dia do plano gratuito, ~5 requisições por execução): `f1040es-3rd-payment` e `arxiv-dcase-park`.

| Tarefa | C, padrão | S, pdfsift |
|---|---|---|
| 1040-ES, 3º pagamento | certo; 23.742 tokens; 2 chamadas | certo; 19.664 (−17%); 2 chamadas |
| arXiv, Tabela I | certo; 32.551 tokens; 3 chamadas | certo; 12.688 (−61%); 1 chamada |

Em C o Nemotron despejou as 200 primeiras linhas do `pdftotext` antes de procurar; em S foi direto ao `find`. No 1040-ES ainda abriu a página depois de um hit que já trazia a data.

**Falhas do próprio experimento (corrigidas antes destes números):**
- O OpenCode toma a pasta do projeto da variável `PWD` herdada do shell, não do diretório do processo. A primeira tentativa rodou no repositório do pdfsift, sem o `opencode.json` e portanto **sem as restrições** (o agente usou `ls` e `find` e achou o PDF no corpus). Nada foi escrito. Agora `--dir` e `PWD` apontam para a caixa de areia, e `opencode debug config` confirma as permissões.
- No Windows, `opencode.cmd` só passa a primeira linha de um argumento: o modelo recebia "Answer a question about a PDF file." sem a pergunta. O prompt agora vai numa linha.
- O OpenCode carregou sozinho uma skill "pdf" instalada na máquina (que ensina pypdf) e chamou um modelo pago para o título da sessão. Skills negadas; `small_model` fixado no modelo gratuito.

## Placar até aqui (critério: mais certeiro **e** mais barato)

| Rodada | Modelo | Tarefas | Acerto C → S | Custo S contra C |
|---|---|---:|---|---|
| 2 | Haiku | 20 fáceis | 19 → 20 | −0,8% média, +0,1% mediana |
| 3 | Haiku | 20 difíceis | 20 → 20 | −3,9% média, −46% chamadas |
| 3b | Nemotron | 2 | 2 → 2 | −17% e −61% |

Leitura honesta: o pdfsift nunca errou onde o padrão acertou, acertou uma que o padrão errou, e é mais barato nas tarefas difíceis e com o modelo mais fraco. A vantagem sobre o Haiku em perguntas fáceis é pequena, porque o padrão já é bom e o custo fixo do harness (~34k tokens) dilui qualquer diferença. "Mais certeiro" ainda se apoia numa pergunta só: falta uma amostra em que o padrão erre mais (modelos mais fracos, tabelas sem `-layout`).

## Entre as rodadas 3 e 4 — correções a partir das falhas achadas

- **Hifenização** (`906c5ef`): um único hífen gravado como objeto próprio fazia o documento inteiro manter os hífens de fim de linha. Agora vale a maioria. PLAW-118publ5 e NASA TN D-4349 perderam as palavras partidas (`Rep-resentatives`, `ampli-fier`).
- **Glifos sem Unicode** (`a09c44d`): o econi desenha os pontos de guia com um glifo sem mapeamento, que vira `�`. Palavras feitas só de dois ou mais `�` saem; o Markdown do econi ficou 17% menor, e a tabela "New Construction" voltou a ser detectada.
- **`find`** (`a09c44d`): os níveis de seção comuns a todos os hits saem uma vez só (`all under: …`), e um termo da busca no título da seção conta no ranking. `find econi "New Construction" 2023` agora traz a linha certa em primeiro.
- **`find` com 10 hits na lei:** não se repetiu. Com "fiscal year 2024" e "age", o trecho certo (53 anos) já vem em primeiro; a falha da rodada 3 veio da busca que o agente montou.
- **`toc` do FEDS** (`fc0923b`): o PDF tem o outline errado (capa inserida depois: 10 entradas uma página antes, e o apêndice apontando para a p.2). O `toc` agora confere cada destino com o texto da página e corrige; a saída diz quantos corrigiu. Dos 39 PDFs do corpus com outline, só o FEDS mudou.

## Rodada 4 — 2026-12-08: armadilhas do pdftotext (Haiku)

- **Versão:** commit `69ae92c` (todas as correções acima), binário release.
- **Tarefas:** 12 novas em `tasks-round4.json`, escolhidas por um agente para *enganar* o fluxo padrão. Ele rodou `pdftotext` e `pdftotext -layout` na página e só ficou com casos em que a resposta sai desalinhada, separada do rótulo ou ambígua. As respostas certas foram conferidas na imagem da página, não na saída do pdfsift. Os tipos: tabelas com colunas deslocadas (arXiv DCASE, KLM HIRS/AMSU, FEDS), texto em duas colunas, página de tabela contra página que a cita, e número de página impresso (que o pdfsift remove de propósito: a tarefa ficou porque é honesta).
- **Método:** o mesmo das rodadas 2 e 3.

| Condição | Acertos | Tokens, média | Tokens, mediana | Chamadas | Renderizou a página |
|---|---:|---:|---:|---:|---:|
| C, padrão | 12/12 | 41.685 | 42.213 | 50 | 4 |
| S, pdfsift | 12/12 | 38.278 (−8,2%) | 36.870 (−12,7%) | 23 (−54%) | 0 |

S saiu mais barato em 10 das 12 perguntas.

**Leitura:**
- **O pdftotext enganou de fato** em 7 das 12 perguntas: deu o valor da linha errada (DCASE C: 54.23 em vez de 59.09), fez 74.10 parecer a coluna Tram, pôs 4.45 na linha do canal 13 ou perdeu os rótulos das linhas. O Haiku **desconfiou em todos os casos** e se recuperou: renderizou a página como imagem (4 vezes), usou `pdftotext -raw` ou recalculou o comprimento de onda a partir do número de onda. Por isso o acerto empatou: com este modelo, a armadilha vira custo, não erro (+5k a +15k tokens e 4 a 7 chamadas).
- **O pdfsift entregou a linha certa direto:** 1 a 3 chamadas, sem imagem.
- **Onde S perdeu:**
  - FEDS Tabela 8, beta: +9,1k. O `find "Table 8" beta` achou a legenda, mas não a tabela: a tabela é um bloco de layout e o hit de legenda não a mostra. O agente leu a página.
  - Número de página impresso: +3,6k. O pdfsift remove o rodapé; o agente o recuperou com `pdfsift blocks`.
- **Erro de página no pdfsift:** a continuação da tabela HIRS/3 (p.13) sai dentro da p.12. Os dois agentes S citaram a p.12 para uma linha que está na p.13. A resposta estava certa; a página citada, não.

**Conclusão parcial:** com o Haiku, "mais certeiro" ainda não se mostrou nos acertos, porque ele detecta as armadilhas e paga para sair delas. "Mais barato" se confirma justamente nas armadilhas. Para medir acerto é preciso um modelo que não desconfie tanto (modelo gratuito, ou um limite de chamadas).

## Rodada 4b — 2026-12-08: armadilhas com o modelo gratuito (Nemotron, OpenCode)

Mesma caixa de areia da 3b, binário `69ae92c`. O plano: 3 tarefas da rodada 4. O limite diário do plano gratuito (50 requisições) acabou no meio: só 3 das 6 execuções terminaram.

| Tarefa | C, padrão | S, pdfsift |
|---|---|---|
| DCASE Tabela I, Device/Tram | certo (51.08); 22.672 tokens | certo; 20.681 (−9%) |
| DCASE Tabela II, Device/C | **errado: 48.52** (certo: 59.09); 20.674 | sem resposta (429 no meio da execução) |
| KLM HIRS/3 canal 13 | 429 | 429 |

**O primeiro erro do caminho padrão por armadilha do pdftotext.** O Nemotron leu o `pdftotext` sem `-layout`, que imprime os valores da tabela coluna a coluna, e tomou o valor errado sem desconfiar. O Haiku, na mesma tarefa, desconfiou e renderizou a página. É a hipótese da rodada 4: o modelo mais fraco é que transforma a armadilha em erro. Ainda é um caso só; repetir amanhã, com a cota renovada, nas 12 tarefas.

## Depois da rodada 4

- **`find` mostra a tabela pequena sob o hit da legenda** (perda da FEDS Tabela 8, +9,1k): `find feds "Table 8" beta` agora traz a tabela de layout inteira (7 linhas) logo abaixo da legenda, com `β 0.991` na coluna (1).
- **Tabela entre páginas sai em um pedaço por página** (`5f8baaf`; perda do KLM HIRS/3, página citada errada): a tabela continua analisada como uma só, mas cada linha sai depois do marcador da sua página. Muda o contrato da 1.0, que imprimia a tabela inteira na primeira página; o usuário decidiu tratar como correção na 1.1. Custo: as tabelas do Census repetem o cabeçalho longo a cada página (só onde o PDF repete). Os blocos de layout continuam inteiros na primeira página.
- **Cabeçalho de tabela de layout separado dos dados** (`5f8baaf`; econi p.14): os dois blocos viram um só quando o de cima é texto e o de baixo é número.
- **Pontos de guia fora do texto** (`71820f2`; ruído do 1040-ES): saem dos parágrafos e dos blocos de layout, mas continuam visíveis para a detecção de tabelas (removê-los antes desfazia a tabela de vencimentos do 1040-ES). Census P60-279: −8,4% de tokens; 1040-ES: −9,2%; corpus inteiro: −2,4%.
- **Ainda aberto:** a lista do 1040-ES para quem não é casado (`$2,050 $4,100` separados dos rótulos) é erro de estrutura, não de ruído.

## Publicação da 1.1.0 e correções seguintes (2026-12-08)

- **1.1.0 publicada** em todos os canais (GitHub Release, npm, Homebrew, PyPI, crates.io). A publicação esbarrou em três coisas que não eram código:
  - **Saída diferente no Linux** em três PDFs com fontes não embutidas (NASA TN D-4349, guia KLM, booklet NOAA-N). O PDFium desenha essas fontes com uma fonte do sistema, cuja métrica muda entre Windows e Linux: uma referência partiu em dois, linhas de status trocaram de ordem. Reproduzido no WSL com o PDFium da CI. Esses três PDFs agora são comparados só no Windows. Isso é uma **ameaça à validade** do experimento: as rodadas rodaram no Windows, e um agente no Linux leria uma saída um pouco diferente nesses documentos.
  - **Timeout de rede** do runner macOS x86_64 ao verificar a atestação do PDFium.
  - **Fila sem runner macOS arm64** no PyPI, cancelada depois de 15 min.
  As duas últimas resolveram com um rerun.
- **JSON `continued` nas tabelas:** o pedaço de tabela que continua de outra página vem marcado. O `find` usa essa marca em vez de adivinhar pela forma do cabeçalho.
- **1040-ES, lista para quem não é casado** (aberto desde a rodada 4): com só duas linhas, ela ficava abaixo do mínimo de 3 da detecção de tabelas. A exceção vale para linhas com pontos de guia; com menos de 3 linhas, só contam as fronteiras onde o agrupamento separou blocos. Agora sai `| 65 or older or blind | $2,050 |`, como a lista de quem é casado. Nenhuma outra mudança no corpus.
- **Legenda dentro da tabela** (12 tabelas do guia KLM, achada ao conferir o `find "channel 13"`): a árvore de estrutura punha a legenda centrada numa célula da primeira linha. A legenda virava o cabeçalho, e o cabeçalho real virava linha de dados. Agora sai como legenda.
- **Frase sem resultado no `find`:** `"channel 13"` não acha `Channel No. 13`, e um agente via MCP que passa a pergunta como uma string cai nisso. A mensagem agora diz como buscar as palavras separadas.

## Rodada 5 — 2026-12-08: as tarefas da rodada 3 de novo, com a 1.1.1 (Haiku)

- **Versão:** 1.1.1 (commit `040c970`), binário release.
- **Tarefas:** as mesmas 20 da rodada 3.
- **Método:** igual ao das rodadas 2 e 3, mas **só a condição S foi refeita**. O caminho padrão (C) não depende do pdfsift, então os números de C são os da rodada 3. Ressalva: C e S5 não rodaram no mesmo dia; a variação de um mesmo agente de uma execução para outra fica dentro da comparação.

| Condição | Acertos | Tokens, média | Tokens, mediana | Maior custo | Chamadas |
|---|---|---:|---:|---:|---:|
| C, rodada 3 | 20/20 | 38.457 | 37.116 | 50.913 | 59 |
| S, rodada 3 (1.0+) | 20/20 | 36.945 | 35.923 | 41.408 | 32 |
| S, rodada 5 (1.1.1) | 20/20 | 38.340 | 36.190 | 53.540 | 41 |

S5 saiu mais barato que C em 12 das 20 perguntas, e mais barato que S3 em 9.

**Leitura:** a média piorou por causa de duas perguntas. Nas outras 18 o custo ficou igual ou caiu (Construção nova do econi: 40,5k → 36,6k, 1 chamada).
- **1040-ES, pessoa casada (53,5k, 10 chamadas; S3 38,8k):** a lista de quem não é casado, que antes saía solta, agora também é tabela (correção da 1.1.1). O `find "both spouses" blind` passou a dar duas tabelas parecidas sob "What's New", sem nada que diga qual é de quem. A pergunta fala em "worksheet instructions", e a lista fica em "What's New"; o agente vasculhou o documento para conferir a premissa errada da pergunta. **Corrigido depois da rodada:** uma tabela sem legenda leva como legenda, no `find`, a frase terminada em dois-pontos logo antes dela ("A married individual … and are:").
- **Census Gini 1996 (51k, 4 chamadas; S3 36,9k):** o hit trazia a linha certa, mas com 19 colunas. O "1996" casava o rótulo da linha, e nesse caso o `find` mostrava todas as colunas; o agente teve de contar até a 14ª e acabou lendo as páginas. **Corrigido depois da rodada:** quando um termo nomeia uma coluna no cabeçalho, o hit mostra só o rótulo e essa coluna (`| 1996 | 0.455 |`, "columns shown: 2 of 19").

**Lição para o artigo:** uma correção de estrutura (a lista virar tabela) piorou o custo de uma pergunta vizinha. Por isso o experimento precisa ser repetido depois de cada correção, não só nas perguntas que a motivaram.

**Confirmação (rodada 5b, mesmo dia, commit `3ca9fa0`):** refiz só as duas perguntas que pioraram, com as correções.

| Pergunta | S3 (1.0+) | S5 (1.1.1) | S5b (`3ca9fa0`) |
|---|---:|---:|---:|
| Census Gini 1996 | 36.867 (1 chamada) | 51.066 (4) | 38.484 (3) |
| 1040-ES, pessoa casada | 38.794 (3) | 53.540 (10) | 37.452 (2) |

As duas voltaram à faixa da rodada 3, com a resposta certa. No Gini, o agente ainda conferiu a página. No 1040-ES, o hit trouxe "A married individual … and are:" acima da tabela, e o agente nem estranhou a premissa da pergunta. Com a S5b no lugar das duas, a média da rodada 5 ficaria em cerca de 36.900 tokens, a mesma da rodada 3. Caso de uma execução só; a variação entre execuções do mesmo agente é da ordem de 1 a 2k.

## Rodada 5c — 2026-12-09: armadilhas com o modelo gratuito, com a 1.1.2 (Nemotron, OpenCode)

A repetição prometida na 4b. A caixa de areia é a mesma, e o binário é o da 1.1.2. A ordem das tarefas foi escolhida para que as armadilhas mais fortes rodassem antes de a cota acabar. Cada tarefa rodou nas duas condições em seguida, para não sobrar tarefa só com um lado. A cota diária (50 requisições) deu para 5 das 12 tarefas. As outras 7 devolveram 429 nas duas condições e ficam para depois da renovação (00:00 UTC).

| Tarefa | C, padrão | S, pdfsift | Tokens S/C |
|---|---|---|---:|
| DCASE Tabela II, Device/C | **errado: 51.89** (certo: 59.09); 77.085, 8 chamadas | certo; 19.319, 2 | −75% |
| KLM HIRS/3 canal 13 | **errado: 4.45 µm** (certo: 4.57); 45.425, 5 | certo; 19.483, 2 | −57% |
| FEDS Tabela 8, β | **errado: 0.048** (certo: 0.991); 58.038, 3 | certo; 20.432, 2 | −65% |
| ACS Tabela 2, SF, MOE | certo (2.6); 43.932, 4 | certo; 22.177, 2 | −50% |
| MeanFlow Tabela 2, MP-SENet RTF | certo (0.019); 35.484, 4 | certo; 21.391, 2 | −40% |
| **Total** | **2/5**; média 51.993 | **5/5**; média 20.560 | **−60%** |

**O objetivo aparece pela primeira vez nos dois eixos, na mesma rodada.** Com o modelo mais fraco, o caminho padrão errou 3 das 5 armadilhas, sem desconfiar de nenhuma. Os três erros são valores da linha ou da coluna vizinha, que o `pdftotext` sem `-layout` embaralha. Com o pdfsift, o modelo acertou as 5. Em todas fez o mesmo par de chamadas: `find` e depois `--pages` da página do hit. Gastou menos tokens em todas as tarefas.

Detalhes:
- **DCASE C:** o erro repete o da 4b, agora com outro valor errado (51.89 em vez de 48.52). Desta vez o modelo procurou mais (8 chamadas), mas sem ler a página com `-layout`, e não saiu do embaralhamento.
- **KLM C:** 4.45 µm não é o valor do canal 13. Na rodada 4, a 1.0 levava o agente S a citar a página errada; com a 1.1.2, ele leu as páginas 12–13 e respondeu certo.
- **FEDS C:** 0.048 é de outra célula da tabela, não o β da coluna (1). O modelo despejou o documento inteiro, e daí vem a maior parte dos 58k tokens.

**Limites:**
- São 5 tarefas, com uma execução cada, todas escolhidas por terem armadilha. Não representam o uso comum; as rodadas 3 e 5 (tarefas comuns) continuam sendo a referência para o custo médio.
- Os tokens são os que o OpenCode reporta, incluindo a leitura de cache, e não se comparam diretamente com os do Haiku.
- As 7 tarefas restantes podem mudar a proporção. Numa delas (DCASE Tabela I, Tram), a 4b já mostrou empate no acerto.

## Rodada 6 — 2026-12-09: modelos gratuitos do OpenCode Zen, armadilhas e perguntas comuns (parcial)

**Por quê:** a rodada 5c só tinha armadilhas, e o uso real não é assim. O pdfsift precisa acertar mais onde há armadilha e não perder nas perguntas comuns, no acerto nem no custo. Por isso a rodada 6 juntou as 12 armadilhas da rodada 4 e as 20 perguntas comuns das rodadas 3 e 5.

**Modelos:** três modelos gratuitos do próprio OpenCode (Zen), de famílias diferentes: `deepseek-v4.1-flash-free`, `mimo-v2.6-flash-free` e `nemotron-3.5-super-vl-free`. Não precisam de credencial e não gastam a cota do OpenRouter. A caixa de areia é a mesma, e o binário é o da 1.1.2. Os seis lotes (3 modelos × 2 conjuntos) rodaram em paralelo.

**O Zen também tem limite gratuito:** "Free usage limit reached" às 20:06 UTC, depois de 31 execuções completas. Nenhuma execução registrada foi afetada; as que estavam no ar quando o limite veio ficaram presas em retentativas e foram descartadas.

### Armadilhas

| Modelo | Tarefas | C acertos | S acertos | Tokens médios C → S |
|---|---:|---:|---:|---|
| DeepSeek V4.1 Flash | 6 | 5 | **6** | 80.205 → 14.575 (−82%) |
| Nemotron 3.5 Super | 2 | 1 | 1 | 71.358 → 95.866 (+34%) |

- **DeepSeek:** o padrão errou de novo a DCASE Tabela II (54.23). Na FEDS Tabela 8 acertou, mas gastou 289k tokens em 25 chamadas. Com o pdfsift, cada tarefa precisou de 1 ou 2 chamadas e de 12k a 20k tokens.
- **Nemotron 3.5, DCASE:** o padrão errou (54.23) e o S acertou, mas o S gastou mais (34,9k contra 26,9k). Antes do `find`, o modelo chamou `info` e depois leu a página inteira; o padrão parou cedo, no `grep`, e errou barato.
- **Nemotron 3.5, KLM canal 13: o S errou (4.45 µm) e gastou 157k tokens, sem chamar o pdfsift nenhuma vez.** Foi de `pdftotext -layout` e caiu na mesma armadilha do padrão. *Correção, 2026-12-10:* a primeira leitura foi "ignorou o AGENTS.md", e está errada. O modelo leu o snippet (procurou `uvx` e `npx`, que só aparecem ali), mas sua primeira chamada, que listaria `bin/`, foi **negada pela caixa de areia**. O Nemotron 3.5 costuma passar um `workdir` inventado (`/scratchpad/...`, `/workspace`), e o OpenCode trata esse caminho como diretório externo e nega a chamada. Ver "Negações da caixa de areia", na continuação abaixo.

### Perguntas comuns

| Modelo | Pares | C acertos | S acertos | Tokens somados C → S |
|---|---:|---:|---:|---|
| DeepSeek V4.1 Flash | 3 | 3 | 3 | 117.636 → 51.167 (−57%) |
| MiMo V2.6 Flash | 2 | 2 | 2 | 124.579 → 23.412 (−81%) |
| Nemotron 3.5 Super | 2 | 2 | 2 | 141.709 → 115.416 (−19%) |

As perguntas foram títulos de seção (página do título 3.3 da apostila de manutenção, "Slewing Rate" da NASA) e uma nota de rodapé da FEDS. Empate no acerto, e o S foi mais barato nos 7 pares. A sobra do Nemotron é menor porque ele explora antes de responder (`ls`, `pwd`, `glob`) mesmo com o pdfsift.

### Problemas de método achados nesta rodada

- **Arquivos de uma execução ficavam para a seguinte.** O `pdftotext ARQ out.txt` está liberado e grava na caixa de areia. Achei `out.txt`, `p11.txt` e `p12.txt` deixados por execuções anteriores. Nenhuma resposta registrada parece ter usado esses arquivos (cada tarefa usa outro PDF e regrava o `out.txt`), mas a contaminação era possível, inclusive nas rodadas 3b, 4b e 5c. **Corrigido:** o executor agora limpa a caixa de areia depois de cada execução.
- **O tempo limite não funcionava no Windows.** Matar o `opencode.cmd` deixava o `opencode.exe` segurando a saída, e com a cota esgotada o OpenCode tenta de novo para sempre. **Corrigido:** agora mata a árvore de processos, para o lote quando aparece a mensagem de cota esgotada e, na próxima chamada, pula as tarefas já feitas. Uma execução sem resposta conta como erro do modelo e não é repetida: repetir até sair resposta seria escolher o resultado.

### Leitura parcial

Somando a 5c (Nemotron 3 Ultra) e esta rodada: nas **armadilhas**, o padrão acertou 8 de 13 e o pdfsift, 12 de 13. O único erro do S veio de uma execução em que a caixa de areia bloqueou o pdfsift. Nas **perguntas comuns**, o acerto empatou (7/7 contra 7/7) e o pdfsift foi mais barato em todos os pares. A exceção de custo é o Nemotron 3.5 na DCASE. Ainda é pouco: faltam 6 armadilhas do DeepSeek, 12 do MiMo, 10 do Nemotron 3.5 e 53 pares de perguntas comuns, que rodam quando a cota renovar.

### Continuação (2026-12-10): mais pares, e dois defeitos do executor

**Cotas.** Às 00:00 UTC a do OpenRouter renovou, mas a do Zen não. As cotas do Zen são por modelo e parecem renovar em janela própria: o DeepSeek rendeu muito mais que o MiMo e o Nemotron 3.5. Só entram na conta os pares completos (C e S da mesma tarefa sem erro).

| Modelo | Conjunto | Pares | C certas | S certas | Tokens médios C | Tokens médios S | Δ | S mais barato | S usou pdfsift |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Nemotron 3 Ultra (OpenRouter) | armadilhas | 6 | 3 | **6** | 50.323 | 19.199 | −62% | 6/6 | 6/6 |
| Nemotron 3 Ultra (OpenRouter) | comuns | 3 | 3 | 3 | 83.215 | 14.568 | −82% | 3/3 | 3/3 |
| DeepSeek V4.1 Flash | armadilhas | 12 | 11 | **12** | 63.315 | 19.073 | −70% | 11/12 | 12/12 |
| DeepSeek V4.1 Flash | comuns | 13 | 13 | 13 | 46.294 | 14.701 | −68% | 13/13 | 13/13 |
| MiMo V2.6 Flash | armadilhas | 1 | 1 | 1 | 155.018 | 18.669 | −88% | 1/1 | 1/1 |
| MiMo V2.6 Flash | comuns | 2 | 2 | 2 | 62.289 | 11.706 | −81% | 2/2 | 2/2 |
| Nemotron 3.5 Super | armadilhas | 5 | 4 | 4 | 96.986 | 78.048 | −20% | 2/5 | 4/5 |
| Nemotron 3.5 Super | comuns | 2 | 2 | 2 | 70.854 | 57.708 | −19% | 2/2 | 2/2 |
| **Total** | **armadilhas** | **24** | **19** | **23** | | | **−56%** | **20/24** | |
| **Total** | **comuns** | **20** | **20** | **20** | | | **−67%** | **20/20** | |

(Os Δ do total somam os tokens de todos os pares, sem tirar média das médias.)

**Leitura.** Nos dois conjuntos o objetivo se cumpre com quatro modelos gratuitos de três famílias:
- **Perguntas comuns:** empate no acerto (20/20 contra 20/20), e o pdfsift foi mais barato em todos os 20 pares.
- **Armadilhas:** o pdfsift acertou mais (23 contra 19) e foi mais barato em 20 dos 24 pares.

O DeepSeek é a série mais completa: as 12 armadilhas e 13 das 20 comuns, sem nenhum erro com o pdfsift.

**Os quatro pares em que o S custou mais:**
- **DeepSeek, folio impresso da FEDS Tabela 8** (54k contra 36k, os dois certos): o pdfsift remove o rodapé, e o agente teve de ler as páginas 1–3 e depois o `pdftotext` da página para achar o número impresso. Já tinha custado +3,6k na rodada 4. **Pendência:** dar ao agente o número impresso da página sem trazer o rodapé de volta.
- **Nemotron 3.5, ACS e DCASE:** a caixa de areia negou chamadas (ver abaixo), e o modelo explora muito (`info`, página inteira) antes de usar o `find`.
- **Nemotron 3.5, KLM:** o pdfsift foi bloqueado, e o modelo caiu no `pdftotext`.

**Negações da caixa de areia.** A caixa de areia só libera alguns programas. `ls`, `which`, `echo` e laços `for` são negados nas duas condições, e cada negação custa uma volta do modelo, em C mais que em S. Contra o S pesa um caso específico: o Nemotron 3.5 passa um `workdir` inventado (`/scratchpad/…`, `/workspace`), e o OpenCode nega a chamada como diretório externo. Isso bloqueou o `bin/pdfsift` na ACS, na FEDS β e no KLM. Os números do Nemotron 3.5 sub-representam o pdfsift. Não mudei a regra no meio da rodada, para não misturar protocolos.

**Defeitos do executor, corrigidos:**
- **Resposta emendada:** os trechos de texto do OpenCode vinham juntados sem quebra de linha, e um "ANSWER:" no começo de um trecho passava despercebido. Uma resposta certa do S (DeepSeek, nota 7 da FEDS) estava contada como vazia. As respostas de todas as execuções foram relidas dos eventos brutos; só essa mudou.
- **Cota invisível:** o aviso de cota esgotada do Zen vai para o log do OpenCode, não para a saída JSON, e a execução só acabava pelo tempo limite (10 min cada). Agora o executor lê o log, só as linhas do próprio modelo (os lotes rodam em paralelo), e para em segundos.

**Falta:** 7 comuns do DeepSeek, 11 armadilhas e 18 comuns do MiMo, 7 e 18 do Nemotron 3.5, e 6 e 17 do Nemotron 3 Ultra. O executor retoma de onde parou.

### Correção depois da rodada 6: número impresso no `find` (1.2.0)

A perda do DeepSeek na pergunta do folio impresso (+18k tokens) virou funcionalidade. Agora o hit diz `p.25 (printed 23) · …`, e o JSON traz `printed_page`. O número vem dos `/PageLabels` do documento ou, se não houver, de um numeral sozinho no cabeçalho ou no rodapé da página. Um numeral que se repete em mais de duas páginas é descartado, porque é ano ou edição, não folio.

No corpus, 7 PDFs ganham o número impresso: FEDS, Census P60-279 (i–iv e depois 1…), NASA, econi (i, ii e depois 1…), o artigo nigeriano (990–1002, páginas da revista), USGS e NPS. Nos que têm as duas fontes, rótulo e rodapé, elas nunca discordaram. O snippet do AGENTS.md ganhou uma frase sobre isso.

As rodadas 6 continuam com o binário 1.1.2, para não misturar versões dentro da rodada. A 1.2.0 se mede à parte, na tarefa do folio e nas armadilhas de página (`feds-table5-pdfpage`), porque a frase nova no snippet pode mudar o comportamento.

### Corte para o artigo (2026-12-11)

As filas seguiram tentando a cada 30 minutos. Entre 00:30 e 01:10 UTC de 2026-12-11 o Zen liberou uma rajada, e depois nenhuma tarefa completou em mais de 10 horas de tentativas. Ao que parece, a cota gratuita do Zen também é diária, como a do OpenRouter (50 requisições por dia, renovadas às 00:00 UTC). No ritmo de uma janela por noite, completar a rodada levaria uma ou duas semanas.

**Decisão:** o artigo sai com os pares completos até aqui. As filas continuam rodando, e o que vier depois entra só neste diário, como fonte de novas correções, sem reabrir o artigo.

| Modelo | Conjunto | Pares | C certas | S certas | Tokens médios C | Tokens médios S | Δ | S mais barato | S usou pdfsift |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Nemotron 3 Ultra (OpenRouter) | armadilhas | 9 | 5 | **9** | 60.721 | 20.053 | −67% | 9/9 | 9/9 |
| Nemotron 3 Ultra (OpenRouter) | comuns | 3 | 3 | 3 | 83.215 | 14.568 | −82% | 3/3 | 3/3 |
| DeepSeek V4.1 Flash | armadilhas | 12 | 11 | **12** | 63.315 | 19.073 | −70% | 11/12 | 12/12 |
| DeepSeek V4.1 Flash | comuns | 20 | 20 | 20 | 39.208 | 15.793 | −60% | 19/20 | 20/20 |
| MiMo V2.6 Flash | armadilhas | 2 | 2 | 2 | 110.699 | 19.077 | −83% | 2/2 | 2/2 |
| MiMo V2.6 Flash | comuns | 2 | 2 | 2 | 62.289 | 11.706 | −81% | 2/2 | 2/2 |
| Nemotron 3.5 Super | armadilhas | 11 | 10 | 10 | 92.049 | 57.011 | −38% | 7/11 | 10/11 |
| Nemotron 3.5 Super | comuns | 2 | 2 | 2 | 70.854 | 57.708 | −19% | 2/2 | 2/2 |
| **Total** | **armadilhas** | **34** | **28** | **33** | | | **−58%** | **29/34** | |
| **Total** | **comuns** | **27** | **27** | **27** | | | **−62%** | **26/27** | |

- **O DeepSeek é a única série completa** (12 armadilhas e 20 comuns): o S acertou tudo, o C errou uma armadilha (DCASE), e o S foi mais barato em 30 dos 32 pares.
- **O único par comum em que o S custou mais:** DeepSeek, P90 de 2015 no Census (32,4k contra 26,1k, os dois certos). É tabela larga, a limitação já conhecida.
- **Nemotron 3 Ultra:** o C errou 4 de 9 armadilhas, todas com o valor vizinho (DCASE, página PDF da Tabela 5, β da FEDS e KLM canal 13), e o S acertou as 9.
- **Nemotron 3.5:** empate no acerto (10 contra 10). O S errou o KLM, a execução em que a caixa de areia negou o pdfsift, e o C errou a DCASE. Os quatro pares em que o S custou mais são do Nemotron 3.5 (ACS, DCASE, KLM e Dewey III). Em dois deles, ACS e KLM, a caixa de areia negou chamadas por `workdir` externo (auditado com `denials`); nos outros dois, o modelo explorou mais antes de usar o `find`.

### Medição da 1.3.0: número impresso e página do PDF (DeepSeek)

O DeepSeek, já sem cota de rodada pendente, rodou as duas tarefas de página com o binário 1.3.0, que traz o número impresso no `find` desde a 1.2.0:

| Tarefa | C | S 1.1.2 (rodada 6) | S 1.3.0 |
|---|---|---|---|
| `feds-table8-folio` | certa, 36,0k (rodada 6); certa, 68,5k (agora) | certa, 54,0k | certa, **18,9k**, 2 chamadas |
| `feds-table5-pdfpage` | certa, 53,9k | — | certa, **18,7k**, 2 chamadas |

O par que tinha piorado na rodada 6 se inverteu: o agente leu `p.25 (printed 23)` no `find` e respondeu sem abrir o rodapé. O C variou muito entre execuções (36k e 68,5k), o que reforça que um par só é uma amostra pequena.

### O que continua rodando

- MiMo (10 armadilhas e 18 comuns), Nemotron 3.5 (1 e 18) e Nemotron 3 Ultra (3 e 17), mesmo protocolo e binário 1.1.2.
- Depois do lote do Nemotron 3.5, o teste do `--cwd-hint` (`hint-nemo`, 5 tarefas): a mesma instrução nas duas condições, dizendo que a pasta de trabalho já é a certa, para ver se as negações por `workdir` somem. O subcomando `denials` conta as negações por execução.

### Depois do corte (2026-12-13), só para o diário

As filas rodaram de novo na janela de 00:00 UTC de 2026-12-13 até serem encerradas por falta de memória na máquina (não do executor). Pares completos agora: Nemotron 3 Ultra 11 armadilhas e 4 comuns, MiMo 10 e 2, Nemotron 3.5 11 e 17 (o DeepSeek já estava completo).

| Modelo | Conjunto | Pares | C certas | S certas | Δ tokens | S mais barato |
|---|---|---:|---:|---:|---:|---:|
| Nemotron 3 Ultra | armadilhas | 11 | 7 | **11** | −64% | 11/11 |
| Nemotron 3 Ultra | comuns | 4 | 4 | 4 | −92% | 4/4 |
| MiMo V2.6 Flash | armadilhas | 10 | 10 | 10 | −71% | 10/10 |
| Nemotron 3.5 Super | comuns | 17 | 16 | **17** | −41% | 13/17 |

Nada contradiz o artigo: o pdfsift não errou nenhuma pergunta nova, e o padrão errou uma comum (Nemotron 3.5, página da seção 401 da lei: respondeu 4 em vez de 40).

**O que aponta para melhoria:** os quatro pares comuns em que o S custou mais são todos do Nemotron 3.5 (econi, KLM albedo, NOAA-N potência a 80% e SNAP). No NOAA-N, o mais caro (82,7k contra 24,7k), o padrão é o já visto: três chamadas negadas por `workdir` externo, uma delas do pdfsift, e depois `info`, `find` e a página inteira, quando o `find` já bastava. Na SNAP o S nem chegou ao pdfsift. O teste do `--cwd-hint` (que não chegou a rodar) é o próximo passo; se as negações sumirem e o custo continuar alto, o problema passa a ser o roteiro `info` → página inteira, e a frase do snippet sobre começar pelo `find` precisa ficar mais forte.

### 2026-12-14: MiMo quase completo e o teste do `--cwd-hint`

**Pares completos agora:** MiMo 12 armadilhas e 15 comuns, Nemotron 3.5 11 e 20, Nemotron 3 Ultra 11 e 9 (o DeepSeek já estava completo).

| Modelo | Conjunto | Pares | C certas | S certas | Δ tokens | S mais barato |
|---|---|---:|---:|---:|---:|---:|
| MiMo V2.6 Flash | armadilhas | 12 | 12 | 12 | −73% | 12/12 |
| MiMo V2.6 Flash | comuns | 15 | 15 | 15 | −67% | 14/15 |
| Nemotron 3.5 Super | comuns | 20 | 19 | **20** | −39% | 15/20 |
| Nemotron 3 Ultra | comuns | 9 | 8 | 8 | −87% | 9/9 |

- **MiMo:** não caiu em nenhuma armadilha, nem com o `pdftotext`, mas pagou por isso (83k contra 22k tokens em média). É o perfil do Haiku: desconfia e gasta para se recuperar.
- **Defeito do corretor:** o "erro" das duas condições do Ultra é `arbor-dracaena-freq`. As duas responderam `0.26%`, e o gabarito exige o texto `0,26`, com a vírgula do PDF em português. O valor está certo; o corretor é que é estrito demais com o separador decimal. Afeta C e S igualmente, então não muda nenhuma comparação, mas a tarefa deve virar `number` com `locale` que aceite os dois separadores.

**O teste do `--cwd-hint`** (Nemotron 3.5, as 5 tarefas em que ele teve chamadas negadas; a mesma frase nas duas condições, dizendo que a pasta de trabalho já é a certa):

| Tarefa | S sem dica (rodada 6) | S com dica | C com dica |
|---|---|---|---|
| KLM canal 13 | **errada** (4.45), 156,9k, pdfsift negado | certa, **26,9k** | certa, 94,0k |
| FEDS β | certa, 67,4k | certa, **35,7k** | certa, 332,3k |
| ACS, variação da MOE | certa, 105,2k | certa, **28,5k** | certa, 37,0k |
| Manual, título 3.3 | certa, 82,3k | certa, **19,6k** | certa, 51,4k |
| NASA, "Slewing Rate" | certa, 33,2k | sem resposta (cota) | errada (10), 62,2k |

**Nenhuma chamada negada** nas 9 execuções com a dica (antes, KLM, FEDS β e ACS tinham negações). Com a dica, o S do Nemotron 3.5 ficou entre 20k e 36k tokens, a mesma faixa dos outros modelos, e o erro do KLM desapareceu. Isso confirma a leitura da rodada 6: o custo alto e o único erro do S no Nemotron 3.5 vinham do ambiente de teste, não do pdfsift. **Para as próximas rodadas:** o `--cwd-hint` passa a ser o padrão do protocolo, nas duas condições, desde o começo da rodada.

### 2026-12-15: MiMo completo

O Zen liberou o MiMo por volta das 01:00 UTC, e as 5 comuns que faltavam rodaram. O MiMo é a segunda série completa, depois do DeepSeek:

| Conjunto | Pares | C certas | S certas | Tokens médios C | Tokens médios S | Δ | S mais barato |
|---|---:|---:|---:|---:|---:|---:|---:|
| armadilhas | 12 | 12 | 12 | 83.050 | 22.043 | −73% | 12/12 |
| comuns | 20 | 20 | 20 | 47.215 | 17.286 | −63% | 19/20 |

Empate no acerto (o MiMo, como o Haiku, não caiu nas armadilhas do `pdftotext`, mas pagou para escapar delas) e o pdfsift mais barato em 31 dos 32 pares. O único par em que o S custou mais foi a potência a 80% do NOAA-N, por menos de mil tokens (23,7k contra 22,7k), dentro da variação entre execuções.

O Ultra também avançou na janela das 00:00 UTC (11 armadilhas e 11 comuns). Numa das comuns (construção nova no *Economic Indicators*), o fluxo padrão gastou 505k tokens em 27 chamadas e esgotou a cota do dia sozinho.

**Fim do teste do `--cwd-hint` (2026-12-15).** A última execução (NASA, "Slewing Rate", condição S) terminou por tempo limite (600 s) sem nenhum evento do modelo: nem uma chamada, nem um token. Pelo padrão das outras, é a cota do Zen travando a requisição sem escrever o aviso no log. Pela regra do protocolo, execução sem resposta não se repete, então o teste fica com 4 pares válidos de 5, todos certos no S e sem nenhuma chamada negada.

### 2026-12-17: rodada 6 completa

O Nemotron 3 Ultra terminou na janela de 00:00 UTC de 2026-12-17, e com ele a rodada. Os quatro modelos rodaram as 32 tarefas (no Nemotron 3.5, uma armadilha ficou sem resposta e, pela regra, não foi repetida). Binário 1.1.2 em tudo.

| Modelo | Conjunto | Pares | C certas | S certas | Tokens médios C | Tokens médios S | Δ | S mais barato | S usou pdfsift |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Nemotron 3 Ultra (OpenRouter) | armadilhas | 12 | 8 | **11** | 58.665 | 27.795 | −53% | 11/12 | 12/12 |
| Nemotron 3 Ultra (OpenRouter) | comuns | 20 | 20 | 20 | 128.760 | 18.139 | −86% | 20/20 | 20/20 |
| DeepSeek V4.1 Flash | armadilhas | 12 | 11 | **12** | 63.315 | 19.073 | −70% | 11/12 | 12/12 |
| DeepSeek V4.1 Flash | comuns | 20 | 20 | 20 | 39.208 | 15.793 | −60% | 19/20 | 20/20 |
| MiMo V2.6 Flash | armadilhas | 12 | 12 | 12 | 83.050 | 22.043 | −73% | 12/12 | 12/12 |
| MiMo V2.6 Flash | comuns | 20 | 20 | 20 | 47.215 | 17.286 | −63% | 19/20 | 20/20 |
| Nemotron 3.5 Super | armadilhas | 11 | 10 | 10 | 92.049 | 57.011 | −38% | 7/11 | 10/11 |
| Nemotron 3.5 Super | comuns | 20 | 19 | **20** | 69.109 | 42.155 | −39% | 15/20 | 19/20 |
| **Total** | **armadilhas** | **47** | **41** | **45** | | | **−58%** | **41/47** | |
| **Total** | **comuns** | **80** | **79** | **80** | | | **−67%** | **73/80** | |

**O critério se cumpre na rodada inteira:** nas armadilhas, o pdfsift acertou mais (45 contra 41) e foi mais barato em 41 de 47 pares; nas comuns, não perdeu no acerto (80 contra 79) e foi mais barato em 73 de 80. O corte do artigo (2026-12-11: 33 contra 28 em 34 armadilhas, 27 contra 27 em 27 comuns, −58% e −62%) aponta na mesma direção do resultado completo.

**Os dois erros do S:**
- **Nemotron 3.5, KLM canal 13:** o pdfsift foi negado pela caixa de areia (`workdir` externo). Com o `--cwd-hint`, a mesma tarefa saiu certa com 26,9k tokens.
- **Nemotron 3 Ultra, folio da FEDS Tabela 8:** respondeu 25 (a página do arquivo) em vez de 23 (o número impresso), depois de 113k tokens lendo páginas para achar o rodapé que o pdfsift remove. É exatamente o defeito que a 1.2.0 corrigiu (`p.25 (printed 23)` no `find`); com a 1.3.0, o DeepSeek acertou essa tarefa com 18,9k tokens.

Os dois têm causa conhecida e já tratada, um no protocolo e outro no próprio pdfsift.

**Corretor:** a tarefa `arbor-dracaena-freq` passou de `contains "0,26"` para `number 0.26`, que aceita os dois separadores decimais. Só mudou o par do Ultra (as duas condições responderam `0.26%`, certo); a tabela acima já está com o corretor novo. Nas rodadas anteriores, as respostas com `0,26` continuam certas.

**Ambiente:** além das cotas, o OpenCode deu duas vezes "database is locked" (dois lotes em paralelo disputando o banco local dele). Foi tratado como erro de ambiente, igual à cota, e a execução foi repetida; nenhuma das duas tinha chegado a chamar o modelo.

**Para a próxima rodada:** binário atual (1.3.0 ou mais nova), `--cwd-hint` nas duas condições desde o começo, e o pdfsift precisa ser medido de novo nas perguntas de página, agora com o número impresso.
