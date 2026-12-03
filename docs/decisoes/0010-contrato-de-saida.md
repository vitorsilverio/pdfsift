# 0010: Pontos do contrato de saída para a 1.0

- **Status:** aceita (escolha do usuário, 2026-12-01); **congelada na 1.0.0** (2026-12-03, escolha do usuário)
- **Data:** 2026-12-01

## Contexto

A 1.0 congela o formato de saída: depois dela, mudar a forma do Markdown ou do JSON quebra quem consome ([distribuicao.md](../distribuicao.md), SemVer). A qualidade das heurísticas **não** é congelada: uma tabela que passa de bloco de layout a grade, no mesmo formato, é melhoria compatível. Antes de congelar, as questões de formato abertas precisavam de resposta: 2 (marcadores de página), 4 (metadados no topo), 5 (figuras vetoriais), 9l (`--no-images`), mais a versão do JSON.

## Decisão

- **Marcadores de página ligados por padrão** (questão 2): `<!-- page: N -->` no início de cada página, desligados com `--no-page-markers`. Custam ~6 tokens por página e permitem citar e voltar com `--pages`.
- **Metadados em comentário HTML** (questão 4): `<!-- pdfsift: source=x.pdf pages=1-3/3 -->` na primeira linha. Sem frontmatter YAML: alguns consumidores o mostram como texto, e concatenar saídas deixaria YAML no meio do documento.
- **Figuras vetoriais** (questão 5): já resolvida na 0.2.0-h (achado 020): a figura com rótulos é renderizada como um PNG; sem imagens, `<!-- figure text: … -->`.
- **`--no-images`** (questão 9l): `\[image: alt\]` quando há alt ou legenda; nada quando não há (uma marca vazia gasta tokens e não diz nada).
- **Letras matemáticas do Unicode** (acréscimo de 2026-12-02, escolha do usuário): negrito, itálico, sem serifa e monoespaçado do bloco Mathematical Alphanumeric Symbols (U+1D400–1D7FF; latinas, gregas e dígitos) e o `ℎ` (U+210E) saem como letras e dígitos comuns (`𝑇𝑜𝑡𝑎𝑙` → `Total`). O estilo só diz "isto é uma variável", e a forma estilizada custa de 2 a 4 tokens por letra e não casa com uma busca pela palavra. Script, fraktur e double-struck (`ℒ`, `𝔤`, `𝔸`, `𝟙`) ficam como estão, porque ali o estilo tem significado. Visto numa equação do Google Docs (achado 039). O `dump` mostra o caractere original.
- **Itens que atravessam páginas no JSON** (escolha do usuário, 2026-12-02; achado 046): lista e citação continuam como um item por página, para cada item ter uma só `page` citável; o item que continua o da página anterior leva `"continued": true` (aditivo). O parágrafo de continuação de um item de lista fica dentro do item (primeira entrada do `list` continuado), como o Markdown o mantém indentado sob o item, e não vira `paragraph`. A imagem `kind: "scan"` tem `alt: "page N (scanned)"`, igual ao Markdown. `info` sugere rodar OCR quando há escaneadas sem camada de texto.
- **Versão do JSON:** campo inteiro `"schema": 1` no topo. Ele só sobe numa mudança incompatível (campo removido, renomeado ou com tipo diferente); campos e tipos de item novos são aditivos e não o sobem. Um JSON Schema publicado em `docs/` descreve o formato, e o consumidor deve ignorar campos e tipos de item que não conhece.

## Consequências

- O que a 1.0 congela: as construções de Markdown descritas em [usage.md](../usage.md) e na skill `markdown-output` (títulos, parágrafos, listas, tabelas GFM achatadas, blocos de layout, imagens, notas `[^n]`, citações, comentários `<!-- pdfsift: … -->` e `<!-- page: N -->`) e o JSON com `schema: 1`.
- Testes de snapshot da saída em todo o corpus (0.6.0) tornam qualquer mudança visível no diff; uma mudança de formato depois da 1.0 exige versão *major* (ou `schema` novo no JSON).
