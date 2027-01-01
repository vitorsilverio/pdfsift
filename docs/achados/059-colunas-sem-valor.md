# Achado 059: colunas sem valor na página

## Estado
- **Feito:** uma coluna com rótulo e nenhum valor na página é coluna da grade (`blank_columns` em `src/layout/table.rs`); células vazias com fundo preenchido não contam como barras de um gráfico (`ink_shapes` em `src/figures.rs`). Corpus: `blank-columns` (feito à mão, dados inventados); teste `tests/blank_columns.rs`.
- **Não feito:** primeira coluna sem valor (uma primeira coluna vazia é como se parece uma linha de continuação); linha de totais sozinha numa página (sai como texto, um parágrafo por valor, não como tabela).

Data: 2027-01-01. Arquivo de origem: um demonstrativo largo gerado por JasperReports (iText 2.1.7), 11 páginas A3 em paisagem com `/Rotate 90`, sem tags, com a mesma tabela de 18 colunas em 10 páginas. É um documento particular: **não está no repositório**, e nada dele aparece aqui além da geometria. PDFium chromium/8179.

## Resumo

| Páginas | Antes | Causa | Depois |
|---|---|---|---|
| 1 (tabela curta, 8 linhas) | figura: a tabela virava um PNG | 8 células vazias com fundo contavam como barras | grade |
| página cheia com valor em todas as colunas (1 página) | grade | | grade, igual |
| páginas cheias com 1 ou 2 colunas sem valor (8 páginas) | bloco `layout` | fronteiras da coluna vazia rejeitadas | grade |
| última (só a linha de totais) | figura | 6 células vazias com fundo | texto |

Grades conferidas célula a célula contra uma segunda leitura do mesmo PDF (palavras do `pdftotext -bbox` postas nos retângulos de fundo das células): 4.212 células, 0 diferentes.

## Achados

1. **A coluna vazia derrubava a tabela inteira.** A validação (variante C do achado 006) pede `MIN_BOTH` (3) linhas com texto dos dois lados de cada fronteira. Uma coluna que só tem o rótulo tem 1. As suas duas fronteiras eram rejeitadas, e uma fronteira rejeitada faz a grade virar bloco `layout`. Por isso só saía em grade a página em que alguma linha tinha valor naquela coluna. Consequência: as células da coluna vazia não podem julgar as suas fronteiras; quem julga são as colunas com valores dos dois lados dela, pela mesma regra de antes.
2. **O que separa uma coluna vazia de uma palavra solta.** Aceita-se a coluna só quando (a) a primeira linha lógica tem rótulo em todas as colunas menos, talvez, a primeira (canto vazio) e (b) o rótulo está a mais de `LINE_SPLIT_GAP` dos vizinhos, o mesmo vão que separa células no agrupamento. Um título com uma palavra à direita não passa em (a); `Valor  pago` com espaço largo não passa em (b). Depois da última coluna com valores não há o que julgar, e bastam (a) e (b).
3. **Os fios não confirmavam.** O JasperReports traça as bordas de cada célula com 1 pt de sobra de cada lado, então as de duas vizinhas se sobrepõem por 2 pt em vez de se encostar (`JOINT_GAP` 1 pt, achado 030). Não mexi nessa tolerância: a tabela sem fios tem o mesmo problema.
4. **Células vazias viravam barras.** Um conjunto de caminhos é figura quando tem `MIN_INK_SHAPES` (3) formas preenchidas sem texto (achado 020). Com um fundo por célula, cada célula vazia é uma dessas formas. Nas páginas cheias o conjunto passa de metade da página e era descartado por isso; na página com tabela curta e na de totais, não. Agora as formas de mesma altura que se encostam formam uma linha, e numa linha com 3 ou mais células com texto (`MIN_ROW_CELLS`) as vazias não contam. Medido: 16 ou 17 de 18 células com texto nas linhas de dados, 12 de 18 na de totais. As barras dos gráficos do corpus ficam separadas e têm alturas diferentes.

## Efeito no corpus

Markdown e `--json` dos 66 PDFs anteriores, antes e depois: 65 iguais byte a byte. Muda `images`, LaTeX: a tabela Produtor / Gera tags / Resultado (ícones na 3ª coluna) sai em grade, como já saía no Chrome, onde os fios confirmavam a fronteira (achado 030). As figuras esperadas por PDF (`tests/figures.rs`) não mudam.

## Limites

- Uma barra única empilhada na horizontal, com 3 ou mais segmentos rotulados e 3 ou mais sem rótulo, deixaria de ser figura. Não há exemplo no corpus.
