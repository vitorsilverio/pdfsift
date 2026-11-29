# Visão e público-alvo

## O problema

Quando um usuário pede a um agente para "ler este PDF", o agente hoje faz uma destas coisas:

1. **Roda `pdftotext`** (poppler). É rápido e costuma estar instalado, mas devolve texto corrido: títulos, listas e tabelas viram uma massa só, e as imagens somem.
2. **Manda as páginas para um modelo de visão.** A qualidade é boa, mas o processo é lento e caro, consome contexto e pode inventar conteúdo.
3. **Instala uma biblioteca Python** (PyMuPDF4LLM, Docling, Marker). Isso exige ambiente Python e muitas vezes modelos de ML pesados. Algumas dessas ferramentas são AGPL ou GPL.
4. **Lê o PDF bruto**, o que não funciona: o conteúdo é comprimido e codificado.

Falta uma opção intermediária: **um binário único, sem modelo, que entregue a estrutura do documento em Markdown.**

## A proposta

`pdfsift` converte PDF em Markdown estruturado usando apenas a informação que já está dentro do arquivo:

- tamanho, peso e família das fontes;
- posição de cada glifo, linha e bloco;
- outline (marcadores) e, quando existe, a árvore de tags estruturais;
- imagens embutidas, objetos vetoriais e anotações de link.

Saída: títulos, parágrafos, listas, tabelas, blocos de código, imagens exportadas e referenciadas, links e ênfase (negrito e itálico).

## Público-alvo

| Quem | Papel | O que precisa |
|---|---|---|
| **Agentes LLM** (primário) | Quem executa a ferramenta e lê a saída | Descobrir a ferramenta, rodá-la sem fricção, saída previsível, avisos acionáveis |
| Pessoas que configuram agentes | Decidem quais ferramentas o agente tem | Confiança (licença, segurança, sem rede), instalação simples, integração MCP ou skill |
| Mantenedores de frameworks e plataformas de agentes | Podem embutir ou pré-instalar | Licença permissiva, binário estável, API JSON |
| Empacotadores de distros | Levam a ferramenta para `apt`, `brew` etc. | Build reproduzível, releases versionadas, dependências claras |
| Pessoas usando diretamente | Público secundário | Um conversor PDF→MD bom e rápido |

O ponto incomum: **o "usuário" principal é uma LLM.** Isso muda prioridades de design (ver princípios).

## Princípios

1. **Zero configuração.** `pdfsift arquivo.pdf` faz a coisa certa. As opções são para casos especiais.
2. **Determinismo.** A mesma entrada e a mesma versão produzem exatamente a mesma saída. Sem aleatoriedade, sem dependência de rede ou de hora.
3. **Honestidade.** Quando não conseguir extrair algo (página escaneada, fonte sem mapeamento Unicode, tabela incerta), dizer isso de forma explícita e acionável. Nunca inventar.
4. **Economia de contexto.** Não gastar tokens com ruído: cabeçalhos e rodapés repetidos, números de página, hifenização, espaços. Permitir ler o documento em partes (`toc`, `--pages`).
5. **Offline e seguro.** Nenhum acesso à rede. Tratar o PDF como entrada não confiável.
6. **Sem ML.** Somente heurísticas explicáveis. Se um caso exigir modelo, ele fica fora do escopo (ou entra no futuro como opção separada).
7. **Fácil de obter.** Disponível onde o agente estiver: `npx`, `uvx`, gerenciadores de pacotes, binário direto.

## Não-objetivos

- **OCR.** Páginas sem camada de texto viram imagem, com aviso. Se a página tiver camada OCR invisível (comum em PDFs escaneados), ela é usada.
- **Fidelidade visual.** Colunas, posições, cores e fontes não são preservadas. A ordem de leitura sim.
- **Editar ou gerar PDFs**, ou converter MD→PDF.
- **Fórmulas matemáticas em LaTeX.** Sem modelo isso é quase impossível. Fórmulas saem como texto ou imagem.
- **Formulários interativos.** Talvez extrair valores de campos no futuro.

## Como saberemos que deu certo

- Num corpus de PDFs variados, a hierarquia de títulos e as listas saem corretas na grande maioria dos documentos digitais.
- Num teste com agentes que tenham a ferramenta disponível, eles a escolhem no lugar de `pdftotext` e respondem perguntas sobre o documento com mais precisão.
- A ferramenta fica disponível em pelo menos npm, PyPI, crates.io, Homebrew, Scoop/winget e AUR.
