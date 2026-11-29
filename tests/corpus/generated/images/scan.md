---
lang: pt-BR
pagestyle: empty
---

Esta página foi digitalizada. Ela chegou ao PDF como uma única imagem do tamanho da folha, sem nenhum caractere de texto, como acontece quando alguém passa um documento impresso pelo scanner de um escritório.

Um extrator que lê apenas o texto do PDF não encontra nada aqui. O comportamento esperado do pdfsift é reconhecer que a página é uma imagem que cobre a folha inteira, gravar essa imagem e avisar que o conteúdo só pode ser lido com reconhecimento óptico de caracteres, que fica fora do escopo do projeto.

Alguns programas de digitalização acrescentam uma camada de texto invisível sobre a imagem, produzida por reconhecimento óptico. O texto existe no PDF, com as posições das palavras, mas usa o modo de renderização 3, que não desenha nada na página. Nesse caso, o texto pode ser extraído normalmente, e a imagem de fundo vira um detalhe.

Acentos e cedilhas aparecem aqui de propósito: ação, coração, órgão, pêssego, saúde, índice, você, à toa.
