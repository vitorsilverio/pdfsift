# Achado 009: sinais por caractere na extração (objeto, marcas, hífens, ligaduras)

- **Data:** 2026-11-29
- **PDFs:** todos os de `tests/corpus/generated/*/out/` (14: `hard-tables`, `kitchen-sink` e `two-columns`; produtores como no achado 003).
- **Ferramentas:** `pdfsift blocks --chars` (agora com os sinais de cada caractere), `pdfsift blocks --words` antes e depois da mudança (PDFium chromium/8179 via pdfium-render 0.9.6).
- **Pergunta:** levar para o `Char` os sinais que os achados 003 e 007 mostraram úteis (objeto de origem, MCID, ActualText da marca e da árvore, `/Artifact`, o hífen de fim de linha do PDFium) sem mudar o agrupamento, e verificar se a ordem de decisão proposta no achado 007 resolve a desifenização.

## O que mudou na extração

`layout::Char` ganhou dois campos (`src/layout/mod.rs`), preenchidos em `layout/extract.rs`:

- `kind: CharKind`: `Text`, `LineEndHyphen` (o U+0002 do PDFium, guardado como `-`) ou `SoftHyphen` (U+00AD que ficou no texto).
- `source: CharSource`:
  - `object`: índice do objeto de origem, contado em profundidade na ordem do content stream (um form XObject vem antes dos filhos). Igual ao índice do `dump` quando nenhum form XObject vem antes.
  - `mcid` e `actual_text`: da marca mais interna que os tenha (os filhos de um form XObject herdam as marcas do form).
  - `struct_actual_text`: ActualText do elemento de estrutura dono do MCID (ou do ancestral mais próximo que tenha um). O mapa MCID → ActualText é montado por página a partir de `RawPage::structure()` (`PageSignals`).
  - `artifact: Option<Artifact { subtype, has_params, pagination }>`.
  - `hidden_text_before`: ActualText do objeto imediatamente anterior no content stream, quando esse objeto não produz nenhum caractere (o PDFium o descarta). Só no primeiro caractere de cada objeto.

Todo o `unsafe` continua em `src/tags.rs`: a extração só usa `object_marks()`, `char_objects()` e `structure()` (achado 007) e converte o resultado em dados puros (`PageSignals`), testados sem PDFium. A entrada passou a ser `analyze_document(&PdfDocument, Option<&RawDoc>)`. O `pdfium-render` não expõe os handles de página e de texto (`pub(crate)`), por isso o handle cru continua sendo um segundo `FPDF_LoadDocument` no mesmo caminho.

Salvaguarda: se o texto cru tiver um número de caracteres diferente do `PdfPageText`, a página fica **sem** sinais (tudo `None`), em vez de sinais deslocados. Nos 14 PDFs as contagens batem.

A iteração sobre os caracteres passou a ser por índice (o iterador do crate para no primeiro caractere ilegível, e o índice é o que liga o caractere aos sinais). Nenhum PDF do corpus tem caractere ilegível, por isso isso não mudou nada no corpus.

## Achados

### 1. Os sinais chegam ao caractere com as contagens dos achados 003 e 007
Contagens de `blocks --chars` em `two-columns` (verificadas por `tests/extraction_signals.rs`):

| | LaTeX | Typst | LibreOffice | LibreOffice tagged | Chrome |
|---|---|---|---|---|---|
| `LineEndHyphen` | 64 | 47 | 106 | 106 | 5 |
| … com `actual_text = "-"` | 0 | **3** | 0 | 0 | 0 |
| … com `struct_actual_text = U+00AD` | 0 | 0 | 0 | **99** | 0 |
| … com `hidden_text_before = U+00AD` | 0 | 0 | 0 | 0 | **1** |
| caracteres com `hidden_text_before = "-"` (hífen repetido) | 0 | **3** | 0 | 0 | 0 |
| `SoftHyphen` | 0 | 3 | 0 | 0 | 0 |
| U+0002 que sobrou | 0 | 0 | 0 | 0 | 0 |

