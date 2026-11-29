# Achado 007: ActualText, Alt e E no marked content

- **Data:** 2026-11-29
- **PDFs:** todos os de `tests/corpus/generated/*/out/`: `kitchen-sink` (chrome, libreoffice, pandoc-lualatex, pandoc-typst) e `two-columns` (os mesmos mais libreoffice-tagged). Produtores como no achado 003.
- **Ferramentas:** `pdfsift dump --marks [--chars]` (novo neste achado; PDFium chromium/8179 via pdfium-render 0.9.6). Para conferir os bytes crus, um script descartável em Python descomprimiu os streams com `zlib` e procurou `/ActualText`, `/Alt` e `/E`.
- **Pergunta:** quem usa ActualText (e Alt/E), sobre o quê, em marca de conteúdo (`BDC`) ou em elemento de estrutura, e o que o PDFium faz com isso no texto que devolve. O objetivo é saber quais sinais a desifenização (achado 003) pode usar.

## O que o `dump` mostra agora

- `--marks` acrescenta a cada objeto `marks=[Nome(chave=valor …) > …]`, da marca mais externa para a mais interna, e no fim da página um resumo `-- marked-content text params` com a contagem de cada valor de ActualText/Alt/E.
- Com `--chars --marks`, cada caractere ganha `obj=N` (o objeto de onde o PDFium o tirou, `N.M` dentro de form XObject, `-` quando não há objeto) e o ActualText/Alt/E da marca mais interna desse objeto que o tenha.
- A árvore de estrutura passa a mostrar `e=` (expansão `/E`) quando existe. Nenhum PDF do corpus tem `/E`.
- Sem `--marks`, a saída é idêntica à anterior (conferido com `cmp` nos 9 PDFs).

## Resumo por produtor

Contagens em objetos de texto (cada `BDC` com ActualText cobre exatamente um objeto em todo o corpus: Chrome 64 marcas = 64 objetos, Typst 55 = 55, LibreOffice 1 = 1).

| | LaTeX | Typst | LibreOffice | LibreOffice tagged | Chrome |
|---|---|---|---|---|---|
| ActualText em `BDC` (two-columns) | 0 | 52 × `(-)`, 3 × `<FEFF 00xx 00AD>` (letra + U+00AD) | 1 × `<FEFF00A0>` | 1 × `<FEFF00A0>` | 33 `fi`, 10 `fl`, 6 `ff`, 6 `ffi`, 5 `ffl`, 3 × `<FEFF00AD>`, 1 × `<FEFF00A0>` |
| ActualText em elemento de estrutura | 0 | 0 | (não tagged) | **102** `Span` com `<FEFF00AD>` (99 com conteúdo, 3 vazios) | 0 |
| ActualText em `BDC` (kitchen-sink) | 0 | 0 | 0 | — | 1 × `<FEFF21A9FE0E>` (`↩︎`) |
| Alt | 0 | `Span(Alt=… MCID=79)` na imagem, mais o `Alt` do `Figure` | 0 | — | só o `Alt` do `Figure` na árvore |
| E (expansão) | 0 | 0 | 0 | 0 | 0 |
| Hífens de fim de linha com sinal recuperável | 0 / 64 | **47 / 47** | 99 / 106 (objeto separado, sem marca) | **106 / 106** (99 por tag, 7 por ausência) | 1 / 5 (o único hífen de composição) |

## Achados

### 1. O PDFium decodifica mal as strings das marcas de conteúdo
- `FPDFPageObjMark_GetParamStringValue` devolve os bytes crus da string interpretados como **UTF-8**, e não como texto PDF (UTF-16BE com BOM ou PDFDocEncoding). Os bytes inválidos em UTF-8 somem:
  - `<FEFF00AD>` (Chrome) → bytes `FE FF 00 AD` → `"\0"` (o `FE`, o `FF` e o `AD` foram descartados);
  - `<FEFF006100AD>` (Typst) → `"\0a"`;
  - `<FEFF21A9FE0E>` (Chrome) → `"!\u{e}"` (sobraram `21` e `0E`);
  - o `Alt` do Typst `<FEFF0047007200E1…>` → `"\0G\0r\0\0f…"` (o `á`, `E1`, sumiu).
