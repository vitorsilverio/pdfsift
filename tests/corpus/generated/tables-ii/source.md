---
title: Tabelas II
author: Projeto pdfsift
lang: pt-BR
---

<!--
Gabarito. Depois de cada tabela, um comentário "esperado" traz a saída que o pdfsift
deve dar (decisões 0006 e 0009): a legenda como parágrafo logo antes da tabela, com o
texto original, e a tabela achatada (valor da célula mesclada repetido; cabeçalho em
dois níveis juntado com " / "). A linha "prefixo" diz que texto cada produtor põe antes
da legenda (LaTeX e Typst numeram sozinhos; nas tabelas da classe "abaixo" os quatro
numeram). Os números das tabelas são fictícios ou arredondados (dados ilustrativos).
As classes das divs (fios, sem-fios, abaixo, duas-colunas, larga) são aplicadas por
tabelas.lua, chrome.css e libreoffice-odt.py; ver o achado 033.
-->

# Cabeçalho em dois níveis

Muitas tabelas agrupam colunas sob um rótulo comum. O rótulo fica centrado sobre o grupo, numa linha de cabeçalho própria, e a linha de baixo traz o nome de cada coluna. A primeira célula do cabeçalho ocupa as duas linhas.

::: fios
+--------------+-----------+----------+-----------+----------+
| Região       | População (mil hab.) | Área urbana (km²)    |
|              +-----------+----------+-----------+----------+
|              | 2010      | 2022     | 2010      | 2022     |
+:=============+:=========:+:========:+:=========:+:========:+
| Norte        | 15.864    | 17.355   | 2.112     | 2.708    |
+--------------+-----------+----------+-----------+----------+
| Nordeste     | 53.082    | 54.658   | 9.871     | 11.243   |
+--------------+-----------+----------+-----------+----------+
| Sudeste      | 80.364    | 84.848   | 18.430    | 20.115   |
+--------------+-----------+----------+-----------+----------+
| Sul          | 27.386    | 29.933   | 7.906     | 9.012    |
+--------------+-----------+----------+-----------+----------+
| Centro-Oeste | 14.058    | 16.287   | 948       | 4.391    |
+--------------+-----------+----------+-----------+----------+

Table: População e área urbana por região (dados ilustrativos).
:::

<!-- esperado:
prefixo: LaTeX e Typst "Tabela 1:"; LibreOffice e Chrome nenhum.
População e área urbana por região (dados ilustrativos).

| Região | População (mil hab.) / 2010 | População (mil hab.) / 2022 | Área urbana (km²) / 2010 | Área urbana (km²) / 2022 |
|:---|:---:|:---:|:---:|:---:|
| Norte | 15.864 | 17.355 | 2.112 | 2.708 |
| Nordeste | 53.082 | 54.658 | 9.871 | 11.243 |
| Sudeste | 80.364 | 84.848 | 18.430 | 20.115 |
| Sul | 27.386 | 29.933 | 7.906 | 9.012 |
| Centro-Oeste | 14.058 | 16.287 | 948 | 4.391 |
-->

A mesma estrutura aparece sem nenhum fio na tabela seguinte. Os grupos têm tamanhos diferentes: três colunas de matrículas e duas de aprovação. Só a posição do rótulo, centrado sobre as colunas do grupo, diz quais colunas ele abrange.

::: {.sem-fios .abaixo}
+--------------------------+--------+--------+--------+---------+---------+
| Escola                   | Matrículas               | Aprovação (%)     |
|                          +--------+--------+--------+---------+---------+
|                          | Manhã  | Tarde  | Noite  | 2023    | 2024    |
+:=========================+:======:+:======:+:======:+:=======:+:=======:+
| E. E. Ipê-Amarelo        | 412    | 385    | 120    | 91,2    | 93,5    |
+--------------------------+--------+--------+--------+---------+---------+
| E. M. Rio Doce           | 298    | 301    | 0      | 88,7    | 90,1    |
+--------------------------+--------+--------+--------+---------+---------+
| Colégio Vale Verde       | 1.050  | 974    | 233    | 95,0    | 94,8    |
+--------------------------+--------+--------+--------+---------+---------+
| E. E. Professora Aurora  | 87     | 64     | 41     | 79,4    | 83,0    |
+--------------------------+--------+--------+--------+---------+---------+

