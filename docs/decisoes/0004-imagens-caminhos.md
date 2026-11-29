# 0004: Onde gravar as imagens e como referenciá-las

- **Status:** aceita (direção do usuário)
- **Data:** 2026-11-29

## Contexto

Na 0.2 as imagens passam a ser extraídas. Era a questão aberta 1: quando a saída vai para stdout, gravar onde? Agentes trabalham muito em diretórios temporários e leem a saída inteira; o que precisam é saber **onde** cada imagem foi parar, sem procurar.

O Markdown (CommonMark) aceita caminho absoluto como destino de imagem: `![alt](/tmp/x/p001-01.png)`. Duas ressalvas: caminho com espaço precisa de `<…>` (`![alt](</tmp/meu pdf/p001-01.png>)`), e no Windows é melhor usar barras normais (`C:/Users/…/p001-01.png`), que todo leitor aceita.

## Decisão

- **Saída em stdout:** as imagens vão para o diretório temporário do sistema, em `<tmp>/pdfsift/<nome-do-pdf>-<hash8>/`, e o Markdown usa o **caminho absoluto**. O `<hash8>` vem do conteúdo do PDF: o mesmo arquivo cai sempre no mesmo diretório (saída determinística na mesma máquina) e PDFs diferentes com o mesmo nome não colidem.
- **`-o saida.md`:** as imagens vão para `saida_assets/` ao lado do arquivo, com **caminho relativo** (o par `.md` + pasta continua válido se for movido).
- **`--assets DIR`** escolhe o diretório nos dois casos; **`--no-images`** não grava nada e emite só o texto alternativo.
- Nomes: `p<página com 3 dígitos>-<n com 2 dígitos>.<ext>` (`p001-01.jpg`). JPEG é copiado sem recodificar; o resto vira PNG.
- Barras normais em todos os sistemas; `<…>` quando o caminho tiver espaço ou parênteses.
- O comentário de metadados do topo informa o diretório: `<!-- pdfsift: source=x.pdf pages=1-12/12 images=/tmp/pdfsift/x-1a2b3c4d/ -->`.

## Consequências

- O agente lê o caminho direto na saída e pode abrir a imagem (muitos agentes leem PNG/JPEG) sem outro passo.
- O temporário não é limpo pelo pdfsift; o sistema limpa. Executar de novo reaproveita o diretório.
- A saída em stdout tem caminhos que dependem da máquina, o que é aceitável: determinismo vale para a mesma entrada no mesmo ambiente.