- Os totais de hífens são os do achado 003, e os sinais são os dos achados 3 a 5 do achado 007.
- No Chrome, `hidden_text_before = U+00AD` também aparece em 2 letras que não são hífen (`t` e `g` de `hiper­texto­grafia­mente`): são os U+00AD do autor que não quebraram a linha. Isso marca onde estavam, coisa que o texto do PDFium perdeu.
- `hidden_text_before = U+00A0` aparece antes de `Palavras` (o objeto vazio com ActualText U+00A0 do achado 007). Não tem uso por enquanto.
- **Consequência:** os sinais da regra de extração do achado 007 estão todos disponíveis no `Char`. O que falta para a desifenização usá-los no pipeline é o `Word` saber de quais caracteres veio (ver próximos passos).

### 2. Caracteres gerados: o objeto depende de onde o PDFium os insere
- O achado 007 disse que caracteres gerados não têm objeto. Isso vale para os `\r\n` gerados (nunca têm) e para os espaços gerados **entre** objetos, mas não para os espaços gerados **dentro** de um objeto: o `FPDFText_GetTextObject` devolve o objeto da linha.
- No LaTeX, que põe uma linha inteira num objeto e não tem espaços reais, 918 dos 1182 caracteres gerados de `two-columns` (595 de 770 em `hard-tables`, 435 de 589 em `kitchen-sink`) têm objeto. No LibreOffice, 209 de 472. No Chrome e no Typst, 0 ou 1. Nenhum caractere gerado que não seja espaço tem objeto, e todo caractere não gerado tem objeto (100% nos 14 PDFs).
- **Consequência:** "o caractere anterior de outro objeto" deve ser lido pelo índice do objeto, não pela flag `generated`. `hidden_text_before` usa o índice.

### 3. U+0002 vira `-` e deixa de sumir do texto
- Antes, o `words()` tratava o U+0002 como caractere de controle, ou seja, como separador: o hífen de fim de linha **sumia** do texto dos blocos (`hife ⏎ nização`), sem nenhum sinal para a desifenização.
- Agora a extração classifica (`classify`): U+0002 (ou `-`, U+2010, U+00AD) com `FPDFText_IsHyphen` verdadeiro → `-` com `LineEndHyphen`. Um U+0002 que o PDFium não marque como hífen continua sendo controle (separador). O PDFium só é consultado para caracteres parecidos com hífen.
- U+00AD que o PDFium não marca fica como está, com `SoftHyphen`: removê-lo fora do fim da linha (achado 003, achado 3) precisa das linhas, e é papel da desifenização.
- **Por que `-` e não manter U+0002:** o texto continua legível se um estágio esquecer de desifenizar (`hife-` em vez de um caractere de controle), e o `kind` guarda a informação de que o hífen é candidato.

### 4. Ligaduras U+FB00–U+FB06: divididas em letras com a caixa repartida
- Nenhum PDF do corpus chega a esse caminho (o PDFium aplica o ActualText do Chrome, e os outros produtores mapeiam ligaduras de 1 para n no ToUnicode, achado 003, achado 4). Outros PDFs podem chegar.
- **Escolha:** dividir em um `Char` por letra (`ﬃ` → `f`, `f`, `i`), com a largura repartida em partes iguais, a mesma linha de base e os mesmos sinais. Alternativa descartada: um `Char` com texto de várias letras, que obrigaria `ch: char` a virar `String` em todo o agrupamento.
- É o que o próprio PDFium faz com as ligaduras do Chrome que têm ActualText (`f` 324.18–326.47, `i` 326.47–328.76): caixas adjacentes, lacuna zero, e as letras ficam na mesma palavra (teste `ligatures_split_into_adjacent_letters`).