- Strings literais ASCII (`(fi)`, `(-)`) passam intactas, por isso o bug só aparece fora do ASCII, justamente nos casos interessantes (U+00AD, U+00A0).
- **Contorno:** `FPDFPageObjMark_GetParamBlobValue` devolve os bytes crus de strings, e o `tags.rs` os decodifica como texto PDF (`decode_text_string`: BOM `FE FF` → UTF-16BE, BOM `EF BB BF` → UTF-8, senão PDFDocEncoding). Com isso, as 64 + 55 + 1 marcas batem com os bytes do arquivo.
- O `FPDF_StructElement_GetActualText` (árvore de estrutura) decodifica certo: os 99 `Span` do LibreOffice saem como `"\u{ad}"`.
- **Nomes não são legíveis:** para valores do tipo nome (`/Type /Pagination`, `/Subtype /Header`), tanto a chamada de string quanto a de blob falham. O `dump` mostra `<name>`. Os valores reais vieram do stream cru (achado 6).
- **Consequência:** nunca usar `GetParamStringValue` para texto; usar o blob e decodificar. Revisar quando o PDFium for atualizado.

### 2. O texto do PDFium já aplica o ActualText das marcas, mas nem sempre
Comparando cada objeto com ActualText com os caracteres que o PDFium ligou a ele (`FPDFText_GetTextObject`):

| ActualText (produtor) | objetos | caracteres que o PDFium devolveu |
|---|---|---|
| `fi` `fl` `ff` `ffi` `ffl` (Chrome) | 60 | as letras: 131 caracteres = 33·2 + 10·2 + 6·2 + 6·3 + 5·3. O glifo é U+FB0x no ToUnicode (achado 003), mas nenhum U+FB0x chega ao texto |
| `-` no meio da linha (Typst) | 46 | `-` (o ToUnicode do glifo é U+00AD; o ActualText venceu) |
| `-` no fim da linha (Typst) | 3 | **U+0002** com `is_hyphen` (a heurística de hífen do PDFium vence o ActualText) |
| `-` no início da linha seguinte (Typst) | 3 | **nenhum**: o objeto tem texto `""` |
| `r­`, `o­`, `a­` (letra + U+00AD, Typst) | 3 | a letra e **U+00AD** (2 caracteres cada) |
| `↩︎` (Chrome, kitchen-sink) | 1 | `↩` e U+FE0E |
| U+00AD sozinho, glifo invisível (Chrome) | 3 | **nenhum** |
| U+00A0 sozinho, glifo invisível (Chrome, LibreOffice, LibreOffice tagged) | 3 | **nenhum**; o espaço que aparece ali é um caractere gerado (`G`, `obj=-`), que o PDFium criaria de qualquer forma pela lacuna (2.72pt = 0.23 em no LibreOffice) |

- **Consequência:** o texto do PDFium **não** deve receber o ActualText de novo (as ligaduras ficariam duplicadas). As marcas servem como **sinal** nos casos que o PDFium apaga: U+00AD isolado, o hífen repetido do Typst e o ActualText `-` de fim de linha.
- **Não verificado:** por que o PDFium descarta o U+00AD/U+00A0 isolados e o hífen repetido. A hipótese é a lógica de marked content do `CPDF_TextPage` (que testa se a fonte codifica algum caractere do ActualText e se ele é "imprimível"), mas não li o código-fonte do PDFium.

### 3. Typst: o ActualText separa os dois tipos de hífen em 47 de 47 casos
- Os 47 hífens de fim de linha (U+0002) são todos objetos próprios:
  - 44 com marcas `Span(MCID=N)` apenas: **hífens de composição** (o achado 003 contou 44);
  - 3 com `Span(MCID=N) > Span(ActualText="-")`: **hífens do texto** (o achado 003 contou 3).
- Cada hífen do texto quebrado tem um par na linha seguinte: um objeto com o mesmo tamanho (`w=2.6 h=0.6`), `ActualText="-"` e texto `""`. Exemplo da página 1 (o exemplo de divisão silábica `pas-sa-gem`):
  ```
  96 T x=367.5 y=413.4 w=8.0 h=4.5 … marks=[Span(MCID=60)]                        "sa"
  97 T x=375.9 y=415.0 w=2.6 h=0.6 … marks=[Span(MCID=60) > Span(ActualText="-")] "\u{2}"
  98 T x=216.9 y=428.0 w=2.6 h=0.6 … marks=[Span(MCID=61) > Span(ActualText="-")] ""
  99 T x=220.2 y=423.8 …               marks=[Span(MCID=62)]                        "gem, enquanto…"
  ```
  No nível de caractere, `1826 '\u{2}' [obj=97,ActualText="-",hyphen]` é seguido direto por `'g'` do objeto 99: o hífen repetido não existe no texto.
