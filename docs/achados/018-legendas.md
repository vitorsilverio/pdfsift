# Achado 018: legendas de figura como texto alternativo

## Estado
- **Feito (0.2.0-f):** `src/captions.rs` (puro) acha a legenda de cada imagem pela geometria; `markdown::render` usa a legenda como alt, não a emite de novo como parágrafo e guarda o `/Alt` como título da imagem quando ele descreve mais que a legenda. Teste de integração `tests/captions.rs` (19 legendas, 12 PDFs); `tests/images.rs` atualizado (o mapa USGS agora tem a legenda como alt).
- **Não feito:** figuras vetoriais (ICASSP Fig. 1, Word Fig. 2, gráfico do documento `images`) não viram imagem ainda (0.2.0-h); a legenda delas continua parágrafo. A API (`captions::find(page, rects, alts, eligible)`) recebe qualquer retângulo, então a 0.2.0-h só precisa passar o retângulo do form.

Data: 2026-11-30. Arquivos: `tests/corpus/generated/{kitchen-sink,images}/out/*.pdf` (9 PDFs, 5 produtores) e os terceiros arXiv ACM 2502.12447, arXiv Word 2509.09931, USGS fs20243057 (o ICASSP 2509.23299 não tem imagem raster). Medidas com um `eprintln!` temporário em `render` (retângulo da imagem e, para cada bloco próximo, vão em em, estilo, linhas), mais `pdfsift blocks`.

## Resumo

| PDF | imagens com legenda | legenda certa | errada | faltando | parágrafos duplicados removidos | `/Alt` mantido como título |
|---|---|---|---|---|---|---|
| kitchen-sink Chrome | 1 | 1 | 0 | 0 | 1 | não (= legenda) |
| kitchen-sink LibreOffice | 1 | 1 | 0 | 0 | 1 | – (sem tags) |
| kitchen-sink LaTeX | 1 | 1 | 0 | 0 | 1 | – |
| kitchen-sink Typst | 1 | 1 | 0 | 0 | 1 | não (= legenda) |
| images Chrome | 2 | 2 | 0 | 0 | 2 | sim, 2 (descrições) |
| images LibreOffice | 2 | 2 | 0 | 0 | 2 | – |
| images LibreOffice-tagged | 2 | 2 | 0 | 0 | 2 | – (sem `/Alt` lido) |
| images LaTeX | 2 | 2 | 0 | 0 | 2 | – |
| images Typst | 2 | 2 | 0 | 0 | 2 | sim, 2 |
| ACM 2502.12447 | 1 | 1 | 0 | 0 | 1 (e um parágrafo deixa de ser cortado) | – |
| Word 2509.09931 | 1 | 1 | 0 | 0 | 1 | – |
| USGS fs20243057 | 3 (mapa = 4 imagens, 1 figura) | 3 | 0 | 0 | 3 (em 7 blocos) | não (Fig. 1 parafraseia: 0,83) |
| **total** | **19** | **19** | **0** | **0** | **19** | |

Imagens sem legenda (os 6 ornamentos de cada PDF `images`, as 3 inserções do mapa USGS, a página escaneada): nenhuma recebeu legenda (0 falsos positivos). Os PDFs `two-columns` e `hard-tables` saem idênticos.

## Achados

### 1. Onde fica a legenda

Vão = topo do bloco (caixa solta) − base da imagem, em em do tamanho da legenda:

| produtor | prefixo | vão | estilo | vão até o bloco seguinte |
|---|---|---|---|---|
| Chrome (ks, images ×2) | nenhum | 0,23 | igual ao corpo | 1,03 em |
| LibreOffice (ks, images ×4) | nenhum | 0,55 | **itálico** | 0,90 em |
| LaTeX (ks, images ×2) | `Figura N:` | 0,71 | igual | 0,98 em |
| Typst (ks, images ×2) | `Figura N:` (NBSP) | 0,49–0,57 | igual | 0,80 em |
| ACM | `Figure 1:` | 1,47 | igual | – |
| Word | `Fig. 1.` | 0,24 | 8 pt (corpo 10) | – |
| USGS Fig. 2 e 3 | `Figure N.` (negrito) | 0,29–0,34 | rótulo negrito | – |
| USGS Fig. 1 | `Figure 1.` | **ao lado**, à esquerda do mapa; base 1,2 em acima da base do form | rótulo negrito | – |

