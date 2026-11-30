---
title: Texto Rico, Links, Notas e Citações
author: Projeto pdfsift
lang: pt-BR
---

# Ênfase no texto corrido

Um extrator de PDF não recebe marcações de ênfase: recebe apenas glifos desenhados com fontes diferentes. Quando o autor escreve uma palavra em **negrito**, outra em *itálico* e uma terceira em ***negrito e itálico ao mesmo tempo***, o PDF guarda três fontes distintas, e o programa precisa reconhecer cada uma pelo nome da fonte. A ênfase pode cair no meio de uma frase, como em "a configuração **obrigatória** do servidor", ou numa única letra, como no *x* de uma fórmula.

Este parágrafo contém um trecho longo em itálico que começa aqui, *atravessa o fim da linha e continua na linha seguinte sem que o autor tenha marcado nada de especial no ponto da quebra*, e depois volta ao texto normal. Um extrator ingênuo fecharia a ênfase no fim da primeira linha e abriria outra no começo da segunda, produzindo dois trechos onde o autor escreveu um. O mesmo vale para o negrito: **este trecho em negrito também foi escrito para ser comprido o bastante para ocupar mais de uma linha da página**, e precisa sair como um único trecho.

**Este parágrafo inteiro está em negrito. Ele imita um aviso ou um resumo que o autor quis destacar do resto do texto. Um título também costuma ser curto e em negrito, mas este bloco tem várias linhas e termina com ponto final, o que o distingue de um título.**

O código em linha usa uma fonte monoespaçada: o comando `pdfsift dump` mostra os objetos de texto, a opção `--pages 2-3` restringe as páginas e a função `PdfPageText::chars()` devolve os caracteres. Nomes de arquivo, como `source.md`, também costumam aparecer assim.

A ênfase também aparece dentro de listas:

- um item com uma palavra em **negrito** no meio;
- um item com *itálico* e com `código` na mesma linha;
- ***um item inteiro em negrito e itálico***.

E dentro das células de uma tabela:

| Estilo | Exemplo | Observação |
|---|---|---|
| Negrito | **importante** | fonte com *Bold* no nome |
| Itálico | *ênfase* | fonte com *Italic* no nome |
| Código | `cargo test` | fonte monoespaçada |
| Misto | texto **forte** e *leve* | dois estilos na mesma célula |

# Links e referências cruzadas

