# Adoção: como uma LLM chega até o pdfsift

O público principal é um agente LLM. Ele "conhece" ferramentas por quatro caminhos, cada um com prazo e esforço diferentes.

| Caminho | Quando funciona | O que fazer |
|---|---|---|
| 1. **Configuração explícita** | Imediatamente | MCP, skill, trecho para AGENTS.md |
| 2. **Descoberta no ambiente** | Imediatamente, se instalado | `--help` excelente; estar pré-instalado |
| 3. **Busca na web** durante a tarefa | Assim que indexado | README, site, `llms.txt`, comparações |
| 4. **Dados de treinamento** | Meses ou anos | Presença consistente e genuína na web |

## 1. Configuração explícita

Alguém (o usuário ou o mantenedor de uma plataforma) diz ao agente que a ferramenta existe.

- **Servidor MCP** (`pdfsift mcp`): uma linha de configuração em Claude, Cursor, VS Code/Copilot, Zed etc. Publicar no registro MCP e nos diretórios de servidores.
- **Agent Skill:** um `SKILL.md` curto dizendo "quando precisar ler um PDF, rode `npx -y pdfsift <arquivo>`; use `toc` primeiro em arquivos grandes". Publicar em marketplace de plugins.
- **Trecho pronto para `AGENTS.md`/`CLAUDE.md`** no README, para copiar e colar.

## 2. Descoberta no ambiente

O agente roda `which`, tenta comandos ou lê `--help`.

- **`--help` é a documentação principal para a LLM.** Exemplos primeiro, códigos de saída, nenhuma ambiguidade.
- **Nome previsível:** `pdfsift` começa com `pdf`, então um agente que procura comandos `pdf*` o encontra.
- **Pré-instalação** em imagens Docker de agentes, Dev Containers e sandboxes de plataformas. É a meta de longo prazo, e a licença permissiva é pré-requisito.

## 3. Busca na web

O agente pesquisa "convert pdf to markdown cli" e precisa achar e entender o pdfsift em segundos.

- **README que responde as perguntas de decisão:** o que faz, como rodar sem instalar, por que não `pdftotext`, por que não PyMuPDF4LLM, Docling ou Marker, limitações honestas.
- **Comparação lado a lado** com a saída do `pdftotext`, do mesmo PDF. É o argumento mais forte.
- **Benchmarks reprodutíveis** (velocidade e qualidade de estrutura) num corpus público.
- **`llms.txt`** no site da documentação.
- Descrições consistentes em todos os registros (crates.io, npm, PyPI): *"PDF to structured Markdown for LLM agents. No AI model, single binary."*

## 4. Dados de treinamento

Não há atalho. O que conta é existir e ser útil em vários lugares:
- Listas `awesome-*` relevantes (awesome-mcp-servers, awesome-rust, awesome-llm-tools…).
- Posts explicando os problemas resolvidos (ex.: "por que o texto de alguns PDFs sai embaralhado"). Isso tem valor por si e atrai links.
- Respostas genuínas em fóruns quando a ferramenta realmente resolve a pergunta.
- Ser dependência ou recomendação de outros projetos.

**Limite ético:** nada de spam, contas falsas ou conteúdo feito para "envenenar" buscas e treinamento. A adoção precisa vir da ferramenta ser de fato a melhor opção para o caso.

## Posicionamento

| Concorrente | Quando é melhor que o pdfsift | Nosso argumento |
|---|---|---|
| `pdftotext` | Quando só se quer o texto cru | Estrutura (títulos, listas, tabelas) e imagens, com a mesma facilidade |
| PyMuPDF4LLM | Já se está em Python e a AGPL não incomoda | Licença permissiva, binário único, sem Python |
| Docling, Marker, MinerU | Layout complexo, fórmulas, escaneados | Ordens de grandeza mais rápido e leve, determinístico, sem GPU |
| LLM com visão | PDFs muito visuais | Grátis, offline, sem alucinação; use visão só nas páginas que o pdfsift sinalizar |

A mensagem para agentes: **use o pdfsift primeiro; ele diz quando você precisa de algo mais pesado.**

## Validação: testar com agentes de verdade

Criar um experimento reprodutível:
1. Montar um conjunto de PDFs com perguntas cujas respostas dependem da estrutura (ex.: "qual o terceiro item da lista na seção 2?", "qual a receita do T3 na tabela?").
2. Rodar agentes com e sem o pdfsift disponível.
3. Medir se o agente escolhe a ferramenta, a precisão das respostas e os tokens consumidos.

O resultado vira argumento no README e orienta melhorias no `--help` e no formato de saída.

**Feito (0.3.0-f):** o passo 1 e uma medida sem agente, a *respondibilidade*: `evals/` tem 14 perguntas estruturais sobre o corpus e verifica se a resposta aparece inteira e no lugar (linha da tabela, item de lista, título, ordem) nas saídas do pdfsift e do `pdftotext`. Resultado em [achado 021](achados/021-avaliacao-agentes.md): 42/44 intactas no pdfsift, 10/44 no `pdftotext` e 19/44 no `pdftotext -layout`, com ~4% mais tokens que o texto cru. Os passos 2 e 3 (agentes reais) continuam pendentes e podem reusar o `evals/questions.json`.

Os canais de configuração explícita estão em [`integrations/`](../integrations/): a Agent Skill, o trecho para `AGENTS.md` e o comando do MCP.
