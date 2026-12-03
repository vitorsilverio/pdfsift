# Corpus de testes

Nenhum PDF pessoal entra no projeto. Todo PDF de teste vem de uma fonte com licença conhecida, que fica registrada no manifesto.

## A ideia mais útil: gerar PDFs a partir de fontes conhecidas

Se escrevemos o Markdown (ou o LaTeX, ou o `.odt`) e geramos o PDF a partir dele, **o gabarito já existe**: sabemos exatamente quais são os títulos, as listas e as tabelas. Isso permite:
- testar cada heurística isoladamente (um PDF só com listas aninhadas, outro só com tabelas sem borda…);
- gerar o mesmo conteúdo por vários **produtores**, já que cada um escreve o PDF de um jeito: LaTeX (pdfTeX/LuaTeX), Typst, LibreOffice, Pandoc, Chrome ("imprimir como PDF"), Word (se houver acesso);
- comparar a saída automaticamente com a fonte original;
- versionar tudo, porque o conteúdo é nosso.

Essa é a **camada 1** e a base dos testes de regressão.

## Camadas

### Camada 1: gerados por nós (versionados em `tests/corpus/generated/`)
Fonte e PDF lado a lado, com um script que regenera os PDFs. Licença: a do projeto.

Documentos atuais:

| Documento | O que exercita | Saídas |
|---|---|---|
| `kitchen-sink` | títulos, listas aninhadas, tabela, código, citação, figura, nota de rodapé, links (coluna única) | `pandoc-lualatex`, `pandoc-typst`, `libreoffice`, `chrome` ([achado 001](achados/001-kitchen-sink.md)) |
| `two-columns` | duas colunas estreitas em A5, hifenização real em português, palavras compostas com hífen, ligaduras, parágrafo que cruza coluna e página | as 4 acima mais `libreoffice-tagged` ([achado 003](achados/003-colunas-hifenizacao-ligaduras.md)) |
| `hard-tables` | seis tabelas difíceis em A4: mínima de 2 colunas; células vazias (1ª coluna e um trecho de coluna inteiro); colunas numéricas à direita e centradas; células mescladas (colspan/rowspan, grid table); tabela larga de 13 colunas; células com várias linhas; tabela sem bordas e sem legenda depois de um parágrafo justificado com vãos largos (isca); legendas | as 4 acima mais `libreoffice-tagged` ([achado 006](achados/006-tabelas-dificeis.md)) |
| `images` | imagens em A4: foto JPEG, PNG com alfa (SMask), gráfico vetorial com rótulos (SVG; PDF incluído como form XObject no LaTeX), ornamento repetido em 4–5 páginas, ícones numa tabela e no meio de uma linha, `alt` diferente da legenda, página digitalizada (JPEG cinza de página inteira, sem texto) e, só no LaTeX, a mesma página com camada OCR invisível (Tr 3) | as 4 acima mais `libreoffice-tagged` ([achado 014](achados/014-corpus-imagens.md)) |
| `rich-text` | texto rico em A5, coluna única: negrito, itálico, os dois, ênfase que atravessa a linha, parágrafo inteiro em negrito, código em linha, ênfase em lista e em célula; links (rótulo curto, URL nua, URL longa quebrada no meio, rótulo em duas linhas, links internos); 7 notas de rodapé em 3+ páginas (duas no mesmo parágrafo, nota de dois parágrafos, numeração **por seção só no LaTeX**; notas de fim no Chrome); citações (simples, de vários parágrafos com autoria, aninhada); listas com marcadores aninhada e numerada atravessando a página, parágrafo logo depois de lista, itens de dois parágrafos; hífens de composição e reais no fim da linha | as 4 acima mais `libreoffice-tagged` ([achado 023](achados/023-corpus-texto-rico.md)) |
| `tables-ii` | tabelas para a 0.5.0 em A4: cabeçalho em 2 níveis (rótulo centrado sobre grupos de colunas) com e sem fios; rowspan/colspan no corpo com fios (grade completa no Typst, LibreOffice e Chrome; booktabs no LaTeX) e sem fios; legendas acima e abaixo, numeradas e sem número, e duas iscas (parágrafos que começam com "Tabela N"); parte final em duas colunas com tabela estreita na coluna e duas tabelas largas (`table*` no LaTeX, uma sem fio nenhum) atravessando a medianiz; gabarito achatado (decisões 0006 e 0009) em comentários no `source.md` | as 4 acima mais `libreoffice-tagged` ([achado 033](achados/033-corpus-tabelas-ii.md)) |

