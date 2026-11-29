# Achado 011: primeira saída Markdown

## Estado
- **Feito:** `pdfsift <arquivo.pdf>` emite Markdown (`src/markdown.rs`, puro; `src/convert.rs`, lado PDFium). Parágrafos com desifenização ligada (`hyphen::decide` sobre as linhas na ordem de leitura, via `Word::chars`), títulos (outline > tags > tipografia), título do documento, listas simples com aninhamento, blocos de código mono, continuação de parágrafo entre colunas e páginas, texto de figura num comentário, escape, comentário de metadados e marcadores de página, pipe quebrado sem pânico. Merge do `main` com o achado 012 feito. Testes unitários (9) e de integração (`tests/markdown_output.rs`, 5) passam.
- **Não feito (fica para depois):** tabelas (saem como um parágrafo por célula), imagens (nem marcador), ênfase, links, notas de rodapé, citações em bloco, `-o` com assets, `--json`, códigos de saída 3/4, `/Lang` do catálogo. `dump` e `blocks` ainda entram em pânico com pipe quebrado (só o comando principal foi corrigido).
- **Próximo sugerido:** tabelas (achado 006), marcador de imagem, ênfase por span.

Data: 2026-11-29. Arquivos: `tests/corpus/generated/*/out/*.pdf` (14 PDFs, 5 produtores), `tests/corpus/third-party/**` (4 PDFs). Ferramentas: pdfsift (esta branch), PDFium chromium/8179, `pdftotext` 4.00 (Xpdf, `/mingw64/bin`).

## Resumo

| doc | produtor | títulos (nível e texto) | parágrafos inteiros (two-columns) | palavras que não existem na fonte |
|---|---|---|---|---|
| hard-tables | chrome | 7/7 | – | 0 |
| hard-tables | libreoffice-tagged | 7/7 | – | 0 |
| hard-tables | libreoffice | 7/7 | – | 0 |
| hard-tables | pandoc-lualatex | 7/7 | – | 0 |
| hard-tables | pandoc-typst | 7/7 | – | 0 |
| kitchen-sink | chrome | 9/9 | – | 0 (*) |
| kitchen-sink | libreoffice | 9/9 | – | 0 (*) |
| kitchen-sink | pandoc-lualatex | 9/9 | – | 0 (*) |
| kitchen-sink | pandoc-typst | 9/9 | – | 1: `1Notas` (marcador de nota colado) |
| two-columns | chrome | 7/7 | 15/15 | 0 |
| two-columns | libreoffice-tagged | 7/7 | 15/15 | 0 |
| two-columns | libreoffice | 7/7 | 15/15 | 0 |
| two-columns | pandoc-lualatex | 7/7 | 13/15 | 5: os 5 erros léxicos do achado 009 |
| two-columns | pandoc-typst | 7/7 | 15/15 | 0 |

"Títulos" conta o título do documento (front matter, nível 1) mais os `#` do `source.md`, com o nível exato. "Parágrafos inteiros": o parágrafo da fonte aparece como **um** parágrafo da saída, idêntico (ordem de leitura + fusão entre colunas/páginas + desifenização). "Palavras": tokens da saída ausentes do `source.md` (U+00AD removido da fonte). (*) Só sobram `exemplo`, `frase`, `repositório` e `texto.↩︎`, artefatos da tokenização do link e da nota no `source.md`, não erros.

Contagem de parágrafos (saída/fonte): two-columns 16–17/14, os 2–3 a mais são o autor, o resumo (que no `source.md` está no front matter) e o rótulo `Resumo`; kitchen-sink 25–36/14 e hard-tables 90–205/9 por causa das tabelas (uma célula por parágrafo), legendas e notas.

## Algoritmo

Entrada: as `Page` do pipeline (blocos em ordem de leitura, mobília já fora), mais o outline. Nada aqui toca o PDFium.

