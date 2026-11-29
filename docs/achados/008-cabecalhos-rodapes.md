# Achado 008: cabeçalhos, rodapés e números de página (etapa 5)

- **Data:** 2026-11-29
- **PDFs:** todos os de `tests/corpus/generated/*/out/`: `kitchen-sink` (chrome, libreoffice, pandoc-lualatex, pandoc-typst), `two-columns` e `hard-tables` (os mesmos mais libreoffice-tagged). 14 PDFs, 41 páginas.
- **Ferramenta:** `pdfsift blocks [--words]` (PDFium chromium/8179 via pdfium-render 0.9.6). Código novo em `src/layout/furniture.rs`; a orquestração por documento está em `group::layout_document`. As medidas de passo vertical saíram de um script descartável sobre a saída de `blocks --words` (baseline da linha de borda e da linha mais próxima). O teste "cada página como documento de uma página" foi um desvio temporário no código, desfeito antes do commit.
- **Contexto:** achado 005, achado 7 (o cabeçalho corrente do LaTeX abre as duas regiões-coluna) e achado 007, achado 6 (marcas `/Artifact /Pagination`, ainda ilegíveis pelo PDFium).

## Resumo

"Esperado" foi contado à mão nos PDFs: um bloco por elemento impresso (data, título, URL, `n/N` no Chrome; número no LibreOffice e no Typst; título corrente + número, ou só o número na p. 1, no LaTeX).

| Documento | Produtor | Páginas | Esperado | Removido | Remoções falsas | Blocos do corpo mudados (além da mobília) |
|---|---|---|---|---|---|---|
| kitchen-sink | LaTeX | 2 | 3 | 3 | 0 | 0 |
| kitchen-sink | Typst | 3 | 3 | 3 | 0 | 0 |
| kitchen-sink | LibreOffice | 3 | 3 | 3 | 0 | 0 |
| kitchen-sink | Chrome | 3 | 12 | 12 | 0 | 0 |
| two-columns | LaTeX | 3 | 5 | 5 | 0 | 0 (as regiões das p. 2–3 começam no texto) |
| two-columns | Typst | 3 | 3 | 3 | 0 | 0 |
| two-columns | LibreOffice | 5 | 5 | 5 | 0 | 0 |
| two-columns | LibreOffice tagged | 5 | 5 | 5 | 0 | 0 |
| two-columns | Chrome | 3 | 12 | 12 | 0 | 0 |
| hard-tables | LaTeX | 3 | 5 | 5 | 0 | 0 |
| hard-tables | Typst | 3 | 3 | 3 | 0 | 0 |
| hard-tables | LibreOffice | 3 | 3 | 3 | 0 | 0 |
| hard-tables | LibreOffice tagged | 3 | 3 | 3 | 0 | 0 |
| hard-tables | Chrome | 3 | 12 | 12 | 0 | **7 → 1**: o parágrafo-isca justificado da p. 3 voltou a ser um bloco (achado 4) |

Total: 77/77 removidos, 0 remoções falsas. O problema do topo das colunas do LaTeX (achado 005, achado 7) está resolvido: nas p. 2–3 do `two-columns`, a coluna 1 começa em `quando a palavra é quebrada…`/`de uma coluna e continue…` e a coluna 2 no texto, com as regiões em y = 41,3 em vez de 6,4. O título do documento na p. 1 continua no corpo em todos os produtores, inclusive no Chrome, que o repete no cabeçalho.

## O algoritmo (`layout::furniture`)

Roda sobre as **palavras de todas as páginas**, antes da detecção de colunas.

