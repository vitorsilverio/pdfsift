<!-- pdfsift: source=libreoffice-tagged.pdf pages=1-5/5 -->
<!-- page: 1 -->
# Colunas Estreitas, Hifenização e Ligaduras

Projeto pdfsift

Este documento é composto em duas colunas estreitas para forçar a hifenização no fim das linhas, exercitar ligaduras tipográficas e criar um desafio de ordem de leitura. O título e este resumo ocupam a largura inteira da página, acima das colunas.

# Introdução

A extração de texto de um arquivo PDF parece simples até o primeiro documento em duas colunas. Quem ordena os caracteres apenas de cima para baixo mistura as linhas da primeira coluna com as da segunda e produz um texto incompreensível. A ordem de leitura correta exige que a primeira coluna seja lida inteira antes da segunda, e que a continuação de um parágrafo seja encontrada no topo da coluna seguinte ou da página seguinte.

As colunas estreitas também obrigam o compositor tipográfico a dividir palavras longas. Desenvolvimento, responsabilidade, interoperabilidade, internacionalização, extraordinariamente, aproximadamente, consequentemente e correspondência são candidatas naturais à divisão silábica, porque raramente cabem inteiras no espaço que sobra no fim de uma linha justificada.

# Hifenização tipográfica

A hifenização é um recurso de apresentação. O autor escreveu a palavra inteira, e foi o programa de composição que decidiu quebrá-la em duas partes para equilibrar os espaços entre as palavras. No Markdown extraído, cada palavra deve voltar a aparecer inteira, sem o hífen e sem a quebra de linha. Para isso é preciso saber se o hífen no fim da linha foi inserido pelo compositor ou se já fazia parte do texto original.

<!-- page: 2 -->
Os padrões de hifenização do português seguem a divisão silábica: des-en-vol-vi-men-to, res-pon-sa-bi-li-da-de, ca-rac-te-rís-ti-ca. Os dígrafos rr e ss são separados, como em car-ro e pas-sa-gem, enquanto ch, lh e nh nunca são divididos. Um programa que conhece essas regras consegue quebrar quase qualquer palavra longa, e por isso as colunas estreitas em português produzem muitos hífens de composição.

Alguns produtores marcam o hífen de composição de um jeito especial. O Unicode tem o hífen condicional, o caractere U+00AD, que só aparece quando a palavra é quebrada no fim da linha. Outros produtores simplesmente desenham um hífen comum, idêntico ao de uma palavra composta, e a diferença só pode ser inferida pelo contexto. A palavra hipertextografiamente contém hífens condicionais escritos pelo próprio autor na fonte deste documento.

# Palavras compostas

O português usa o hífen em muitas palavras compostas e locuções. Sejam bem-vindos ao estudo de casos como guarda-chuva, auto-observação, arco-íris, segunda-feira, pré-requisito, micro-ondas, ex-presidente, pós-graduação, contra-ataque, anti-inflamatório, couve-flor e beija-flor. Em todos eles o hífen pertence à palavra e deve ser preservado mesmo quando cai exatamente no fim de uma linha.

Há ainda os pronomes ligados ao verbo por hífen, muito frequentes na escrita formal: disse-lhe, fazê-lo, encontrá-la, entregar-lhe-ia, dir-se-ia, vê-los-emos. Uma regra ingênua que apaga todo hífen no fim da linha juntaria fazê e lo em fazêlo, uma palavra que não existe. A tradição tipográfica portuguesa recomenda repetir o hífen no início da linha seguinte quando a quebra coincide com o hífen de uma palavra composta, escrevendo guarda- no fim de uma linha e -chuva no começo da outra, mas poucos programas fazem isso automaticamente.

<!-- page: 3 -->
Também aparecem hífens em intervalos numéricos e em códigos, como nas páginas 120-135, no padrão ISO-8859-1 e na norma ABNT NBR-6023. Esses casos raramente são divididos pelo compositor, mas um extrator precisa tratá-los com o mesmo cuidado que as palavras compostas.

# Ligaduras

Uma ligadura é um único glifo que substitui uma sequência de letras. As fontes clássicas, como a Latin Modern usada pelo LaTeX, desenham fi, fl, ff, ffi e ffl como glifos próprios, para evitar que o pingo do i colida com o gancho do f. Palavras como ficha, fluxo, eficiência, afinidade, flexível, reflexão, suficiente, configuração, oficina, influência, conflito e superfície exercitam essas ligaduras. Termos emprestados do inglês, como buffer, offset, staff, office, efficient, traffic, waffle e shuffle, completam o repertório com ff, ffi e ffl.

Quando o PDF guarda uma ligadura, o texto extraído pode trazer o caractere U+FB01 no lugar de fi, ou pode trazer as duas letras separadas, se o produtor registrou essa correspondência no mapa ToUnicode da fonte. No pior caso, a ligadura não tem correspondência nenhuma e a palavra perde letras. Em todos os casos, o Markdown final precisa conter fi, fl, ff, ffi e ffl como letras comuns, para que a busca por eficiência encontre a palavra.

# Ordem de leitura

O parágrafo a seguir é deliberadamente longo, para que comece no fim de uma coluna e continue no topo da coluna seguinte e, se possível, na página seguinte. A fronteira entre colunas não é uma fronteira de parágrafo: um extrator que trate cada coluna como um bloco fechado vai quebrar a frase no meio.

<!-- page: 4 -->
Imagine um arquivo que descreve, ao longo de várias páginas, a configuração de um sistema de interoperabilidade entre instituições, com responsabilidades distribuídas, procedimentos administrativos extraordinariamente detalhados e uma quantidade considerável de referências cruzadas entre seções, anexos e tabelas, de modo que cada parágrafo dependa do anterior e a leitura fora de ordem torne o conjunto incompreensível; nesse arquivo, a primeira coluna termina no meio de uma frase sobre a certificação dos participantes, a segunda coluna retoma exatamente a mesma frase e prossegue com a descrição dos mecanismos de autenticação, de autorização e de auditoria, e a página seguinte continua a explicação com os prazos de implementação, os critérios de aceitação e as consequências do descumprimento, sem que nenhum título ou espaço adicional sinalize essas passagens; somente a geometria das linhas, a largura das colunas e a ausência de recuo na primeira linha da coluna seguinte indicam que se trata do mesmo parágrafo, e é exatamente esse tipo de evidência que o pdfsift precisa aprender a combinar para reconstruir o texto na ordem em que o autor o escreveu, sem misturar a primeira coluna com a segunda e sem inventar parágrafos onde existe apenas uma mudança de coluna ou de página.

Depois do parágrafo longo, um parágrafo curto confirma que a sequência foi preservada.

# Conclusão

Colunas estreitas reúnem três dificuldades em um só documento: a ordem de leitura, a hifenização de composição e as ligaduras. Comparar a extração com esta fonte, produtor por produtor, mostra quais sinais são confiáveis e quais precisam de heurísticas. O objetivo final é um texto em que nenhuma palavra fique partida, nenhuma ligadura perca letras e nenhuma linha troque de lugar com a vizinha.

<!-- page: 5 -->
