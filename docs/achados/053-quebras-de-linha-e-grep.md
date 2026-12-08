# 053 — Quebras de linha dentro do parágrafo e custo do `grep` (microtarefa 1.1-c)

## Estado

- **Implementado como opt-in (microtarefa 1.1-f)**, ver a seção "Implementação" no fim. A medição abaixo (seções 1 a 6) é do protótipo Python; o padrão continua `joined`. Escolher outro padrão é decisão do usuário (formato congelado na 1.0).
- **Data:** 2026-12-07. pdfsift 1.0.0 (release, build do worktree), `pdftotext` 4.00 (Xpdf, `-enc UTF-8`).
- **Script:** `evals/linebreaks.py` (stdlib; `markdown_it` e `tiktoken` só se existirem). Reproduz tudo: `python -I evals/linebreaks.py --out relatório.md` (cache em `target/lb/`). Usa as 29 tarefas de `evals/agents/tasks.json` (16 PDFs distintos, 3 deles do corpus gerado).

## Hipótese e o que foi medido

Hipótese: o agente roda `grep` no texto convertido e lê as linhas que casam; o `pdftotext` mantém quebras físicas (~80 car. por acerto) e o pdfsift junta o parágrafo numa linha só, então o mesmo `grep` devolve o parágrafo todo. Correção testada: inserir quebras **depois** da de-hifenização (uma quebra suave dentro de um parágrafo CommonMark não muda o parágrafo), sem partir palavra.

Variantes, aplicadas por pós-processamento ao Markdown atual:

| variante | regra |
|---|---|
| `current` | pdfsift 1.0.0 como está |
| `sent` (a) | uma frase por linha. Não quebra em abreviações (`e.g.`, `Fig.`, `et al.`, `Sr.`, `Dr.`, `pp.`, `etc.`...), iniciais (`J. Smith`), números (`3.5`, `Section 3.`), nem dentro de código inline, texto de link ou URL; só quebra se a próxima palavra começa com maiúscula (conservador: frase começando com dígito não é separada) e se a nova linha não parece início de bloco (`- `, `1. `, `#`, `>`, `|`, `[^`) |
| `wrap90` (b) | preenchimento guloso em 90 car., em fronteira de palavra, com as mesmas proteções |
| `hybrid` (c) | `sent`, e a frase com mais de 120 car. é quebrada em 100 |
| `pdftotext`, `layout` | linhas de base (`pdftotext` e `pdftotext -layout`) |

Itens de lista levam a continuação com recuo do marcador (2 espaços sob `- `, 3 sob `1. `), citações repetem `> `, definições de nota `[^n]:` recuam 4 espaços, parágrafo extra de item mantém o recuo. Tabelas, títulos, cercas de código (inclusive blocos de layout), comentários HTML e imagens não são tocados (célula GFM não aceita quebra).

Palavras-chave: campo opcional `grep` da tarefa; senão o token da pergunta (sem stopwords, ≥ 4 letras) mais raro no texto atual. Também se mede **toda** palavra-chave da pergunta que ocorre em 1 a 30 linhas (101 buscas) e, dentro delas, as 20 em que a palavra e o gabarito dividem a mesma linha do `current` (o caso em que quebrar pode separar a pergunta da resposta).

## 1. A premissa só vale em parte: o `pdftotext` padrão também tem linhas longas

| variante (tarefas de terceiros, só prosa; 13 PDFs) | linhas | comprimento médio | % dos caracteres em linhas > 200 | comprimento esperado da linha que contém um caractere qualquer |
|---|---:|---:|---:|---:|
| `current` | 2091 | 189 | 75% | 687 |
| `sent` | 3642 | 108 | 34% | 183 |
| `wrap90` | 5731 | 69 | 0% | 81 |
| `pdftotext` (Xpdf padrão, todas as linhas não vazias, **inclui tabelas**) | 10492 | 55 | 62% | 571 |

