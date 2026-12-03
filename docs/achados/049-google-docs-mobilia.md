# Achado 049: Google Docs, cabeçalho em duas linhas, itens de lista com estilo de título, recuo de 0,5 pol

## Estado

- **Feito:** os três defeitos do achado 041 (seção 2) no PDF do Google Docs (`zenodo/19543243-electricity-policy-nigeria.pdf`, Skia/PDF m148) estão corrigidos; o eval `zenodo-electricity-en` foi de 3/4 parágrafos e 25 ocorrências de cabeçalho/rodapé para 4/4 e 0. Nenhum outro documento do eval piorou; dois melhoraram de leve (1040-ES).
- **Não verificado:** um segundo PDF real do Google Docs (confidencial, fora do repositório) foi só inspecionado, sem número aqui; um conjunto cego maior de PDFs do Google Docs não existe.
- **Não feito (de propósito):** a numeração duplicada `1. 1.` é conteúdo real da página (ver 2) e foi mantida.

Data: 2026-12-03. Ferramentas: `pdfsift` deste ramo, `dump --marks`, `blocks --words`.

## 1. Cabeçalho e rodapé nunca removidos

Observado (`blocks --pages 2-3`): o cabeçalho tem **duas linhas** (`Journal of … (JCARM)` em y=36,4 e `Volume 1 | Issue 2 | March 2026` em y=50,9, passo de 1,32 em); o rodapé tem **duas linhas** (`Copyright © 2026 by the authors`, 10 pt, em y=778,8 e o número, 11 pt, em y=792,1: passo 1,19 em). `dump --marks` não mostra `/Artifact` algum: Skia marca tudo com `P`/`H1`, então a regra de artefato não tem como agir.

Causa: o estágio de furniture só examina a linha de borda mais externa e exige `ISOLATION` (1,8 em) até a linha seguinte. A linha externa do cabeçalho está a 1,32 em da sua segunda linha e a do rodapé a 1,19 em da linha do copyright, então **nenhuma das quatro era "isolada"** e a regra "repetida" nunca rodava. Não é o número variável (a máscara de dígitos já cobre `990`…`1002`) nem y diferente (baseline idêntica em todas as páginas).

Correção (`src/layout/furniture.rs`): cada borda vira uma **pilha** de até `MAX_STACK` = 3 linhas encadeadas por passo ≤ `STACK_STEP` = 1,6 em (medido 1,19 e 1,32; linhas de corpo ≤ 1,45 em `MAX_LEADING`, então uma cadeia que ainda continua no limite é corpo e não vira pilha). O isolamento é medido no fim interno da pilha, e todas as linhas da pilha viram candidatas às mesmas regras (repetida, número de página, linha compartilhada). A regra de página única só vale para linhas sem pilha. Sem evidência de repetição nada é removido: a pilha só amplia candidatos.

A página 1 (capa com `An Online Peer Reviewed Journal`, `Volume 1 | Issue 2`, site) mantém seu bloco: não repete em metade das páginas, conforme o desenho conservador.

## 2. Itens numerados em negrito viram títulos com `1. 1.`

Observado: os 8 itens são texto **regular**, 12 pt (tamanho do corpo), recuado 18 pt, e o `dump --marks` mostra todos sob `H1` (estrutura) e no outline como favoritos planos (`1.\u{200b}1. Policy and regulatory barriers`). O número aparece **duas vezes na página**: o marcador da lista do Docs (`1. ` em x=95,9) e o `1. ` digitado pelo autor (x=113,9), separados por um `Span` com ActualText U+200B. A duplicação é, portanto, conteúdo visível, não artefato do pdfsift.

Decisão: o estilo de título do Docs foi aplicado a itens de lista, mas na página eles são lista (marcador, corpo, sem negrito). Em `src/markdown.rs`, `plain_list_item`: um bloco que **começa com marcador de lista e não é negrito nem maior que o corpo** (`SIZE_TOL`) perde o veredito do outline e das tags (a tipografia é a fonte de verdade quando contradiz). Títulos numerados de verdade (`2.2 Barriers…`, negrito, e sem marcador `N.`) mantêm o veredito. Saída: lista ordenada `1. 1\. Policy…`. Não removi o número duplicado (não inventar nem apagar conteúdo).

## 3. Parágrafo cortado depois da primeira frase

Observado: a primeira linha começa em x=112,5 e a continuação em 76,4: recuo de 36,1 pt = 3,008 em a 12 pt, acima de `MAX_FIRST_INDENT` = 3,0 (0,5 pol do Docs e do Word). Correção: `MAX_FIRST_INDENT` 3,0 → 3,5 (o 0,5 pol do Word a 11 pt dá 3,3 em). A tolerância é relativa ao corpo, não depende de caixas soltas (achado 047).

## Resultados

Eval `evals/third_party.py` (pdfsift / pdftotext / -layout):

| Documento | Antes | Depois |
|---|---|---|
| `zenodo-electricity-en` parágrafos | 3/4 | **4/4** |
| `zenodo-electricity-en` cabeçalho/rodapé deixado | 25 | **0** (pdftotext: 25) |
| `zenodo-electricity-en` títulos falsos | 0 (mas 8 itens como `#`) | 0, itens são lista |
| `zenodo-electricity-en` caracteres | 29 403 | 27 623 |
| `irs-f1040es` caracteres | 67 253 | 67 238 |
| Total: parágrafos / cabeçalho-rodapé | 33/36 / 74 | **34/36 / 49** |

Snapshots alterados: `zenodo/19543243-…` (o esperado: 1, 2, 3, mais parágrafos agora juntos entre páginas porque o cabeçalho não os separa) e `irs/f1040es-2026` (2 mudanças, ambas melhorias: os rodapés `-14-` e `-15-` saem como número de página; `Department of / Revenue and Taxation…` volta a ser um parágrafo por causa do recuo 3,5 em). Nenhum outro snapshot mudou.

Segundo PDF do Google Docs (confidencial, 12+ páginas, fora do repositório): a saída antes e depois tem a mesma estrutura de títulos (11 linhas `#`) e nenhuma furniture detectada nos dois casos; pelas posições das primeiras linhas por página o documento não tem cabeçalho/rodapé repetido, então não serve de teste para a correção 1. Nada dele foi copiado.

## Questões abertas

- O `1. 1.` duplicado poderia ser colapsado quando o texto do item repete exatamente o rótulo da lista (ActualText U+200B entre eles é um sinal do Docs); não feito por ser edição de conteúdo.
- Pilhas de mais de 3 linhas (cabeçalho com 4 linhas) continuam sem remoção.
