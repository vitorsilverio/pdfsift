<!-- pdfsift: source=pandoc-lualatex.pdf pages=1-5/5 images=pandoc-lualatex_assets/ -->
<!-- page: 1 -->
# Imagens, Figuras e Páginas Digitalizadas

Projeto pdfsift

# Introdução

Este documento reúne os tipos de imagem que um extrator de PDF encontra com mais frequência: uma fotografia comprimida em JPEG, uma imagem PNG com canal de transparência, um gráfico vetorial com rótulos de texto, um ornamento decorativo que se repete em várias páginas, ícones pequenos dentro de uma tabela e, no fim, uma página digitalizada que não contém nenhum caractere de texto.

Cada figura tem uma legenda e um texto alternativo diferentes. A legenda é visível na página; o texto alternativo só aparece na estrutura de tags, quando o produtor gera um PDF com tags. Todas as imagens foram criadas por scripts do próprio projeto, sem nenhum arquivo de terceiros.

# Fotografia em JPEG

Fotografias costumam chegar ao PDF com o filtro DCTDecode, ou seja, o próprio arquivo JPEG é copiado para dentro do documento. Nesse caso, o extrator pode gravar os bytes do fluxo diretamente num arquivo `.jpg`, sem decodificar nem recomprimir a imagem.

![Figura 1: Pôr do sol sintético sobre colinas, gerado por script](pandoc-lualatex_assets/p001-01.jpg)

A imagem acima tem ruído de propósito, como uma fotografia de verdade, para que a compressão JPEG não fique pequena demais e para que uma recompressão com perdas seja fácil de perceber numa comparação de bytes.

# Transparência em PNG

Uma imagem PNG com canal alfa não pode ser guardada como um único objeto de imagem. O PDF separa as cores e a transparência em duas imagens: a principal e uma máscara suave, a SMask, em tons de cinza. Para reconstruir o PNG original, o extrator precisa juntar as duas.

<!-- page: 2 -->
![Figura 2: Selo circular com centro vazado e anel semitransparente](pandoc-lualatex_assets/p002-01.png)

O selo tem três níveis de transparência: o furo central é totalmente transparente, o anel perto da borda deixa passar metade do fundo, e a borda externa é suavizada.

# Gráfico vetorial

Gráficos de barras feitos em programas de planilha ou de desenho costumam chegar ao PDF como desenho vetorial: retângulos preenchidos, linhas dos eixos e rótulos de texto comuns. Não há nenhum objeto de imagem. O extrator precisa perceber que um aglomerado de caminhos com textos curtos ao redor é uma figura, e não parágrafos soltos.

![Figura 3: Desempenho fictício de quatro produtores de PDF](pandoc-lualatex_assets/p002-02.png)

Os números do gráfico são inventados. O que importa é que os rótulos dos eixos, os valores sobre as barras e os nomes dos produtores sejam texto de verdade, que o extrator vai encontrar no meio do desenho.

# Ícones numa tabela

![](pandoc-lualatex_assets/p002-03.png)

Imagens pequenas também aparecem dentro de células de tabela e no meio de uma linha de texto, como este ícone de uma vez.

ao lado da palavra que ele ilustra. A tabela abaixo usa dois ícones, cada um repetido mais

<!-- page: 3 -->
| Produtor | Gera tags | Resultado |
|---|---|---|
| LaTeX | não | |
| Typst | sim | |
| LibreOffice | opcional | |
| Chrome | sim | |

![](pandoc-lualatex_assets/p003-01.png)

![](pandoc-lualatex_assets/p002-03.png)

![](pandoc-lualatex_assets/p002-03.png)

![](pandoc-lualatex_assets/p002-03.png)

Ícones repetidos são o caso mais comum de imagem duplicada num PDF. Um bom produtor grava a imagem uma vez só e a desenha várias vezes; um extrator que grava uma cópia por ocorrência enche o diretório de saída de arquivos iguais.

# Página digitalizada

A página seguinte é uma digitalização: uma única imagem em tons de cinza do tamanho da folha, sem texto. Ela foi gerada pelo próprio projeto, a partir de um texto composto e depois rasterizado com ruído de papel.

<!-- page: 4 -->
<!-- pdfsift: page 4 has no text layer (scanned); run OCR if its text is needed -->
![page 4 (scanned)](pandoc-lualatex_assets/p004-page.jpg)

<!-- page: 5 -->
<!-- pdfsift: page 5 is a scan; its text comes from an OCR layer -->
Esta página foi digitalizada. Ela chegou ao PDF como uma única imagem do tamanho da folha, sem nenhum caractere de texto, como acontece quando alguém passa um documento impresso pelo scanner de um escritório.

Um extrator que lê apenas o texto do PDF não encontra nada aqui. O comportamento esperado do pdfsift é reconhecer que a página é uma imagem que cobre a folha inteira, gravar essa imagem e avisar que o conteúdo só pode ser lido com reconhecimento óptico de caracteres, que fica fora do escopo do projeto.

Alguns programas de digitalização acrescentam uma camada de texto invisível sobre a imagem, produzida por reconhecimento óptico. O texto existe no PDF, com as posições das palavras, mas usa o modo de renderização 3, que não desenha nada na página. Nesse caso, o texto pode ser extraído normalmente, e a imagem de fundo vira um detalhe.

Acentos e cedilhas aparecem aqui de propósito: ação, coração, órgão, pêssego, saúde, índice, você, à toa.
