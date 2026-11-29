---
title: Tabelas Difíceis
author: Projeto pdfsift
lang: pt-BR
---

# Tabela mínima

A menor tabela possível tem duas colunas. Sem bordas e sem cabeçalho destacado, ela se confunde facilmente com uma lista de definições ou com dois parágrafos curtos lado a lado.

| Sigla | Significado                                  |
|:------|:---------------------------------------------|
| ABNT  | Associação Brasileira de Normas Técnicas     |
| IBGE  | Instituto Brasileiro de Geografia e Estatística |
| INPE  | Instituto Nacional de Pesquisas Espaciais    |
| SUS   | Sistema Único de Saúde                       |
| CEP   | Código de Endereçamento Postal               |

Table: Siglas citadas nos relatórios.

# Células vazias e alinhamentos

Na tabela seguinte, o nome da região aparece só na primeira linha de cada grupo, deixando a primeira célula das outras linhas vazia. A coluna de observações fica vazia nas cinco primeiras linhas. As colunas numéricas usam alinhamentos diferentes: à direita, centralizado e à direita de novo.

| Região       | Estado             |   Soja | Milho  | Feijão | Observação           |
|:-------------|:-------------------|-------:|:------:|-------:|:---------------------|
| Centro-Oeste | Mato Grosso        | 39.817 | 42.301 |    512 |                      |
|              | Goiás              | 17.650 | 11.920 |    398 |                      |
|              | Mato Grosso do Sul | 13.904 |  9.877 |        |                      |
| Sul          | Paraná             | 21.009 | 15.334 |    701 |                      |
|              | Rio Grande do Sul  | 18.552 |  5.618 |    120 |                      |
|              | Santa Catarina     |  2.731 |        |     98 | Estiagem no verão    |
| Nordeste     | Bahia              |  7.341 |  2.904 |    305 | Dados preliminares   |

Table: Produção de grãos por região (mil toneladas, safra 2023/24).

# Células mescladas

Esta tabela tem um cabeçalho em dois níveis: cada semestre ocupa duas colunas, e a primeira célula do cabeçalho ocupa duas linhas. No corpo, uma célula ocupa duas colunas e outra ocupa duas linhas.

+------------------+-------------------------+-------------------------+
| Indicador        | 1º semestre             | 2º semestre             |
|                  +------------+------------+------------+------------+
|                  | 2023       | 2024       | 2023       | 2024       |
+:=================+===========:+===========:+===========:+===========:+
| Receita líquida  | 1.240,5    | 1.318,2    | 1.402,9    | 1.511,0    |
+------------------+------------+------------+------------+------------+
| Despesa total    | 980,1      | 1.002,7    | 1.115,3    | 1.090,4    |
+------------------+------------+------------+------------+------------+
| Investimento     | sem investimento        | 87,6       | 120,0      |
+------------------+------------+------------+------------+------------+
| Margem           | 21,0       | 23,9       | 20,5       | 27,8       |
|                  +------------+------------+------------+------------+
|                  | 18,4       | 19,2       | 17,9       | 22,1       |
+------------------+------------+------------+------------+------------+

Table: Resultado financeiro por semestre (R$ milhões). Na linha da margem, a primeira linha é a margem bruta e a segunda, a margem líquida.

# Tabela larga

Com muitas colunas estreitas, o espaço entre as colunas fica próximo do espaço entre as palavras, e os números de colunas vizinhas quase se encostam.

| Cidade         |  Jan |  Fev |  Mar |  Abr |  Mai |  Jun |  Jul |  Ago |  Set |  Out |  Nov |  Dez |
|:---------------|-----:|-----:|-----:|-----:|-----:|-----:|-----:|-----:|-----:|-----:|-----:|-----:|
| Manaus         | 26,1 | 26,0 | 26,1 | 26,3 | 26,5 | 26,6 | 26,9 | 27,5 | 27,9 | 27,7 | 27,3 | 26,7 |
| Recife         | 27,6 | 27,7 | 27,5 | 27,0 | 26,3 | 25,4 | 24,8 | 24,9 | 25,6 | 26,5 | 27,0 | 27,4 |
| Brasília       | 21,6 | 21,8 | 21,9 | 21,4 | 20,1 | 18,8 | 18,8 | 20,7 | 22,4 | 22,4 | 21,6 | 21,5 |
| São Paulo      | 22,5 | 22,8 | 22,0 | 20,5 | 18,0 | 16,7 | 16,3 | 17,6 | 18,5 | 19,8 | 20,9 | 21,8 |
| Porto Alegre   | 24,7 | 24,6 | 23,2 | 20,1 | 16,8 | 14,3 | 13,8 | 15,2 | 16,6 | 19,4 | 21,4 | 23,4 |

Table: Temperatura média mensal (°C) em cinco capitais.

# Células com várias linhas

Quando o texto de uma célula não cabe na largura da coluna, ele quebra em várias linhas. As linhas de continuação deixam vazias as colunas cujas células já terminaram, o que cria faixas em branco que não são fronteiras de coluna.

| Etapa | Descrição | Responsável | Prazo |
|:------|:----------------------------------------------------------|:------------------|------:|
| 1 | Levantamento dos documentos existentes, incluindo contratos antigos, atas de reunião e correspondências trocadas com os fornecedores. | Coordenação de arquivo | 15 dias |
| 2 | Digitalização e conferência da qualidade das imagens. | Equipe técnica | 30 dias |
| 3 | Extração do texto, revisão manual das tabelas e marcação dos títulos, das listas e das notas de rodapé de cada documento. | Equipe técnica e revisores externos | 45 dias |
| 4 | Publicação. | Comunicação | 5 dias |

Table: Cronograma do projeto de digitalização do acervo.

# Tabela sem bordas junto de texto justificado

O parágrafo abaixo é justificado e cheio de palavras longas, para que o compositor estique os espaços entre as palavras. Logo depois vem uma tabela sem bordas e sem legenda. Um detector de colunas que olha uma linha só confunde os espaços largos do parágrafo com fronteiras de colunas.

Responsabilidades extraordinariamente desproporcionais, características socioeconômicas, inconstitucionalidades, procedimentos administrativos, contemporaneamente, interdisciplinaridade, otorrinolaringologista, paralelepípedos, desenvolvimento sustentável, correspondências institucionais, superintendência regional, fundamentalmente, telecomunicações, eletroencefalograma, internacionalização, aproximadamente, consequentemente, regulamentações, comprometimento orçamentário, descentralização administrativa.

```{=latex}
\begingroup
\renewcommand{\toprule}{}
\renewcommand{\midrule}{}
\renewcommand{\bottomrule}{}
```

```{=typst}
#set table.hline(stroke: none)
```

| Material   | Quantidade | Unidade  |
|:-----------|-----------:|:---------|
| Cimento    |        120 | sacos    |
| Areia      |         18 | m³       |
| Brita      |         22 | m³       |
| Vergalhão  |        340 | barras   |
| Tijolo     |      9.500 | unidades |

```{=latex}
\endgroup
```

O texto continua depois da tabela com mais um parágrafo justificado, para que a tabela fique entre dois blocos de texto corrido e o detector precise encontrar o começo e o fim dela sem a ajuda de bordas, de legenda ou de espaço extra.
