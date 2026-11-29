# Achado 003: duas colunas, hifenização e ligaduras

- **Data:** 2026-11-29
- **Fonte:** `tests/corpus/generated/two-columns/source.md` (A5, duas colunas, português com palavras longas, compostas e ligaduras; opções por produtor no mesmo diretório)
- **PDFs:** `tests/corpus/generated/two-columns/out/` (`scripts/gen-corpus.sh`): `pandoc-lualatex`, `pandoc-typst`, `libreoffice`, `libreoffice-tagged`, `chrome`
- **Ferramentas:** `pdfsift dump` (PDFium chromium/8179 via pdfium-render 0.9.6). Para o nível de caractere, que o `dump` ainda não mostra, um script descartável em Python (ctypes) chamou a API C do mesmo `pdfium.dll` (`FPDFText_GetUnicode`, `FPDFText_IsHyphen`, `FPDFText_IsGenerated`, `FPDFText_GetCharOrigin`, `FPDFText_GetCharBox`). Os mapas ToUnicode e os content streams foram lidos descomprimindo os streams com `zlib`. O `pdftotext` (Poppler) serviu de comparação.
- **Produtores:** pandoc 3.14; LuaHBTeX 1.24.0 (MiKTeX 25.12); Typst 0.15.1; LibreOffice 7.2; Chrome 158 (Skia/PDF m158).

## Resumo dos produtores

| | LaTeX | Typst | LibreOffice | LibreOffice tagged | Chrome |
|---|---|---|---|---|---|
| Como as colunas foram feitas | `classoption: twocolumn` | `columns: 2` do template do pandoc | estilo de página com 2 colunas no `reference.odt` | igual | CSS `columns: 2` |
| Páginas (A5, 420×595 pt) | 3 | 3 | 5 (a 5ª tem 1 linha) | 5 | 3 |
| Área de largura total no topo | título + autor (o resumo fica na coluna 1) | título + autor + resumo | **nenhuma** (título 28pt quebrado em 4 linhas na coluna 1) | igual | título + autor + resumo |
| Fonte do corpo | Latin Modern 10pt | Libertinus Serif 10pt | Carlito 12pt, **não embutida** | igual | Carlito 10pt, embutida |
| Hifenização automática | **sim** | **sim** | **sim** | sim | **não** (sem dicionário no Chrome headless) |
| Hífens de fim de linha (total / de composição / do texto) | 64 / 58 / 6 | 47 / 44 / 3 | 106 / 99 / 7 | igual | 5 / 1 / 4 |
| Glifo do hífen de composição → ToUnicode | `0x40` → U+002D | `0x27` → **U+00AD** | → U+002D | → U+002D, mais `Span` com **ActualText U+00AD** na árvore | → U+002D |
| Onde fica o hífen de composição | no mesmo objeto da linha | objeto próprio, MCID próprio | **objeto próprio** | objeto próprio | um objeto por glifo |
| Quebra num hífen do texto | sem marca | **repete o hífen no início da linha seguinte** | sem marca, hífen no mesmo objeto da linha | igual | sem marca |
| Ligaduras | ff fi fl ffi ffl | fi fl ff ffi ffl ft | fi fl ff ffi ffl ft **ti tí fí** | igual | iguais às do LibreOffice |
| Codificação da ligadura | ToUnicode 1→n (`fi`) | ToUnicode 1→n | ToUnicode 1→n | igual | fi/fl/ff/ffi/ffl: ToUnicode → **U+FB00–U+FB04** mais ActualText `(fi)`; ft/ti/tí/fí: ToUnicode 1→n |
| Ordem do content stream | coluna 1 inteira, depois coluna 2 | igual | igual | igual | igual |
| Tagged | não | sim | não | **sim** | sim |

## Achados