1. **Linhas de borda.** Por página, as palavras são agrupadas em linhas de página inteira por baseline (`columns::rows`, a mesma função das colunas). Só a primeira e a última são candidatas.
2. **Isolamento.** Passo de baseline da linha de borda até a linha mais próxima, em em do tamanho da própria linha de borda. A linha só é candidata com passo ≥ `ISOLATION`.
3. **Segmentos.** A linha de borda é cortada em vãos > `SEGMENT_GAP` (`29/11/2026, 08:54` | `Tabelas Difíceis`; `PALAVRAS COMPOSTAS` | `2`).
4. **Regras, por segmento:**
   - **repeated:** o mesmo texto com cada sequência de dígitos trocada por `#` (e numeral romano sozinho por `#`), o mesmo tamanho (`SIZE_TOL`), baseline a até `POS_TOL` e borda esquerda, direita ou centro a até `X_TOL`, ou a posição espelhada (`x ↔ largura − x`), em pelo menos metade das páginas e em pelo menos 2;
   - **page-number:** número sozinho (arábico até 5 dígitos, romano canônico, `n/N`, com traços ou barras em volta) cujo valor menos o número da página é igual ao de um número sozinho na borda de **outra** página. É o que pega o `1` do rodapé da p. 1 do LaTeX, cujas outras páginas têm o número no cabeçalho;
   - **page-number, documento de uma página:** só o arábico `1`, sozinho na sua linha de borda e a pelo menos `SINGLE_PAGE_ISOLATION` do resto;
   - **shared-row:** o resto de uma linha de borda isolada que já tem mobília. É o título corrente do LaTeX, que muda de página para página (`PALAVRAS COMPOSTAS`, `CONCLUSÃO`; `TABELA LARGA`, `TABELA SEM BORDAS…`) e por isso não se repete;
   - **artifact:** a extração marcou a palavra com `Hint::Pagination` (ponto de extensão, ver o achado 6).
5. **Saída.** As palavras de mobília saem do fluxo antes de `columns::split`; o resto segue o pipeline de sempre. A mobília vira blocos (`lines_in` sem coluna → `blocks`, agrupados por motivo) em `Page::furniture`, e o `pdfsift blocks` os lista depois dos blocos da página:

```
-- furniture (out of the reading order)
[ 11] x= 42.5 y=  6.4 w=121.0 h= 14.1  1 line  10.0pt italic  [furniture: shared-row]
      PALAVRAS COMPOSTAS
[ 12] x=372.0 y=  6.4 w=  5.0 h= 14.1  1 line  10.0pt regular  [furniture: repeated]
      2
```

### Por que antes das colunas, e não depois

- A mobília é definida pela **página** (a primeira e a última linha), não pela coluna. Detectá-la por região exigiria saber que o topo da coluna 1 e o topo da coluna 2 são a mesma linha de página, que é justamente o que o `rows` já dá.
- Se ela fica, ela molda as regiões: no LaTeX abre as duas colunas (achado 005, achado 7), e no Chrome o cabeçalho (x = 24) e o rodapé (até x = 571) alargam a região de coluna única além do texto. Com a região mais larga que as linhas, a regra de linha justificada (achado 005, achado 6: as duas pontas a até `ALIGN_TOL` das bordas da região) não reconhecia as linhas frouxas do parágrafo-isca do hard-tables, que saía em 7 pedaços. Sem a mobília, sai em 1.
- Removendo antes, nada precisa ser recalculado. O custo é que `blocks --pages N` analisa o documento inteiro (a repetição precisa das outras páginas).

## Tolerâncias

| Constante | Valor | Motivo (medido) |
|---|---|---|
| `SEGMENT_GAP` | 2,0 em | data → título do Chrome ≈ 29 em, título corrente → número do LaTeX ≈ 21 em. Espaços entre palavras 0,17–0,6 em (achado 002). Mantém `Página 3 de 10` e `29/11/2026, 08:54` num segmento só |
| `POS_TOL` | 0,5 em | as baselines da mobília são idênticas em todas as páginas (Chrome 22,5 e 825,8; LaTeX 17,6; Typst 786,1; LibreOffice 549,8 ou 782,0; diferenças < 0,1 pt) |
| `X_TOL` | 0,5 em | posições idênticas (< 0,1 pt). A folga é para o número ganhar um dígito (`9` → `10` desloca o centro ≈ 0,25 em) |
| `ISOLATION` | 1,8 em (da linha de borda) | passos medidos nas linhas de mobília: Chrome **1,96** (cabeçalho de 8 pt acima de um item de lista de 12 pt, p. 2–3 do kitchen-sink) a 47; LaTeX 2,89–5,92; LibreOffice 2,32–3,49; Typst 3,01–58. Linhas de parágrafo ou tabela: ≤ 1,45 em (`MAX_LEADING`). Barra um cabeçalho de tabela repetido no topo das páginas (≈ 1,2–1,6 em acima da 1ª linha de dados) |
| `SINGLE_PAGE_ISOLATION` | 2,2 em (do maior tamanho das duas linhas) | números de página sozinhos: 2,32 (LibreOffice kitchen-sink p. 1, acima de uma nota de 10 pt) a 10,2. Maiores passos entre blocos do corpo numa borda: 2,01 (LibreOffice, legenda → parágrafo) e 2,02 (LaTeX, título → autor). **Margem fina dos dois lados** |
| apoio mínimo | metade das páginas, ≥ 2 | o cabeçalho do LaTeX falta só na p. 1 (2 de 3); "Capítulo N" no topo de poucas páginas não passa |

