---
title: Documento de Referência do pdfsift
author: Projeto pdfsift
lang: pt-BR
---

# Introdução

Este documento existe para testar a extração de estrutura. Ele combina, de propósito, todos os elementos que o pdfsift precisa reconhecer: títulos em vários níveis, parágrafos longos, listas aninhadas, tabelas, código, imagens, citações, notas de rodapé e links. Como conhecemos a fonte original, qualquer diferença entre ela e a saída extraída é um erro mensurável.

Palavras com ligaduras tipográficas aparecem com frequência: eficiência, afinidade, flexível, reflexão, suficiente, configuração e oficina. Muitos geradores de PDF substituem "fi" e "fl" por um único glifo, e o texto extraído precisa voltar a ter as duas letras separadas.

Um parágrafo também pode conter **texto em negrito**, *texto em itálico*, ***os dois ao mesmo tempo***, `código inline` e um [link para o repositório](https://github.com/vitorsilverio/pdfsift). Há ainda uma nota de rodapé ao final desta frase.[^nota]

[^nota]: Notas de rodapé costumam usar uma fonte menor, ficar na parte inferior da página e ser referenciadas por um número sobrescrito no texto.

## Motivação

Interoperabilidade, internacionalização e responsabilidade são palavras longas o bastante para provocar hifenização no fim das linhas quando o texto é justificado em colunas estreitas. A hifenização é um detalhe de apresentação: no Markdown extraído, cada palavra deve aparecer inteira, sem o hífen e sem a quebra de linha que o compositor tipográfico inseriu para equilibrar o espaçamento entre as palavras.

### Um subtítulo de terceiro nível

Títulos de terceiro nível costumam ter um tamanho de fonte próximo ao do corpo do texto. Muitas vezes a única diferença está no peso da fonte, o que torna a detecção mais difícil.

# Listas

Uma lista não ordenada com aninhamento:

- Primeiro item da lista
- Segundo item, longo o suficiente para ocupar mais de uma linha quando o texto é composto em uma página de tamanho comum, o que testa a continuação de itens
  - Subitem do segundo item
  - Outro subitem
    - Terceiro nível de aninhamento
- Terceiro item

Uma lista ordenada com uma lista não ordenada dentro:

1. Preparar o ambiente
2. Gerar os PDFs a partir desta fonte
   - com LaTeX
   - com Typst
   - com LibreOffice
3. Comparar a extração com o original

# Tabelas

A tabela abaixo tem uma linha de cabeçalho, números alinhados à direita e uma coluna de texto.

| Produtor     | Motor        | Páginas | Observação                 |
|:-------------|:-------------|--------:|:---------------------------|
| LaTeX        | LuaTeX       |       4 | Tipografia clássica        |
| Typst        | typst        |       4 | Compilador moderno         |
| LibreOffice  | Writer       |       5 | Documento de escritório    |
| Chrome       | Skia         |       5 | Impressão de página HTML   |

: Produtores de PDF usados no corpus

# Código e citações

Um bloco de código usa fonte monoespaçada e preserva a indentação:

```rust
fn main() {
    let doc = load("exemplo.pdf");
    for page in doc.pages() {
        println!("{}", page.number());
    }
}
```

> Uma citação em bloco aparece recuada e, às vezes, em itálico.
> Ela pode ocupar mais de uma linha.

# Figuras

A figura a seguir foi gerada por um script e não contém texto embutido.

![Gráfico de barras de exemplo](figura.png){width=60%}

O parágrafo depois da figura confirma que a ordem de leitura foi preservada.

# Conclusão

Se o pdfsift reproduzir este documento com fidelidade a partir de cada um dos PDFs gerados, as heurísticas básicas estão funcionando. Os casos difíceis virão de PDFs reais, mas este é o ponto de partida.
