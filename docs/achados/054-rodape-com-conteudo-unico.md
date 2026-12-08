# 054. Rodape repetido com conteudo: manter a primeira ocorrencia

Estado: implementado (microtarefa 1.1-d). Data: 2026-12-07.

## 1. Problema

`tests/corpus/third-party/zenodo/18880565-arborizacao-florestal.pdf` repete, no pe de cada pagina (31 paginas), uma nota de 8 linhas: o artigo deriva de um TCC e os dados estao em repositorio publico, `DOI: 10.5281/zenodo.17939557`. O produtor a marca como `/Artifact` (`Reason::Artifact`), entao `furniture::detect` a removia em todas as paginas e o DOI sumia da saida. No experimento com agentes (achado 050, secao 4) a pergunta sobre o DOI falhou 3/3 com pdfsift e passou 3/3 com pdftotext. Perder conteudo e pior que repeti-lo.

## 2. Medicao no corpus (45 PDFs, `pdfsift blocks`)

Blocos removidos como mobilia (exceto numeros de pagina), agrupados por texto com digitos mascarados:

| Classe | Exemplos | Palavras |
|---|---|---|
| Numero de pagina | `3`, `2/3`, `Page 3` | 1-2 |
| Cabecalho do Chrome | data/hora, titulo, `file:///...` | 2-8 |
| Titulo corrido LaTeX (shared-row) | `TABELAS`, `CONCLUSAO` | 1-6 |
| Revista / volume / copyright | `Journal of Contemporary ... (JCARM)`, `Volume # \| Issue # \| March #`, `Copyright (c) # by the authors` | 3-8 |
| Linhas de conferencia/autores (arXiv) | `Tools For Thought at CHI ..., Yokohama, Japan`, lista de autores | 9-12 |
| Formularios IRS | `Form 1040-ES (2026)`, `Page #` | 2-4 |
| Texto girado (turned) | carimbo arXiv, rodape do Census | 3-10 |
| **Frase com conteudo** | nota do Zenodo com DOI | **68** |

Nenhuma outra linha removida tem 15 palavras ou termina em ponto final: o rodape do Zenodo e o unico caso de conteudo no corpus.

## 3. Regra

`furniture::keep_first_content` (funcao pura, roda no fim de `detect`). Sobre as palavras ja marcadas como mobilia por `Artifact`, `Repeated` ou `SharedRow` (nunca `PageNumber`; `Turned` e posto depois, no agrupamento):

1. Agrupa em linhas por baseline (`BASELINE_TOL`) e em pilhas de linhas encadeadas por `STACK_STEP` (1.6 em); a pilha e cortada depois de toda linha que termina frase (`.`, `!`, `?`), para que a nota seja julgada sem o numero de pagina logo abaixo.
2. A pilha e conteudo se tem pelo menos `CONTENT_MIN_WORDS` = 15 palavras e termina em `.`, `!` ou `?`. Titulos corridos, linhas de periodico e copyright sao curtos e nao terminam assim (maximo medido 12 palavras, nenhum com ponto final).
3. Para cada texto de conteudo (digitos mascarados), a primeira pagina em que aparece volta ao corpo; as repeticoes continuam mobilia.

Sem medicao de DOI/URL como sinal: o Chrome repete `file:///...` em todo cabecalho, e um DOI no cabecalho de periodico seria titulo corrido. O comprimento mais a frase completa separa melhor.

## 4. Resultados

- Testes unitarios em `furniture.rs`: nota repetida em 4 paginas fica so na primeira; titulo corrido e numero seguem mobilia.
- Snapshots (`PDFSIFT_UPDATE_SNAPSHOTS=1 cargo test --test snapshots`): mudou **so** `third-party/zenodo/18880565-arborizacao-florestal.{md,json}` (+2 linhas no md, +1 bloco `paragraph` na pagina 1 no json): a nota aparece uma vez, apos o resumo em ingles, antes do marcador da pagina 2; o DOI esta na saida. Nenhum dos outros 44 documentos mudou (nenhum titulo corrido vazou).
- A nota sai como paragrafo comum, nao como nota de rodape `[^n]` (nao ha chamada no texto).

## 5. Limites

- Conteudo que muda por pagina e foi marcado como artefato (nota diferente em cada pagina) agora e mantido por inteiro, o que e o correto, mas nao ha caso no corpus.
- Uma nota repetida curta (< 15 palavras ou sem ponto final) continua removida.
- Nao verificado: rerodar o experimento com agentes (`arbor-footnote-doi`).
