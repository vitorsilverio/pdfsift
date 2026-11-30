# Achado 021: a resposta está lá, inteira e no lugar? (0.3.0-f)

## Estado

- **Feito:** avaliação de *respondibilidade* reprodutível em `evals/` (`questions.json` com 14 perguntas que dependem da estrutura, `answerability.py` só com a biblioteca padrão do Python, sem rede e sem LLM); `--help` reescrito para agentes (54 linhas, `tests/help.rs`); Agent Skill (`integrations/skill/pdfsift/SKILL.md`), trecho para `AGENTS.md` (`integrations/AGENTS-snippet.md`); teste a seco do `--help` + skill, com correções.
- **Não feito:** os passos 2 e 3 da validação de [adocao.md](../adocao.md#validação-testar-com-agentes-de-verdade) (rodar agentes reais com e sem o pdfsift, medir escolha da ferramenta, acerto e tokens). Esta avaliação mede a pré-condição: se a resposta nem está legível no lugar, o agente não tem como acertar.
- **Próximo sugerido:** rodar agentes de verdade sobre as mesmas 14 perguntas (o `questions.json` já tem pergunta e resposta esperada); corrigir os dois defeitos achados aqui (URL partida, item de lista que engole o parágrafo seguinte) e a tabela de layout cortada por quebra de página.

Data: 2026-11-30. Ferramentas: `pdfsift` 0.2.0 (este commit, `-q --no-images`), `pdftotext` 4.00 do Xpdf (MSYS2 `/mingw64/bin`) nos modos padrão e `-layout`. PDFs: `tests/corpus/generated/{kitchen-sink,hard-tables,two-columns}/out/*.pdf` (respostas conhecidas pelo `source.md`) e os 4 PDFs de terceiros (`arxiv/*`, `usgs/fs20243057.pdf`, respostas verificadas à mão na renderização). Reproduzir: `python evals/answerability.py` (com o PDFium visível para o pdfsift; `--pdftotext CAMINHO` se não estiver no PATH).

## Método

Cada pergunta tem a resposta esperada e o que a torna *estrutural*: as células da linha da tabela (`row`), o marcador de lista (`line_prefix`), o título isolado (`heading`), âncoras de contexto antes (`context`, opcionalmente nas `within` linhas anteriores) e depois (`then`). Cada saída é classificada:

- **intacta:** a resposta está numa linha só, com as células da linha da tabela na mesma linha e em ordem, o marcador de lista, o título sozinho na linha e o contexto na ordem certa;
- **partida:** a resposta só aparece ignorando quebras de linha, hífens de fim de linha e espaços, ou aparece mas a estrutura se perdeu (células em outras linhas, item de lista sem marcador, contexto fora de ordem);
- **ausente:** nem isso. Em `pdftotext -layout`, quase sempre é texto **embaralhado** com a coluna vizinha (duas colunas lado a lado na mesma linha), não texto perdido.

O teste é textual e conservador: "partida" não quer dizer que um modelo erraria (ele às vezes remonta a linha de uma tabela), mas sim que precisaria adivinhar a estrutura.

## Resultado

44 pares pergunta × PDF (as perguntas dos documentos gerados valem para cada produtor).

| Ferramenta | intacta | partida | ausente/embaralhada |
|---|---:|---:|---:|
| pdfsift | **42 (95%)** | 2 | 0 |
| pdftotext | 10 (22%) | 31 | 3 |
| pdftotext -layout | 19 (43%) | 17 | 8 |

Intactas por pergunta (de N PDFs):

| Pergunta | N | pdfsift | pdftotext | -layout | O que decide |
|---|---:|---:|---:|---:|---|
| `ks-lista-ordenada`: 3º passo da lista ordenada | 4 | 4 | 1 | 4 | o modo padrão junta os itens numa linha (`1. … 2. … com LaTeX com Typst … 3. Comparar…`) |
| `ks-tabela-typst`: linha Typst | 4 | 4 | 0 | 4 | modo padrão emite a tabela coluna por coluna |
| `ht-soja-sc`: Santa Catarina (célula vazia no meio) | 5 | 5 | 0 | 3 | `-layout` parte a linha em Chrome e LaTeX; o pdfsift mantém a célula vazia (`\| \| Santa Catarina \| 2.731 \| \| 98 \| …`) |
| `ht-recife-julho`: tabela de 13 colunas | 5 | 5 | 1 | 5 | — |
| `ht-etapa-3`: célula de várias linhas | 5 | 5 | 0 | 0 | `-layout` intercala as linhas das células vizinhas |
| `ht-margem-liquida`: células mescladas | 5 | 4 | 0 | 1 | no LaTeX a tabela é cortada pela quebra de página e a 2ª linha da margem vai para a página 2, longe do rótulo (no pdfsift também) |
| `tc-continuacao-coluna`: frase que cruza a coluna | 5 | 5 | 2 | 0 | hífen de fim de linha (`autentica-`/`ção`) no padrão; colunas lado a lado no `-layout` |
| `tc-secao-u00ad`: em que seção | 5 | 5 | 4 | 0 | título na mesma linha que o texto da outra coluna |
| `ax-meanflowse-wer`: Tabela 2 (arXiv) | 1 | 1 | 0 | 1 | — |
| `ax-dewey-terceiro`: 3º item de lista (arXiv, 2 colunas) | 1 | 1 | 1 | 0 | `-layout` põe o item ao lado da outra coluna |
| `ax-dcase-park`: tabela de 12 colunas (arXiv Word) | 1 | 1 | 0 | 0 | cabeçalhos de duas linhas desalinham o `-layout` |
| `ax-dcase-restricao`: 2º item de lista | 1 | 1 | 0 | 0 | — |
| `usgs-criterio-3`: 3º critério (lista) | 1 | 1 | 1 | 1 | lista simples de uma coluna: todos acertam |
| `usgs-url-mapa`: URL quebrada na linha | 1 | 0 | 0 | 0 | ver defeitos |

Tamanho da saída somado nos 18 PDFs: pdfsift 159 166 caracteres (≈39,8 mil tokens), `pdftotext` 152 505 (≈38,1 mil, −4%), `pdftotext -layout` 207 173 (≈51,8 mil, +30%). A estrutura custa ~4% a mais que o texto cru (marcadores `|`, `#`, `<!-- page: N -->`) e sai 23% menor que o `-layout`, que paga em espaços o alinhamento. As tabelas pesam mais no pdfsift (hard-tables: 5,4–5,8 mil vs 4,4–4,8 mil); nos artigos a diferença é de ±4%. Com imagens (sem `--no-images`) o pdfsift soma um link por imagem, dezenas de caracteres cada.

## Defeitos do pdfsift que a avaliação expôs

1. **URL partida com espaço** (USGS p. 2): `https://rconnect.usgs. gov/crnmap/CRNmap.html` e `https:// dashboard.waterdata.usgs.gov/`. A junção de linhas põe espaço entre `usgs.` e `gov`; numa URL (sem espaço dentro, linha que termina em `.` ou `/` seguida de minúscula) o certo seria colar. Também nas referências (`https://doi.org/10.1175/ BAMS-D-23-0236.1`).
2. **Item de lista que engole o parágrafo seguinte** (arXiv 2509.09931 p. 1): `- Maximum number of MACs per inference: 30 MMAC Numerous CNN models distilled…`. A resposta ainda está intacta, mas o item fica com o parágrafo inteiro.
3. **Tabela de layout cortada por quebra de página** (hard-tables LaTeX): o segundo bloco repete o cabeçalho, mas a linha da margem líquida perde o rótulo `Margem`, que ficou na página anterior. Junto: no Chrome o rótulo de uma célula mesclada verticalmente sai **abaixo** dos valores (`21,0 … 27,8` / `Margem` / `18,4 … 22,1`), porque o bloco de layout ordena por y e o rótulo está centralizado entre as duas linhas.
4. Hífen não desfeito em `classifi-cation` e `submis-sions` (arXiv 2509.09931, Word): não afetou nenhuma pergunta, mas quebra buscas.

Os dois primeiros e o 3 viraram avisos na skill (seção *Pitfalls* e *Tables*) até serem corrigidos.

## Limitações

- As perguntas foram escritas por quem conhece o pdfsift, e o corpus gerado é o mesmo em que as heurísticas foram ajustadas: o 95% é um teto otimista. Os 4 PDFs de terceiros (6 perguntas, 5 intactas) são o número mais honesto, e ainda poucos.
- "Partida" no `pdftotext` padrão inclui casos que um modelo forte resolveria (o item `3.` no meio da linha). O que se mede é o esforço e o risco de erro, não o erro.
- `pdftotext` aqui é o Xpdf 4.00; o do Poppler (mais comum no Linux) tem heurísticas de ordem de leitura diferentes no modo padrão.

## Teste a seco: só `--help` e SKILL.md

Lendo apenas o `pdfsift --help` novo e a skill, como um agente sem outro contexto, as dúvidas foram:

| Dúvida | Correção |
|---|---|
| `--pages 4` é a página impressa "4" ou a 4ª folha? (livros com numeração romana na frente) | `--help` e skill: "PDF page order from 1, not printed numbers", e os números são os do `toc` e dos marcadores |
| Aceita URL ou stdin? (`docs/uso.md` ainda lista `pdfsift -`, que não existe) | `[FILE]  Local PDF file to convert (download URLs first)`; skill mostra o `curl -L -o` |
| Imagens são gravadas mesmo com saída em stdout? Onde? | `--help` mostra os dois formatos de caminho (absoluto no stdout, `doc_assets/` com `-o`) |
| Código 4 é falha? Devo tentar de novo? | `--help`: "the Markdown and page images are still written; look at the images or run OCR"; skill: "not a crash; don't retry" |
| Como ler a tabela em bloco cercado? | skill: ler por posição de coluna; rótulo mesclado acima/abaixo; continua depois de `<!-- page: N -->` |
| `-h` e `--help` diferentes (o longo tinha 64 linhas, uma descrição por linha) | flag própria: os dois imprimem a mesma ajuda compacta, também nos subcomandos |

Ficou de fora do `--help` (está na skill): o esquema dos itens do `--json` além de `{type, page}`, e as armadilhas.
