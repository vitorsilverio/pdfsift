# 047 — Determinismo entre plataformas: caixa frouxa de texto girado

## Estado

- **Feito (branch `agent/determinismo`):** causa medida, corrigida e validada. Windows e Linux (Docker) produzem snapshots idênticos byte a byte; o teste de snapshots passa no contêiner sem modo de atualização. Única mudança de snapshot: `rotation/handmade` p. 8 (bloco de layout vira tabela GFM).
- **Não verificado:** macOS (a CI de macOS passava antes e o mecanismo é o mesmo do Windows, fontes do sistema); outras distribuições Linux; fontes do sistema diferentes das do contêiner.
- **Data:** 2026-12-02. PDFium chromium/8179 (Windows x64 e Linux x64 de `scripts/bundle-pdfium.sh`), `rust:1-bookworm` (1.100.1).

## O que a CI viu

`tests/snapshots.rs` falhava no ubuntu-22.04 em `rotation/handmade.{md,json}`, p. 8: tabela GFM no Linux, bloco de layout no Windows e no macOS.

## Medidas (p. 8, Windows contra Linux)

`pdfsift dump --chars` e `blocks --words` nos dois sistemas, mesmo PDF:

| Grandeza | Windows | Linux |
|---|---|---|
| Origem do glifo girado "P" (x da linha de base) | 232,00 | 232,00 |
| Tinta (`tight`) do "P" girado, x | 224,84–232,00 | 224,82–232,00 |
| Caixa frouxa do "P" girado, x | 222,95–234,11 (11,16) | 222,38–234,27 (11,89) |
| Cabeçalho deitado "Precisão" (x) | 222,9–234,1 | 222,4–234,3 |
| Altura do objeto de texto 10 pt (Helvetica, `h`) | 7,4 / 8,6 / 9,1 | 7,6 / 8,5 / 9,5 |
| Caixas frouxas de texto em pé, x e largura | iguais | iguais |

Sem diferença: origens, larguras de avanço, tinta (≤ 0,02 pt), textos. A diferença está só na **extensão vertical da caixa frouxa** (ascendente + descendente da fonte que o PDFium usou no lugar da Helvetica não embutida: Arial no Windows, uma substituta métrica no Linux). Em texto em pé isso é altura de linha e quase nada a lê com tolerância apertada; em texto girado vira **extensão em x**.

## Causa

`turned::lay_flat` deita cada corrida girada usando a caixa frouxa da corrida como extensão em x. O cabeçalho deitado fica então com 222,9 (Windows) ou 222,4 (Linux) como borda esquerda; os números do corpo ficam em 222,0. A validação de colunas (variante C, achado 006) exige borda esquerda, direita ou centro com dispersão ≤ `ALIGN_MIN_PT` = 0,5 pt: 0,9 pt no Windows (reprova), 0,4 pt no Linux (passa). O achado 037 já dizia que a tabela errava "por um fio"; era um fio que depende de fonte.

## Correção

Pelo achado 037 o cabeçalho girado não tem borda de texto: a extensão em x dele é a espessura da linha, não uma largura de texto, então **não é evidência de alinhamento**, nem a favor nem contra. Em vez de alargar 0,5 pt:

- `Word::flat` (novo): palavra vinda de texto deitado por `turned::lay_flat`, marcada em `group::layout_document` (as mesmas corridas que já definem `margin`).
- `table::alignment` ignora as células deitadas ao calcular a dispersão das bordas de uma coluna. A célula continua na coluna (as colunas vêm dos vãos vazios). Se sobrarem menos de 2 células, não há alinhamento (como antes). As salvaguardas contra tabelas falsas (≥ 3 linhas com texto dos dois lados, vãos mínimos, régua) não mudaram.
- Teste unitário `a_flat_header_does_not_break_column_alignment`.

Resultado nos dois sistemas: tabela GFM com `---:` nas colunas numéricas.

### Tentativa descartada

Deitar usando a união da **tinta** (independente de fonte, 224,84 contra 224,82) em vez da caixa frouxa também tirava a dependência da caixa, mas mudou a saída de duas páginas de PDFs de terceiros: IRS 1040-ES (a palavra girada "Form" saiu da ordem: "Department of the Treasury Internal Revenue Service ... Form") e o gráfico do Zenodo (rótulos do eixo). Sem melhora e fora do escopo, foi revertida; o `flat` basta para o caso medido.

## Snapshots

Reescritos no Windows: só `tests/snapshots/rotation/handmade.{md,json}`. No Linux (Docker, `cargo test --test snapshots` sem atualização) passa; com `PDFSIFT_UPDATE_SNAPSHOTS=1` no contêiner o diretório inteiro de snapshots fica idêntico ao do Windows (`diff -r`). Nenhuma outra diferença Windows/Linux em todo o corpus (gerado e de terceiros).

## Outros lugares em risco (não corrigidos)

Só vi a classe "geometria derivada da extensão vertical da caixa frouxa de fonte não embutida", que muda entre plataformas. O corpus inteiro passa hoje, então as margens atuais bastam, mas:

1. **Texto girado deitado** (`turned::lay_flat`): ainda usa a caixa frouxa como x para qualquer corrida (cabeçalhos girados de outros PDFs, rótulos de eixo). Só a validação de alinhamento foi isolada. Vãos de coluna (`MIN_GUTTER`) e a ordem de leitura de palavras deitadas ainda dependem dela; a tentativa com tinta mostra que mexer nisso muda a saída de terceiros, por isso fica como próximo passo com validação própria.
2. **Alturas e `y` de blocos** (`h` e `y` da caixa frouxa diferem até 1,0 pt entre sistemas: 17,9 contra 19,0 num título de 16 pt). O agrupamento usa linha de base e tamanho, não a altura, e os snapshots não carregam essas alturas; mas toda comparação de `top`/`bottom` com tolerância apertada (sobrepor linhas, `ISOLATION`, regras de alinhamento vertical de legendas) herda a incerteza.
3. **`ALIGN_MIN_PT` = 0,5 pt e `POS_TOL`/`X_TOL` = 0,5 pt** (furniture): comparam coordenadas x de texto em pé, que são iguais nos dois sistemas (avanços vêm do PDF); sem risco medido. Se algum PDF não embutir larguras (fonte padrão 14 sem `/Widths`), as larguras também passam a vir da fonte do sistema.
4. Fontes substitutas dependem do que está instalado: o contêiner `rust:bookworm` e o runner `ubuntu-22.04` podem não ter as mesmas fontes. Aqui a diferença só afeta a caixa vertical, mas um PDF de fonte padrão sem `/Widths` poderia mudar larguras. Recomendável fixar fontes na CI se aparecer outra falha.

## Próximos passos

- Rodar a CI e confirmar o ubuntu-22.04 (aqui só Debian bookworm).
- Decidir se `lay_flat` deve usar a tinta quando se aceitar o novo snapshot de IRS e Zenodo (a ordem de "Form" no IRS ficou pior, então não).