1. **Tamanho do corpo**: o tamanho que cobre mais caracteres no documento.
2. **Títulos**, uma fonte só por documento, para duas fontes nunca discordarem na mesma saída:
   1. **outline**: cada entrada procura, na página de destino, depois na seguinte e na anterior, o primeiro bloco ainda livre cujo texto normalizado (só letras e dígitos, minúsculo) é igual ao título, com ou sem o número de seção na frente (`2.2.1. SSL Encoder` = ` SSL Encoder`). Blocos menores que 0,95× o corpo não entram (rótulo `SSL Encoder` dentro da Fig. 1 do arXiv 2509.23299, 7,3 pt). Nível = profundidade no outline. O outline vale se casou pelo menos metade das entradas;
   2. **tags**: nível do `H1`..`H6` mais próximo acima do MCID (`CharSource::struct_heading`, novo), quando mais da metade dos caracteres do bloco está sob o mesmo nível;
   3. **tipografia**: candidato é um bloco isolado na sua região (nenhum outro bloco da mesma região na mesma faixa vertical: isso tira as células de cabeçalho das tabelas), com até 3 linhas e 200 caracteres, sem terminar em `.,;:`, sem marcador de lista, não mono; e com tamanho ≥ 1,15× o corpo, ou negrito numa linha só no tamanho do corpo. Primeiro a parte da frente: na página 1, os candidatos antes do primeiro cuja classe de tamanho se repete no documento são o título (o maior, nível 1) e linhas únicas que não são títulos (autor, rótulo). Depois os tamanhos são ordenados do maior para o menor (nível 1, 2, …); negrito no tamanho do corpo vem por último.
   - **Título do documento** (outline e tags, que não o têm): o maior bloco da página 1 antes do primeiro título, com tamanho ≥ 1,15× o corpo e ≥ 0,95× o maior título, até 5 linhas (LibreOffice two-columns põe o título de 28 pt na primeira coluna, 4 linhas). Sai em `#`, o mesmo nível das seções de topo (Chrome marca título e seções como `H1`, ambos 24 pt).
   - Um título partido em dois blocos na mesma linha (`4.` e `CONCLUSIONS`, arXiv 2509.09931, gap maior que `LINE_SPLIT_GAP`) é juntado: mesmo nível, mesma página, baseline a menos de `BASELINE_TOL`.
3. **Tipo do bloco**: texto de figura (todas as palavras com `Word::figure` no mesmo form, achado 012) → um comentário `<!-- figure text: a | b -->` por figura; título; mono → bloco de código cercado, cada palavra na sua coluna (avanço mono mediano); primeira palavra é marcador (`group::is_marker`) → item de lista; senão parágrafo.
4. **Texto de um parágrafo**: as linhas unidas por um espaço, salvo:
   - a última palavra termina num `CharKind::LineEndHyphen` (lido pelo `Word::chars`, novo): candidato montado como em `hyphen::candidates` (sinais do hífen, do primeiro char da linha seguinte, granularidade de objeto) e decidido por `hyphen::decide`; juntar tira o hífen, manter cola sem espaço. As evidências do documento (`DocEvidence::from_pages`) vêm dos caracteres de todas as páginas. O português é detectado contando palavras funcionais (`de`, `que`, `não`… contra `the`, `of`, `and`…);
   - U+00AD no fim da linha: junta; no meio, some;
   - `-` depois de dígito (`120-` / `135`): cola, mantendo o hífen; `-` sozinho no fim da linha (`e -` / `chuva`, LibreOffice): cola.
5. **Continuação de parágrafo**: um bloco de parágrafo continua o último parágrafo de mesmo tamanho (±5 %) se este não termina frase (`.!?;…`, ignorando aspas e parênteses de fecho) e:
   - o bloco começa com minúscula (aqui `:` não fecha: LibreOffice p. 3→4, `…de parágrafo:` / `um extrator…`). Vale também dentro da região: o rótulo `Resumo` do Typst parte a primeira linha do resumo num bloco próprio;
   - ou o bloco abre uma coluna ou página e a última linha do parágrafo é cheia (chega a 1 em da borda direita do bloco; parágrafo termina com linha curta). Chrome two-columns p. 2→3 continua com `Markdown final…`, maiúscula.
   Numa quebra de coluna ou página, parágrafos menores (< 0,95×, notas de rodapé) entre os dois são pulados; o texto continuado entra no parágrafo de antes, a nota fica depois.