Os links são anotações do PDF, retângulos clicáveis desenhados por cima do texto, e não fazem parte do fluxo de caracteres. O texto do link pode ser curto, como o [site do Pandoc](https://pandoc.org), ou pode ser o próprio endereço, como <https://www.example.com>. Um endereço comprido costuma ser quebrado no meio, porque não cabe no fim da linha, e a quebra não pode virar um espaço no texto extraído: <https://www.example.com/documentacao/manual-do-usuario/capitulo-12/secao-quatro/exemplos-de-configuracao-avancada.html?versao=2026&idioma=pt-BR>.

Às vezes o rótulo do link é uma frase inteira, como em [este link aponta para a especificação do formato PDF publicada como norma internacional](https://www.iso.org/standard/75839.html), e o retângulo clicável ocupa então duas linhas, com uma anotação por linha ou uma anotação só com vários retângulos. Um link interno não sai do documento: ele leva a outra parte do mesmo arquivo, como a [seção sobre citações](#citações-em-bloco) mais adiante ou a [seção de listas](#listas-longas).

As notas de rodapé são o caso mais comum de referência interna. Uma nota pode vir depois de uma palavra[^palavra] ou depois de uma pontuação, no fim da frase.[^pontuacao] O número da nota é desenhado menor e acima da linha de base, e um extrator precisa separá-lo da palavra para não produzir "palavra1".

[^palavra]: Esta nota está presa a uma palavra, sem pontuação entre a palavra e o número.

[^pontuacao]: Esta nota vem depois de um ponto final. Na tipografia brasileira é comum a chamada vir depois da pontuação; em outras tradições, antes.

# Citações em bloco

Uma citação curta, de um único parágrafo, costuma ser recuada dos dois lados e às vezes composta em corpo menor:

> A forma de um documento não está no arquivo: está na cabeça de quem o lê, e o arquivo guarda apenas pistas dessa forma.

Uma citação longa pode ter vários parágrafos. O recuo é o mesmo em todos eles, e o espaço entre os parágrafos da citação não pode ser confundido com o fim da citação:

> O primeiro parágrafo da citação apresenta a ideia. Ele é longo o suficiente para ocupar algumas linhas e mostrar que o recuo se mantém em todas elas, inclusive na última.
>
> O segundo parágrafo continua o raciocínio do primeiro. Só o recuo indica que ele ainda pertence à citação, porque não há aspas nem outra marca visível no começo da linha.
>
> --- Autor Fictício, *Tratado sobre Documentos*, 2026

Uma citação pode conter outra citação, com um recuo maior para o trecho interno:

> O revisor respondeu ao comentário do autor com estas palavras:
>
> > Uma citação dentro de outra citação é rara, mas acontece em respostas de correio eletrônico e em textos jurídicos.
>
> E acrescentou que o recuo duplo era a única pista da estrutura.

Depois da citação, o texto volta à margem normal. Este parágrafo serve para marcar o fim do bloco e tem uma nota de rodapé com dois parágrafos.[^dois-paragrafos]

[^dois-paragrafos]: Primeiro parágrafo da nota. Notas longas aparecem em textos acadêmicos e jurídicos.

    Segundo parágrafo da mesma nota. Ele precisa ficar junto do primeiro, e não ser lido como texto do corpo nem como uma nota nova.

# Listas longas

Uma lista com marcadores e itens aninhados, comprida o bastante para atravessar a quebra de página:

- Produtores que geram PDF com tags:
    - Typst, sempre;
    - Chrome, ao imprimir como PDF;
    - LibreOffice, quando a opção de PDF marcado está ligada.
- Produtores que geram PDF sem tags:
    - LuaLaTeX, na configuração padrão;
    - LibreOffice, na configuração padrão;
    - muitos geradores de relatórios antigos.
- Sinais que todo PDF oferece:
    - a posição de cada caractere;
    - o nome e o tamanho da fonte;
    - os traços e retângulos desenhados.
- Sinais que só alguns PDFs oferecem:
    - o sumário;
    - os rótulos das listas na árvore de tags;
    - o texto alternativo das imagens.
- Sinais que exigem cuidado:
    - o peso da fonte informado pelo PDFium;
    - a ordem dos objetos no fluxo de conteúdo;
    - os espaços gerados entre as palavras.
- Produtores que ainda não estão no corpus:
    - Microsoft Word;
    - Adobe InDesign;
    - geradores de faturas e extratos.

Nos PDFs com tags, cada lista vira um elemento `L`, cada item um `LI`, e dentro do item o rótulo (`Lbl`) fica separado do corpo (`LBody`). Nos PDFs sem tags, o marcador é só mais um objeto de texto à esquerda, e a hierarquia dos itens aninhados precisa ser deduzida do recuo de cada linha, que muda de um produtor para outro.

Uma lista numerada comprida tende a atravessar a quebra de página, e a numeração precisa continuar na página seguinte:

1. Abrir o arquivo e verificar se ele é realmente um PDF.
2. Ler a tabela de referências cruzadas e localizar o catálogo.
3. Percorrer a árvore de páginas e contar as páginas.
4. Verificar se o documento está criptografado e pedir a senha quando for preciso, sem tentar adivinhá-la.
5. Verificar se o documento tem uma árvore de estrutura (tags).
6. Ler o sumário (*outline*), quando existir.
7. Extrair os caracteres de cada página com as suas caixas.
8. Agrupar os caracteres em palavras pela distância entre eles.
9. Agrupar as palavras em linhas pela linha de base, e não pela sobreposição das caixas, que no LaTeX são mais altas que o espaçamento entre as linhas.
10. Remover cabeçalhos, rodapés e números de página.
11. Detectar as colunas como faixas verticais vazias.
12. Agrupar as linhas em blocos pelo espaçamento vertical.
13. Reconhecer as páginas digitalizadas, que não têm camada de texto.
14. Classificar os blocos em títulos, parágrafos, listas e tabelas.
15. Separar as notas de rodapé do corpo do texto e associar cada nota à sua chamada.
16. Reconhecer as citações em bloco pelo recuo.
17. Juntar as palavras hifenizadas no fim da linha.
18. Preservar os hífens das palavras compostas.
19. Extrair as imagens e as legendas.
20. Renderizar os gráficos vetoriais como imagens.
21. Marcar a ênfase com asteriscos, sem abrir e fechar a marcação a cada linha.
22. Escrever os links com os seus endereços.
23. Escrever o Markdown na ordem de leitura.
24. Avisar o usuário, em uma linha, sobre tudo o que não foi possível extrair.

Este parágrafo vem logo depois da lista, sem título nem frase de transição entre eles. Só a geometria indica que ele não é a continuação do último item: o recuo volta à margem e não há marcador.

Uma lista com itens de vários parágrafos:

1.  O primeiro item tem um parágrafo de abertura.

    E um segundo parágrafo, recuado como o item, que pertence ao mesmo item e não é um parágrafo solto do corpo do texto.

2.  O segundo item também tem dois parágrafos.

    O segundo parágrafo deste item tem uma nota de rodapé.[^item]

3.  O terceiro item tem um parágrafo só.

[^item]: Uma nota chamada de dentro de um item de lista.

# Hifenização e hífens reais

Esta seção tem palavras longas para que o compositor as divida no fim da linha: a interoperabilidade dos documentos digitais depende da responsabilidade dos desenvolvedores, da disponibilidade de especificações públicas e da compatibilidade entre implementações independentes, características extraordinariamente difíceis de garantir simultaneamente. A internacionalização e a acessibilidade completam o conjunto de requisitos.

Palavras compostas têm hífen próprio, que deve ser preservado mesmo quando cai no fim da linha: guarda-chuva, segunda-feira, pré-requisito, micro-ondas, pós-graduação, contra-ataque, anti-inflamatório, couve-flor, beija-flor, arco-íris e bem-te-vi. Os pronomes ligados ao verbo também usam hífen: disse-lhe, fazê-lo, encontrá-la e entregar-lhe-ia. Outros exemplos frequentes em textos jornalísticos são quebra-cabeça, recém-chegado, vice-presidente, ex-aluno, primeiro-ministro, norte-americano e luso-brasileiro.

# Notas em várias páginas

As notas desta seção estão em outra página, longe das primeiras. Duas notas podem aparecer no mesmo parágrafo, uma aqui[^mesmo1] e outra logo adiante,[^mesmo2] e cada uma precisa ser associada ao seu número. A numeração continua a das seções anteriores em quase todos os produtores, mas no LaTeX deste documento ela recomeça em cada seção, como em livros que numeram as notas por capítulo.

Uma última nota fecha o documento e mostra que o rodapé da última página também precisa ser separado do corpo do texto.[^ultima]

[^mesmo1]: Primeira de duas notas no mesmo parágrafo.

[^mesmo2]: Segunda de duas notas no mesmo parágrafo, chamada depois de uma vírgula.

[^ultima]: A última nota do documento. Ela tem um link para o [repositório do Typst](https://github.com/typst/typst) e uma palavra em *itálico*.
