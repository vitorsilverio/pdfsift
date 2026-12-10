# Questões abertas

Pontos a decidir. Quando um deles for resolvido, ele sai daqui e vira uma [decisão](decisoes/) ou entra no documento correspondente.

## Formato de saída
1. ~~Imagens em modo stdout~~: [decisão 0004](decisoes/0004-imagens-caminhos.md).
2. ~~Marcadores de página por padrão~~: [decisão 0010](decisoes/0010-contrato-de-saida.md) (ligados).
3. ~~Tabelas com células mescladas~~: [decisão 0006](decisoes/0006-celulas-mescladas.md) (aceita).
4. ~~Metadados no topo~~: [decisão 0010](decisoes/0010-contrato-de-saida.md) (comentário HTML).
5. ~~Figuras vetoriais~~: renderizadas como PNG (0.2.0-h, achado 020; decisão 0010).
6. ~~Notas de rodapé~~: [decisão 0005](decisoes/0005-notas-de-rodape.md) (aceita; implementada na 0.4.0-c, achado 024).

6b. ~~Texto de figura~~: resolvida na 0.2.0-h (achado 020): a figura vira um PNG e os rótulos saem do texto; sem imagem (`--no-images`), um comentário `<!-- figure text -->`.

## Comportamento
7. ~~Código de saída 4~~: [decisão 0007](decisoes/0007-codigos-de-saida.md) (aceita: código 4, Markdown escrito mesmo assim).
8. **Hifenização:** como tratar palavras com hífen legítimo que quebram no fim da linha? Usar um dicionário? Qual idioma?
9. **Idiomas da direita para a esquerda** (árabe, hebraico) e escrita vertical (CJK): quanto suportar no início?

9b. **Tabela ou layout de duas colunas?** As duas formam uma faixa vazia, persistente e alinhada. Que sinais as distinguem? Candidatos: o número de linhas por célula, o comprimento dos trechos, o fato de o texto continuar de uma coluna para a outra, tags e linhas vetoriais. (Levantada no achado 002.)

9c. ~~**`LINE_SPLIT_GAP` de 0.9 em resiste a colunas estreitas e justificadas?**~~ **Não**: o espaço entre colunas do LaTeX em A5 é ≈ 0,8 em (achado 004, validação posterior). As colunas precisam ser detectadas antes da formação de linhas. A margem é pequena: os espaços de prosa chegam a 0.60 e as colunas de tabela começam em 1.00. O `\columnsep` padrão do LaTeX é ≈ 1 em. (Achado 004.) **Resolvida no [achado 005](achados/005-colunas-ordem-de-leitura.md)**: medianizes detectadas antes das linhas, e linhas justificadas deixam de ser cortadas pelo `LINE_SPLIT_GAP`.

9d. **Região da tabela:** como separar uma tabela sem bordas de um parágrafo vizinho? Aplicada aos dois juntos, a regra de faixas não acha nada e a tabela se perde. Candidatos: largura das linhas, passo vertical, vão vertical. (Achado 006.) Os fios não resolvem: a T6 não tem fio em nenhum produtor (achado 030).

9e. **Célula vazia ou continuação?** Uma linha sem tinta na 1ª coluna pode ser continuação da anterior ou ter a 1ª célula vazia; no LaTeX e no LibreOffice o passo vertical é igual. (Achado 006.)

9f. ~~Colspan só pela geometria~~: [decisão 0009](decisoes/0009-spans-e-legendas-de-tabela.md): só no cabeçalho (rótulo centrado sobre colunas que o corpo confirma); no corpo, só com tags ou fios.

9g. **Mobília em página avulsa:** remover também números de rodapé cujo valor é o número da página (31/31 no corpus, 0 falsos) ou só o `1` isolado, como hoje? E o título corrente sem número na mesma linha? (Achado 008.)

9h. **Ordem das tags:** quando confiar nela em vez da geométrica? No Word ela é a de leitura; no InDesign, não. (Achado 010.)

