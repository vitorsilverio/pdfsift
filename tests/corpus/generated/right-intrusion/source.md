---
title: Intrusão pela direita
lang: pt-BR
---

# Introdução

Este documento existe para testar a detecção de colunas quando uma tabela larga, posta acima das duas colunas, tem células que entram na medianiz pela coluna da direita. A tabela não tem réguas horizontais, de modo que nenhum traço vetorial denuncia a sua extensão, e as células da esquerda terminam antes da borda justificada da primeira coluna.

```{=latex}
\begin{table*}[t]
\caption{Resultados por método, sem réguas, com as células da direita começando dentro da medianiz.}
\newlength{\celula}\setlength{\celula}{\columnwidth}\addtolength{\celula}{-2em}%
\newlength{\salto}\setlength{\salto}{\columnsep}\addtolength{\salto}{2em}\addtolength{\salto}{-8pt}%
\noindent\begin{tabular}{@{}p{\celula}@{\hspace{\salto}}lll@{}}
\textbf{Método} & \textbf{Precisão} & \textbf{Revocação} & \textbf{Medida F} \tabularnewline
Linha de base lexical & 0,712 & 0,654 & 0,682 \tabularnewline
Regras de posição & 0,801 & 0,733 & 0,765 \tabularnewline
Agrupamento por linhas & 0,843 & 0,790 & 0,816 \tabularnewline
Faixas vazias verticais & 0,902 & 0,861 & 0,881 \tabularnewline
Faixas com réguas & 0,915 & 0,872 & 0,893 \tabularnewline
Combinação final & 0,934 & 0,897 & 0,915 \tabularnewline
\end{tabular}
\end{table*}
```

O texto que segue é prosa comum, justificada nas duas colunas, com parágrafos longos o bastante para que cada coluna tenha dezenas de linhas. A ordem de leitura esperada é a tabela inteira, de largura total, seguida da primeira coluna e depois da segunda, sem que nenhuma célula da tabela apareça no meio das colunas.

# Método

A detecção de medianizes procura faixas verticais vazias em todas as linhas da página. Uma faixa que se mantém vazia por muitas linhas, com texto dos dois lados, separa duas colunas. Quando uma tabela larga ocupa o alto da página e a sua lacuna interna coincide com a medianiz, a faixa continua vazia também nas linhas da tabela, e a tabela é cortada ao meio, com a metade esquerda lida junto da primeira coluna e a metade direita junto da segunda.

As réguas horizontais, quando existem, resolvem o caso: uma régua que atravessa a medianiz com folga dos dois lados parte a faixa entre as linhas que ela separa. Sem réguas, resta a geometria do texto. A borda justificada da coluna da esquerda é cruzada pelas células que passam dela, e esse sinal já é usado. Pela direita, a borda esquerda da segunda coluna é cruzada legitimamente por rótulos de referências pendurados, marcadores de lista e títulos, de modo que a regra precisa de outra referência.

A referência escolhida é o início mais à esquerda entre as linhas da coluna da direita que terminam na sua borda justificada. Essas linhas são prosa, e a prosa nunca começa antes da margem da sua coluna; rótulos pendurados e marcadores começam exatamente nessa margem, e as linhas que eles abrem também terminam na borda. Uma célula de tabela que começa antes dessa margem, por mais de três décimos de eme, invade a medianiz.

# Resultados

Nos documentos gerados com duas colunas e nos artigos reais do corpus, nenhuma linha da coluna da direita começa antes dessa referência, nem mesmo por cinco centésimos de eme. A regra, portanto, não muda nenhuma saída existente. No caso de teste, as seis linhas de dados e a linha de cabeçalho começam oito pontos antes da margem, e cada uma corta a faixa, que passa a valer apenas abaixo da tabela.

Os pedaços que sobram depois do corte são validados de novo: cada um precisa ter linhas suficientes com texto dos dois lados e colunas largas e cheias. Os pedaços dentro da tabela não passam nesse teste, e as linhas da tabela vão para uma banda de largura total, lida antes das colunas.

# Limitações

Uma tabela cujas linhas terminam exatamente na borda justificada da coluna da direita define, ela mesma, a referência, e não é detectada. A regra também depende de a coluna da direita ser justificada; texto alinhado só à esquerda não tem borda e não corta nada, que é o comportamento conservador desejado.

Por fim, quando a célula invade tanto a medianiz que a faixa livre fica mais estreita que o mínimo, a própria varredura já interrompe a faixa, e a regra nova não é necessária. O caso que ela cobre é o intermediário, em que a faixa sobrevive estreitada.

