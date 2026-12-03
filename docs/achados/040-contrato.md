# Achado 040: o contrato de saída completo em `uso.md` (0.7.0-a), conferido contra o código, o esquema e os snapshots

## Estado

- **Feito (0.7.0-a, branch `agent/contrato`):** `docs/uso.md` descreve cada construção de Markdown (cabeçalho, marcadores, títulos, parágrafos, listas, citações, ênfase/links/código, notas, tabelas e bloco de layout, bloco de código, imagens e figuras, páginas sem texto, frações, letras matemáticas) e os itens do JSON, `info --json` e `toc --json`; cada construção tem um exemplo, o que é **garantido** (o que a 1.0 congela) e o que **pode mudar** (qualidade da heurística). O JSON aponta para o esquema em vez de repetir campos.
- **Não feito:** nada do código foi mudado (divergências abaixo, para o coordenador decidir); a seção "Avisos e erros" de `uso.md` não foi tocada (0.7.0-c); os exemplos de `--no-images` (`\[image: …\]`, `<!-- figure text: … -->`), da camada OCR, de página em branco e sem camada de texto não vêm de um snapshot (não existe snapshot com `--no-images`, e o corpus só tem a escaneada sem OCR): vêm de uma execução do `pdfsift` sobre `tests/corpus/generated/images/out/chrome.pdf` e do código de `markdown.rs`.
- **Próximo sugerido:** decidir as divergências 1 a 5; um snapshot de `--no-images` do documento `images` e um PDF sintético com OCR/branco como snapshot (hoje só `tests/scanned_pages.rs` os exercita).

Data: 2026-12-02. Fontes: `src/markdown.rs`, `src/json.rs`, `src/convert.rs`, `src/info.rs`, `src/toc.rs`, `src/inline.rs`, `src/footnotes.rs`, `src/assets.rs`, `docs/schema/pdfsift.schema.json`, decisão 0010 e `tests/snapshots/`.

## Resumo

| Construção | Onde o contrato mora | Exemplo vem de |
|---|---|---|
| Cabeçalho, marcadores | `uso.md` "Cabeçalho e marcadores de página" | `kitchen-sink/pandoc-lualatex.md` |
| Títulos, parágrafos | idem | `kitchen-sink/chrome.md` |
| Listas, citações | idem | `kitchen-sink/chrome.md`, `rich-text/chrome.md` (citação aninhada `> >`) |
| Ênfase, links, código | idem | `kitchen-sink/pandoc-lualatex.md` |
| Notas de rodapé | idem | `kitchen-sink/pandoc-lualatex.md`, `rich-text/pandoc-lualatex.md` (`[^p2-1]`) |
| Tabela GFM, legenda, ` / ` | idem | `tables-ii/chrome.md` |
| Bloco de layout | idem | `hard-tables/libreoffice.md` |
| Bloco de código | idem | `kitchen-sink/chrome.md` |
| Imagem, título, página escaneada | idem | `images/chrome.md` |
| `--no-images`, `figure text` | idem | execução (sem snapshot) |
| Fração, letras matemáticas | idem | `loose-layout/chrome.md`; as letras: teste de `extract.rs` e decisão 0010 |
| JSON, `info`, `toc` | `uso.md` "Saída estruturada" + esquema | `images/chrome.json`, execução de `info`/`toc` |

## 1. O que foi reescrito em `uso.md`

Observado: partes descreviam comportamento que não existe mais, ou eram rascunho.

1. Cabeçalho do arquivo: "Rascunho da interface" virou a descrição do contrato.
2. "Formato de saída (Markdown)": o exemplo único e a lista "Decisões de formato" foram substituídos por uma seção por construção. Saiu "decisão 0006, **proposta**": ela está **aceita** (0006 e 0009).
3. A regra do texto alternativo da imagem continua (legenda, senão `/Alt`, senão vazio), agora com o `title` do `/Alt` e o `--no-images`.
4. "Tipos de item" do JSON: a tabela de campos foi trocada por uma tabela de correspondência com o Markdown e links para o esquema; as diferenças com o Markdown ganharam itens (sem ênfase; listas e citações recomeçam por página; alt da página escaneada).
5. "Onde ficam as imagens **(?)**" / "Proposta": a decisão 0004 está aceita; a seção agora diz "Decisão 0004 (aceita)", sem o `(?)`.
6. `info` e `toc`: não estavam descritos além de uma linha em "Comandos"; ganharam a subseção `info --json` e `toc --json`.

