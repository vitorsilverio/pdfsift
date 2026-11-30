# 0006: Tabelas com células mescladas

- **Status:** aceita (confirmada pelo usuário em 2026-11-30; complementada pela [decisão 0009](0009-spans-e-legendas-de-tabela.md))
- **Data:** 2026-11-29

## Contexto

Questão aberta 3: HTML `<table>` com `rowspan`/`colspan`, ou pipe table "achatada"? Hoje a tabela com células mescladas sai como bloco de layout (texto alinhado por posição), o que preserva tudo mas obriga a LLM a reconstruir a grade.

Com `rowspan`/`colspan`, a LLM precisa *interpretar a estrutura* para saber o valor de cada célula, e o HTML gasta muitos tokens. Na tabela achatada, cada linha é autossuficiente: lê-se uma linha e já se tem todos os valores dela.

## Decisão

- **Pipe table achatada**: o valor da célula mesclada é **repetido** em cada célula que ela cobre (na vertical e na horizontal).
- **Cabeçalho em vários níveis** vira um cabeçalho só, juntando os rótulos de cima para baixo com ` / `: `1º semestre / 2023`.
- HTML não é usado. Se a grade não puder ser reconstruída com segurança, continua o bloco de layout atual.

## Consequências

- Cada linha da tabela pode ser lida isoladamente, sem interpretar spans; consultas como "qual o valor de X em 2023" ficam diretas.
- A informação de que a célula era mesclada se perde. Aceitável: o conteúdo é o que importa para a LLM.
- A repetição aumenta um pouco os tokens em tabelas com muitas mesclas, bem menos que o HTML.
