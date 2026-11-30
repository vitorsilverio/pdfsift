# Achado 019: imagens decorativas

- **Data:** 2026-11-30
- **Microtarefa:** 0.2.0-g (marco 0.2.0, imagens)
- **Ferramentas:** pdfsift (branch `agent/decorativas`), `dump --images` e `--image-stats`, PDFium chromium/8179 via pdfium-render 0.9.6
- **Fontes:** os 23 PDFs do corpus (`tests/corpus/generated/*/out/*.pdf`, `tests/corpus/third-party/**`) e mais 10 PDFs de terceiros baixados para investigações anteriores e **não** commitados (arXiv 2506.02908, 2509.07134, 2509.10593, 2509.10874, 2509.25192, 2509.25568; USGS fs20243056, fs20253014, fs20253033, fs20253037).

## Estado

- **Feito:** `src/decorative.rs` (puro: `Occurrence`, `PageText`, `classify`, `page_text`), sinal `/Artifact` nas imagens (`tags::ImageInfo::artifact`, objeto ou form em volta) e elemento de estrutura `Artifact` (`images::artifact_elem`), filtro ligado em `convert::collect_images` em duas passadas (candidatos de todas as páginas → decisão → codificação só das selecionadas). `--image-stats` mostra `decorative=N (artifact= tiny= rule= repeated=)`. Saem `MIN_PIXELS` e `MIN_PAGE_SHARE` (achado 016), que descartavam os ícones da tabela.
- **Não feito:** ícone dentro da célula da tabela ou da linha de texto (sai como bloco depois da tabela/parágrafo, ver Falhas); marca d'água repetida no meio da página; logo repetido em posições x diferentes com alturas diferentes.
- **Próximo sugerido:** emitir ícones inline (`![sim](…)` dentro da célula / da frase) quando a tabela virar pipe table.

## Medidas

Imagens do documento `images` (achado 014), por desenho (y a partir do topo, corpo 10–12 pt):

| imagem | nativo | exibido | aspecto | ocorrências | páginas (de páginas com texto) | texto na mesma linha | alt |
|---|---|---|---|---|---|---|---|
| ornamento | 360×24 | 208–227 × 13,8–15,1 pt (1,4–1,5 em) | 14,6–15,2 | 5 | 3 de 3 (todos os produtores) | nunca | nunca (Typst/Chrome/LO-tagged: `Figure` sem alt) |
| foto | 480×320 | 223–272 × 148–181 | 1,5 | 1 | – | – | Typst, Chrome |
| selo (alfa) | 160×160 | 112–136 | 1,0 | 1 | – | – | Typst, Chrome |
| ícone ok | 32×32 | 9,8–12 pt (0,8–1,2 em) | 1,0–1,07 | 4 (1 na frase, 3 na tabela) | LaTeX/Typst 2 de 3; LO/Chrome 1 | **sempre** | "confirmado"/"sim" (Typst, Chrome) |
| ícone erro | 32×32 | 12 pt | 1,0 | 1 | 1 | sim | "não" (Typst, Chrome) |

Nenhuma imagem do documento tem `/Artifact`: nem o ornamento (achado 014, item 5). O ornamento **não** está na mesma posição nas páginas (segue o fluxo, entre seções) nem na faixa de mobília, e não é pequeno (50 % da largura): a regra 5d do achado 015 ("mesma posição ou faixa de mobília") não o pega. O que o separa dos ícones, que também se repetem, é o formato (faixa 15:1) e não ter texto na mesma linha.

PDFs de terceiros (36 imagens de conteúdo + 4 decorativas):

- Aspecto das imagens de conteúdo: 1,00–3,50 (maior: painel do arXiv 2509.10593, 3,50; inserção do mapa USGS, 3,39). Menor lado exibido: 21,8 pt (inserção USGS 154×46 px).
- Nenhuma imagem repetida (mesmos bytes) em página diferente: o arXiv 2509.10874 tem 14 imagens na p. 4 com o mesmo tamanho, mas dados diferentes.
- **Faixa do topo dos fact sheets USGS** (4 de 4 dos novos): JPX 1276×151, 612×72 pt na borda da página 1 (aspecto 8,49), BDC `Figure` (MCID 0) cujo elemento de estrutura é **`Artifact`** (`Document > Art > Artifact`, tipo não padrão do InDesign). É uma faixa fotográfica decorativa (relevo colorido), sem texto. Desenhada uma vez só: nenhuma regra de repetição a pega; o elemento `Artifact` sim.
- Nenhuma imagem raster com marca `/Artifact` no conteúdo, nenhuma com lado nativo ≤ 8 px, nenhuma régua raster.

## Algoritmo (`decorative::classify`)

Por desenho, a primeira regra que vale:

1. **artifact:** a imagem ou um form em volta está em `/Artifact` (BMC/BDC), ou o elemento de estrutura dono do MCID (ou um ancestral) é `Artifact`.
2. **tiny:** lado nativo ≤ `TINY_PIXELS` (8) ou lado exibido < `TINY_EM` (0,5 em do corpo). Ícones de conteúdo têm 0,8–1,2 em.
3. **rule:** aspecto > `RULE_ASPECT` (20) e lado menor < `RULE_EM` (1 em). Não visto no corpus (réguas são vetoriais); da proposta do achado 015.
4. **repeated:** a mesma chave (`images::Key`: tamanho e hash dos dados, pixels) em ≥ `REPEAT_MIN_PAGES` (2) páginas e em ≥ `REPEAT_PAGE_SHARE` (50 %) das páginas com texto (escaneadas não contam); **nenhuma** ocorrência com uma linha do corpo sobrepondo ≥ `INLINE_OVERLAP` (50 %) da menor altura (ícone em frase ou célula = conteúdo); e, por ocorrência:
   - **faixa** (separador): todas as ocorrências com aspecto > `STRIP_ASPECT` (6) e nenhuma com alt; ou
   - **logo de cabeçalho/rodapé:** centro acima da primeira ou abaixo da última linha do corpo **e** outra ocorrência, em outra página, também fora do corpo, com topo a ≤ `POS_TOL` (0,5 em). Só "fora do corpo" não basta: na página 2 do PDF sintético do achado 016 há uma linha de texto e a imagem A abaixo dela.

O em é o tamanho dominante do corpo (`markdown::body_size`), 10 pt sem texto (`FALLBACK_BODY`). Repetição é decidida sobre o documento inteiro, também com `--pages` (a decisão não muda com a seleção). Imagem decorativa não é gravada nem referenciada; `--no-images` também não emite o `\[image: …\]` dela.

Por que `STRIP_ASPECT` = 6: conteúdo vai até 3,50, decorativas medidas têm 8,49 e 14,6–15,2. Por que o veto "inline": sem ele o ícone ok (2 de 3 páginas no LaTeX e no Typst) cairia junto com o ornamento.

## Resultado

| PDF | achadas | decorativas descartadas | corretas? | conteúdo mantido |
|---|---|---|---|---|
| images LaTeX | 12 | 5 (repeated: ornamento ×5) | sim | foto, selo, 5 ícones (antes: ícones descartados como pequenos, ornamento ×5 mantido) |
| images Typst | 12 | 5 (idem) | sim | idem, ícones com alt `confirmado`/`não`/`sim` |
| images LibreOffice | 12 | 5 (idem) | sim | idem |
| images LibreOffice tagged | 12 | 5 (idem) | sim | idem |
| images Chrome | 12 | 5 (idem) | sim | idem, ícones com alt |
| kitchen-sink (4) | 1 cada | 0 | – | 1 |
| arXiv ACM, Word, ICASSP | 1, 1, 0 | 0 | – | todas |
| USGS fs20243057 | 6 | 0 | – | 6 (inserções de 49×36 pt mantidas) |
| two-columns, hard-tables (10) | 0 | 0 | – | – |
| arXiv 2506.02908, 2509.07134, 2509.10593, 2509.10874, 2509.25192, 2509.25568 (fora do corpus) | 1, 3, 2, 14, 2, 3 | 0 | – | todas |
| USGS fs20243056, fs20253014, fs20253033, fs20253037 (fora do corpus) | 2 cada | 1 cada (artifact: faixa do topo) | sim | a figura de cada um |

Diff do Markdown antes/depois: só mudam os 5 documentos `images` (somem 5 linhas do ornamento, entram 5 ícones; os nomes passam de `p001-02.jpg` a `p001-01.jpg` porque o ornamento era o primeiro arquivo) e os 4 fact sheets USGS (some a faixa). O texto não muda em nenhum PDF. Nenhum falso positivo e nenhum falso negativo nos 33 PDFs.

Testes: unitários em `decorative.rs` (regras isoladas, ornamento × ícones, logo na faixa × repetido no corpo, geometria degenerada) e `images.rs` (`artifact_elem`); `tests/images.rs::decorative_images_are_dropped_and_content_icons_kept` (5 produtores, também com `--pages 2`), e o teste sintético do achado 016 continua (o 8×8 agora conta como `tiny`).

## Falhas conhecidas e limites

- **Ícones fora do lugar:** os da tabela saem depois do bloco da tabela (que é um bloco cercado de layout: a coluna "Resultado" fica vazia), o da frase sai depois do parágrafo. São conteúdo e ficam, mas o ideal é `![sim](…)` dentro da célula; precisa da emissão de tabelas (`markdown.rs`).
- Sem tags (LaTeX, LibreOffice), os ícones não têm alt: `![](…)`. Nada a inventar.
- Separador **desenhado uma vez só** com aspecto < 20 ou mais grosso que 1 em é mantido (não há sinal).
- Marca d'água ou fundo repetido no meio da página, na mesma posição: mantido (conservador; o PDF sintético do achado 016 tem exatamente isso com uma imagem de conteúdo).
- Um separador em faixa que, numa página com duas colunas, fica ao lado de texto da outra coluna conta como "inline" e salva o grupo todo (conservador; não visto).
- `rule` e `tiny` (lado nativo) não foram vistos em PDF real: limiares da proposta do achado 015.
- O tipo de estrutura `Artifact` não é padrão (ISO 32000 usa conteúdo marcado `/Artifact`); visto só no InDesign dos fact sheets USGS.

## Não verificado

- Logos de cabeçalho repetidos em PDFs reais (nenhum no corpus: os logos USGS são vetoriais).
- Imagens com `/Artifact` no conteúdo (o sinal é lido, mas nenhuma imagem do corpus o tem).