### 1. O PDFium troca o hífen de fim de linha por U+0002, e faz isso sozinho
- Em **todos** os produtores, o `-` que termina uma linha e vem depois de uma letra sai do PDFium como **U+0002** (o `dump` mostra `"hife\u{2}"`), e `FPDFText_IsHyphen()` retorna verdadeiro para ele. Isso vale tanto para `FPDFText_GetUnicode` quanto para o texto do objeto (`FPDFTextObj_GetText`).
- A marca é **do PDFium, não do produtor**: o LaTeX, o LibreOffice e o Chrome gravam um hífen comum (ToUnicode → U+002D), e o Typst grava U+00AD. Tudo vira U+0002.
- O PDFium **não** marca um hífen precedido de dígito: `"ISO-8859-"` no fim de uma linha do LaTeX ficou com `-` comum.
- O PDFium marca **todo** hífen de fim de linha precedido de letra, inclusive os que pertencem ao texto: `segunda\u{2}` + `feira`, `ex\u{2}` + `presidente`, `contra\u{2}` + `ataque` (LaTeX), `arco\u{2}` + `íris`, `micro\u{2}` + `ondas` (Chrome), `beija\u{2}` + `flor`, `disse\u{2}` + `lhe` (LibreOffice).
- **Consequência:** U+0002 é um sinal útil ("aqui há um hífen no fim da linha"), mas **não** quer dizer "hífen de composição". Apagar todo U+0002 erraria 6 de 64 casos no LaTeX, 3 de 47 no Typst, 7 de 106 no LibreOffice e 4 de 5 no Chrome. O pipeline também precisa tratar U+0002 como caractere especial: ele nunca deve aparecer no Markdown.

### 2. Cada produtor guarda (ou não) a diferença entre hífen de composição e hífen do texto
Separando observação de interpretação:
- **LaTeX:** nenhuma diferença. O mesmo glifo (`0x40` → U+002D), no mesmo objeto de texto da linha, para os dois casos. Só o léxico pode decidir.
- **Typst:** a diferença está no PDF, mas o PDFium a apaga.
  - O glifo do hífen é sempre o mesmo, e o ToUnicode o mapeia para **U+00AD** (hífen condicional). Isso acontece mesmo sem nenhum U+00AD na fonte (testado removendo os do `source.md`).
  - Os hífens do texto vêm envoltos em `/Span<</ActualText(-)>>BDC … EMC`. Os de composição não têm ActualText, então o texto "correto" deles é U+00AD.
  - Cada hífen é um objeto de texto próprio. O de composição tem um MCID próprio (ex.: linha `mcid=10`, hífen `mcid=11`); o hífen do texto fica no MCID da linha.
  - Quando a quebra cai num hífen do texto, o Typst **repete o hífen no começo da linha seguinte** (a convenção tipográfica portuguesa): o Poppler mostra `des-en-vol-` / `-vi-men-to`. O PDFium **descarta** esse hífen inicial: o objeto existe (`T x=216.9 w=2.6 h=0.6`, mesmo tamanho de um hífen), mas com texto `""`, e ele some do texto da página (`vol\u{2}vi-men-to`).
- **LibreOffice:** o hífen de composição é um **objeto de texto separado** (`T x=163.1 w=2.8 h=0.9 "\u{2}"`, no resumo), e o hífen do texto fica **no fim do objeto da linha** (`"…couve-flor e beija\u{2}"`). A separação bateu 106/106 com o gabarito neste documento. É um sinal específico deste produtor, não uma regra do formato.
- **LibreOffice tagged:** cada hífen de composição é um `Span` na árvore de estrutura com **`ActualText` U+00AD** (99 spans no documento). É o sinal mais limpo de todos e não depende da granularidade dos objetos.
- **Chrome:** sem hifenização automática, todo hífen de fim de linha é do texto, menos um: a quebra num U+00AD escrito pelo autor (`hipertextografia-` / `mente`). Nesse caso, o Chrome desenha o hífen visível num `BT` separado (glifo → U+002D, sem marca), logo depois de um glifo invisível envolto em ActualText U+00AD.
- **Consequência:** a ordem de confiança é tags (ActualText U+00AD) > repetição do hífen na linha seguinte > granularidade específica do produtor > léxico. O PDFium perde dois dos sinais (o U+00AD do Typst e o hífen repetido). Recuperá-los exige ler o código de caractere bruto do objeto de texto ou o ActualText do marked content (ver próximos passos).