(O `pdftotext` inclui linhas de tabela e rodapé que o pdfsift põe fora da "prosa"; a comparação é aproximada.) O Xpdf 4.00 em modo padrão **não** devolve linhas de 80 caracteres em vários documentos: no artigo Dewey a mediana é 102 e o p90 é 706; no artigo da Nigéria, 102 e 849 (o pdfsift: 196/896 e 94/464). Só o `-layout` tem linhas curtas (mediana 73 a 141, p90 ≤ 227). Ou seja, o agente de B paga caro em `grep` também, e a vantagem do `-layout` custa +32% de caracteres no total (ver abaixo). A hipótese vale contra `-layout` e contra o `pdftotext` padrão em tabelas, não contra o padrão em prosa corrida.

## 2. Custo do `grep` (caracteres devolvidos, `grep -i -n` e `-n -C2`)

Soma sobre as 28 tarefas com palavra-chave (uma por tarefa):

| variante | `-n` | vs. current | `-C2` | vs. current |
|---|---:|---:|---:|---:|
| `current` | 38 591 | 0 | 74 542 | 0 |
| `sent` | 18 391 | −52% | 46 771 | −37% |
| `wrap90` | 10 465 | −73% | 36 215 | −51% |
| `hybrid` | 10 807 | −72% | 35 876 | −52% |
| `pdftotext` | 43 972 | +14% | 99 127 | +33% |
| `layout` | 13 215 | −66% | 52 404 | −30% |

Todas as palavras-chave (101 buscas):

| variante | `-n` | vs. current | `-C2` | vs. current | gabarito nas linhas (`-n` / `-C2`) |
|---|---:|---:|---:|---:|---:|
| `current` | 365 274 | 0 | 631 108 | 0 | 20 / 28 |
| `sent` | 195 536 | −46% | 443 448 | −30% | 20 / 28 |
| `wrap90` | 134 209 | −63% | 346 264 | −45% | 19 / 26 |
| `hybrid` | 135 063 | −63% | 348 583 | −45% | 20 / 27 |
| `pdftotext` | 420 461 | +15% | 843 987 | +34% | 17 / 44 |
| `layout` | 151 930 | −58% | 518 202 | −18% | 15 / 25 |

Só as 20 buscas em que palavra e gabarito dividem uma linha do `current`:

| variante | `-n` | vs. current | `-C2` | vs. current | com gabarito (`-n` / `-C2`) |
|---|---:|---:|---:|---:|---:|
| `current` | 61 808 | 0 | 122 934 | 0 | 20 / 20 |
| `sent` | 38 761 | −37% | 96 320 | −22% | **20 / 20** |
| `wrap90` | 29 519 | −52% | 83 396 | −32% | 19 / 20 |
| `hybrid` | 29 883 | −52% | 83 292 | −32% | 20 / 20 |
| `pdftotext` | 75 052 | +21% | 155 485 | +26% | 10 / 12 |
| `layout` | 38 550 | −38% | 128 387 | +4% | 15 / 18 |

Ressalvas (observadas): (i) a maior parte dos caracteres vem de **linhas de tabela e de linhas muito longas de cabeçalho** que as variantes não alteram (ex.: `A-4a` devolve 2531 car. no `current` porque a legenda de ~600 car. se repete em cada célula do cabeçalho, ponto fraco já registrado no achado 048); por isso o ganho em prosa pura é maior que o da soma (nos artigos de prosa: `arxiv-dewey-third` 1490 → 497 → 159 car. com `current`/`sent`/`wrap90`; `arxiv-dcase-park` 1448 → 243 → 171). (ii) A taxa de acerto em palavra-chave única (5 de 24 tarefas textuais) é baixa por causa da regra de escolha da palavra (a palavra mais rara costuma ser o nome da tabela, não a linha da resposta) e **não discrimina** as variantes; por isso a tabela das 20 buscas co-localizadas é a que testa o risco real. (iii) No `pdftotext` o `-C2` acha o gabarito em 44 buscas contra 28 do pdfsift, (inferência, não verificada: o `-C2` no `pdftotext`, que parte a linha de tabela em várias linhas, devolve as células vizinhas; no pdfsift a linha da tabela já é uma só e o contexto traz outras linhas).

## 3. Frases partidas (o `grep` de uma expressão não casa)