## 2. Divergências entre código, documentos e esquema

Nenhuma foi corrigida (regra da tarefa). Cada uma com a recomendação.

1. **JSON e Markdown tratam a página de forma diferente em listas e citações.** O Markdown continua a lista ou a citação após `<!-- page: N -->` sem linha em branco (teste `a_list_goes_on_after_a_page_break`); `json::nodes` faz `prev_list = is_list` também no item de marcador, então a continuação vira **outro** item `list`/`quote` (visto em `rich-text/*.json`, páginas 1 e 2 seguidas). `uso.md` agora documenta isso ("da mesma página"), igual ao texto anterior. *Recomendação:* aceitar como contrato (a `page` de cada item continua exata); mudar para juntar quebraria quem já consome. Se for juntado, só antes da 1.0.
2. **Parágrafo de continuação de item numa página nova vira `paragraph` no JSON.** Pelo mesmo `prev_list` (o `ListPara` depois do marcador). No Markdown ele fica indentado sob o item. *Recomendação:* mesma do 1; se mudar o 1, muda este junto.
3. **Alt da página escaneada.** Markdown: `![page 4 (scanned)](…)`; JSON: `alt: ""` com `kind: "scan"`. *Recomendação:* documentado como está; se quiser simetria, `alt` = `page N (scanned)` no JSON (campo existente, valor novo: aditivo).
4. **Skill `markdown-output` desatualizada** (não editei): "Unordered list nested by 2 spaces per level" (o código indenta pela largura do conteúdo do pai: 2 sob `- `, 3 sob `1. `); "caption as alt: 2nd wave" (já é o alt: legenda, senão `/Alt`); "Ordered list: `1. ` using the source's numbers when they are sequential" (o código usa o número da fonte sempre, sequencial ou não: `3)` vira `3.`, sem renumerar). *Recomendação:* o coordenador atualizar a skill apontando para `uso.md`.
5. **`uso.md`, "Códigos de saída": "(proposta)"** na decisão 0007, que está **aceita** (implementada na 0.3.0-d). Está na seção reservada ao 0.7.0-c. *Recomendação:* o 0.7.0-c remover "(proposta)".
6. **`info --json` guarda o caminho dado em `file` e em `suggestions`**, o que contraria "sem caminho absoluto na saída" das regras gerais (que valem para o Markdown). Não é divergência de código, mas é uma exceção ao determinismo entre diretórios; documentada em `uso.md`. *Recomendação:* manter (sem isso `suggestions` não seria um comando executável).
7. **`image.kind: "figure"` com `--no-images`**: o esquema diz "figura renderizada inteira", mas com `--no-images` o item (quando tem alt) sai com `kind: figure` e `path: null`, sem ter sido renderizada. *Recomendação:* ajustar a descrição no esquema para "figura vetorial reconhecida" (não é mudança de formato).
8. **`pdfsift: page N has no text layer` sem `(scanned)`** (item `no_text_layer`): só acontece sem entrada de análise de escaneadas para a página; não achei caminho do `convert.rs` que o produza no corpus, só o teste sintético. *Recomendação:* confirmar com o 0.7.0-c se a mensagem continua; está documentada como "leia por `page N`".

## 3. O que cada construção garante (resumo para o congelamento)

- **Congelado:** as quatro formas de comentário, `#`..`######`, `- `/`N. `/`> `/`> > `, `**`/`*`/`***`/`` ` ``/`[t](u)`, `[^n]`/`[^pP-n]`, tabela GFM com `---`/`---:`/`:---:`, ` / ` nos níveis de cabeçalho, legenda como parágrafo antes, bloco cercado de layout e de código, `![alt](path "title")`, `\[image: alt\]`, `<!-- figure text: a | b -->`, os quatro comentários de página sem texto, fração linear `X = ((a) / (b)) × 100`, dobra das letras matemáticas, e os campos do JSON no esquema.
- **Não congelado:** quais blocos são o quê, níveis, recuos, o texto das mensagens depois de `page N`, qualquer coisa que o contrato marca "pode mudar".

## 4. Não verificado

- Que cada comentário de página sem texto apareça no corpus: só `<!-- pdfsift: page 4 has no text layer (scanned)… -->` aparece nos snapshots.
- A afirmação "a página vazia também recebe `<!-- page: N -->`" vem do código (`Item::PageMarker` sempre emitido), não de um snapshot.