Opções por produtor ficam ao lado do `source.md` e só são usadas quando existem (os documentos sem elas saem com os padrões):

- `pandoc-lualatex.yaml`, `pandoc-typst.yaml`, `libreoffice.yaml`, `chrome.yaml`: arquivos de *defaults* do pandoc, passados depois das opções padrão do script, então os valores deles prevalecem (ex.: `classoption: twocolumn`, `columns: 2`, `reference-doc`, `css`).
- `libreoffice-tagged.xcu`: configuração do LibreOffice (`registrymodifications.xcu`) usada num perfil descartável para exportar também `out/libreoffice-tagged.pdf`. O LibreOffice 7.2 ignora as opções de filtro em JSON no `--convert-to` (elas chegaram na 7.4), então o perfil é o jeito de ligar `UseTaggedPDF` pela linha de comando.
- `libreoffice-odt.py`: script Python rodado sobre o `.odt` (editado no lugar) entre o pandoc e o LibreOffice, para o que o writer ODT não expressa (bordas de célula, que são estilos automáticos; legenda abaixo; seções de 2 colunas; células cobertas). Só o `tables-ii` usa.
- Arquivos auxiliares do próprio documento (ex.: `two-columns/libreoffice-reference.odt`, gerado por `make-libreoffice-reference.py`, e `chrome.css`).

Em `hard-tables`, as bordas da última tabela são removidas por blocos crus no `source.md` (`{=latex}` esvazia `\toprule`/`\midrule`/`\bottomrule` num grupo; `{=typst}` faz `set table.hline(stroke: none)`) e por `table:last-of-type` no `chrome.css`. O `chrome.yaml` usa `document-css: true`, porque com `--css` o pandoc deixa de incluir o CSS padrão (réguas de tabela, corpo de 36 em), e o `chrome.css` põe `table { display: table; }`, porque o `overflow-x: auto` do CSS padrão faz o Chrome imprimir a tabela larga cortada. O pandoc 3.14 mantém colspan/rowspan em todos os writers usados (LaTeX, Typst, ODT, HTML), mas o writer ODT não escreve as células cobertas e erra o alinhamento da 1ª célula depois de um rowspan (achado 006).

Em `images`, todas as imagens saem de `make-assets.sh`: `make-images.py` (stdlib, com um codificador JPEG baseline próprio, `jpeg_enc.py`, porque o `ffmpeg` não grava JPEG de 1 componente) e, para a página digitalizada, `scan.md` composto pelo LuaLaTeX e rasterizado pelo `pdftoppm` (Poppler, vem com o MiKTeX). O filtro `digitalizada.lua`, chamado por todos os `<produtor>.yaml`, põe essa imagem sozinha numa página (LaTeX: `eso-pic`, mais a variante OCR com `pdfrender`; Typst: `page(margin: 0pt)`; Chrome: página nomeada sem margens no `chrome.css`; LibreOffice: estilo de parágrafo `Digitalizada` com quebra de página no `libreoffice-reference.odt`, dentro das margens). O gráfico do LaTeX é `grafico.figpdf`: um PDF, mas sem a extensão `.pdf`, porque os testes de integração tratam todo `*.pdf` sob `generated/` como documento. O texto alternativo vai no atributo `{alt="…"}` (o `fig-alt` do Quarto é ignorado pelo pandoc). O gabarito da página com OCR do LaTeX é o `scan.md`.

Em `rich-text`, todos os produtores usam A5 com margens de 1,5 cm. O `pandoc-lualatex.yaml` zera o contador de notas a cada `\section` com `\AddToHook{cmd/section/before}` (as seções do pandoc não são numeradas, então `\counterwithin*` não funcionaria); os outros produtores numeram as notas no documento todo. O `libreoffice-reference.odt` (de `make-libreoffice-reference.py`) liga a hifenização pt-BR. As quebras de página que o documento exercita (listas e o item 9 do LibreOffice atravessando a página, hífens reais no fim da linha) dependem do texto: depois de editar o `source.md`, conferir de novo com `pdfsift blocks` (o achado 023 lista onde cada quebra cai).