### 5. `/Artifact`: o subtipo não é legível, mas a chave `Subtype` é
- Confirmado: com o chromium/8179, `FPDFPageObjMark_GetParamStringValue` e `…GetParamBlobValue` falham para valores do tipo nome (`Subtype=<name> Type=<name>` no `dump`). O comentário do `tags.rs` que dizia o contrário foi corrigido.
- **Varredura crua do content stream:** não é viável de forma segura. O PDFium não tem API para os bytes do content stream da página (as únicas funções "raw" são de imagem, miniatura e fonte). Ler o arquivo por conta própria exigiria um parser de PDF (xref, object streams, filtros, `FlateDecode` com uma dependência nova) sobre entrada não confiável, só para ler um nome. Fica `subtype: None`.
- **Mas a presença das chaves é legível.** A ISO 32000-1 (tabela 330) diz que `/Subtype` só deve aparecer quando `/Type` é `/Pagination`. Por isso `Artifact::pagination` = "tem a chave Subtype" (ou `Type` legível igual a `Pagination`). Chrome e Typst escrevem `/Subtype`; o `/Artifact BMC` do LibreOffice tagged (sem parâmetros) fica de fora.
- Contagens (`blocks --chars`): Chrome kitchen-sink 348 caracteres de artefato, two-columns 372, hard-tables 303; Typst 3 em cada documento (o número de página); LibreOffice tagged 5 em two-columns e 3 em hard-tables, todos sem parâmetros.
- **Ligação com o estágio 5 (achado 008):** `group::words_with_hints` dá `furniture::Hint::Pagination` à palavra cujos caracteres estão **todos** num artefato de paginação. Nos 14 PDFs isso não mudou nenhum bloco: só o motivo de 9 blocos do Chrome por documento (3 páginas × cabeçalho esquerdo, cabeçalho direito e rodapé) e de 3 do Typst passou de `repeated` para `artifact`. Os blocos já eram detectados pela geometria; o sinal passa a valer também para documentos de uma página ou com cabeçalho que muda.

### 6. O agrupamento não mudou, só o texto e a largura onde o hífen voltou
Comparei `blocks --words` antes e depois em todos os 14 PDFs (primeiro contra o `main` anterior, depois contra o `main` com o estágio de cabeçalhos e rodapés). Removendo os `-` e as larguras `w=`, a saída é **idêntica** (mesmos blocos, linhas, regiões e palavras; contra o `main` atual, também ignorando o motivo da mobília, ver achado 5). As diferenças restantes:

| PDF | linhas que mudaram | o quê |
|---|---|---|
| two-columns LaTeX / Typst / LibreOffice / LO tagged / Chrome | 94 / 83 / 158 / 158 / 9 | o `-` de fim de linha voltou ao texto e à última palavra |
| hard-tables LaTeX / Typst / Chrome | 5 / 14 / 3 | idem, em células e parágrafos |
| kitchen-sink (4) | 0 | não há hífen de fim de linha |

- As larguras crescem porque o hífen agora faz parte da última palavra: no LaTeX e no Typst ele avança na margem (protrusão; o bloco vai de 162.3 para 163.9pt numa coluna; a região de largura total do hard-tables LaTeX, de 454.9 para 455.2pt), no LibreOffice até 160.2pt. Numa célula do hard-tables Chrome, de 32.6 para 36.6pt. Nenhuma coluna mudou, e os testes de colunas (bloco ≤ largura da região + 0.5pt) continuam passando.
- O teste `two_columns_reading_order` comparava o título `Hifenização tipo- ⏎ gráfica` do LibreOffice sem espaços; agora também tira o `- ` do fim da linha (a desifenização é um estágio posterior).

### 7. A ordem de decisão do achado 007 zera os erros em quatro dos cinco produtores
`layout::hyphen::decide` é uma função pura (ainda **não** ligada ao Markdown) sobre um `Candidate { before, after, signals }` e um `DocEvidence` do documento. Ordem:

1. Sinais do próprio hífen: `struct_actual_text = U+00AD` → juntar; `hidden_text_before = U+00AD` → juntar; a primeira palavra da linha seguinte tem `hidden_text_before = "-"` (hífen repetido) → manter; `actual_text = "-"` → manter.
2. Convenções do documento (cada uma inferida de **um** produtor):
   - o documento põe ActualText `-` em hífens reais e este não tem → juntar (Typst);
   - o documento marca hífens de composição com U+00AD (algum caso de 1) e este não tem marca → manter (LibreOffice tagged, Chrome);
   - o hífen é um objeto próprio depois de um objeto com várias letras → juntar; ou o documento tem hífens assim e este está dentro do objeto da linha → manter (LibreOffice). No LaTeX (hífen sempre no objeto da linha) e no Chrome (um objeto por glifo) a regra fica inativa.
