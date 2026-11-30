# 0007: Códigos de saída, erros e avisos

- **Status:** aceita (aprovada pelo usuário em 2026-11-30; implementada na 0.3.0-d)
- **Data:** 2026-11-30

## Contexto

Questão aberta 7: "nenhum texto no documento" é erro ou sucesso com aviso? Mais amplo: um agente que roda `pdfsift x.pdf` precisa saber **o que aconteceu e o que fazer em seguida** sem ler a documentação. Ele tem três canais: o código de saída (barato, mas só um número), a primeira linha do stderr e o próprio Markdown (com os comentários `<!-- pdfsift: … -->`).

Até a 0.2.0 havia só 0, 1 e 2, e o erro de abertura era um só ("cannot open x.pdf (is it a PDF? encrypted PDFs are not supported yet)"). Um HTML salvo como `.pdf`, um PDF truncado e um PDF com senha davam a mesma mensagem, e nenhuma dizia o que fazer.

O PDFium distingue as falhas de carga (`FPDF_GetLastError`): `FPDF_ERR_FILE` (não abriu/leu o arquivo), `FORMAT` (não é PDF, ou está estragado além do reparo), `PASSWORD` (senha ausente ou errada), `SECURITY` (handler de segurança não suportado, p. ex. criptografia por certificado), `PAGE` (página corrompida). `FORMAT` não separa "não é PDF" de "PDF estragado"; isso é feito olhando os primeiros 1024 bytes atrás de `%PDF-` (a mesma janela que o Acrobat tolera antes do cabeçalho).

## Decisão

| Código | Significado | Exemplo de mensagem (stderr) |
|---|---|---|
| 0 | Sucesso, talvez com avisos | — |
| 1 | Erro: arquivo inexistente, ilegível, diretório, não é PDF, PDF estragado sem reparo, sem páginas; também falhas do ambiente (PDFium ausente, escrita) | `error: page.pdf is not a PDF (it starts with "<html><head><tit"); pass a PDF file` |
| 2 | Uso inválido: argumentos (clap), `--pages` mal formado ou além da última página, sem arquivo | `error: --pages asks for page 12, but x.pdf has 10 pages; choose pages within 1-10` |
| 3 | Criptografado: falta senha, senha errada, ou criptografia não suportada | `error: x.pdf is encrypted; rerun with --password <password>` |
| 4 | Nenhum texto extraível na seleção inteira (só scans, páginas em branco ou só imagens). **O Markdown é escrito mesmo assim** | `error: no extractable text in x.pdf: all its pages are scanned images (…); run OCR, e.g. ocrmypdf in.pdf out.pdf, and convert its output` |

Regras de mensagem:

- Toda falha é **uma linha** `error: …` e todo aviso é **uma linha** `warning: …`; ambas terminam com a ação (`rerun with --password`, `run OCR`, `choose pages within 1-10`, `check the path`).
- `-q` suprime avisos, nunca o erro.
- Avisos consolidados: páginas escaneadas consecutivas ou não viram um aviso só (`pages 3-5,9 have no text layer (scanned?): saved to a/p003-page.png … a/p009-page.png; run OCR if their text is needed`), e o mesmo para páginas com camada de OCR e para falhas de imagem (decodificação, escrita, renderização de figura), em vez de uma linha por página ou por imagem.
- `--password` foi adicionado: no PDFium é só o segundo argumento de `FPDF_LoadDocument`, custo zero. A senha do dono também abre o arquivo.
- `--pages` além da última página é erro de uso (não é recortado em silêncio): a mensagem traz o total de páginas, então o agente corrige numa tentativa.
- Pipe fechado (`pdfsift x.pdf | head`) continua saindo com 0, sem mensagem.
- O tipo `engine::PdfError` carrega o código e a mensagem, e `engine::open` traduz as falhas do PDFium. `info`, `toc`, `dump` e `blocks` usam os dois (com os mesmos códigos; `info` e `toc` também aceitam `--password`); o `mcp` deve reutilizá-los (o código vira o tipo do erro da ferramenta). `convert::convert` devolve o texto completo e, à parte, o erro de "sem texto" (`Converted::no_text`): quem chama decide (a CLI escreve a saída e sai com 4; com `--json`, os avisos consolidados vão em `warnings`).

### Por que 4, e não 0 com aviso

A favor de 0 + aviso: agentes costumam rodar comandos em shells onde código diferente de zero parece falha, e o Markdown (com as imagens das páginas) ainda é útil para um modelo com visão; `cmd && próximo` seria interrompido.

A favor de 4 (escolhido):

- O caso "PDF escaneado sem OCR" é **o** caso em que o próximo passo do agente muda (OCR, ou avisar o usuário). Um código próprio deixa isso detectável sem ler o stderr, que muitos harnesses truncam ou misturam ao stdout. Um script em lote também separa esses arquivos sem analisar texto.
- Seguir com `&&` para "resuma o texto" estaria errado nesse caso: não há texto. Interromper é o comportamento certo.
- O custo do "parece falha" é baixo porque a saída **não se perde**: o Markdown e as imagens são escritos antes do erro, e a mensagem diz isso. É a mesma convenção do `grep` (1 = rodou, mas não achou nada), não um travamento.
- Código distinto de 1: "não consegui abrir" e "abri, mas não há texto" pedem ações diferentes.

Páginas com camada de OCR contam como texto (o código é 0, com aviso). O código vale para a seleção: `--pages 4` num documento com texto, se a página 4 for um scan, também dá 4.

## Consequências

- Um agente decide o próximo passo pelo código: 1 corrigir o caminho/arquivo, 2 corrigir os argumentos, 3 pedir a senha, 4 OCR. A linha `error:` repete a ação.
- Em pipelines com `set -e`, um PDF escaneado interrompe o script; quem quiser tratar como sucesso usa `|| [ $? -eq 4 ]`.
- Mensagens são contrato: os testes (`tests/exit_codes.rs`) fixam o código e o trecho acionável de cada uma. As fixtures são geradas no teste (texto com nome `.pdf`, arquivo vazio, PDF truncado, PDF com RC4 de 40 bits montado à mão, scan sem texto), sem ferramenta externa.
- Fecha a questão aberta 7 quando aceita.