## Achados

### 1. Cada produtor põe a mobília num lugar fixo, mas não no mesmo
- **Chrome:** cabeçalho com data/hora à esquerda e título do documento centrado (8 pt, baseline 22,5), rodapé com a URL `file:///…` e `n/N` (8 pt, baseline 825,8 em A4). Todas as páginas. O título no cabeçalho é idêntico ao título do corpo (24 pt), e só o tamanho (e a linha de borda) os separa.
- **LibreOffice** (tagged ou não) e **Typst:** só o número, centrado no rodapé, em todas as páginas, com o tamanho do corpo.
- **LaTeX (pandoc, `article`):** p. 1 no estilo `plain` (número centrado no rodapé); as outras no estilo `headings`: título da seção em versalete itálico à esquerda e número à direita no **cabeçalho**, sem rodapé. O título corrente muda por página. O kitchen-sink tem só 2 páginas: o cabeçalho aparece numa só, e é o número (`1` no rodapé da p. 1, `2` no cabeçalho da p. 2, mesmo deslocamento 0) que segura as duas.
- **Consequência:** "texto repetido" sozinho perde o LaTeX (título que muda e número que muda de lugar). As três regras geométricas se completam: repetição (Chrome, Typst, LibreOffice, número do LaTeX nas p. ≥ 2), sequência de números (p. 1 do LaTeX, documentos de 2 páginas) e linha compartilhada (título corrente).

### 2. A posição sozinha não basta: a primeira linha do corpo também se repete
- No LaTeX (p. 2–3) e no LibreOffice (p. 2–4), a primeira linha do corpo está na **mesma baseline, mesma margem esquerda, mesmo tamanho e estilo** em todas as páginas (`equilibrar os espaços…`, `pográfica portuguesa…`: baseline 54,2, x = 42,6). Uma regra "mesma posição e estilo em várias páginas" removeria a primeira linha de cada página.
- **Consequência:** para texto que muda, só se aceita a linha de borda que já tem uma outra prova de mobília (o número). Um título corrente sem número na mesma linha (cabeçalho só com texto e número no rodapé) **fica**. Não há caso assim no corpus.

### 3. O isolamento vertical é a guarda das regras, e a margem do Chrome é a menor
- O cabeçalho do Chrome fica a 15,7 pt do primeiro item de lista (1,96 em de 8 pt; 1,31 em de 12 pt). Medido no tamanho da própria linha de borda, ele passa; medido no tamanho do corpo, não passaria. Por isso `ISOLATION` usa o tamanho da linha de borda.
- A regra de uma página usa o maior tamanho das duas linhas e um limiar maior, porque não tem repetição para confirmar.

### 4. Documento de uma página: só o `1` claro
- Experimento: cada página do corpus tratada como um documento de uma página (desvio temporário no código).
  - Com a regra adotada (só `1`): removidos os 11 `1` sozinhos das p. 1 (todos os produtores menos o Chrome); nada mais.
  - Variante com "valor = número da página" (simulando uma página avulsa de um documento maior): removidos os 31 números sozinhos de rodapé de LibreOffice, Typst e p. 1 do LaTeX, com **0 remoções falsas**. Todos tinham passo ≥ 2,32 em.
  - O `n/N` do Chrome não sai em nenhum dos dois modos, porque divide a linha com a URL. Os números do cabeçalho do LaTeX também não (dividem a linha com o título).
- **Consequência:** a regra de uma página fica restrita ao `1`. A variante funcionaria no corpus, mas um número sozinho e afastado no fim de uma página avulsa pode ser conteúdo, e na dúvida o texto fica.

