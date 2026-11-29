---
title: Imagens, Figuras e Páginas Digitalizadas
author: Projeto pdfsift
lang: pt-BR
---

# Introdução

Este documento reúne os tipos de imagem que um extrator de PDF encontra com mais frequência: uma fotografia comprimida em JPEG, uma imagem PNG com canal de transparência, um gráfico vetorial com rótulos de texto, um ornamento decorativo que se repete em várias páginas, ícones pequenos dentro de uma tabela e, no fim, uma página digitalizada que não contém nenhum caractere de texto.

Cada figura tem uma legenda e um texto alternativo diferentes. A legenda é visível na página; o texto alternativo só aparece na estrutura de tags, quando o produtor gera um PDF com tags. Todas as imagens foram criadas por scripts do próprio projeto, sem nenhum arquivo de terceiros.

![](ornamento.png){width=50%}

# Fotografia em JPEG

Fotografias costumam chegar ao PDF com o filtro DCTDecode, ou seja, o próprio arquivo JPEG é copiado para dentro do documento. Nesse caso, o extrator pode gravar os bytes do fluxo diretamente num arquivo `.jpg`, sem decodificar nem recomprimir a imagem.

![Pôr do sol sintético sobre colinas, gerado por script](foto.jpg){fig-alt="Paisagem com céu azul que fica alaranjado perto do horizonte, um sol difuso à direita e duas camadas de colinas verdes" width=60%}

A imagem acima tem ruído de propósito, como uma fotografia de verdade, para que a compressão JPEG não fique pequena demais e para que uma recompressão com perdas seja fácil de perceber numa comparação de bytes.

![](ornamento.png){width=50%}

# Transparência em PNG

Uma imagem PNG com canal alfa não pode ser guardada como um único objeto de imagem. O PDF separa as cores e a transparência em duas imagens: a principal e uma máscara suave, a SMask, em tons de cinza. Para reconstruir o PNG original, o extrator precisa juntar as duas.

![Selo circular com centro vazado e anel semitransparente](selo.png){fig-alt="Disco avermelhado com um furo transparente no centro e um anel translúcido perto da borda" width=30%}

O selo tem três níveis de transparência: o furo central é totalmente transparente, o anel perto da borda deixa passar metade do fundo, e a borda externa é suavizada.

![](ornamento.png){width=50%}

# Gráfico vetorial

Gráficos de barras feitos em programas de planilha ou de desenho costumam chegar ao PDF como desenho vetorial: retângulos preenchidos, linhas dos eixos e rótulos de texto comuns. Não há nenhum objeto de imagem. O extrator precisa perceber que um aglomerado de caminhos com textos curtos ao redor é uma figura, e não parágrafos soltos.

![Desempenho fictício de quatro produtores de PDF](grafico){fig-alt="Gráfico de barras: LaTeX 42, Typst 35, LibreOffice 27 e Chrome 19 páginas por segundo" width=70%}

Os números do gráfico são inventados. O que importa é que os rótulos dos eixos, os valores sobre as barras e os nomes dos produtores sejam texto de verdade, que o extrator vai encontrar no meio do desenho.

![](ornamento.png){width=50%}

# Ícones numa tabela

Imagens pequenas também aparecem dentro de células de tabela e no meio de uma linha de texto, como este ícone ![confirmado](icone-ok.png){width=10pt} ao lado da palavra que ele ilustra. A tabela abaixo usa dois ícones, cada um repetido mais de uma vez.

| Produtor    | Gera tags | Resultado                                  |
|-------------|-----------|--------------------------------------------|
| LaTeX       | não       | ![não](icone-erro.png){width=12pt}         |
| Typst       | sim       | ![sim](icone-ok.png){width=12pt}           |
| LibreOffice | opcional  | ![sim](icone-ok.png){width=12pt}           |
| Chrome      | sim       | ![sim](icone-ok.png){width=12pt}           |

Ícones repetidos são o caso mais comum de imagem duplicada num PDF. Um bom produtor grava a imagem uma vez só e a desenha várias vezes; um extrator que grava uma cópia por ocorrência enche o diretório de saída de arquivos iguais.

![](ornamento.png){width=50%}

# Página digitalizada

A página seguinte é uma digitalização: uma única imagem em tons de cinza do tamanho da folha, sem texto. Ela foi gerada pelo próprio projeto, a partir de um texto composto e depois rasterizado com ruído de papel.

::: digitalizada
![](scan.jpg)
:::