### 3. U+00AD escrito pelo autor
- A fonte tem `hiper­texto­grafia­mente` com três U+00AD.
- **LaTeX** usa os U+00AD como pontos de quebra (quebrou em `hipertextografia-` / `mente`) e não os deixa no texto.
- **Typst** deixa os U+00AD não usados **no texto extraído**: o PDFium devolve `"r\u{ad}"`, `"o\u{ad}"`, `"a\u{ad}"` (3 caracteres U+00AD na página 2).
- **LibreOffice** remove os U+00AD do texto.
- **Chrome** desenha cada um como um glifo invisível (o espaço do subset) dentro de `/Span<</ActualText <FEFF00AD>>>`. O PDFium os descarta.
- **Consequência:** remover todo U+00AD que não esteja no fim de uma linha. No fim de uma linha, U+00AD é a prova de um hífen de composição.

### 4. Ligaduras: o PDFium já devolve as letras, mas a geometria muda
- Com Latin Modern (LaTeX) e Libertinus (Typst), as ligaduras são glifos únicos com **ToUnicode de 1 para n** (`<007D> → "fi"`, `<007B> → "ffi"`). O PDFium expande cada ligadura em vários caracteres com **a mesma origem**. No LaTeX, o `f` e o `i` de `fi` têm **a mesma caixa** (`l=326.70 r=331.78` para os dois).
- O Chrome codifica fi/fl/ff/ffi/ffl de outro jeito: o ToUnicode aponta para as **formas de apresentação U+FB01 etc.**, e cada ligadura vem num `/Span<</ActualText (fi)>>`. O PDFium aplica o ActualText (devolve `f` + `i`) e **divide a caixa** do glifo entre os caracteres (`f` 324.18–326.47, `i` 326.47–328.76), com a mesma origem. Um extrator que ignore o ActualText receberia U+FB01.
- A Carlito tem ligaduras que não existem no Unicode: **`ti`, `tí`, `ft`, `fí`**. Em português, `ti` é frequentíssimo (`tipográfica`, `continuação`). Nesses casos, o LibreOffice e o Chrome usam ToUnicode de 1 para n.
- Nenhuma ligadura saiu como U+FB0x, e não houve erro de mapeamento (`FPDFText_HasUnicodeMapError` = 0 em todos os PDFs).
- Com a fonte padrão (Times New Roman), o Chrome e o LibreOffice **não usaram ligadura nenhuma** (gerações preliminares). Por isso este documento força a Carlito nesses dois produtores.
- **Consequência:** (a) normalizar U+FB00–U+FB06 para as letras, porque outros PDFs ou outros caminhos de extração podem trazê-las; (b) a geometria por caractere não pode supor caixas disjuntas e crescentes, já que duas letras podem ter a mesma caixa ou a mesma origem; (c) o espaçamento entre caracteres de uma mesma ligadura é zero ou negativo, e isso não é fronteira de palavra.