O que não é legenda e fica logo abaixo de uma imagem: títulos de seção depois dos ornamentos (1,05–1,55 em) e, sob o mapa USGS, o rodapé `Fact Sheet 2024–3057` (7 pt, negrito, 0,38 em). Este último derrubou a primeira versão da regra, que aceitava "menor que o corpo" como estilo distinto.

Consequência: abaixo em 18/19, ao lado em 1/19, nenhuma acima. 11/19 com rótulo.

### 2. O USGS corta a legenda em blocos

`Figure 2.` (negrito) e o resto da 1ª linha são blocos separados (vão de 1,0 em, maior que `LINE_SPLIT_GAP`), e as linhas seguintes formam um terceiro bloco, 0,02 em abaixo. Na saída antiga isso dava três parágrafos (`Figure 2.` sozinho). A legenda é o bloco inicial mais os blocos seguintes na ordem de leitura que estão na mesma linha de base (até 2 em à direita) ou começam até 0,4 em abaixo (o parágrafo depois de uma legenda está a ≥ 0,80 em).

### 3. `/Alt` × legenda

Fração das palavras do `/Alt` que estão na legenda: igual (Chrome e Typst kitchen-sink, USGS Fig. 2 e 3 sem o rótulo) 1,0; paráfrase USGS Fig. 1 10/12 = 0,83; descrições reais do documento `images` 3/21 = 0,14 e 4/15 = 0,27.

Consequência: com 0,75 como corte, o `/Alt` é redundante (nada a emitir) ou é uma descrição de verdade, que não deve ser perdida.

## Algoritmo (`src/captions.rs`)

Para cada imagem (na ordem de leitura; uma imagem com o mesmo retângulo de uma anterior, ou seja, outra imagem do mesmo form de figura, não recebe legenda; um bloco legenda no máximo uma imagem):

1. **Abaixo:** os blocos que se sobrepõem horizontalmente à imagem e começam abaixo da base dela (tolerância `OVERLAP_TOL` 0,25 em), sem texto de figura. Pega a linha mais próxima e, nela, o bloco mais à esquerda (USGS Fig. 3: `Groundwater hydrograph` está 0,02 em mais perto que `Figure 3.`). Se esse bloco não é elegível (título, item de lista, código, célula de tabela), não há legenda: nunca se salta um bloco.
2. **Rótulo** (`is_labelled`): `Figura|Figure|Fig.` (sem diferenciar caixa) + número (com subnúmeros `2.1`) + pontuação (`.` `:` `–` `—` `-` `|`), ou rótulo em negrito seguido de texto não negrito. `Figure 1 shows…` não é rótulo.
3. Com rótulo: vão ≤ `MAX_GAP_LABELLED` 2,0 em.
4. Sem rótulo: vão ≤ `MAX_GAP_UNLABELLED` 0,75 em, ≤ 3 linhas, e (itálico, ou texto igual ao `/Alt` nos dois sentidos, ou o bloco seguinte está ≥ `UNLABELLED_ISOLATION` 2× mais longe da legenda do que a legenda da imagem).
5. **Ao lado** (só com rótulo; tem prioridade sobre um bloco sem rótulo abaixo): bloco que começa fora da imagem horizontalmente e dentro dela verticalmente; a legenda inteira (depois do passo 6) alcança a borda da imagem a ≤ `BESIDE_GAP` 2 em e tem a base até `BESIDE_BOTTOM_TOL` 2 em acima da base da imagem.
6. **Extensão:** blocos seguintes na mesma linha de base ou ≤ `CONTINUATION_GAP` 0,4 em abaixo, mesmo tamanho (achado 2).