Fonte: todas as sequências de n palavras dentro das linhas de prosa do `current` (35 696 bigramas, 44 210 trigramas, 46 965 de 5 palavras). "Só atravessando quebra" = existem na variante, mas partidas entre duas linhas (um `grep -i "a b c"` perde).

| n | `sent` | `wrap90` | `hybrid` | `layout` | `pdftotext` |
|---:|---:|---:|---:|---:|---:|
| 2 | 3,5% | 5,2% | 6,7% | 3,2% | 0,4% |
| 3 | 6,1% | 11,5% | 12,8% | 6,6% | 0,8% |
| 5 | 11,5% | 25,0% | 26,0% | 13,8% | 1,6% |

(`pdftotext` perde pouco porque, no modo padrão, as linhas de prosa de vários documentos são parágrafos inteiros, como na seção 1.) Com as expressões das 29 tarefas (o gabarito de ≥ 2 palavras e os bi/trigramas da pergunta que existem no texto): ainda numa linha só em `current` 235/238, `sent` 235/238, `hybrid` 234/238, `pdftotext` 233/238, `wrap90` 232/238, `layout` 225/238. Para a quebra por frase o custo é baixo e pequeno nas tarefas reais, mas existe (1 em 9 expressões de 5 palavras). `hybrid` (c) herda o problema do `wrap90` nas frases longas e **não** é melhor que `sent` em recall.

## 4. Tamanho e renderização

- **Caracteres:** `sent` +240 em 678 077 (+0,04%; a quebra troca um espaço por `\n`; só o recuo de continuação acrescenta). `wrap90` +0,1%, `layout` +32,1%, `pdftotext` −9,7% (sem tabelas, cabeçalho nem marcação).
- **Tokens (cl100k_base):** `current` 203 503; `sent` +0,1%; `hybrid` +1,4%; `wrap90` +2,1%; `layout` +9,0%; `pdftotext` −2,1%. Quebrar por frase praticamente não custa tokens.
- **Renderização (markdown-it, CommonMark + tabelas):** nos 16 documentos, para as três variantes, o número de parágrafos e o texto de cada parágrafo (quebra suave lida como espaço) são **idênticos** ao `current`, e a sequência de tipos de token é idêntica (ou seja, nenhuma continuação virou lista, título, citação ou tabela). O markdown-it não conhece notas `[^n]:`: elas aparecem como parágrafo com continuação recuada, que continua parágrafo; com extensão de notas de rodapé o recuo de 4 espaços é o correto.
- **Erros de quebra por frase vistos** (não medidos contra gabarito): de 2277 linhas novas, 144 têm menos de 25 car.; a maioria é legítima (rótulos `Table A-4a.`, `**Test sets.**`, `Accessed: 2025-02-13.`, referências `[27] Harvard Gazette.`), mas há falsos cortes como `[37] Lee, H.-P.` (inicial com hífen) e `> Full`. Nenhum quebra palavra; o pior caso é uma quebra a mais.

Exemplo (`fs20243057.pdf`, item de lista com `sent`):

```markdown
- Federally-funded sites: These sites are authorized by the SECURE Water Act of 2009 (U.S. Congress, 2009) through the USGS Groundwater and Streamflow Information Program (U.S. Geological Survey, 2024a).
  Groundwater levels are continuously measured at 15- to 60-minute intervals with water level sensors and regularly transmit data to USGS databases.
  These data are available for viewing on the Water Data for the Nation website (U.S. Geological Survey, 2024b).
```

## 5. Implicações para o contrato (formato congelado na 1.0)