Table: Matrículas por turno e taxa de aprovação em quatro escolas.
:::

<!-- esperado:
prefixo: "Tabela 2:" nos quatro produtores (legenda abaixo da tabela no PDF).
Tabela 2: Matrículas por turno e taxa de aprovação em quatro escolas.

| Escola | Matrículas / Manhã | Matrículas / Tarde | Matrículas / Noite | Aprovação (%) / 2023 | Aprovação (%) / 2024 |
|:---|:---:|:---:|:---:|:---:|:---:|
| E. E. Ipê-Amarelo | 412 | 385 | 120 | 91,2 | 93,5 |
| E. M. Rio Doce | 298 | 301 | 0 | 88,7 | 90,1 |
| Colégio Vale Verde | 1.050 | 974 | 233 | 95,0 | 94,8 |
| E. E. Professora Aurora | 87 | 64 | 41 | 79,4 | 83,0 |
-->

# Células mescladas no corpo

No corpo da tabela, a mescla mais comum é a da primeira coluna: o nome do grupo aparece uma vez e vale para várias linhas. Aqui também há uma mescla na segunda coluna e uma célula que ocupa três colunas.

::: fios
+----------+-------------+-----------+---------+-----------+
| Campus   | Curso       | Turno     | Vagas   | Inscritos |
+:=========+:============+:==========+========:+==========:+
| Centro   | Direito     | Manhã     | 60      | 412       |
|          |             +-----------+---------+-----------+
|          |             | Noite     | 40      | 388       |
|          +-------------+-----------+---------+-----------+
|          | Medicina    | Integral  | 50      | 1.905     |
+----------+-------------+-----------+---------+-----------+
| Norte    | Enfermagem  | Noite     | 45      | 233       |
|          +-------------+-----------+---------+-----------+
|          | Pedagogia   | sem oferta em 2024              |
+----------+-------------+-----------+---------+-----------+
| Sul      | Agronomia   | Integral  | 45      | 197       |
+----------+-------------+-----------+---------+-----------+

Table: Vagas e inscritos por campus e curso no vestibular de 2024.
:::

<!-- esperado:
prefixo: LaTeX e Typst "Tabela 3:"; LibreOffice e Chrome nenhum.
Vagas e inscritos por campus e curso no vestibular de 2024.

| Campus | Curso | Turno | Vagas | Inscritos |
|:---|:---|:---|---:|---:|
| Centro | Direito | Manhã | 60 | 412 |
| Centro | Direito | Noite | 40 | 388 |
| Centro | Medicina | Integral | 50 | 1.905 |
| Norte | Enfermagem | Noite | 45 | 233 |
| Norte | Pedagogia | sem oferta em 2024 | sem oferta em 2024 | sem oferta em 2024 |
| Sul | Agronomia | Integral | 45 | 197 |
-->

Sem fios, as mesmas mesclas ficam muito mais difíceis de ver. Na tabela abaixo, a etapa 1 e a equipe responsável por ela ocupam duas linhas, e o período da revisão ainda não tem datas.

::: {.sem-fios .abaixo}
+-------+---------------+--------+--------+-------------+
| Etapa | Atividade     | Início | Fim    | Responsável |
+:======+:==============+:=======+:=======+:============+
| 1     | Levantamento  | 03/02  | 14/02  | Equipe A    |
|       +---------------+--------+--------+             |
|       | Digitalização | 17/02  | 28/03  |             |
+-------+---------------+--------+--------+-------------+
| 2     | Revisão       | a definir       | Equipe B    |
+-------+---------------+--------+--------+-------------+
| 3     | Publicação    | 07/04  | 11/04  | Comunicação |
+-------+---------------+--------+--------+-------------+

Table: Cronograma da digitalização do arquivo municipal.
:::

<!-- esperado:
prefixo: "Tabela 4:" nos quatro produtores (legenda abaixo da tabela no PDF).
Sem tags e sem fios, a decisão 0009 aceita o bloco de layout no lugar desta grade.
Tabela 4: Cronograma da digitalização do arquivo municipal.

| Etapa | Atividade | Início | Fim | Responsável |
|:---|:---|:---|:---|:---|
| 1 | Levantamento | 03/02 | 14/02 | Equipe A |
| 1 | Digitalização | 17/02 | 28/03 | Equipe A |
| 2 | Revisão | a definir | a definir | Equipe B |
| 3 | Publicação | 07/04 | 11/04 | Comunicação |
-->

