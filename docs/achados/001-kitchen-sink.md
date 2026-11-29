# Achado 001: o mesmo documento em 4 produtores

- **Data:** 2026-11-29
- **Fonte:** `tests/corpus/generated/kitchen-sink/source.md`
- **PDFs:** `tests/corpus/generated/kitchen-sink/out/` (gerados com `scripts/gen-corpus.sh`)
- **Ferramenta:** `pdfsift dump` (PDFium chromium/8179, via pdfium-render 0.9.6)

## Resumo dos produtores

| | LaTeX (LuaTeX 1.24) | Typst 0.15.1 | LibreOffice 7.2 | Chrome 158 (Skia) |
|---|---|---|---|---|
| Versão PDF | 1.5 | 1.7 | 1.6 | 1.4 |
| Páginas | 2 (A4) | 3 (A4) | 3 (Letter) | 3 (Letter) |
| **Tagged** | não | **sim** | não | **sim** |
| **Outline** | sim, com hierarquia | sim, com hierarquia | sim, com hierarquia | **não** |
| Fontes embutidas (subset) | sim (`XXXXXX+`) | sim | **não** (nome puro, ex. `Arial-BoldMT`) | sim (`AAAAAA+`) |
| Granularidade do texto | linha ou trecho de mesmo estilo | linha ou trecho | linha ou trecho | linha, **mas código e cabeçalho/rodapé saem caractere por caractere** |
| Peso da fonte (PDFium) | 415–840, inconsistente | 475 / 812 | **sempre 400** | 225–685 |

## Achados

### 1. Estrutura "de graça" é comum em produtores modernos
- **Typst** gera uma árvore de tags completa: `H1/H2/H3`, `P`, `L > LI > Lbl + LBody`, `Table > THead > TR > TH/TD`, `Code`, `Link`, `Note`, `Span`, todos ligados aos objetos de texto por MCID.
- **Chrome** também gera tags (`H1`, `P`, `Strong`, `Em`, `Code`, `Link`, envoltos em `NonStruct`), mas **não gera outline**. ~~Não apareceram tags de tabela.~~ **Correção ([achado 002](002-caracteres-e-tabela.md)):** o Chrome gera, sim, `Table > TR > TH/TD`. A busca usada aqui estava errada.
- LaTeX e LibreOffice, nas configurações padrão, não geram tags. O LibreOffice tem opção para isso na exportação.
- **Consequência:** a estratégia "tags > outline > tipografia" se justifica. Mas as tags variam de produtor para produtor (o `NonStruct` do Chrome, a lista aninhada do Typst aparece como irmã do `LI` e não dentro dele), e por isso precisam de normalização.

### 2. O peso da fonte informado pelo PDFium não é confiável
- LaTeX: `LMMono10-Regular` aparece com **peso 840**, o que daria falso positivo de negrito em todo o código. `LMRoman10-Regular` tem 465, e `LMRoman10-Bold`, só 530.
- LibreOffice: **tudo tem peso 400**, inclusive `Arial-BoldMT`.
- O **nome da fonte** (`-Bold`, `-Italic`, `BoldItalic`, `Oblique`, `Mono`/`Courier`/`Consolas`) foi correto em 100% dos casos observados.
- **Consequência:** detectar ênfase primeiro pelo nome (sem o prefixo de subset) e pelas flags do descritor. O peso fica como sinal secundário, e só relativo dentro do mesmo documento.

### 3. Títulos: tamanho relativo funciona, mas não sozinho
| Nível | LaTeX | Typst | LibreOffice | Chrome |
|---|---|---|---|---|
| Título do documento | 17.2 | 16.5 bold | 28.0 bold | 24.0 bold |
| H1 | 14.3 bold | 15.4 bold | 16.1 bold | 24.0 bold |
| H2 | 12.0 bold | 13.2 bold | 14.0 bold+italic | ? |
| H3 | **10.0 bold (igual ao corpo)** | **11.0 bold (igual ao corpo)** | ? | ? |
| Corpo | 10.0 | 11.0 | 12.0 | 12.0 |

- O H3 tem o **mesmo tamanho do corpo** em LaTeX e Typst. Só o negrito, a linha curta e isolada e o espaço acima o distinguem, como previsto em `arquitetura.md`.
- No Chrome, o título do documento e o H1 têm **o mesmo tamanho** (24pt). Só a posição (topo, centralizado) e a árvore de tags os diferenciam.
- O título do documento (`title` do Pandoc) **não está no outline** de nenhum produtor.