6. **Listas**: `- ` para marcadores gráficos, `n. ` com o número da fonte para `n.`/`n)`, `- a) ` para letras e romanos. O nível vem do x do marcador numa pilha (tolerância `ALIGN_TOL`, 0,5 em); o recuo de cada nível é a largura do prefixo do pai (2 para `- `, 3 para `1. `). Itens seguidos ficam sem linha em branco.
7. **Escape**: `\`, `*`, `` ` `` sempre; `_` só fora de palavra; `]` só antes de `(`, `[` ou `:`; `<` só antes de letra, `/`, `!`, `?`. Citações `[14]` ficam sem escape (economia em todo artigo). No início do parágrafo: `#`, `>`, `-`, `+`, `=`, `~`, `|` e `1.`/`1)`. `#` final de título escapado.
8. **Emissão**: `<!-- pdfsift: source=<nome do arquivo> pages=<intervalos>/<total> -->`, `<!-- page: n -->` antes de cada página (desligável), página sem texto → `<!-- pdfsift: page n has no text layer -->` mais aviso em stderr, uma linha em branco entre blocos, um `\n` final. Nome sem caminho e `--` trocado em comentários, para ser determinístico e válido.

`--pages` só filtra a emissão: a análise (mobília, evidências de hífen) usa o documento inteiro.

## Tolerâncias

| Constante | Valor | Motivo |
|---|---|---|
| `HEADING_SIZE_RATIO` | 1,15 | H3 do Chrome é 1,17× (14/12); H3 de LaTeX e Typst é 1,0× (negrito); nenhum texto que não é título acima do corpo no corpus |
| `MAX_HEADING_LINES` / `MAX_HEADING_CHARS` | 3 / 200 | títulos do corpus têm 1 linha; artigos quebram em 2–3 |
| `MAX_TITLE_LINES` | 5 | título do LibreOffice two-columns: 4 linhas |
| `TITLE_VS_HEADING` | 0,95 | título e H1 do Chrome: 24 pt ambos |
| `FOOTNOTE_RATIO` | 0,95 | notas do corpus: 0,8× o corpo; também o piso de tamanho de um título do outline |
| `FULL_LINE_TOL` | 1,0 em | linha justificada termina na borda a 0,05 pt (achado 002); a última linha de parágrafo fica curta |
| reusadas | `SIZE_TOL` 5 %, `BASELINE_TOL` 0,15, `ALIGN_TOL` 0,5 | `group.rs` |

## Validação por fonte de títulos

Forçando cada fonte (`--heading-source`, flag oculta):

| fonte | acertos (títulos com nível certo, todos os 14 PDFs) | falhas |
|---|---|---|
| outline (padrão quando há) | 11/11 PDFs com outline, todos | – |
| tags | Chrome 3/3, Typst 3/3, LibreOffice tagged 2/2 | os outros não têm tags |
| tipografia | 11/14 PDFs perfeitos | LibreOffice kitchen-sink: H3 sai nível 2; LaTeX kitchen-sink: autor (12 pt, mesmo tamanho do `\subsection`) vira título nível 2; LaTeX two-columns: rótulo `Resumo` vira título |

Terceiros (sanidade, sem fonte): os 4 PDFs convertem sem erro. arXiv 2509.23299 (outline): 16 títulos com 3 níveis, todos certos depois das correções acima. arXiv 2509.09931 (tags do Word): 9 títulos, todos certos, sem título do documento (não marcado `H1`). arXiv 2502.12447 (tipografia): título, `Abstract`, 5 seções, `References`. USGS fs20243057: 9 títulos plausíveis, mas a ordem de leitura do verso da página 1 ainda mistura colunas e legenda do mapa (achado 012).

## Comparação com `pdftotext` (Xpdf 4.00)

two-columns, mesma métrica dos parágrafos inteiros (15 parágrafos da fonte) e hífens de fim de linha restantes:

| produtor | `pdftotext` | `pdftotext -layout` | `pdfsift` |
|---|---|---|---|
| Chrome | 9/15, 2 hífens | 0/15, 2 | 15/15, 0 |
| LibreOffice (ambos) | 6/15, 3 | 0/15, 56 | 15/15, 0 |
| LaTeX | 0/15, 29 | 0/15, 35 | 13/15, 0 |
| Typst | 0/15, 1 (+ U+00AD com espaço: `docu­ mento`) | 0/15, 23 | 15/15, 0 |