### 5. Ordem de leitura em duas colunas
- Nos 5 PDFs, o content stream traz **a coluna 1 inteira e depois a coluna 2**, página por página. O cabeçalho corrente do LaTeX vem antes das colunas, e os números de página e o cabeçalho e rodapé do Chrome vêm depois. Como no achado 001, a ordem do stream coincidiu com a ordem de leitura. Ordenar por `y` misturaria as colunas linha a linha.
- **Medianiz** (espaço entre colunas, medido pelas caixas): LaTeX ≈ 10.5pt; Typst ≈ 12.2pt; LibreOffice ≈ 14.8pt; Chrome ≈ 14.2pt (`column-gap: 0.5cm`).
- **Espaço entre palavras numa linha justificada:** o p99 fica entre 5.7 e 13.3pt, mas o máximo chega a 20.2pt (LaTeX), 26.2pt (LibreOffice) e ~31pt (Chrome, que justifica sem hifenizar). O Typst chegou a 13.3pt.
- **Consequência:** **o maior espaço entre palavras é maior que a medianiz.** Um limiar fixo ("lacuna > X pt é coluna") falha. A coluna precisa ser detectada como uma **faixa branca vertical contínua ao longo de muitas linhas**, com as bordas esquerdas alinhadas (x0 da coluna 2 entre 214.7 e 222.8 no LaTeX), e não como uma lacuna numa única linha.
- **Parágrafos que cruzam coluna e página:** LaTeX `"…no espaço que"` (fim da coluna 1) → `"sobra no fim…"` (topo da coluna 2) e `"…que só aparece"` (página 1) → `"quando a palavra…"` (página 2). LibreOffice: a palavra **`mis-`/`tura` é hifenizada através da fronteira entre colunas**, e `ti-`/`pográfica`, **através da fronteira entre páginas**, com o número da página no meio. Typst: `ca-`/`ractere` entre as páginas 1 e 2.
- Nos PDFs tagged (Typst, LibreOffice tagged), o mesmo `P` reúne MCIDs das duas páginas (`P mcid=69,70,71,72,0,1,…,11`). **As tags resolvem a continuação do parágrafo diretamente.**
- **Consequência:** a desifenização tem que rodar **depois** da ordem de leitura e da remoção de cabeçalhos e rodapés, sobre a sequência de linhas do bloco, e não sobre linhas vizinhas na página.

### 6. Outros
- O título do resumo no LaTeX (`Resumo`, LMRoman12-Bold 14.3pt) tem o **mesmo tamanho e peso de um H1**. Ele não está no outline, que é a pista para não tratá-lo como seção.
- O LibreOffice 7.2 **não incorpora a Carlito** (o nome sai sem o prefixo de subset). Também não incorporava a Times New Roman no achado 001.
- Os padrões de hifenização variam e às vezes erram: LibreOffice `parág-rafo` (o correto é pa-rá-gra-fo) e `internaci-onalização`; LaTeX `adici-onal`. Para juntar as partes isso não importa, mas um validador "a quebra caiu numa fronteira silábica?" não seria confiável.
- Numa geração preliminar (LibreOffice com Times New Roman), a linha terminou em `guarda-` seguido de espaço (`"escrevendo guarda- no fim"`). O PDFium marcou o hífen como U+0002 e o espaço sumiu, então uma junção ingênua daria `guardano`. É o mesmo caso dos prefixos suspensos, comuns em português (`pré- e pós-operatório`).
- Opções de exportação do LibreOffice 7.2: o `--convert-to 'pdf:writer_pdf_Export:{"UseTaggedPDF":…}'` é aceito sem erro, mas **ignorado** (o PDF saiu idêntico, sem `StructTreeRoot`). Um perfil descartável com `registrymodifications.xcu` (`/org.openoffice.Office.Common/Filter/PDF/Export/UseTaggedPDF = true`, passado com `-env:UserInstallation=`) funciona. O `gen-corpus.sh` usa esse perfil.

## Regra de desifenização proposta

A regra se aplica a cada par de linhas consecutivas **na ordem de leitura do mesmo bloco** (inclusive através de coluna e página, depois de remover cabeçalhos e rodapés) em que a linha A termina em hífen (U+0002 do PDFium, U+002D, U+2010 ou U+00AD) precedido de letra. Sejam `a` o fragmento final de A e `b` o fragmento inicial de B.

1. **Evidência estrutural, nesta ordem:**
   1. Tag `Span` com ActualText U+00AD cobrindo o hífen, ou código bruto que mapeia para U+00AD sem ActualText (Typst): **juntar** (`ab`).
   2. B começa com um hífen (repetição tipográfica do português): **manter um hífen** (`a-b`) e descartar o repetido.
   3. ActualText `-` no hífen: **manter**.
