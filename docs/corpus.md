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

### Camada 2: terceiros com licença clara (versionados em `tests/corpus/third-party/`)

| Fonte | Licença | Para quê |
|---|---|---|
| [veraPDF corpus](https://github.com/veraPDF/veraPDF-corpus) | CC-BY-4.0 | Mais de 1.500 arquivos de teste de PDF/A e PDF/UA. Os de PDF/UA são **tagged PDFs**, bons para testar a leitura da árvore de tags |
| Recursos de teste do PDFium (`testing/resources`) | BSD | Casos técnicos: codificações de fonte, imagens, PDFs malformados |
| Documentos do governo federal dos EUA (ex.: publicações NIST) | Domínio público | Documentos reais longos, com sumário, tabelas e figuras |
| Artigos do arXiv com licença CC-BY ou CC0 | Por artigo | Duas colunas, notas de rodapé, legendas. A licença é conferida artigo por artigo |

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
