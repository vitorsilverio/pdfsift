---
# Ground truth of out/handmade.pdf, written by make-handmade.py (not a pandoc source).
lang: pt-BR
---

# Páginas giradas

Este parágrafo existe para medir o que o PDFium entrega quando a página tem uma rotação. A ordem de leitura esperada é a de quem lê a página em pé, de cima para baixo e da esquerda para a direita, sem letras soltas.

Na margem esquerda há um carimbo girado de noventa graus, como o do arXiv, e na margem direita um rótulo girado no sentido contrário. Nenhum dos dois faz parte do texto corrido.

# Tabela em paisagem

A tabela abaixo é larga e por isso foi posta numa página em paisagem.

| Produtor    | Rotação   | Caixa     | Resultado            |
|-------------|-----------|-----------|----------------------|
| LaTeX       | 90 graus  | MediaBox  | em pé                |
| Typst       | nenhuma   | CropBox   | sem rotação          |
| LibreOffice | 180 graus | deslocada | de cabeça para baixo |
| Chrome      | 270 graus | MediaBox  | em pé                |

Depois da tabela, um parágrafo curto fecha a página em paisagem.

# Página de cabeça para baixo

Este parágrafo existe para medir o que o PDFium entrega quando a página tem uma rotação. A ordem de leitura esperada é a de quem lê a página em pé, de cima para baixo e da esquerda para a direita, sem letras soltas.

# Rotação de 270 graus

Este parágrafo existe para medir o que o PDFium entrega quando a página tem uma rotação. A ordem de leitura esperada é a de quem lê a página em pé, de cima para baixo e da esquerda para a direita, sem letras soltas.

# Página girada pelo leitor

Esta página foi girada num visualizador e salva assim: o conteúdo é o de uma página comum, e só a entrada Rotate mudou. Quem a abre vê o texto de lado, mas o texto em si continua em pé no seu próprio sistema.

# Caixa deslocada

A MediaBox desta página começa em cem pontos à direita e cinquenta acima da origem. As coordenadas do texto não começam em zero.

# Área recortada

Só o que está dentro da CropBox aparece na tela e na impressão. As marcas de corte e a etiqueta da gráfica ficam fora dela.

# Cabeçalhos girados

Os cabeçalhos das colunas numéricas estão girados de noventa graus.

| Método  | Precisão | Revocação | Medida F |
|---------|---------:|----------:|---------:|
| Lexical |     0,71 |      0,65 |     0,68 |
| Posição |     0,80 |      0,73 |     0,76 |
| Faixas  |     0,90 |      0,86 |     0,88 |

O parágrafo depois da tabela volta ao texto horizontal.

# Tudo junto

MediaBox deslocada, CropBox menor e rotação de 270 graus na mesma página.

# Paisagem pelo cm

Uma tabela larga girada sem a entrada Rotate: só a matriz do conteúdo gira.

| Produtor    | Rotação   | Caixa     | Resultado            |
|-------------|-----------|-----------|----------------------|
| LaTeX       | 90 graus  | MediaBox  | em pé                |
| Typst       | nenhuma   | CropBox   | sem rotação          |
| LibreOffice | 180 graus | deslocada | de cabeça para baixo |
| Chrome      | 270 graus | MediaBox  | em pé                |

O leitor precisa virar a cabeça para ler esta página.