2. `b` começa com dígito, ou `a` termina e `b` começa com maiúscula (`NBR-` / `6023`): **manter**. (A regra mais ampla, "`b` começa com maiúscula", erra `La-` / `TeX`.)
3. **Evidência no próprio documento** (sem diferenciar maiúsculas de minúsculas, fora de pontos de quebra): se `ab` aparece em outro lugar, **juntar**. Se só `a-b` aparece, **manter**.
4. **Pistas ortográficas do português**, só quando o idioma do documento é `pt`:
   - `a` termina na mesma vogal com que `b` começa (`micro-`/`ondas`, `anti-`/`inflamatório`, `contra-`/`ataque`): **manter**;
   - `b` começa com `h`: **manter**, porque o `h` só aparece no meio de palavra nos dígrafos ch/lh/nh, que nunca se dividem;
   - `b` ∈ {lo, la, los, las} e `a` termina em vogal acentuada (`fazê-`/`lo`): **manter**.
5. Caso contrário: **juntar** (`ab`).

**Avaliação neste documento**, só com as regras 2 a 5 (léxicas), comparada a "sempre juntar":

| | hífens | erros "sempre juntar" | erros da regra (2–5) | com a evidência estrutural |
|---|---|---|---|---|
| LaTeX | 64 | 6 | 5 | 5 (não há sinal estrutural) |
| Typst | 46 | 3 | 3 | **0** (regra 1.ii) |
| LibreOffice | 105 | 7 | 6 | **0** (regra 1.i na versão tagged, ou objeto separado) |
| Chrome | 5 | 4 | 2 | 2 |

- A regra 3 decidiu 21 a 36 casos em cada um dos três PDFs hifenizados, sem nenhum erro. A tabela exclui as duas quebras entre páginas (Typst `ca-`/`ractere`, LibreOffice `ti-`/`pográfica`), porque o script de avaliação via o número da página no meio delas.
- Os erros restantes: `des-`/`en`, `da-`/`de`, `pas-`/`sa`, `li-`/`da` (os exemplos de divisão silábica do próprio texto, um caso artificial), mais `segunda-`/`feira`, `ex-`/`presidente`, `arco-`/`íris`, `beija-`/`flor`, `disse-`/`lhe` e `pós-`/`graduação`. Todos exigiriam um vocabulário (lista de compostos ou de palavras).
- **Testada e rejeitada:** "manter quando o fragmento já contém hífen". Ela acerta `des-en-vol-` / `vi`, mas erra `se-` / `gunda-feira` e `mi-` / `cro-ondas` (LibreOffice) e `pós-gradu-` / `ação` (Typst), porque o compositor hifeniza dentro de palavras compostas.
- **Prefixos (`ex-`, `pré-`, `pós-`, `sem-`)** não entram como regra: `ex-`/`tensão`, `pré-`/`dio` e `sem-`/`pre` são quebras de composição comuns.

## Bugs e limitações da ferramenta encontrados
- PDFium: o hífen repetido no início da linha (Typst) vira um objeto com texto `""` e some do texto da página. O U+00AD de fim de linha do Typst e o ActualText `-` de fim de linha também são achatados em U+0002. Falta verificar se o pdfium-render expõe os códigos de caractere brutos do objeto (o que permitiria recuperar esses sinais).
- PDFium: `FPDFText_IsHyphen` não distingue hífen de composição de hífen do texto. É uma heurística posicional (fim de linha + letra antes).
- O `pdfsift dump` não mostra o nível de caractere (precisei de ctypes) nem o ActualText do marked content (só o da árvore de estrutura).

## Próximos passos sugeridos
1. Adicionar ao `dump` uma vista por caractere (`--chars`) com `is_hyphen`, U+0002/U+00AD, origem e caixa, e o ActualText do marked content.
2. Investigar no pdfium-render (`PdfPageTextObject`, `PdfPageTextChar`) se dá para obter o código bruto e o ActualText por caractere, para recuperar os sinais do Typst.
3. Implementar a desifenização como função pura sobre as linhas já ordenadas, com testes de unidade com os casos deste achado. Medir de novo em PDFs reais (arXiv em duas colunas) antes de fixar a regra.
4. Detectar colunas pela faixa branca vertical contínua, não por limiar de lacuna. Os números do achado 5 dão os casos de teste.
5. Avaliar um vocabulário opcional e pequeno (ex.: segundos elementos de compostos frequentes, como `feira`, `chuva`, `flor`), ponderando o custo para o princípio de configuração zero.
