# Achado 022: ênfase em linha e links das anotações `/Link`

## Estado
- **Feito (0.4.0-a):** negrito, itálico, os dois e código em linha aplicados só ao trecho (`src/inline.rs`, puro); links `/Link` com URI (`src/links.rs`, extração) como `[texto](uri)`; URL nua mantida nua e **consertada pela anotação** quando a quebra de linha a partiu; negrito por códigos de nome (`Medi`, `TB`, `TBO`, `It`, `Obl`); um título em linha (run-in) em negrito não corta mais o seu parágrafo (`group::joins`).
- **Não feito:** JSON continua com texto puro (sem `links`); ênfase dentro de blocos de layout cercados (` ``` `) e de código; peso relativo como sinal de negrito (ver 2).
- **Próximo sugerido:** decidir se o JSON ganha `links: [{text, uri}]` por item (barato: os `Attr` já existem em `join_rich`); célula de tabela em fonte mono que vira bloco de código (`rich-text`, linha `Código`).

Data: 2026-11-30. Arquivos: todo `tests/corpus/generated/*/out/*.pdf` (inclusive `rich-text`, achado 023) e os 4 PDFs de terceiros. Ferramentas: pdfsift `dump`, `blocks --words` e a conversão (branch `agent/inline`), PDFium chromium/8179.

## Resumo por produtor

`rich-text` (gabarito do achado 023), 21 trechos conferidos com `grep -F` na saída:

| Trecho | LaTeX | Typst | LibreOffice | LO tagged | Chrome |
|---|---|---|---|---|---|
| `**negrito**`, `*itálico*`, `***negrito e itálico…***` | ok | ok | ok | ok | ok |
| ênfase no meio da frase, numa letra (`*x*`) | ok | ok | ok | ok | ok |
| itálico e negrito que atravessam a quebra de linha (um trecho só) | ok | ok | ok | ok | ok |
| código em linha (4 trechos) | ok | ok | ok | ok | ok |
| ênfase e código em itens de lista | ok | ok | ok | ok | ok |
| ênfase em células (`**importante**`, `*ênfase*`, `texto **forte** e *leve*`) | — (tabela sai como bloco de layout, sem marcação) | ok | ok | ok | ok |
| `[site do Pandoc](…)`, rótulo de duas linhas, link na nota 7 | ok | ok | ok | ok | ok |
| URL nua curta e URL longa quebrada: nuas e inteiras | ok | ok | ok | ok | ok |
| links internos: texto puro | ok | ok | ok | ok | ok |

`kitchen-sink`: a frase `**texto em negrito**, *texto em itálico*, ***os dois ao mesmo tempo***, `código inline` e um [link para o repositório](…)` sai idêntica ao `source.md` nos 4 produtores. `images`: `` `.jpg` `` igual ao `source.md` nos 5. `hard-tables` e `two-columns`: **nenhuma** marcação nova (teste automático).

Terceiros: Word (2509.09931) `***Index Terms—***`, variáveis em itálico do autor, e-mails `mailto:` nus; ACM (2502.12447) títulos em linha `**Reasoning**`, títulos de livros e periódicos em itálico nas referências; ICASSP (2509.23299) `**Training data.**`, `**MeanFlowSE**`, melhores valores em negrito na Tabela 2, nenhuma letra de `CMMI10` em itálico; USGS: 6 URLs quebradas na linha voltaram inteiras.

## Achados

### 1. O estilo das fontes já chegava certo nos 5 produtores gerados
- **Observado:** `blocks --words` do kitchen-sink: `texto em negrito` [bold], `texto em itálico` [italic], `os dois…` [bold+italic], `código inline` [mono] em LaTeX, Typst, LibreOffice e Chrome. Faltava só a emissão.
- **Consequência:** a ênfase é decidida por palavra (as palavras já se partem na troca de fonte, `glued`), sem tocar na extração.

### 2. O peso do PDFium não serve nem como sinal relativo
- **Observado** (soma dos objetos de texto do corpus): Chrome `TimesNewRomanPS-ItalicMT` w610 e `-BoldItalicMT` w685, mas `-BoldMT` w415; `ArialMT` w225 × `TimesNewRomanPSMT` w305; LaTeX `LMMono10` w840; LibreOffice w400 para tudo; Typst `LibertinusSerif-Semibold` w716. Nos PDFs reais o peso é coerente (`NimbusRomNo9L-Medi` w700 × `-Regu` w425; `LinLibertineTB` w650 × `T` w395), mas os nomes já resolvem esses casos.
- **Consequência:** nenhuma regra de peso. "Peso relativo ao corpo" daria negrito ao itálico do Chrome. Negrito e itálico vêm do nome:
  - parte de estilo depois do último `-` ou `,`: `Medi…` (URW: negrito; `Medium` **não**, é outro peso em quase todas as famílias), termina em `it` ou contém `ital`/`obl` (Adobe `It`, `BoldIt`, URW `ReguItal`, `BoldObl`) → itálico;
  - Linux Libertine/Biolinum Type 1 (`LinLibertine`/`LinBiolinum` + `T` + código): `B` negrito, `I` itálico. `TBO` **não** é oblíquo: o descritor tem `/ItalicAngle 0` (o de `TI` tem −12), então `TBO` = negrito só.

### 3. Fontes matemáticas do TeX são marcadas itálicas pelo descritor
- **Observado:** 2509.23299: `CMMI10` (90 objetos), `CMMI7`, `CMSY10` [italic] (o de símbolos também).
- **Consequência:** `math_font` (nomes `cmmi`, `cmsy`, `cmex`, `msbm`, `lmmath`, `symbol`…) não gera ênfase: `*x*` em cada variável de equação custaria tokens e não é ênfase do autor. O itálico de uma letra escrito pelo autor em fonte de texto (rich-text `*x*`, Word `*F*`) continua.

### 4. Regras de emissão (`inline::render`)
Cada caractere do texto juntado (`join_rich`, mesmos caracteres de `join_lines`: desifenização e texto puro não mudam) leva `Attr {bold, italic, code, link}`; os espaços inseridos levam `None`.
1. **Espaços** recebem um atributo só se as palavras dos dois lados o têm: o espaço fica fora dos marcadores (`**word** next`) e um trecho que atravessa a quebra de linha sai **inteiro** (rich-text: itálico de 2 linhas, negrito de 2 linhas, em todos os produtores).
2. **Ênfase que cobre todas as letras do item** é o estilo do item, não ênfase: título em negrito, parágrafo inteiro em negrito (pseudo-título ou aviso), item de lista inteiro, citação em itálico. Tabelas: decidido **por linha** (cabeçalho em negrito sai limpo; `**importante**` numa linha comum fica). Nos títulos, código que cobre o título todo também sai.
3. Trecho de ênfase **sem letra nem dígito** (vírgula em negrito, travessão itálico) é descartado.
4. **CommonMark**: se o trecho não pode abrir ou fechar (começa com pontuação colado a uma letra: `a**(b)**`) ou se uma ênfase fecha exatamente onde outra abre sem espaço (`**a***b*`), a ênfase é descartada: texto puro em vez de `*` soltos.
5. Código: sem escape dentro; cerca mais longa que qualquer sequência de crases; dentro do código não há negrito/itálico.
6. Escape: o mesmo de `escape_text` (agora `escape_flags`, com o contexto do texto inteiro), mais `[`/`]` dentro do texto do link e `]`/`!` imediatamente antes de um link (`![…]` viraria imagem).

### 5. Links: um retângulo por linha em todos os produtores, casamento por ponto
- **Observado:** `dump` lista as anotações (`-- links`). Links de várias linhas são **uma anotação por linha** com a mesma URI (arXiv 23299, USGS, achado 023). Retângulos de 12,5–14,8 pt de altura para texto de 10–12 pt. Internos (citações `[12]`, chamadas de nota, seções) são GoTo/`/Dest`: 103 no ACM.
- **Regra:** um caractere está no link se o centro x da sua caixa e o ponto `LINK_MID` = 0,3 em acima da linha de base estão no retângulo (caixas soltas de 1,4 em não servem para área). Por caractere quando o texto da palavra casa com os chars (`word_char_indices`), senão pela caixa da palavra (sobrescritos reescritos). O ponto final depois de `repositório` fica fora do link em todos os produtores. Trechos com a mesma URI juntos por espaços viram **um** link.
- **Internos:** texto puro. `(p. N)` custaria tokens em cada citação e o texto já diz o alvo (`[12]`, `Fig. 3`, `¹`).
- **Segurança:** só `http://`, `https://`, `mailto:`, `ftp://` sem espaços e até 2048 bytes; `javascript:`/`file:` ficam texto puro. Destino com `md_destination` (`<…>` com parênteses).
- **URL nua:** se o texto do link (sem espaços, sem esquema, `www.`, `/` final e pontuação final) é a própria URI, sai o texto **sem os espaços** da quebra, sem colchetes (e sem crases, se mono). Se só difere por hífens, sai a URI da anotação: a desifenização tinha comido o hífen da URL (`streamflow-` / `information`, USGS). E-mails `mailto:` nus no Word (a vírgula dentro do retângulo é ignorada na comparação).

### 6. Título em linha em negrito cortava o parágrafo
- **Observado:** com `LinBiolinumTBO` e `Medi` lidos como negrito, a primeira linha de `Dewey’s Theory of Reflective Thinking In ‘How We Think’ / [17], Dewey…` (ACM) ficou com maioria de caracteres em negrito, e `group::joins` (que comparava o estilo **majoritário** da primeira linha com o da linha nova) partiu o parágrafo em dois.
- **Consequência:** `joins` compara agora "toda palavra com letra em negrito" (`all_bold`): uma linha de título é negrito do começo ao fim; a de um título em linha continua em redondo. Sem mudança nos 19 PDFs gerados.

## Mudanças de saída no corpus (diff antes × depois, todas explicadas)
- Gerados: só as linhas com ênfase/código/link do `source.md` (kitchen-sink 1 linha × 4, images `` `.jpg` `` × 5). Removendo os marcadores, o texto é idêntico.
- 2502.12447: 71 linhas com ênfase; texto idêntico sem marcadores.
- 2509.23299: ênfase; `ABSTRACT` (linha centrada em `Medi`) sai como parágrafo próprio em vez de colado ao resumo; `Baseline Systems.` sai separado de `SOTA SE models…` (ver falhas).
- 2509.09931: e-mails, `***Index Terms—***`, variáveis `*F*`, `*C*`, `*H*`, `*B*`.
- USGS: 6 URLs quebradas na linha agora inteiras (efeito das anotações; o defeito `usgs. gov` do achado 021).
- `tests/tables.rs`: Tabela 2 do ICASSP agora `**0.013**` (melhor valor em negrito no PDF).

## Falhas conhecidas
- LaTeX `rich-text`: a tabela sai como bloco de layout cercado, sem marcação (não há ênfase dentro de ` ``` `).
- `rich-text`, todos os produtores: a célula `cargo test` (mono) sai fora da tabela como bloco de código (a tabela exclui blocos mono; etapa de tabelas).
- `***um item inteiro em negrito e itálico***` e o parágrafo inteiro em negrito do `rich-text` saem sem marcação: decisão (regra 2), não acidente.
- 2509.23299 `Baseline Systems. We compare MeanFlowSE with`: a linha justificada já era partida em 3 blocos antes (defeito de linhas); agora o título em linha também se separa do resto.
- LibreOffice `rich-text` nota 7: `*itálico* .` (o ponto vira palavra separada já na extração; existia antes como `itálico .`).
- Chamada de nota dentro de um span de código ou de um link sai dentro dele (`[^1]` literal no código); não observado.

## Não verificado
- Fontes cujo nome não diz o estilo (`F1`, `T3`): sem negrito/itálico, como antes.
- `Medium` como negrito, `Demi`, `Book`, `Heavy` em famílias fora do corpus.
- Uma anotação com vários retângulos (`/QuadPoints`): o pdfium-render 0.9.6 não expõe os quads do `PdfLink`; só o `/Rect` é usado. No corpus, todos os produtores usam uma anotação por linha.
- Links sobre imagens ou figuras (texto de figura não passa pelo `inline`).