## Saída (decisão)

- Legenda encontrada: `![Figura 1: legenda](caminho)`, sozinha; o parágrafo da legenda some.
- `/Alt` que descreve mais (< 75 % das palavras na legenda): vai como **título** da imagem, `![legenda](caminho "descrição")`. Escolha: é CommonMark padrão, fica na mesma linha, custa dois tokens de aspas, e o LLM recebe o que a página mostra (legenda) e o que só a estrutura tinha (descrição). As alternativas eram perder a descrição (contra "sem perda") ou um parágrafo/comentário extra (mais estrutura inventada). `"` e `\` do título são escapados.
- `/Alt` redundante: não sai.
- Sem legenda: comportamento anterior (`/Alt`, senão vazio).
- `--no-images`: `\[image: legenda\]` ou `\[image: legenda — descrição\]`.
- Alt escapado como texto inline e, além disso, `[` ou `]` sem par são escapados (fechariam o `![…]`); pares como `[USGS]` ficam.

O texto da legenda é montado como um parágrafo (`join_lines`: hifenização desfeita, sobrescritos), e espaços (incluindo o NBSP do Typst) colapsados.

## Diferenças na saída (antes → depois), explicadas

- kitchen-sink e images, todos os produtores: a linha da legenda saiu do texto e entrou no alt (19 casos, tabela acima). Chrome kitchen-sink: só a remoção (o alt já era a legenda pelo `/Alt`). Chrome e Typst `images`: o alt passou de descrição para legenda, e a descrição virou título.
- ACM: antes a legenda (coluna direita) era tomada como continuação do parágrafo de Dewey, que saía cortado (`…(iii) belief based Figure 1: Comparing… engagement.` e, depois da imagem, `on evidence…`). Agora o parágrafo sai inteiro e a imagem vem depois dele, com a legenda como alt.
- USGS: os três blocos de cada legenda (`Figure 1.` / `The 2024 federally funded` / `National Groundwater…`) somem do texto. O alt do mapa passa do `/Alt` (`Map showing the 2024…`) para a legenda `Figure 1. The 2024…` (o `/Alt` é paráfrase, não vira título).

## Falhas conhecidas e limites

- Só os rótulos vistos no corpus (`Figura`, `Figure`, `Fig.`). Outras línguas (`Abbildung`, `Figuur`, `Imagem`) e `Gráfico N`, `Foto N` não são reconhecidos: sem rótulo, só a regra conservadora do passo 4 vale.
- Legenda acima da imagem não é procurada (nenhuma no corpus).
- Subfiguras (`(a)`, `(b)`) em imagens separadas sem form: a legenda vai para a primeira imagem da linha; as outras ficam sem.
- Uma legenda sem rótulo, no mesmo estilo do corpo, no pé da página (sem bloco seguinte) não é aceita (a regra de isolamento precisa de um bloco depois).
- O retângulo do form do mapa USGS inclui uma margem branca à esquerda (achado 015 item 5) onde a legenda está; a regra "ao lado" mede a partir da borda esquerda do bloco, não do retângulo, por isso funciona mesmo assim. Quando a 0.2.0-h recortar o form pelos filhos não vazios, a legenda continua ao lado.
- Não verificado: legendas de figuras vetoriais (dependem da 0.2.0-h), PDFs com legenda em coluna diferente da imagem, legendas longas cortadas entre colunas ou páginas.

## Próximos passos

1. 0.2.0-h: passar o retângulo da figura vetorial renderizada para `captions::find` (já funciona com qualquer retângulo); conferir ICASSP Fig. 1 (`Fig. 1`, 1,24 em) e Word Fig. 2 (0,40 em).
2. Tabelas: o mesmo módulo pode procurar a legenda **acima** (`Tabela N`, `Table N`) quando a etapa de tabelas precisar.
3. Ampliar `LABELS` só quando um PDF real com outro rótulo entrar no corpus.