### 4. Um objeto de texto não é uma "palavra" nem uma "linha" de forma confiável
- Em geral, um objeto de texto equivale a uma linha ou a um trecho de mesmo estilo dentro da linha.
- Chrome: `"Intr"` + `"odução"` aparecem como **dois objetos** (provavelmente por kerning). O código inline e o cabeçalho/rodapé saem **um caractere por objeto**, e há objetos de texto **vazios**.
- LaTeX: na tabela (sem linhas verticais), **cada linha da tabela é um único objeto de texto**: `"LaTeX LuaTeX 4 Tipografia clássica"`. As colunas só podem ser recuperadas pela **posição de cada caractere**.
- **Consequência:** o pipeline deve trabalhar no nível de **caractere** (`PdfPageText::chars()`, com bbox por caractere) e agrupar por geometria. Os objetos de texto não podem ser a unidade.

### 5. Marcadores de lista variam, mas são objetos separados
- LaTeX: `•`, `–` (em fonte **Bold**), `∗` nos níveis 1, 2 e 3.
- Typst: `•`, `‣`, `–`.
- LibreOffice: `•` na fonte `OpenSymbol`.
- Em todos, o marcador é **um objeto de texto separado**, à esquerda, e o recuo do texto cresce com o nível (LaTeX: 96 → 118 → 136; Typst: 99 → 109 → 120).
- **Consequência:** a heurística de lista baseada em "glifo-marcador + recuo do corpo" é viável. O conjunto de marcadores precisa ser amplo, e o marcador não deve virar ênfase (o `–` em negrito do LaTeX).

### 6. Cabeçalhos e rodapés
- LaTeX (`pagestyle=headings`): o cabeçalho tem o nome da seção em versalete inclinado (`"TABELAS "` + `"2"`), e o rodapé, o número da página. O cabeçalho **muda a cada página**, então detectar "texto repetido" não basta: é preciso também a **faixa de posição** e a consistência de estilo.
- Chrome: data, título e URL no cabeçalho e no rodapé, **um caractere por objeto**, em Arial 8pt, a ~17pt da borda.

### 7. Outros
- **Notas de rodapé:** a chamada é sobrescrita (LaTeX 7pt, LibreOffice 7pt; no Typst, o mesmo tamanho do corpo, mas deslocada) e o texto da nota vem em fonte menor no pé da página. O Typst marca a nota como `Note` nas tags.
- **Links:** as anotações `/Link` com URI aparecem em LaTeX (inclusive o link interno da nota de rodapé → página 1).
- **Imagem:** o PNG original virou `FlateDecode`, `DeviceRGB`, 24bpp, 480×280. Seria preciso recodificar para PNG (não dá para copiar).
- **Hifenização:** não ocorreu em nenhum produtor com este texto (colunas largas). **Lacuna no corpus:** falta um documento em colunas estreitas.
- **Ligaduras:** "fi" e "fl" saíram corretos em todos (o PDFium já normaliza ou os produtores não usaram ligadura). Falta confirmar com fontes que usam ligadura de fato.
- **Ordem do content stream:** nestes 4 produtores, ela coincidiu com a ordem de leitura. Não dá para generalizar.

## Bugs e limitações da ferramenta encontrados
- `PdfBookmark::iter_siblings()` **não inclui o próprio nó**. O primeiro item do outline sumia (corrigido no `dump`).
- O `pdfium-render` 0.9.6 expõe `structure_tree()` só como um handle opaco e não expõe o MCID dos objetos. Contornamos abrindo um segundo handle bruto do documento e usando a API C (`src/tags.rs`). Vale abrir uma issue ou PR no `pdfium-render`.

## Próximos passos sugeridos
1. Adicionar ao corpus documentos que forcem a **hifenização** (duas colunas, estreitas) e **ligaduras** reais.
2. Mostrar no `dump` o **nível de caractere** de uma região (`--chars`), para estudar a tabela do LaTeX.
3. Gerar uma variante do LibreOffice **com tags** e outra com fontes embutidas.
4. Começar a fase 2 pelo agrupamento caractere → linha → bloco.