- Os U+00AD escritos pelo autor e não usados (`hiper­texto­grafia­mente`) vêm do **ActualText**, não do ToUnicode: o Typst envolve a letra anterior em `/Span<</ActualText<FEFF007200AD>>>BDC`. Isso corrige o mecanismo descrito no achado 003 (achado 3), sem mudar a consequência.
- **Consequência:** no Typst, a regra 1.iii do achado 003 ("ActualText `-` no hífen: manter") decide os 3 hífens do texto sozinha, e a ausência dela, num documento que marca hífens com ActualText `-`, indica os 44 de composição. O hífen repetido (regra 1.ii) é redundante com a 1.iii neste produtor, mas continua útil como confirmação, e só é visível no nível de **objeto** (o caractere some).

### 4. LibreOffice tagged: o ActualText está na árvore, não na marca
- A marca do hífen é só `Span(MCID=N)` (99 objetos com texto `"\u{2}"`). O ActualText U+00AD fica no **elemento de estrutura** `Span` ligado a esse MCID (`Span mcid=49 actual="\u{ad}"`). O PDFium não o aplica ao texto: o caractere continua U+0002.
- Os outros 7 hífens de fim de linha (os do texto) ficam no fim do objeto da linha, com marcas `Text body(MCID=N)` ou `First paragraph(MCID=N)` e sem `Span`. Total: 99 + 7 = 106, como no achado 003.
- O arquivo tem **102** `Span` com `ActualText <FEFF00AD>`, e não 99. Os 3 a mais não têm `/K` (nenhum conteúdo) e estão na página 2 (`/Pg 36 0 R`), a página de `hiper­texto­grafia­mente`, que o LibreOffice divide em 4 objetos com MCIDs próprios (44 a 47) nos pontos dos U+00AD. **Inferência, não verificada:** são os três U+00AD do autor, que não quebraram a linha e não desenham nada. O PDFium não os mostra na árvore da página.
- Uma marca `Span(ActualText="\u{a0}")` envolve um objeto vazio (`x=109.7 w=0`) entre `"gancho do f. "` e `"Palavras como fi"`; a mesma marca aparece no LibreOffice **sem** tags. É a única marca de conteúdo do PDF não tagged.
- **Consequência:** para usar o sinal do LibreOffice é preciso o mapa MCID → elemento de estrutura → ActualText (a árvore já é lida em `tags.rs`). Confirma o achado 003, com a precisão de que o sinal está no elemento, não no `BDC`.

### 5. Chrome: ligaduras e hífen condicional
- As 60 ligaduras fi/fl/ff/ffi/ffl estão em `NonStruct(MCID=N) > Span(ActualText="fi")`, uma por objeto. Confirma o achado 003.
- Os 3 U+00AD do autor estão em objetos vazios (`w=0.0 h=0.0`) com `Span(ActualText="\u{ad}")`. Só o terceiro quebrou a linha, e ele vem **imediatamente antes** do objeto do hífen visível:
  ```
  339 T x=195.5 … marks=[NonStruct(MCID=0)]                             "a"
  340 T x=199.8 w=0.0 h=0.0 … marks=[NonStruct(MCID=0) > Span(ActualText="\u{ad}")]  ""
  341 T x=200.2 w=2.3 h=0.8 … marks=[NonStruct(MCID=0)]                  "\u{2}"
  342 T x= 43.5 …                                                         "m"
  ```
  Os outros 4 hífens de fim de linha (todos do texto) não têm nada antes. O sinal separa 5 de 5.
- **Consequência:** no Chrome, "objeto com ActualText U+00AD logo antes do objeto do hífen de fim de linha" indica hífen condicional. O sinal só existe no nível de objeto, porque o PDFium descarta o U+00AD.

### 6. Outras marcas úteis (fora da hifenização)
- **Artefatos de paginação:** o Chrome marca cabeçalho e rodapé com `/Artifact <</Type /Pagination /Subtype /Header>>` e `/Subtype /Footer` (3 de cada no kitchen-sink, 354 objetos, porque o Chrome faz um objeto por glifo), e o Typst marca o rodapé com `/Artifact <</Attached [/Bottom] /Subtype /Footer /Type /Pagination>>`. O LibreOffice tagged usa `/Artifact BMC` sem parâmetros (10 objetos). É um sinal direto para o estágio 5 (cabeçalhos e rodapés), hoje só legível pelo stream cru, porque o PDFium não devolve valores do tipo nome (achado 1).
- **Alt da imagem:** o Typst põe o `Alt` também na marca do objeto de imagem (`I … marks=[Span(Alt="Gráfico de barras de exemplo" MCID=79)]`), além do elemento `Figure`. O Chrome só no `Figure`.
- **Lang:** o Typst marca trechos com `Span(Lang="pt-BR" MCID=N)` (5 no kitchen-sink).
- **Nomes de marca do LibreOffice tagged** são os nomes dos estilos de parágrafo (`Text body`, `First paragraph`, `Abstract`, `Author`, `Title`, `H1`). Eles batem com os tipos da árvore só via role map; não usar o nome da marca como tipo de estrutura.