O que muda para uma LLM:
- **Ordem de leitura**: no LaTeX, o `pdftotext` sem `-layout` intercala as colunas linha a linha (`…criar um de- A hifenização é um recurso de apre-`); com `-layout`, as duas colunas saem lado a lado na mesma linha, o que é ilegível como prosa. O pdfsift lê a coluna 1 e depois a 2 em todos os produtores.
- **Hífens**: o `pdftotext` deixa 29–56 palavras partidas por documento (LaTeX, LibreOffice), e no Typst deixa U+00AD seguido de espaço, o que parte a palavra para a busca e para o tokenizador. O pdfsift não deixa nenhum, com 5 decisões erradas no LaTeX (palavras compostas juntadas ou divisões mantidas, achado 009).
- **Mobília**: o `pdftotext` mantém cabeçalho e rodapé do Chrome (data, título, `file:///…/chrome.html`, `1/3`) em cada página, 9 linhas no kitchen-sink; o pdfsift tira tudo e põe `<!-- page: n -->`.
- **Estrutura**: o `pdftotext` não marca títulos (são linhas soltas iguais ao texto) e **apaga os marcadores de lista** do Chrome, juntando itens numa linha (`Primeiro item da lista Segundo item, longo…`, `1. Preparar o ambiente 2. Gerar os PDFs…`). O pdfsift dá `#`/`##`/`###` com o nível certo e listas aninhadas.
- **Tokens**: tamanho parecido. two-columns: 6,8–7,2 mil caracteres no `pdftotext`, 6,9 mil no pdfsift (as marcas de Markdown custam o que a mobília economiza); `-layout` gasta 8,0–9,6 mil em espaços de alinhamento. arXiv 2502.12447: 40,8 mil (`pdftotext`), 53,1 mil (`-layout`), 40,2 mil (pdfsift).
- **Onde o pdfsift perde**: tabelas. `pdftotext -layout` preserva o alinhamento das colunas da tabela; o pdfsift emite uma célula por parágrafo (hard-tables: 90–205 parágrafos para 9 da fonte), mais caro e sem a relação linha/coluna. É a próxima etapa (achado 006).

## Falhas conhecidas
- Tabelas: uma célula por parágrafo; células minúsculas podem até ser fundidas a um parágrafo anterior pela regra da minúscula.
- Uma lista interrompida por nota de rodapé e quebra de página recomeça (`3.` sai como lista nova; o número é preservado, o aninhamento dos níveis internos se perde).
- ~~Marcadores de nota colados (`1Notas`, `frase.1`, Typst)~~: resolvido em 0.1.1-a (seção abaixo). Notas de rodapé continuam parágrafos comuns no fim da página.
- Tipografia: um tamanho usado só no autor e numa subseção (LaTeX 12 pt) vira título; rótulos curtos em negrito no tamanho do corpo também.
- Títulos numerados que o outline não tem e que o produtor desenha longe do número continuam juntados só quando são títulos.
- Texto de figura em forms separados (emojis Type3 do arXiv 2509.23299) vira vários comentários `figure text` curtos.
- Português detectado por palavras funcionais; o `/Lang` do catálogo seria melhor.

## Marcadores sobrescritos (0.1.1-a, 2026-11-29)

Problema: o marcador de chamada de nota saía colado (`frase.1`, `1Notas`, Typst) ou solto (`frase. 1`, LaTeX/LibreOffice/Chrome). Medido no kitchen-sink com `dump --chars`:

| Produtor | Chamada | Nota | Sinal |
|---|---|---|---|
| pandoc-lualatex | `1` 7 pt, 3,6 pt acima da linha de 10 pt (0,36 em) | `1` 6 pt, 2,9 pt acima de 8 pt (0,36 em) | tamanho + base |
| libreoffice | 7 pt, 4,7 pt acima de 12 pt (0,39 em) | `1` 10 pt **na base** (não é sobrescrito) | tamanho + base |
| chrome | 10 pt, 5 pt acima de 12 pt (0,42 em) | lista `1.` na base | tamanho + base |
| pandoc-typst | `1` **11 pt, na base**, no mesmo objeto/palavra que `frase.` | `1` 9,4 pt na base, mesma palavra que `Notas` (gap 0,05 em) | só a tinta: glifo sobrescrito da fonte, base da tinta 0,36 em acima da linha, altura 0,34 em (algarismo normal: ~0,62–0,70 em, apoiado na base) |

Por isso o achado 004/skill dizia que o Typst não é detectável pela geometria: é, mas só pela caixa justa (`tight_bounds`), não pela caixa frouxa nem pelo tamanho. `Char` ganhou `ink: Option<Rect>` (extração).