- `docs/usage.md`, linha "Paragraphs", coluna **Guaranteed**: *"Lines joined by a single space"*. E a ADR 0010 diz que a 1.0 congela "as construções de Markdown descritas em usage.md" e que "mudar a forma do Markdown ... quebra quem consome". Portanto, **lido ao pé da letra, uma quebra dentro do parágrafo muda uma garantia escrita**, mesmo sem mudar a renderização: quem faz `split("\n\n")` e espera um parágrafo por linha, quem faz `grep -c` por parágrafo ou compara por linha (e o próprio `tests/snapshots`) vê diferença. Para quem renderiza Markdown, é invisível.
- O JSON não muda (`text` continua sem quebra; o texto do parágrafo é o mesmo).
- Opções coerentes com o SemVer: (1) **opt-in aditivo** (`--line-breaks sentence`, e o mesmo parâmetro no MCP), padrão igual ao de hoje: não altera nenhuma garantia, é compatível na 1.x; (2) mudar o padrão numa 1.x só depois de reescrever a linha do contrato para "Lines joined by a single space **or soft-wrapped at sentence ends**" na coluna *May change*: ainda é uma mudança de comportamento, e a ADR a trata como major; (3) padrão novo na 2.0.

## 6. Recomendação

1. **Estratégia: (a) uma frase por linha.** Corta 46% (todas as buscas, `-n`) a 52% (uma palavra por tarefa) dos caracteres devolvidos, conserva 20/20 no caso co-localizado e custa +0,1% de tokens. O `wrap90` economiza mais (−63%) mas perde mais expressões (25% das de 5 palavras contra 11,5%) e já perdeu 1 de 20 respostas co-localizadas; a (c) junta o pior dos dois. Se se quiser economizar também nas frases longas, valeria medir um corte por vírgula/ponto e vírgula antes de usar largura fixa.
2. **Entrega:** primeiro como **opt-in** (opção 1 acima), sem tocar `src/layout/`: é pós-processamento puro sobre o Markdown já emitido (portável para Rust em ~100 linhas; o splitter do script serve de especificação, com os testes de abreviação). Decidir o padrão só depois da rodada de agentes do achado 048, que mede o efeito de fim a fim; este achado mede só um proxy (caracteres devolvidos por um `grep` simulado).
3. Não mexer em tabelas: o maior custo de `grep` que sobra é a linha de tabela com legenda repetida (achado 048, ameaça 7), um problema separado e maior que este.

## O que não foi verificado

- Nenhum agente real foi executado; o `grep` é simulado com uma regra fixa de palavra-chave (a regra escolhe mal a palavra para ~19 das 24 tarefas textuais). O comportamento de agentes que usam `-A/-B` maiores, `rg` ou pedem a página inteira não foi medido.
- Tokens: apenas `cl100k_base`; não foi medido com o tokenizador dos modelos Claude, nem o efeito do `\n` extra em modelos específicos.
- A precisão do separador de frases não foi medida contra um gabarito manual (só contagem de linhas curtas e inspeção); o corpus é quase todo inglês e português, sem abreviações de outras línguas na lista (por exemplo `p. ex.` em português cai na regra de `p`, mas `ex.` sozinho não está listado).
- Renderização conferida só com markdown-it (CommonMark); GitHub, Obsidian etc. não foram testados; o recuo de 4 espaços de continuação de nota de rodapé depende da extensão.
- O `pdftotext` do corpus é o Xpdf 4.00; o Poppler tem outra regra de linhas e pode ter linhas mais curtas.
- O efeito sobre as 3 colunas de `evals/agents` (modelos que contam linhas ou fazem `sed -n 'N,Mp'`) não foi avaliado.

## Atualizações sugeridas (para o coordenador)

- `docs/roadmap.md`: microtarefa 1.1-c medida (achado 053); decisão pendente do usuário: opt-in `--line-breaks sentence` sim/não.
- `docs/questoes-abertas.md`: nova questão "quebra de linha por frase: opt-in, padrão ou 2.0?" (contrato de usage.md, parágrafos) e "linha de tabela com legenda repetida no cabeçalho" (de 048).

## Implementação (microtarefa 1.1-f, opt-in)

**Interface.** `pdfsift doc.pdf --line-breaks <joined|sentence>` (padrão `joined`, saída idêntica byte a byte à 1.0) e o parâmetro `line_breaks` (`"joined"` padrão, `"sentence"`) da ferramenta MCP `pdf_to_markdown`. O JSON não muda. `docs/usage.md` ganhou a opção e a seção "Line breaks inside prose"; a garantia "Lines joined by a single space" continua valendo para o padrão. CHANGELOG `[Unreleased]` / Added.