# Legendas

Uma legenda pode vir acima ou abaixo da tabela, com ou sem número. O texto corrido também cita tabelas pelo número, às vezes logo no começo do parágrafo, e esse parágrafo não é uma legenda.

| Combustível       | Preço médio (R\$/L) | Variação no ano |
|:------------------|--------------------:|----------------:|
| Gasolina comum    |                6,12 |          +4,3 % |
| Etanol hidratado  |                4,05 |          −1,8 % |
| Óleo diesel S10   |                5,98 |          +2,1 % |
| Gás natural (m³)  |                4,71 |          +0,6 % |

Table: Preços médios de combustíveis no varejo em dezembro.

<!-- esperado:
prefixo: LaTeX e Typst "Tabela 5:"; LibreOffice e Chrome nenhum.
Preços médios de combustíveis no varejo em dezembro.

| Combustível | Preço médio (R$/L) | Variação no ano |
|:---|---:|---:|
| Gasolina comum | 6,12 | +4,3 % |
| Etanol hidratado | 4,05 | −1,8 % |
| Óleo diesel S10 | 5,98 | +2,1 % |
| Gás natural (m³) | 4,71 | +0,6 % |
-->

Tabela 5 mostra que o etanol foi o único combustível que ficou mais barato no ano. Este parágrafo começa como uma legenda, mas é texto corrido: vem depois da tabela, é justificado como os outros e tem várias frases. A queda se explica pela safra recorde de cana-de-açúcar e pela demanda menor nos meses de chuva.

Tabela 6 resume os prazos de entrega por região, contados em dias úteis a partir da confirmação do pagamento. A legenda verdadeira dessa tabela fica abaixo dela, e este parágrafo, logo acima, é só texto que cita a tabela pelo número.

::: abaixo
| Região       | Prazo mínimo | Prazo máximo |
|:-------------|-------------:|-------------:|
| Sudeste      |            2 |            5 |
| Sul          |            3 |            6 |
| Nordeste     |            5 |           10 |
| Norte        |            7 |           15 |

Table: Prazos de entrega em dias úteis.
:::

<!-- esperado:
prefixo: "Tabela 6:" nos quatro produtores (legenda abaixo da tabela no PDF).
O parágrafo "Tabela 6 resume…" continua parágrafo, antes da legenda.
Tabela 6: Prazos de entrega em dias úteis.

| Região | Prazo mínimo | Prazo máximo |
|:---|---:|---:|
| Sudeste | 2 | 5 |
| Sul | 3 | 6 |
| Nordeste | 5 | 10 |
| Norte | 7 | 15 |
-->

::: duas-colunas

# Tabelas em duas colunas

Em artigos de duas colunas, uma tabela estreita cabe dentro de uma coluna e o texto da outra coluna continua ao lado dela. Já uma tabela larga ocupa a largura das duas colunas, em geral no alto da página, e atravessa a medianiz, o espaço em branco entre as colunas.

Um detector de colunas que procura faixas verticais vazias encontra a medianiz no texto, mas dentro da tabela larga essa faixa pode estar ocupada por uma célula ou, pior, pode coincidir com o espaço entre duas colunas da própria tabela. Sem fios, nada mostra que a tabela continua do outro lado.

Em PDF não existe tabela. O arquivo guarda apenas instruções de desenho: escreva estes caracteres nesta posição, trace uma linha daqui até ali. A grade, as linhas e as colunas que o leitor vê precisam ser reconstruídas a partir dessas instruções, e cada programa que gera PDF as escreve de um jeito diferente.

Alguns produtores desenham fios entre todas as células, outros só três réguas horizontais, e muitos não desenham fio nenhum. Alguns marcam a estrutura com etiquetas lógicas, que dizem quais caracteres formam uma célula e quantas colunas ela ocupa; a maioria dos arquivos antigos não tem etiqueta alguma.

| Sigla | Grandeza        | Unidade   |
|:------|:----------------|:----------|
| m     | comprimento     | metro     |
| kg    | massa           | quilograma |
| s     | tempo           | segundo   |
| K     | temperatura     | kelvin    |