3. Léxico (regras 2 a 5 do achado 003): dígito depois, ou maiúsculas dos dois lados → manter; a palavra junta em outro lugar do documento → juntar; só a forma com hífen → manter; pistas do português (mesma vogal, `h`, `-lo`) quando quem chama diz que o texto é português; senão, juntar.

Validação (`hyphen::corpus::two_columns_against_source`, os caracteres de cada página na ordem do content stream, que nestes PDFs é a de leitura; o esperado vem do `source.md`: `a-b` nele = manter, `ab` = juntar):

| | candidatos | erros (tudo) | sem pistas do português | só léxico (linha de base do achado 003) | regras que decidiram |
|---|---|---|---|---|---|
| LaTeX | 64 | **5** | 6 | 5 | léxico: 23 palavra vista, 1 vogal, 40 padrão |
| Typst | 46 (+1 entre páginas) | **0** | 0 | 3 | 3 hífen repetido, 43 convenção ActualText `-` |
| LibreOffice | 105 (+1) | **0** | 0 | 6 | 98 objeto próprio, 7 dentro do objeto |
| LibreOffice tagged | 105 (+1) | **0** | 0 | 6 | 98 Span U+00AD, 7 convenção U+00AD |
| Chrome | 5 | **0** | 0 | 2 | 1 U+00AD escondido, 4 convenção U+00AD |

- A coluna "só léxico" reproduz exatamente a tabela do achado 003 (5, 3, 6, 2), o que confere a extração dos candidatos.
- Os 5 erros do LaTeX são os do achado 003 (`des-`/`en`, `res-pon-sa-bi-li-da-`/`de`, `pas-`/`sa`, `segunda-`/`feira`, `ex-`/`presidente`): o LaTeX não deixa nenhum sinal, e só um vocabulário resolveria.
- Os 3 casos fora da tabela são as quebras entre páginas (`ca-`/`ractere` no Typst, `ti-`/`pográfica` nos LibreOffice): sem a remoção de rodapé aplicada aos caracteres, a "palavra seguinte" é o número da página. Com o pipeline (ordem de leitura + mobília), devem entrar.
- A regra 1.c (hífen repetido) vem antes da 1.d no código e decide os 3 hífens do texto do Typst; as duas concordam nos 3.

## Limitações e riscos
- **As convenções do documento (regra 2) são inferências de um produtor cada.** Em especial, "o documento marca U+00AD, então hífen sem marca é do texto" foi visto no Chrome com **um** único caso de U+00AD, num Chrome sem hifenização automática. Não sei se o Chrome com dicionário marca os hífens automáticos. E um produtor que ponha palavras em objetos próprios, mas desenhe o hífen dentro do objeto da palavra, enganaria a regra de granularidade.
- O ActualText pode cobrir vários objetos pela norma; aqui ele é lido por objeto (no corpus cada marca cobre um objeto, achado 007).
- `hidden_text_before` olha só o objeto imediatamente anterior. Um produtor que ponha outro objeto (um path, por exemplo) entre o U+00AD invisível e o hífen perderia o sinal.
- Os MCIDs de objetos dentro de form XObjects pertencem ao stream do form; o mapa MCID → ActualText da árvore não distingue isso (não há form XObject com MCID no corpus).
- A validação roda sobre a ordem do content stream, não sobre a ordem de leitura do pipeline, porque o `Word` ainda não carrega os caracteres.

## Próximos passos sugeridos
1. Dar ao `Word` o intervalo dos seus caracteres (ou os sinais do último caractere), para a desifenização rodar sobre as linhas na ordem de leitura e depois da mobília, como pede o achado 003. Aí ligar `hyphen::decide` à emissão do Markdown.
2. Detectar o idioma (o `/Lang` do catálogo ou das marcas `Span(Lang=…)` do Typst) para ligar as pistas do português sem configuração.
3. Testar as convenções da regra 2 em PDFs de terceiros (Word, InDesign, Chrome com hifenização automática).
4. Revisar a leitura de nomes das marcas quando o PDFium for atualizado (`Artifact::subtype` já está pronto para recebê-la).