## Regra de extração proposta

1. **Texto:** usar o texto do PDFium como está, **sem** reaplicar ActualText de marcas. O PDFium já aplica nos casos com letras (ligaduras, `-` no meio da linha, letra + U+00AD), e reaplicar duplicaria.
2. **Normalização depois disso:** NFKC de U+FB00–U+FB06 (para PDFs em que o ActualText falte), remover U+00AD fora do fim da linha (achado 003), U+0002 nunca chega ao Markdown.
3. **Sinais de hifenização por objeto**, guardados no `Char` (ou no `Word`) durante a extração (`layout/extract.rs`), para a desifenização usar depois da ordem de leitura:
   - `hyphen_actual: Option<String>`: ActualText da marca mais interna do objeto do U+0002. `Some("-")` → **hífen do texto, manter** (Typst, 3/3).
   - `soft_before: bool`: o objeto imediatamente anterior no content stream é vazio e tem ActualText U+00AD → **juntar** (Chrome, 1/1).
   - ActualText U+00AD do **elemento de estrutura** ligado ao MCID do objeto do hífen → **juntar** (LibreOffice tagged, 99/99). Precisa do mapa MCID → elemento, por página.
   - Documento que tem algum ActualText `-` em hífen: um U+0002 sem ele é **de composição, juntar** (Typst, 44/44). É uma regra inferida de um produtor; registrar como tal e manter atrás da evidência do próprio documento.
   - Objeto vazio com ActualText `-` no início de uma linha cuja anterior termina em U+0002 → hífen repetido, **manter** (Typst, 3/3; redundante com o primeiro item).
4. **Armadilhas:**
   - Ler strings de marca com o blob e decodificar como texto PDF (achado 1). Um ActualText vazio (`""`) é válido e significa "este conteúdo não tem texto"; não confundir com a falha de leitura. Nenhum ActualText vazio real apareceu no corpus: os `""` da primeira versão do `dump` eram o bug.
   - Pela norma, o ActualText substitui **toda** a sequência marcada, que pode cobrir vários objetos, ou objetos dentro de form XObjects. No corpus cada marca cobre um objeto, mas o pipeline deve aplicar o sinal uma vez por sequência, não por objeto.
   - Os caracteres gerados pelo PDFium (espaços, `\r\n`) não têm objeto (`obj=-`). Quem procura o "objeto anterior" deve andar pela lista de objetos, não pela de caracteres.
   - O índice dos caracteres do texto "cru" (`FPDFText_LoadPage` no segundo handle) bate com o do `PdfPageText` nos 9 PDFs (o `dump` avisa se a contagem diferir). Isso depende de os dois handles verem o mesmo arquivo com as mesmas opções.

## Bugs e limitações encontrados
- PDFium (chromium/8179): `FPDFPageObjMark_GetParamStringValue` decodifica texto PDF como UTF-8 (achado 1). Contornado com `GetParamBlobValue`.
- PDFium: valores do tipo nome em marcas não são legíveis nem pela chamada de string nem pela de blob.
- PDFium: o texto da página perde o U+00AD isolado, o U+00A0 isolado e o hífen repetido do Typst, todos dentro de ActualText.
- PDFium: os 3 `Span` sem `/K` do LibreOffice tagged não aparecem em `FPDF_StructTree_GetForPage`.

## Próximos passos sugeridos
1. Na extração (`layout/extract.rs`), guardar por caractere o índice do objeto e as marcas relevantes (ActualText, MCID), e por página o mapa MCID → ActualText da árvore. A API já existe em `tags.rs` (`object_marks`, `char_objects`, `structure`).
2. Implementar os sinais da regra acima na desifenização e medir de novo a tabela do achado 003: esperado 0 erros no Typst e no LibreOffice tagged, e 1 erro a menos no Chrome.
3. Para o estágio 5, ler `/Artifact /Pagination` (Header/Footer). Como o PDFium não devolve os nomes, avaliar ler o dicionário de propriedades de outra forma, ou usar só a presença de `Artifact` com parâmetros como sinal.
4. Testar em PDFs de terceiros (Word, InDesign, arXiv) se há ActualText cobrindo vários objetos e ActualText vazio.