# Discussão

A medianiz de uma página em duas colunas é estreita: entre um e dois emes e meio nos documentos medidos. Os espaços entre palavras de uma linha justificada podem ser mais largos que isso, e por esse motivo a detecção nunca usa um limiar de lacuna numa linha isolada. O que separa uma medianiz de um rio de espaços é a persistência: a faixa vazia precisa atravessar muitas linhas seguidas, com texto dos dois lados.

Tabelas também produzem faixas vazias persistentes, uma por lacuna entre colunas da tabela. Quando a tabela está dentro de uma coluna, as suas faixas limitam a coluna e a página não é cortada ali. Quando a tabela ocupa a largura toda e uma das suas lacunas cai sobre a medianiz da página, a faixa da tabela e a medianiz se fundem, e só um sinal adicional permite separar a tabela das colunas.

Os sinais disponíveis são as réguas, a intrusão pela esquerda e, agora, a intrusão pela direita. Nenhum deles é necessário em todos os casos, e cada um é conservador: na dúvida, a faixa continua sendo medianiz, e o pior resultado é uma tabela lida em duas metades, que é o comportamento anterior.

# Trabalhos futuros

Resta o caso das linhas de dados que terminam exatamente na borda e começam exatamente na margem, como a primeira tabela do artigo de reconhecimento de fala do corpus, sem as suas réguas. Nesse caso nenhuma linha invade a medianiz, e só o cabeçalho, mais largo, denuncia a tabela. Cortar a faixa no cabeçalho não basta, porque as linhas de dados continuam dentro dela.

Uma saída seria propagar o corte às linhas vizinhas que compartilham a mesma estrutura de lacunas do cabeçalho, isto é, as linhas cujas faixas vazias coincidem com as da linha que invadiu. Outra seria usar a etapa de tabelas antes da detecção de colunas. As duas ideias mudam a ordem das etapas e ficam para depois, com dados que as justifiquem.

Também ficaria para depois o tratamento de páginas cujas colunas têm larguras diferentes, ou cuja coluna da direita é alinhada só à esquerda. Nesses casos a borda justificada não existe, e as duas regras de intrusão não se aplicam; restam as réguas, quando houver, e a validação das colunas por largura e preenchimento.

Por último, a medianiz pode ser invadida por uma figura desenhada sem form XObject, por uma equação larga ou por um bloco de código que passa da coluna. A mesma referência, a margem esquerda da prosa justificada, vale para esses casos, desde que eles comecem antes dela por mais de três décimos de eme, o que não foi observado no corpus.

# Conclusão

A regra nova usa uma referência que a prosa justificada fornece de graça: o início mais à esquerda das linhas que chegam à borda direita da coluna. Ela não depende do agrupamento mais populoso de inícios de linha, que numa lista de referências com recuo pendente é o recuo, e não a margem. Foi esse o erro da primeira versão simétrica da regra, que tirou as colunas de páginas inteiras de referências.

Com a referência certa, os rótulos pendurados, os marcadores de lista e os títulos começam exatamente na margem e não cruzam nada. Uma célula de tabela, uma equação ou uma figura que comece antes da margem cruza, e a linha onde isso acontece deixa de pertencer à medianiz. A mesma validação de antes decide se os pedaços restantes continuam sendo medianizes.

O custo da regra é pequeno: uma passagem pelas linhas da faixa candidata, depois de calculadas as bordas da coluna da direita. O risco também é pequeno, porque nenhuma linha de nenhum documento do corpus começa antes da referência, e a saída dos documentos existentes não muda.

Fica registrado, enfim, que a regra pela direita não substitui a pela esquerda nem as réguas. Cada uma enxerga um tipo de invasão, e uma tabela larga real costuma mostrar mais de um deles ao mesmo tempo, o que torna a detecção mais robusta do que qualquer sinal isolado.

Este parágrafo final existe apenas para encher a segunda coluna da segunda página, de modo que as duas colunas abaixo da tabela tenham linhas suficientes para que a medianiz seja reconhecida pela varredura. Sem ele, a coluna da direita teria poucas linhas, e a página seria lida como uma coluna só, o que esconderia o problema que o documento quer mostrar.

Mais um parágrafo de enchimento, pelo mesmo motivo: a medianiz precisa de pelo menos seis linhas com texto de cada lado, e as colunas precisam ser largas e cheias. A prosa justificada em português, com palavras longas e hifenização, garante as duas coisas com folga, e o documento fica pequeno o bastante para entrar no corpus sem pesar.