9i. **Desifenização sem sinal (LaTeX):** as convenções por documento vêm de um produtor cada; testar em PDFs do Word, InDesign e Chrome com hifenização antes de confiar. Dicionário por idioma? (Achados 003, 009; ver também a 8.)

9j. **Texto invisível em páginas normais** (render mode 3 fora de scans): filtrar ou manter? E uma página `Mixed` com pouco texto visível sobre um scan sem OCR deveria gerar aviso? (Achado 017.)

9k. ~~**Alfa nas imagens**~~ resolvida na 0.2.0-i (achado 016, "Máscara e alfa"): PNG RGBA quando algum pixel é translúcido. Texto original: imagem RGBA com cor preta sob a transparência deve ser exportada com alfa (hoje o `GetBitmap` ignora a SMask)? A moldura de alfa das fotos JPX do USGS é reamostragem ou opacidade real? (Achado 015.)

9l. ~~`--no-images`~~: [decisão 0010](decisoes/0010-contrato-de-saida.md) (`\[image: alt\]`, nada sem alt).

9m. **Documentos com mais de um idioma:** ler o `Lang` de spans e elementos de estrutura (hoje só o `/Lang` do catálogo). (Achado 026.)

9n. **Convenção de hífens do Word** (hífen real como objeto próprio) vem de um único documento: confirmar em outros PDFs do Word. (Achado 026.)

9o. **`--line-breaks sentence` em escritas sem caixa** (chinês, japonês, árabe, hebraico, tailandês): hoje nunca quebra (seguro, sem ganho). Quebrar depois de `。！？` sem espaço, e decidir o padrão (`joined` ou `sentence`) depois da rodada com agentes. (Achado 053.)

## Técnico
10. **PDFium estático:** existe build estático confiável para todos os alvos (especialmente musl e Windows arm64)? Se não, qual é o plano B? (A ser respondido no spike.)
11. **Tamanho do binário:** qual é o limite aceitável? (Estimativa: 10 a 20 MB.)
12. ~~Corpus de testes~~: resolvido em [corpus.md](corpus.md).
13. **Valores do tipo nome nas marcas** (`/Artifact <</Type /Pagination /Subtype /Header>>`): o PDFium não os expõe por nenhuma chamada. Ler o stream de conteúdo cru, ou abrir issue no PDFium? (Achado 007; o achado 009 infere paginação pela presença de `/Subtype`, ISO 32000-1 tabela 330, e deixa o campo `subtype` pronto.)
14. **ActualText em PDFs de terceiros:** cobrindo vários objetos, vazio, ou dentro de form XObjects? O corpus atual não tem nenhum caso. (Achado 007.)
15. **Texto Type3 dentro de forms com coordenadas erradas** (emojis do ICASSP caem no meio das colunas): a matriz do form não é aplicada? PDFium ou pdfium-render? O `dump` deveria mostrar objetos de forms em coordenadas da página. (Achado 010.)
16. ~~Texto girado nas margens~~: resolvido no [achado 037](achados/037-rotacao.md) (furniture `turned`). Pendente: expor o carimbo do arXiv (ID, área, data) como metadado? **Texto girado nas margens** (carimbo do arXiv): hoje só some porque o PDFium relata 0 pt. Tratar explicitamente pela rotação da matriz. (Achado 010.)
17. **Falha intermitente sem mensagem** (2026-12-02): na suíte completa, sob carga (agentes em paralelo), `pdfsift --no-images` saiu com erro e stderr vazio no PDF da USGS (`tests/footnotes.rs`). Não reproduziu em 30 execuções seguidas, 12 em paralelo, nem em 3 reexecuções do teste. Suspeita: crash nativo no PDFium sob carga. O teste agora mostra o status de saída; se voltar, investigar com o código. Voltou a ocorrer no mesmo dia em `tests/figures.rs` (pandoc-typst de hard-tables), também sem stderr, e não reproduziu em 210 conversões paralelas fora da suíte. Todos os testes agora mostram o status de saída. O fuzzing (achado 035, seção 7) também não reproduziu em 144 conversões paralelas e cerca de 4000 casos; o único código nativo visto foi 0xC00000FD, sempre com mensagem. Um stderr vazio aponta para crash nativo no PDFium (0xC0000005) ou processo morto de fora.
18. **MCP e PDFs que travam o PDFium:** hoje o watchdog encerra o servidor MCP inteiro quando uma requisição trava. Rodar cada requisição num processo filho, para devolver um erro e manter o servidor vivo? (Achado 035.)
19. **Limite do watchdog:** 60 s sem progresso numa página é suficiente em máquinas muito lentas? (Achado 035.)
20. **Entrelinha folgada:** validar `MAX_WRAP_PITCH` (2,6 em) e `PITCH_SLACK` (1,15) em documentos reais com espaço duplo (Word, ABNT) e em HTML com `line-height: 1.5`. (Achado 039.)
21. ~~Tabelas entre páginas com tags~~: resolvido no [achado 043](achados/043-tabelas-entre-paginas.md) (junção pelas `TR` das tags; células de tag vazias contam). Texto original: a grade das tags deve vencer a geometria ao juntar as partes? Hoje `table::join` refaz a geometria e, no PDF do Google Docs, a continuação vira outra tabela com a primeira linha de dados como cabeçalho. (Achado 039.)
22. **Erros do clap** (argumento desconhecido, flags em conflito) saem em várias linhas, no formato do clap, fora do padrão `error: …; o que fazer`. Vale um formatador próprio? (Achado 042.)
23. **MCIDs de outras páginas:** o PDFium lista todos os MCIDs de um elemento de estrutura em cada página que ele toca (cabeçalho `thead` repetido, parágrafo que atravessa a página). Nas células de tabela isso já é resolvido (`resolve_claims`, achado 043); títulos, citações e notas lidos das tags podem ter o mesmo problema.
24. **Fontes substitutas e determinismo:** com fonte padrão não embutida, o PDFium usa uma fonte do sistema, e a altura das caixas soltas muda ~1 pt entre plataformas (sem `/Widths`, até a largura mudaria). Fixar as fontes na CI? Trocar a caixa solta pela tinta do glifo em `lay_flat` mexeu em dois PDFs de terceiros. (Achado 047.)