Em `tables-ii`, as classes das divs do `source.md` (`fios`, `sem-fios`, `abaixo`, `duas-colunas`, `larga`) valem para todos os produtores: o filtro `tabelas.lua` (chamado pelos `<produtor>.yaml`) as traduz para LaTeX e Typst e escreve marcadores OpenDocument que o `libreoffice-odt.py` aplica; o Chrome as estiliza no `chrome.css`. No LaTeX, as tabelas da parte em duas colunas viram `table`/`table*` com `tabular` montado pelo filtro, porque o longtable do pandoc não funciona em `	wocolumn`. O `libreoffice-odt.py` também corrige o bug do writer ODT do achado 006 (células cobertas ausentes e alinhamento pela posição na linha). O gabarito de cada tabela está num comentário `<!-- esperado: … -->` logo depois dela; a linha de base da 0.5.0 está no achado 033.

Em `two-columns`, o Chrome e o LibreOffice usam a fonte **Carlito** (OFL; no Linux, pacote `fonts-crosextra-carlito`), porque a Times New Roman padrão não gerou ligaduras. Sem a Carlito instalada, eles caem em outra fonte e o PDF muda.

### Camada 2: terceiros com licença clara (versionados em `tests/corpus/third-party/`)

| Fonte | Licença | Para quê |
|---|---|---|
| [veraPDF corpus](https://github.com/veraPDF/veraPDF-corpus) | CC-BY-4.0 | Mais de 1.500 arquivos de teste de PDF/A e PDF/UA. Os de PDF/UA são **tagged PDFs**, bons para testar a leitura da árvore de tags |
| Recursos de teste do PDFium (`testing/resources`) | BSD | Casos técnicos: codificações de fonte, imagens, PDFs malformados |
| Documentos do governo federal dos EUA (ex.: publicações NIST) | Domínio público | Documentos reais longos, com sumário, tabelas e figuras |
| Artigos do arXiv com licença CC-BY ou CC0 | Por artigo | Duas colunas, notas de rodapé, legendas. A licença é conferida artigo por artigo |

Arquivos atuais (detalhes, sha256 e gabarito conferido à mão em `tests/corpus/MANIFEST.toml`; atribuições em `THIRD_PARTY_LICENSES`):

| Arquivo | Licença | Produtor | O que exercita |
|---|---|---|---|
| `arxiv/2509.23299v2.pdf` (5 p., 378 KB) | CC BY 4.0 | LaTeX (modelo ICASSP), sem tags | duas colunas; figura e tabela de largura total (`table*` com réguas); equações; notas de rodapé; carimbo do arXiv girado na margem ([achado 010](achados/010-colunas-pdfs-reais.md)) |
| `arxiv/2502.12447v3.pdf` (6 p., 606 KB) | CC BY 4.0 | LaTeX (ACM `acmart` sigconf, Linux Libertine), sem tags | duas colunas; grade de autores 2 × 2; cabeçalhos correntes dos dois lados da medianiz; títulos em linha; listas; referências em 7 pt |
| `arxiv/2509.09931v1.pdf` (3 p., 289 KB) | CC BY 4.0 | Microsoft Word 365, com tags | duas colunas; diagrama com ~60 rótulos de texto dentro de uma coluna; tabelas de largura total; última página com uma coluna só |
| `usgs/fs20243057.pdf` (2 p., 439 KB) | domínio público (USGS) | Adobe InDesign 19.5, com tags | **três colunas**; parágrafo de abertura sobre as colunas 1–2 ao lado da coluna 3; texto contornando figura; caixas laterais sombreadas; mapa de largura total |
| `irs/fw9-2024-03.pdf` (6 p., 141 KB) | domínio público (IRS) | Designer 6.5, com tags | formulário (caixas numeradas, TIN, assinatura); instruções em 2 colunas; tabelas pequenas SE/ENTÃO; cabeçalho corrente; notas de tabela ([achado 041](achados/041-corpus-terceiros.md)) |
| `irs/f1040es-2026.pdf` (16 p., 331 KB) | domínio público (IRS) | Antenna House (AH XSL Formatter), sem tags | instruções com caixas TIP/CAUTION dentro do texto; tabelas com pontilhados; vales de pagamento; cabeçalho corrente |
| `census/p60-279.pdf` (62 p., 2,5 MB) | domínio público (Census) | Adobe InDesign 18.2, com tags | relatório do governo: sumário com pontilhados; apêndice com ~40 páginas de tabelas largas que continuam na página seguinte (`--Con.`); rodapé corrente; marcadores de nota colados às palavras |
| `zenodo/18749492-manutencao-estrategica.pdf` (16 p., 341 KB) | CC BY 4.0 | Microsoft Word 2019, com tags | português; espaçamento 1,5 (não duplo); texto justificado; títulos numerados; parágrafo que cruza a página |
| `zenodo/18880565-arborizacao-florestal.pdf` (31 p., 812 KB) | CC BY 4.0 | Microsoft Word 365, com tags | português; tabela de 143 linhas que cruza 4 páginas; legendas bilíngues; nota repetida no pé de toda página |
| `zenodo/19543243-electricity-policy-nigeria.pdf` (13 p., 363 KB) | CC BY 4.0 (registro do Zenodo) | Google Docs (Skia/PDF), com tags | inglês; cabeçalho e rodapé com número em toda página; títulos numerados; listas |
| `commons/training-of-trainers-slides.pdf` (8 p., 515 KB) | CC0 | Google Slides, sem tags | apresentação 16:9; marcadores aninhados; citação |
| `commons/material-didactico-16-diapositivas.pdf` (13 p., 787 KB) | CC BY 4.0 (Argentina, Ministerio de Salud) | Microsoft PowerPoint, com tags | espanhol; um título e uma lista por slide; títulos repetidos em slides seguidos; slide de título com texto duplicado (sombra) |

Como escolher: a licença de cada artigo do arXiv é conferida no link da página do resumo (só CC BY 4.0 ou CC0; nunca a licença padrão do arXiv nem variantes NC/ND) e a versão fica fixa no nome do arquivo. Artigos com aviso de copyright de editora no PDF (ex.: "© IEEE", mesmo com CC0 no arXiv) foram evitados. Em documentos do governo dos EUA, conferir os créditos das figuras: imagens "courtesy of" terceiros não são domínio público (por isso as fact sheets 3DEP do USGS ficaram de fora). Os PDFs baixados não têm `source.md`; o gabarito (colunas por página, ordem de leitura da 1ª página) está no campo `expected` do manifesto.

### Camada 3: conjuntos grandes baixados sob demanda (não versionados)
Um script baixa os arquivos para `corpus-cache/` (no `.gitignore`). São usados em benchmarks e avaliações, não em testes de unidade.

| Fonte | Licença | Para quê |
|---|---|---|
| [DocLayNet](https://huggingface.co/datasets/ds4sd/DocLayNet) (IBM) | CDLA-Permissive-1.0 | ~80 mil páginas anotadas à mão, com o PDF de cada página nos assets "extra". As classes (Title, Section-header, Text, List-item, Table, Picture, Caption, Footnote, Page-header, Page-footer, Formula) **correspondem quase 1:1 aos nossos tipos de bloco**: é o gabarito ideal para medir a classificação |
| [olmOCR-bench](https://huggingface.co/datasets/allenai/olmOCR-bench) (AllenAI) | ODC-BY-1.0 | 1.403 PDFs com ~7 mil testes de unidade (presença de texto, ordem de leitura, células de tabela). Dá para reaproveitar os testes diretamente. Tem muita matemática e escaneado, então só um subconjunto é relevante para nós |
| [GovDocs1](https://digitalcorpora.org/corpora/file-corpora/) (Digital Corpora) | "Freely redistributable", segundo o projeto | ~1 milhão de arquivos variados de sites .gov, sem gabarito. Bom para testar robustez e variedade de produtores |

### Evitar ou usar só com cuidado
- **OmniDocBench:** o uso do dataset é reportado como restrito a pesquisa não comercial (falta confirmar na fonte oficial). Não versionar.
- **SafeDocs (CC-MAIN-2021-31-PDF-UNTRUNCATED):** 8 milhões de PDFs da web, com termos de uso a verificar e **não sanitizados**, ou seja, podem conter PDFs maliciosos. Útil só para fuzzing e testes de robustez, em ambiente isolado.

## Manifesto

`tests/corpus/MANIFEST.toml` registra cada arquivo versionado:

```toml
[[file]]
path = "third-party/verapdf/7.1-t01-pass-a.pdf"
source = "https://github.com/veraPDF/veraPDF-corpus/..."
license = "CC-BY-4.0"
attribution = "veraPDF Consortium"
sha256 = "…"
features = ["tagged", "headings"]     # o que o arquivo exercita
```

## Cuidados
- PDFs de terceiros são **entrada não confiável**: abrir só com o pdfsift ou o PDFium, nunca executar nada que venha deles.
- Manter os arquivos versionados pequenos (meta: menos de 50 MB no total). O que for grande vai para a camada 3.
- As licenças CC-BY e ODC-BY exigem atribuição, que vai no manifesto e em `THIRD_PARTY_LICENSES`.
