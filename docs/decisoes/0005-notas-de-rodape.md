# 0005: Notas de rodapé

- **Status:** aceita (implementada em 0.4.0-c, [achado 024](../achados/024-notas-de-rodape.md): 7/7 notas no rich-text em todos os produtores, sem falso positivo no corpus; o usuário delegou a escolha ao que for mais claro para a LLM)
- **Data:** 2026-11-29

## Contexto

Questão aberta 6: sintaxe `[^1]` ou texto no fim da página? Hoje a nota sai como parágrafo solto no fim da página e a chamada fica colada ao texto (`1Notas` no Typst). Para uma LLM, o que importa é: (a) saber que aquele trecho é uma nota, (b) saber a qual ponto do texto ela se liga, (c) não tê-la no meio de um parágrafo.

## Decisão

- Chamada no texto como `[^n]` e definição `[^n]: texto da nota` (notas de rodapé do GFM, que as LLMs conhecem bem).
- A definição fica **no fim da página em que aparece**, antes do próximo `<!-- page: N -->`. Fica perto da chamada (sem obrigar a ler o documento inteiro) e respeita `--pages`.
- `n` é o número da própria nota no PDF. Se o número se repetir no documento (numeração reinicia por capítulo), usar `p<página>-<n>` (`[^p12-3]`) para manter o rótulo único.
- Sinais: geometria (fonte menor no pé da página, número sobrescrito no texto) e tags `Note`/`FENote` quando existirem.
- Na dúvida (número sobrescrito que pode ser expoente, por exemplo), não converter: manter o texto como está.

## Consequências

- O parágrafo não é interrompido pela nota, e a ligação chamada → nota fica explícita.
- Notas de fim (endnotes) agrupadas no fim do documento seguem a mesma sintaxe, com a definição onde estão no PDF.
- Implementação ([achado 024](../achados/024-notas-de-rodape.md)): no JSON, item `footnote {label, text}` e a chamada como `[^n]` no texto; um sobrescrito só vira chamada quando há nota com o mesmo número (na página, ou nota de fim com `↩︎` do pandoc/Chrome), e expoentes e afiliações ficam como estão.
