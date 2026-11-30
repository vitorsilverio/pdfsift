# 0008: Servidor MCP escrito à mão sobre serde_json

- **Status:** aceita (0.3.0-e)
- **Data:** 2026-11-30

## Contexto

`pdfsift mcp` expõe três ferramentas (`pdf_info`, `pdf_toc`, `pdf_to_markdown`) a clientes MCP por stdio. Duas opções:

- **SDK oficial (`rmcp`)**: acompanha a especificação, mas é assíncrono (tokio), traz macros, `schemars` e várias dezenas de crates. Para um binário que hoje tem 6 dependências diretas e é distribuído por npm/PyPI/Homebrew, isso pesa em tamanho e tempo de compilação.
- **À mão**: o subconjunto necessário é pequeno. Transporte stdio = uma mensagem JSON-RPC 2.0 por linha. Métodos: `initialize` (negociação de versão), `notifications/initialized`, `ping`, `tools/list`, `tools/call`. Sem recursos, prompts, amostragem, paginação nem notificações do servidor.

## Decisão

- Implementação própria em `src/mcp.rs`, com `serde_json` (`Value` e `json!`, sem derive) como única dependência nova.
- **Síncrona e sequencial**: lê uma linha, responde, lê a próxima. Uma conversão ocupa o processo de qualquer forma; sem runtime assíncrono. `notifications/cancelled` é ignorada (a requisição já terminou quando a notificação é lida).
- **Versões**: fala 2025-11-25 (a mais recente), 2025-06-18, 2025-03-26 e 2024-11-05; ecoa a do cliente quando a conhece, senão oferece a mais recente. O subconjunto usado (conteúdo `text`, `isError`, `instructions`, `title`, `annotations`) é compatível entre elas. Lotes JSON-RPC (só da 2025-03-26) são aceitos.
- **Erros**: JSON-RPC para falhas de protocolo (-32700, -32600, -32601; ferramenta desconhecida = -32602). Argumento inválido e falha de conversão viram resultado com `isError: true` e a mensagem acionável, para o modelo corrigir a chamada. Um *panic* numa conversão é capturado e vira `isError`, sem derrubar o servidor.
- **Stdout só com protocolo**: avisos da conversão vão no resultado (um segundo bloco de texto, `pdfsift warnings:`), nunca em stderr/stdout soltos.
- **Teto de 200 000 caracteres** (≈ 50 mil tokens) por resposta de `pdf_to_markdown`: corta no fim de uma linha e acrescenta um comentário dizendo quanto foi mostrado, em que página parou e que `pages`/`pdf_toc` buscam o resto.
- **Imagens**: as mesmas regras da saída em stdout ([decisão 0004](0004-imagens-caminhos.md)): `<tmp>/pdfsift/<nome>-<hash8>/`, caminhos absolutos; `images: false` não grava nada.
- O PDFium só pode ser ligado uma vez por processo (o pdfium-render guarda as ligações num global), então `engine::load` passou a guardar a instância (`OnceLock`) para as conversões seguintes.

## Consequências

- O binário ganha só o `serde_json` (que a 0.3.0-c deve trazer de qualquer forma para o `--json`).
- Revisões novas da especificação exigem acompanhar à mão; como só usamos ferramentas, o custo esperado é acrescentar a versão à lista. Se um dia precisarmos de recursos, prompts, HTTP ou progresso, reavaliar o `rmcp`.
- As ferramentas reaproveitam os comandos (`info::info`, `toc::toc`, `convert::convert`). As mensagens de erro compartilhadas ([decisão 0007](0007-codigos-de-saida.md)) citam opções da CLI; o servidor troca `--password`/`--pages` pelos nomes dos argumentos, e as linhas `next: pdfsift …` do `pdf_info` viram chamadas de ferramenta.
- Sem texto extraível (código 4 na CLI) não vira `isError`: o Markdown com as imagens das páginas volta, com o aviso no topo do bloco de avisos.