Table: Unidades de base do Sistema Internacional.

<!-- esperado:
prefixo: LaTeX e Typst "Tabela 7:"; LibreOffice e Chrome nenhum.
Unidades de base do Sistema Internacional.

| Sigla | Grandeza | Unidade |
|:---|:---|:---|
| m | comprimento | metro |
| kg | massa | quilograma |
| s | tempo | segundo |
| K | temperatura | kelvin |
-->

A tabela seguinte compara quatro métodos de detecção de tabelas em dois cenários de ruído. Cada cenário tem três medidas: precisão, revocação e a média harmônica das duas. É o formato mais comum em artigos científicos, com fios só no alto, no fim e sob os rótulos dos grupos.

::: larga
+----------------------+------+------+------+------+------+------+
| Método               | Ruído leve         | Ruído forte        |
|                      +------+------+------+------+------+------+
|                      | P    | R    | F1   | P    | R    | F1   |
+:=====================+:====:+:====:+:====:+:====:+:====:+:====:+
| Faixas vazias (base) | 0,91 | 0,84 | 0,87 | 0,72 | 0,61 | 0,66 |
+----------------------+------+------+------+------+------+------+
| Faixas e fios        | 0,95 | 0,88 | 0,91 | 0,83 | 0,70 | 0,76 |
+----------------------+------+------+------+------+------+------+
| Faixas e tags        | 0,97 | 0,93 | 0,95 | 0,90 | 0,85 | 0,87 |
+----------------------+------+------+------+------+------+------+
| Tags, fios e faixas  | 0,98 | 0,95 | 0,96 | 0,92 | 0,89 | 0,90 |
+----------------------+------+------+------+------+------+------+

Table: Precisão (P), revocação (R) e F1 da detecção de tabelas em dois cenários de ruído.
:::

<!-- esperado:
prefixo: LaTeX e Typst "Tabela 8:"; LibreOffice e Chrome nenhum.
Precisão (P), revocação (R) e F1 da detecção de tabelas em dois cenários de ruído.

| Método | Ruído leve / P | Ruído leve / R | Ruído leve / F1 | Ruído forte / P | Ruído forte / R | Ruído forte / F1 |
|:---|:---:|:---:|:---:|:---:|:---:|:---:|
| Faixas vazias (base) | 0,91 | 0,84 | 0,87 | 0,72 | 0,61 | 0,66 |
| Faixas e fios | 0,95 | 0,88 | 0,91 | 0,83 | 0,70 | 0,76 |
| Faixas e tags | 0,97 | 0,93 | 0,95 | 0,90 | 0,85 | 0,87 |
| Tags, fios e faixas | 0,98 | 0,95 | 0,96 | 0,92 | 0,89 | 0,90 |
-->

Os números da tabela larga mostram a vantagem das tags quando o ruído aumenta: as faixas vazias sozinhas perdem quase vinte pontos de F1, enquanto a combinação com tags perde só seis. Com fios, o ganho é menor, porque muitos documentos não desenham fio nenhum.

Quando a tabela larga fica no alto da página, as duas colunas de texto começam logo abaixo dela. A ordem de leitura então é a tabela inteira, depois a coluna da esquerda e por fim a coluna da direita. Se o detector de colunas cortar a tabela ao meio, a metade direita da tabela vai parar no meio do texto da coluna da direita, e as linhas da tabela perdem o sentido.

A última tabela também é larga, mas não tem fio algum, e a legenda fica abaixo dela. Algumas colunas caem exatamente sobre a medianiz das colunas de texto da página.

::: {.larga .sem-fios .abaixo}
| Município          | UF | População 2010 | População 2022 | Variação (%) | Área (km²) | Densidade (hab./km²) |
|:-------------------|:---|---------------:|---------------:|-------------:|-----------:|---------------------:|
| Vale do Ipê        | MG |         12.408 |         13.917 |        +12,2 |      412,6 |                 33,7 |
| Serra Alta         | SC |          8.215 |          7.904 |         −3,8 |      198,0 |                 39,9 |
| Porto das Garças   | PA |         31.770 |         36.052 |        +13,5 |    2.884,1 |                 12,5 |
| Lagoa Funda        | PB |          5.603 |          5.511 |         −1,6 |       96,3 |                 57,2 |
| Campo Belo do Sul  | RS |         19.340 |         20.126 |         +4,1 |      731,8 |                 27,5 |

