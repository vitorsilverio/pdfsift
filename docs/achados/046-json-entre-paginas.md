# Achado 046: JSON entre páginas, alt da escaneada e dica de OCR (0.7.0-g)

- **Estado:** implementado; decisões do usuário de 2026-12-02 sobre as divergências 1 a 3 do achado 040.
- **Data:** 2026-12-02. **Ferramenta:** `pdfsift` do worktree `agent/json-paginas`, corpus `tests/corpus/generated`.

## 1. O que mudou

1. **Lista e citação que atravessam a página (JSON).** Continua um item por página (cada item tem uma só `page` citável), mas o item que continua o da página anterior leva `"continued": true`. O campo é omitido nos demais (aditivo; `schema` continua 1). O estado "lista aberta" / "citação aberta" (`json::nodes`: índice do nó e página do último item) atravessa `<!-- page -->` e notas de rodapé, como o `Nesting` do Markdown; qualquer outro item o fecha.
2. **Parágrafo de continuação de item de lista.** Antes virava `paragraph` solto quando caía na página nova (o `prev_list` era zerado no marcador). Agora, se o item começou na página anterior, o `list` da página nova é `continued: true` e sua **primeira entrada** é o parágrafo: `depth` do último item da lista anterior, sem `number`, `ordered` herdado. Itens seguintes entram depois dela. Na mesma página o parágrafo continua indo ao `text` do item, após `\n\n` (forma já existente).
3. **Alt da escaneada.** `image` com `kind: "scan"` tem `alt: "page N (scanned)"` (antes `""`), o texto do Markdown.
4. **`info`.** Com páginas escaneadas **sem** camada OCR, `suggestions` ganha por último uma frase (e o texto imprime `next: …`): `run OCR on the scanned pages to get their text (e.g. ocrmypdf x.pdf x-ocr.pdf), then convert the new file`. Caminho como dado (com aspas de shell se preciso), saída `<stem>-ocr.pdf`. Não aparece quando todas as escaneadas já têm OCR. No MCP a linha passa sem mudança (só `next: pdfsift …` é reescrito).

## 2. Formas, antes e depois

Antes (lista que continua na página 2):

```json
{ "type": "list", "page": 2, "ordered": true, "items": [ { "text": "…", "depth": 0, "number": 10 } ] }
```

Depois:

```json
{ "type": "list", "page": 2, "continued": true, "ordered": true, "items": [ … ] }
```

Item que continua com parágrafo na página nova (antes: `{"type":"paragraph","page":2,…}` seguido de um `list` sem `continued`):

```json
{ "type": "list", "page": 2, "continued": true, "ordered": true,
  "items": [ { "text": "parágrafo de continuação", "depth": 0 },
             { "text": "…", "depth": 0, "number": 4 } ] }
```

Citação: igual, `{"type":"quote","page":N,"continued":true,"paragraphs":[…]}`. Escaneada: `"alt": "page 4 (scanned)"`.

## 3. Resultados

- Snapshots: só `.json` mudam (12 arquivos, 21 linhas inseridas, 5 trocadas); nenhum `.md`. `images/*.json` (5): `alt` da escaneada da página 4. `rich-text/*.json` (5) e `kitchen-sink/{libreoffice,pandoc-typst}.json`: `"continued": true` em listas e na citação da página 4 (LibreOffice) que atravessam páginas (2 a 4 campos por arquivo, listas das páginas 5 a 7 no rich-text).
- **Nenhum PDF do corpus tem o parágrafo de continuação de item na primeira linha da página** (as linhas indentadas após `<!-- page -->` nos `.md` são subitens), então esse caso é coberto por testes unitários sobre `Item` sintético (`json::tests`), não por um PDF real. Não verificado em PDF real.
- Testes: unitários (`json::tests`: lista, parágrafo de continuação, fechamento por outro item, citação), `tests/quotes_lists.rs` (`continued` em todos os produtores do rich-text; nunca fora de lista/citação anterior de página menor; parágrafos de item nunca soltos), `tests/scanned_pages.rs` (alt e dica de OCR no texto e no JSON de `info`; sem dica sem escaneadas), `info::tests`, catálogo de mensagens (`info-next-scanned`).

## 4. Limites e questões

- `continued` marca a continuação pela ordem dos itens, não por haver quebra no meio do item: uma lista que termina no fim da página 1 e uma nova lista, sem relação, no topo da 2 (sem nada entre elas) também sai `continued`. O Markdown tem a mesma ambiguidade (sem linha em branco no marcador).
- A entrada de continuação tem `number` ausente: um consumidor que lê `items[0]` de um `list` continuado deve checar `continued` antes de tratá-la como item novo.
- A frase de OCR em `suggestions` não é um comando `pdfsift`; consumidores que assumiam "toda sugestão começa com `pdfsift`" precisam tolerar prosa (o esquema de `info` só diz `string`).