### 5. As marcas de artefato (achado 007) entram como dica, sem regra nova
- `furniture::Hint` (`None` / `Pagination`) chega por palavra em `PageWords::hints` (vazio hoje). Uma palavra `Pagination` é mobília sem teste geométrico (motivo `artifact`).
- Quando a extração ler as marcas por caractere: marcar `Pagination` só para `/Artifact` com `/Type /Pagination` (Chrome: Header/Footer; Typst: Footer). O `/Artifact BMC` sem propriedades do LibreOffice tagged pode ser decoração, e deve ficar `None` até ser medido. Como o PDFium não devolve valores do tipo nome (achado 007, achado 1), talvez só a presença de propriedades seja legível; isso precisa ser medido antes.
- As palavras são feitas de caracteres de um mesmo objeto, na maioria; uma palavra com caracteres de marcas diferentes (raro) deveria herdar a dica só se todos os caracteres a tiverem.

## Testes

- Unidade (`furniture.rs`, dados sintéticos): cabeçalho e rodapé do Chrome com dígitos variando e o título de 24 pt mantido; título corrente do LaTeX que muda, levado pelo número, e o número do rodapé da p. 1 pela sequência; números em bordas diferentes que se confirmam (e um deslocamento diferente que não confirma); página única (o `1` afastado sai; `1` a 2,0 em, `7`, e `1` dividindo a linha ficam); cabeçalho de tabela repetido e próximo do texto fica; "Capítulo N" em 2 de 6 páginas fica; números espelhados de página dupla; dica `Pagination`; numerais e máscaras; entrada inválida (NaN, ∞, tamanho 0) sem pânico, determinismo.
- Unidade (`group.rs`): duas páginas em duas colunas com título corrente e número sobre as colunas: a mobília sai antes do corte, as duas regiões começam no texto.
- Integração (`tests/layout_blocks.rs`, `corpus_furniture`): a contagem da tabela acima para os 14 PDFs; todo bloco removido é um número, `n/N`, data, URL, o título do documento ou um título do `source.md` em maiúsculas; o título está no corpo da p. 1; no `two-columns`, nenhum bloco do corpo é só número ou só maiúsculas. `kitchen_sink_blocks` exige ≥ 3 blocos de mobília e procura as estruturas só no corpo. Os testes pulam sem PDFium.

## Limitações e o que não foi verificado

- **Uma linha por borda.** Um cabeçalho de duas linhas perde só a de fora; a de dentro fica no texto. Nenhum caso no corpus.
- Título corrente sem número na mesma linha não é removido (achado 2).
- Mobília em menos da metade das páginas (ex.: só nas páginas pares, sem espelhamento) não é removida, a menos que seja número de página em sequência.
- O espelhamento (`x ↔ largura − x`) só foi testado com dados sintéticos; o corpus não tem documento de página dupla.
- Numeração que reinicia (romanos no prefácio, arábicos depois) funciona só se cada sistema tiver pelo menos duas páginas com o mesmo deslocamento. Não testado em PDF real.
- Notas de rodapé não são mobília e ficam (estão acima do número da página, que é a linha de borda). Um rodapé de página de várias linhas pode ter a nota como linha de borda se o produtor não imprimir número: ela não se repete e fica.
- Margens finas: `ISOLATION` 1,8 contra 1,96 do Chrome; `SINGLE_PAGE_ISOLATION` 2,2 entre 2,02 (corpo) e 2,32 (número).
- Faltam PDFs reais (Word, InDesign, artigos do arXiv com cabeçalho de periódico, livros com cabeçalho de capítulo).

## Próximos passos sugeridos

1. Ler as marcas `/Artifact /Pagination` na extração e preencher `Hint::Pagination` (achado 007, próximo passo 3); comparar com o resultado geométrico desta etapa (deve bater 100% no Chrome e no rodapé do Typst).
2. Adicionar ao corpus um documento com cabeçalho de duas linhas, página dupla (`twoside`) e numeração romana + arábica, para medir as limitações acima.
3. Com a mobília fora, juntar parágrafos que continuam entre colunas e páginas, junto com a desifenização (achado 003).