Table: População e densidade de cinco municípios fictícios.
:::

<!-- esperado:
prefixo: "Tabela 9:" nos quatro produtores (legenda abaixo da tabela no PDF).
Tabela 9: População e densidade de cinco municípios fictícios.

| Município | UF | População 2010 | População 2022 | Variação (%) | Área (km²) | Densidade (hab./km²) |
|:---|:---|---:|---:|---:|---:|---:|
| Vale do Ipê | MG | 12.408 | 13.917 | +12,2 | 412,6 | 33,7 |
| Serra Alta | SC | 8.215 | 7.904 | −3,8 | 198,0 | 39,9 |
| Porto das Garças | PA | 31.770 | 36.052 | +13,5 | 2.884,1 | 12,5 |
| Lagoa Funda | PB | 5.603 | 5.511 | −1,6 | 96,3 | 57,2 |
| Campo Belo do Sul | RS | 19.340 | 20.126 | +4,1 | 731,8 | 27,5 |
-->

O texto continua depois das tabelas largas, de novo em duas colunas. Um leitor humano percebe sem esforço que a tabela atravessa a página inteira, porque os números de cada linha formam uma sequência e o cabeçalho está centrado sobre todas as colunas. Um programa precisa reconstruir essa mesma evidência a partir das posições dos caracteres.

Por isso o documento termina com mais alguns parágrafos de texto corrido, para que as duas colunas tenham conteúdo abaixo das tabelas e a medianiz apareça com clareza na parte de baixo da página, onde não há tabela nenhuma.

O último parágrafo repete a ideia central: uma tabela que cruza a medianiz não pode ser cortada ao meio pelo detector de colunas, e uma legenda só é legenda quando está junto da tabela e tem o estilo de legenda, não quando um parágrafo comum começa com a palavra tabela seguida de um número.

Resta lembrar que as legendas também variam muito entre os produtores. Os compositores tipográficos numeram as tabelas sozinhos e escrevem a palavra tabela antes do número. Os processadores de texto e os navegadores só numeram quando o autor pede, e às vezes a legenda é um parágrafo comum em itálico, sem nada que a ligue à tabela além da proximidade.

Também a distância entre a legenda e a tabela muda de um produtor para outro. Em alguns ela é menor que o espaço entre dois parágrafos, o que ajuda a reconhecê-la; em outros é igual, e só o estilo diferente, centrado ou em itálico, separa a legenda do texto corrido que vem antes dela.

Por fim, uma tabela larga pode ter mais colunas do que cabem com folga na largura da página. O compositor então aperta o espaço entre as colunas, e o vão entre duas colunas da tabela chega perto do vão entre duas palavras, ou fica do mesmo tamanho da medianiz, como acontece na última tabela deste documento.

Uma última observação diz respeito aos números. Nas colunas numéricas, os valores costumam ser alinhados à direita ou pela vírgula decimal, enquanto os rótulos ficam à esquerda. Essa diferença de alinhamento entre colunas vizinhas é um dos sinais mais fortes de que existe uma fronteira entre elas, mesmo quando o vão é estreito.

Os rótulos dos grupos no cabeçalho seguem outra regra: ficam centrados sobre as colunas que abrangem. Quando o produtor desenha um fio curto logo abaixo do rótulo, a extensão do fio mostra o grupo com precisão. Quando não desenha, o centro do rótulo precisa coincidir com o centro do conjunto de colunas, e as colunas do grupo precisam aparecer também no corpo da tabela.

Já as células mescladas no corpo da tabela são mais traiçoeiras. Um valor que vale para duas linhas pode estar escrito só na primeira delas, centrado entre as duas ou alinhado pelo topo, e uma célula vazia pode significar que o valor se repete ou que ele simplesmente não existe. Sem fios e sem etiquetas, não há como distinguir os dois casos com segurança.

É por isso que, nesses casos, a saída mais honesta é preservar o arranjo visual do texto, em vez de inventar uma grade que talvez esteja errada. A grade só é reconstruída quando há evidência suficiente: etiquetas consistentes com a geometria, fios que delimitam as células ou um cabeçalho cujo agrupamento o corpo da tabela confirma.

:::