**Código.** `src/linebreaks.rs`, função pura `sentence_per_line(&str) -> String`, aplicada em `convert::convert` ao Markdown já emitido (depois da de-hifenização, que roda antes na emissão). Decisão de projeto: pós-processar o texto final, como o protótipo, em vez de mexer em `markdown.rs` (3600 linhas), porque o texto final já reflete tudo (escapes, listas, notas, citações) e a regra "só parágrafo" se decide por linha. Linhas de prosa: parágrafos, texto de item de lista (continuação recuada pela largura do marcador), citações (`> ` repetido), definições `[^n]:` (4 espaços). Não tocam: títulos ATX, linhas de tabela (`|`), cercas de código/layout (``` ou ~~~, inclusive cercas mais longas), comentários HTML (inclusive de várias linhas), linhas de imagem (`![`, `\[image`), linhas `<`, réguas. Linha com tabulação, espaço duplo, ou espaço no começo ou no fim fica inteira (quebra rígida).

**Regra de fronteira** (`split_sentences`). Pontuação final (`.`, `!`, `?`, seguida de fechos `" ' ” ’ » ) ] * _`), um espaço, e a palavra seguinte (depois de aberturas `" ' “ ‘ « ( [ * _ ¿ ¡`) começa com **maiúscula ou dígito**. Não quebra: reticências (`...`, `…`); abreviações (lista inglês + português: `et al.`, `Fig.`, `Eq.`, `No.`, `vs.`, `Sr.`, `Sra.`, `Dr.`, `p.`, `pp.`, `cap.`, `ex.`, `etc.`...); iniciais e siglas pontuadas (todo segmento entre `.` e `-` é uma letra: `J.`, `H.-P.`, `e.g.`, `i.e.`, `U.S.`); número solto de até 2 dígitos (`Section 3.`) e numeração de seção (`3.5.1.`); abreviações que só valem diante de dígito (meses, `Pub.`, `Rev.`, `Ser.`: `Pub. 505`, `fev. 2026`); o ano entre parênteses de uma referência (`da. (2024).`); dentro de código inline, texto e destino de link, e spans de ênfase (`**Line 12b. Prior year's tax.**`); e quando a nova linha seria lida como outro bloco (`#`, `>`, `|`, `=`, `<`, `~`, `-`/`+`/`*` + espaço, `1.`/`1)`, `[...`, régua ou sublinhado setext, cerca).

**Correções sobre o protótipo** (falsos cortes da seção 4): `[37] Lee, H.-P.` (inicial com hífen), `Pub.`/`Rev.`/`Ser.`/`Cat.` seguidos de número ou `No.`, `(2015).` separado do autor, `**Line 12b.` partido dentro de negrito, `1\.` (número de lista escapado) e `3.5.1.` (numeração). Um primeiro build do `--line-breaks` entrou em pânico em `’2015` (fatia de bytes dentro de caractere multibyte), pego pelo teste de integração do corpus; agora há um teste que passa por todos os prefixos de um texto multibyte.

**Testes.** 20 testes unitários em `linebreaks.rs` (inglês e português: abreviações, iniciais, decimais, reticências, aspas e parênteses depois do ponto, código e links, blocos que não podem começar uma linha, listas aninhadas, citações aninhadas, notas, cercas longas, comentário de várias linhas, idempotência, entrada degenerada e multibyte). `tests/line_breaks.rs` roda o corpus inteiro (45 PDFs: gerados e de terceiros; `pulldown-cmark` como **dev-dependency** com só a feature `html`, MIT, sem dependências transitivas além de `pulldown-cmark-escape`) e verifica, por documento: (1) o HTML renderizado (tabelas, notas, quebra suave lida como espaço) é igual ao do modo `joined`; (2) tirar as quebras inseridas devolve exatamente a saída `joined` (linha a linha); mais o padrão idêntico a `joined` e o JSON inalterado. Os snapshots existentes não mudaram. Pula com mensagem se não houver PDFium.

**Medição sobre a saída Rust** (`python -I evals/linebreaks.py --rust-sent`, que troca a variante `sent` do protótipo pela saída de `pdfsift --line-breaks sentence`; mesmas 29 tarefas e 16 PDFs):

| medida | protótipo (seção 2) | Rust |
|---|---:|---:|
| caracteres do `grep -n`, 28 tarefas (uma palavra) | -52% | **-53%** (38 591 para 18 095) |
| caracteres do `grep -n -C2` | -37% | -38% |
| todas as palavras (101 buscas), `-n` | -46% | -47% |
| todas as palavras, `-C2` | -30% | -30% |
| gabarito presente (co-localizado, 20 buscas, `-n`) | 20/20 | **20/20** |
| expressões da pergunta/gabarito ainda numa linha | 235/238 | 235/238 |
| caracteres / tokens (cl100k) do documento | +0,04% / +0,1% | +0,03% / +0,1% |
| parágrafos iguais ao `current` (markdown-it, 15 docs) | 15/15 | 15/15, mesma sequência de blocos |

**Taxa de erro do separador.** Não há gabarito manual. Auditoria sobre a saída Rust dos 15 documentos do `evals`: 1585 quebras inseridas; 142 marcadas como suspeitas (palavra anterior com até 4 letras, ou linha nova que não começa por maiúscula); inspeção de todas as 142 e de uma amostra aleatória (semente 7) de 60 das 1585. Falsos cortes claros achados: 1 (`Cat.` / `No. 10231X` em formulário do IRS, corrigido com `cat` na lista), ou seja ~0,1% (1/1585). Cortes discutíveis mas inofensivos: rótulos de referência (`[27] Harvard Gazette.` / título), `*Revista*.` / `Springer, 2013`, legendas `Table A-4a.` / título em negrito (o corte é na fronteira sintática; só acrescenta uma quebra). A medida é uma contagem por inspeção, não precisão contra anotação humana; não mede **cortes que faltam** (frases não separadas por regra conservadora: `U.S. Navy`, `I.`, sigla seguida de maiúscula, reticências, frase que começa com minúscula ou símbolo, abreviação real no fim de frase).

**Não verificado.** Agentes reais (nenhuma rodada); outros renderizadores além de pulldown-cmark (testes de `markdown-it` só no script do protótipo); línguas sem espaço entre frases (japonês, chinês: nunca quebra); a recomendação de padrão continua a do item 6 (decidir depois da rodada de agentes).

## Revisão do coordenador (2026-12-08): estrutura CommonMark e abreviações aprendidas do documento

- **Blocos de código.** Com o corpus ampliado (achado 051), `PLAW-118publ5.pdf` quebrou o teste do corpus: uma lista aninhada funda vira bloco de código indentado no CommonMark, e o divisor, que lê linha a linha, partia frases dentro do bloco (o HTML mudava). Agora o `pulldown-cmark` (dependência de execução, sem o recurso `html`) diz quais linhas são bloco de código ou de HTML, e essas linhas nunca são tocadas. Uma reimplementação dos contêineres do CommonMark linha a linha seria frágil; o parser já estava no projeto como dependência de teste.
- **Abreviações em qualquer idioma.** As listas fixas (inglês e português) só cobrem o que alguém lembrou de listar, e o usuário apontou isso. O divisor agora aprende as abreviações do próprio documento, como o `DocEvidence` dos hífens: uma palavra com ponto final seguida de palavra minúscula (nenhuma frase começa em minúscula em alfabetos com caixa: latino, cirílico, grego), ou uma palavra de até 5 letras seguida de um número que não é ano e depois do qual a frase continua (`Res. 14 (117th`, `Reg. 61513 et seq.`, `Abs. 2 und`, `pág. 125 del`). Vale também no início de uma cadeia (`Con. Res. 14`). As listas continuam como reforço. Não quebrar é sempre seguro: a linha só fica mais longa.
- **Limite:** escritas sem caixa (chinês, japonês, árabe, hebraico, tailandês, devanágari) nunca são quebradas, porque a regra exige maiúscula ou dígito depois do ponto, e o chinês e o japonês não usam espaço entre frases. A saída fica igual à do modo `joined`: segura, sem ganho no grep. Quebrar depois de `。！？` é o próximo passo se aparecer um documento desses no corpus.