## Fontes não embutidas: saída diferente entre plataformas (2026-12-08)

PDFs com fontes só referenciadas pelo nome (Arial, Times, Helvetica, Courier; NASA TN D-4349, guia KLM e booklet NOAA-N da NOAA) são desenhados pelo PDFium com uma fonte do sistema, e a métrica dos glifos muda entre Windows e Linux: a CI da 1.1.0 no Ubuntu deu uma referência partida em dois (NASA p. 27) e linhas de status em outra ordem (KLM). A saída é determinística em cada plataforma, mas não entre elas. Na 1.1 o teste de snapshot compara esses PDFs só no Windows (`SYSTEM_FONTS` em `tests/snapshots.rs`). Caminho para resolver: dar ao PDFium fontes fixas, de métrica compatível (Liberation, por exemplo), via `FPDF_SetSystemFontInfo`, nas três plataformas; custo: tamanho do pacote e licenças.

**Atualização (achado 058, branch `agent/fontes-fixas`, aguardando decisão):** não precisa de Liberation. Sem fonte de sistema que case o nome, o PDFium usa as fontes Foxit que já estão dentro dele (o que o Linux faz hoje); `FPDF_SetSystemFontInfo` com uma tabela vazia faz o Windows (e, a verificar, o macOS) fazer o mesmo: 0 byte de pacote, nenhuma licença nova, 72 linhas. Windows e Linux dão saída idêntica nos três PDFs e `SYSTEM_FONTS` some do teste de snapshots. Preço: 6 snapshots mudam (NASA p. 27 e KLM p. 19 ficam piores, NOAA-N p. 9 melhor). Pendente: CI nos três sistemas; macOS; PDF não embutido com CJK ou Wingdings.