Regra (`markdown::superscript_line`, pura, roda no início de `render` sobre uma cópia das páginas; `Page::chars` e a desifenização não mudam):
1. Palavra elevada: todos os chars com tamanho ≤ `SCRIPT_MAX_RATIO` (0,9) da linha e base ≥ `SCRIPT_RAISE` (0,2 em) acima da base da linha (medidos 0,36–0,42; `BASELINE_TOL` é 0,15). Palavras elevadas adjacentes (gap ≤ `WORD_GAP`) formam uma corrida; ela só é convertida se tiver algarismo e **todo** char tiver forma sobrescrita (algarismos, `+ − - = ( )`; `,` fica): `²,¹`, `⁻³`. Corrida com letra (`−(1−γ)`) fica como está, em vez de meio convertida.
2. Tinta elevada (Typst): algarismo na base da linha com tinta de altura ≤ `INK_MAX_HEIGHT` (0,5 em) e base da tinta ≥ `INK_RAISE` (0,25 em) acima da base; convertido dentro da palavra.
3. Marca convertida encostada na palavra anterior (gap ≤ `WORD_GAP`) é colada (`frase.¹`), e pontuação logo depois dela também (`Tan¹,`).
4. Linha que começa com marca colada a uma letra ganha espaço (`¹ Notas`).
Algarismos na base, `º`/`ª`, `*`, `†`, `∗`, subscritos e código (mono) não mudam.

Antes/depois (todas as diferenças da saída em 14 PDFs gerados + 4 de terceiros; nenhuma não intencional):

| PDF | Mudanças |
|---|---|
| kitchen-sink chrome, libreoffice | `frase. 1` → `frase.¹` |
| kitchen-sink pandoc-lualatex | `frase. 1` → `frase.¹`; `1 Notas` → `¹ Notas` |
| kitchen-sink pandoc-typst | `frase.1` → `frase.¹`; `1Notas` → `¹ Notas` |
| arXiv 2509.09931 | autores `Tan 1 ,` → `Tan¹,` (×6); afiliação `1 Smart Nation` → `¹ Smart Nation` |
| arXiv 2509.23299 | autores `Kang 2,1 †` → `Kang²,¹ †` etc. (×9) e afiliações `¹ ² ³`; `∥u∥ 2 2` → `∥u∥² 2` (sub fica); `(δ 2 +c)` → `(δ² +c)`; `10 −3` → `10⁻³` (×2); `[24] 1 ;` → `[24]¹;`, `[25] 2` → `[25]²`; nota `¹ https://…` `² https://…` |
| hard-tables (5), two-columns (5), arXiv 2502.12447, USGS | nenhuma |

Testes: `superscript_marks_become_unicode`, `baseline_digits_and_other_scripts_stay` (sintéticos) e `tests/markdown_output.rs::footnote_marks_are_superscripts` (todos os produtores; sem PDFium, pula).

Limites: `*`, `†`, `‡` elevados não têm forma Unicode e ficam como estão (com espaço antes quando separados); um isótopo `²³⁵U` sairia `²³⁵ U`; duas notas no mesmo bloco seguem num parágrafo só (`¹ https://… ² https://…`); notas de rodapé completas (`[^n]`, ADR 0005) ficam para 0.4. Não verificado: fontes com algarismos sobrescritos em outros produtores (Word, InDesign) e caixas justas de fontes Type3.

## Mudanças fora dos módulos novos
- `Word::chars` (intervalo em `Page::chars`) e `Page::chars` (`group.rs`, `mod.rs`); literais de teste de `columns.rs` e `furniture.rs` ganharam o campo.
- `CharSource::struct_heading` e `collect_struct_heading` (`extract.rs`).
- CLI: o comando padrão é a conversão (`-o`, `--pages`, `--no-page-markers`, `-q`, `--heading-source` oculto); `dump` e `blocks` continuam.

## Não verificado
- Escrita em stdout com pipe fechado foi testada no Windows (`ErrorKind::BrokenPipe`); no Unix o Rust ignora SIGPIPE, então deve dar o mesmo erro, mas não rodei.
- PDFs criptografados, sem texto, girados, ou com outline cíclico (há limite de profundidade 16 e de 10 000 entradas).
- Listas com marcadores de letra e romanos fora dos testes sintéticos.
