# Achado 050: linhas de largura total em tabelas com tags (legenda e notas repetidas em cada célula)

## Estado

- **Feito:** linhas de tabela que são uma célula só sobre todas as colunas saem da grade (`table::lift_full_width`). No topo do cabeçalho, viram parágrafo antes da tabela (depois da legenda ligada). No pé do corpo, viram parágrafo depois da tabela. No meio do corpo (rótulo de seção), o texto fica só na primeira coluna. No `--json`, as de cima entram em `caption` e as de baixo no campo novo `notes` (aditivo, `schema` continua 1).
- **Medido:** a saída do Census `p60-279.pdf` caiu de 609.369 para 341.076 caracteres (−44%), com as linhas de dados idênticas. Nenhum outro snapshot do corpus mudou.
- **Não feito:** a nota de rodapé repetida em todas as páginas com conteúdo único (DOI do Zenodo em `zenodo/18880565-arborizacao-florestal.pdf`) continua sendo removida como rodapé corrido (ver 3). As partes de uma mesma tabela em páginas seguidas do Census (`—Con.`) continuam tabelas separadas, cada uma com a legenda repetida.

Data: 2026-12-07. Origem: experimento com agentes reais (achado 048), rodada com Claude Haiku, planilha `pdfsift-experimento-agentes-2026-12-07.xlsx` (fora do repositório).

## 1. O que o experimento mostrou

Haiku, 29 perguntas × 3 repetições, grep liberado: pdfsift e pdftotext empatam em acerto (83/87). Em tokens lidos (medidos reexecutando os comandos), a média foi 2.315 com pdfsift contra 1.307 com pdftotext, mas a mediana foi 942 contra 879. Sem as duas perguntas das tabelas A-4 do Census, a média cai para 1.323 contra 1.195. Sem elas e sem `arbor-dracaena-freq` (o agente leu páginas inteiras em vez de usar grep), o resultado é empate (1.220 contra 1.220). Quase todo o excesso vinha de um defeito, não da abordagem. `census-a4b-gini-1996` sozinha custou 24.022 tokens contra 2.902.

## 2. Causa

O Census (InDesign 18.2, Adobe PDF Library 17.0) é marcado com tags, e a legenda (`Table A-4b. Selected Measures… (Income in 2022 dollars… <https://…>)`, cerca de 600 caracteres) é um `TH` com `/ColSpan` sobre todas as colunas, na primeira linha do cabeçalho. As notas de rodapé da tabela são um `TD` com `/ColSpan` total na última linha. `flatten` (ADR 0006) repete a célula mesclada em cada posição para que cada linha se leia sozinha. Isso está certo para um rótulo de grupo de colunas, mas uma célula sobre todas as colunas não pertence a nenhuma. Resultado: 17 linhas com mais de 1.500 caracteres somavam 296.071 caracteres, quase metade do Markdown. Uma delas tinha 78.699 caracteres (as notas da A-4b, repetidas em 19 colunas). Cada `grep "Gini"` ou `grep 1996` devolvia essas linhas.

## 3. Decisão de detalhe

- Uma linha conta como de largura total só quando todas as células são **as mesmas palavras** (mesmas caixas), o que só acontece por repetição de span. Uma linha de valores iguais (`0 | 0 | 0`) nunca conta.
- Fica sempre ao menos uma linha de cabeçalho e uma de corpo. Uma tabela cujo único cabeçalho é um título sobre todas as colunas mantém esse título na grade, porque tirá-lo promoveria a primeira linha de dados a cabeçalho.
- Vale para os dois caminhos (tags e geometria), porque age sobre a grade achatada, no `TableItem`, depois da junção entre páginas.

## 4. Aberto

- DOI no rodapé repetido (`arbor-footnote-doi`, 0/3 com pdfsift e 3/3 com pdftotext): o pdfsift perde conteúdo. Hipótese: manter a primeira ocorrência de um rodapé corrido que não é número de página nem título corrido. Precisa de medição no corpus antes.
- Unir as partes `—Con.` do Census em uma tabela só (achado 027/043 cobrem tabelas que continuam sem legenda repetida).
- Rodar o experimento de novo depois disso, com perguntas que exigem estrutura e com um modelo do OpenRouter (nesta rodada, nenhuma execução válida por limite do plano gratuito).
