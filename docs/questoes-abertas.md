# Questões abertas

Pontos a decidir. Quando um deles for resolvido, ele sai daqui e vira uma [decisão](decisoes/) ou entra no documento correspondente.

## Formato de saída
1. **Imagens em modo stdout:** gravar automaticamente em `<nome>_assets/` no diretório atual, ou não gravar nada sem `--assets`? Gravar arquivos sem pedir pode surpreender, mas não gravar quebra as referências.
2. **Marcadores de página por padrão?** Custam poucos tokens e ajudam a citar. A proposta é deixá-los ligados.
3. **Tabelas com células mescladas:** HTML `<table>`, ou pipe table "achatada" com células repetidas?
4. **Metadados no topo:** comentário HTML (proposta atual) ou frontmatter YAML? O YAML é mais padrão, mas alguns consumidores o exibem como texto.
5. **Figuras vetoriais:** renderizar a região como PNG ou só emitir um marcador?
6. **Notas de rodapé:** sintaxe `[^1]` do Markdown estendido, ou texto no fim da página?

## Comportamento
7. **Código de saída 4** (nenhum texto no documento): é erro ou sucesso com aviso? Um agente se beneficia de saber disso sem precisar ler o stderr.
8. **Hifenização:** como tratar palavras com hífen legítimo que quebram no fim da linha? Usar um dicionário? Qual idioma?
9. **Idiomas da direita para a esquerda** (árabe, hebraico) e escrita vertical (CJK): quanto suportar no início?

9b. **Tabela ou layout de duas colunas?** As duas formam uma faixa vazia, persistente e alinhada. Que sinais as distinguem? Candidatos: o número de linhas por célula, o comprimento dos trechos, o fato de o texto continuar de uma coluna para a outra, tags e linhas vetoriais. (Levantada no achado 002.)

9c. ~~**`LINE_SPLIT_GAP` de 0.9 em resiste a colunas estreitas e justificadas?**~~ **Não**: o espaço entre colunas do LaTeX em A5 é ≈ 0,8 em (achado 004, validação posterior). As colunas precisam ser detectadas antes da formação de linhas. A margem é pequena: os espaços de prosa chegam a 0.60 e as colunas de tabela começam em 1.00. O `\columnsep` padrão do LaTeX é ≈ 1 em. (Achado 004.)

## Técnico
10. **PDFium estático:** existe build estático confiável para todos os alvos (especialmente musl e Windows arm64)? Se não, qual é o plano B? (A ser respondido no spike.)
11. **Tamanho do binário:** qual é o limite aceitável? (Estimativa: 10 a 20 MB.)
12. ~~Corpus de testes~~: resolvido em [corpus.md](corpus.md).
