# Arquitetura

Este documento tem duas partes: **como um PDF funciona por dentro** (o necessário para entender o problema) e **como o pdfsift transforma isso em estrutura**.

---

## Parte 1: o PDF por dentro

### A ideia central: PDF não tem parágrafos

Um PDF é uma **descrição de como desenhar páginas**, não um documento estruturado. Não existe "parágrafo", "título" ou "tabela" no formato básico. Existem instruções do tipo "use a fonte F1 a 12pt, vá para a posição (72, 700), desenhe os glifos `Hello`". Muitas vezes nem existe "palavra": o espaço entre palavras pode ser só um deslocamento horizontal.

**Toda a estrutura precisa ser reconstruída** a partir de geometria e tipografia. Esse é o problema que o projeto resolve.

### Estrutura do arquivo

- **Objetos:** dicionários, arrays, números, strings, nomes e streams (dados binários, normalmente comprimidos com Flate/zlib).
- **Tabela xref:** índice de onde cada objeto está no arquivo. Pode ser quebrada; leitores robustos reconstroem.
- **Catálogo → árvore de páginas → página.** Cada página tem `MediaBox`/`CropBox` (tamanho), `Rotate`, `Resources` (fontes, imagens) e `Contents` (o content stream).

### Content stream: as instruções de desenho

Exemplo simplificado:

```
BT                      % begin text
/F1 12 Tf               % fonte F1, tamanho 12
1 0 0 1 72 700 Tm       % matriz de texto: posição (72, 700)
(Hello) Tj              % desenha a string
[(W) 80 (orld)] TJ      % desenha com ajustes de espaçamento (kerning)
ET                      % end text
```

Implicações:
- **A ordem no stream não é a ordem de leitura.** Um gerador pode desenhar o rodapé primeiro, ou cada coluna intercalada.
- **O tamanho efetivo** é o tamanho da fonte × a escala das matrizes (`Tm`, `cm`). Uma fonte "1pt" com matriz de escala 12 é, visualmente, 12pt.
- **Espaços podem não existir.** Eles precisam ser inferidos pela distância entre glifos.
- **Render mode 3 = texto invisível.** É assim que PDFs escaneados com OCR guardam o texto (camada invisível sobre a imagem). Esse texto é valioso.

### Fontes e codificação: onde o texto vira lixo

Os bytes da string não são Unicode. São **códigos de glifo**, cujo significado depende da fonte:
- **Fontes simples** (Type1, TrueType): um byte por glifo e uma `Encoding` (WinAnsi, MacRoman ou customizada com `Differences`).
- **Fontes compostas** (Type0/CID): dois ou mais bytes por glifo, mapeados por CMap.
- **ToUnicode CMap:** tabela opcional que diz "glifo X = caractere Y". **Sem ela, e sem uma codificação padrão, não há como saber qual letra é.** É daí que vem o texto "embaralhado" de alguns PDFs.
- **Ligaduras:** "fi" e "fl" podem ser um único glifo (U+FB01). É preciso normalizar.
- **Type3:** glifos desenhados como gráficos. Costumam ter mapeamento ruim.
- **Nome da fonte** (ex.: `ABCDEF+Helvetica-Bold`): o prefixo é um subset aleatório, e o sufixo indica peso e estilo. Há também os flags no `FontDescriptor` (Bold, Italic, FixedPitch) e o `StemV`/peso.

Por isso usamos o **PDFium**: ele já resolve esse emaranhado de codificações. Ver [decisão 0002](decisoes/0002-motor-pdfium.md).

### Imagens

- **Image XObjects:** imagens nomeadas, desenhadas com `Do`. A posição e o tamanho vêm da matriz `cm` ativa.
- **Imagens inline** (`BI … ID … EI`): pequenas, dentro do próprio stream.
- **Filtros:** `DCTDecode` (JPEG, pode ser copiado direto), `JPXDecode` (JPEG 2000), `FlateDecode` (pixels brutos, que precisam virar PNG), `JBIG2Decode`/`CCITTFax` (monocromático, comum em escaneados).
- **Máscaras** (`SMask`): transparência separada da imagem.
- **Uma "figura" pode ser várias imagens** (ladrilhos) ou **gráficos vetoriais**, que não são imagem nenhuma. Nesse último caso, a única forma de exportar é renderizar a região.

### Form XObjects

Sub-streams reutilizáveis. Contêm texto e imagens, às vezes aninhados. Logos e cabeçalhos repetidos muitas vezes são forms.

### Estrutura "de graça", quando existe

1. **Outline (marcadores):** árvore de títulos com destino (página e posição). É o sinal mais confiável de títulos e hierarquia, mas muitos PDFs não têm.
2. **Tagged PDF** (`StructTreeRoot`): árvore semântica com H1-H6, P, L/LI, Table/TR/TD, Figure (com `/Alt`), ligada ao conteúdo por *marked content* (MCID). Quando é bem feita, entrega quase tudo pronto. Mas muitas vezes é ausente ou de baixa qualidade, gerada automaticamente.
3. **Artifacts:** em PDFs com tags, cabeçalhos, rodapés e números de página podem estar marcados como `/Artifact`, ou seja, ignoráveis.
4. **Anotações de link** (`/Link` com URI): retângulos clicáveis que podem ser cruzados com o texto que cobrem.
5. **Metadados:** `Info` (Title, Author) e XMP.

---

## Parte 2: o pipeline do pdfsift

```
PDF
 │  1. Carregar        (PDFium: abrir, senha, páginas)
 ▼
 │  2. Primitivas      glifos (texto, fonte, tamanho, peso, cor, bbox, render mode)
 │                     imagens (bbox, bytes, filtro) · caminhos vetoriais · links
 ▼
 │  3. Agrupar         glifos → palavras → linhas → blocos
 ▼
 │  4. Ordem de leitura   detecção simples de colunas; ordenar blocos
 ▼
 │  5. Limpar          remover cabeçalhos/rodapés repetidos, números de página
 ▼
 │  6. Classificar     título · parágrafo · item de lista · tabela · código ·
 │                     legenda · imagem · nota de rodapé
 ▼
 │  7. Hierarquia      níveis de título, aninhamento de listas, juntar
 │                     parágrafos que atravessam página/coluna
 ▼
 │  8. Emitir          Markdown ou JSON + arquivos de imagem
```

Fontes de sinal, da mais confiável para a menos:
**tags estruturais > outline > tipografia/geometria**. Cada etapa usa o melhor sinal disponível e recorre ao seguinte quando ele falta.

### Etapas e heurísticas

**3. Agrupar**
- Palavras: espaço explícito, ou um gap horizontal maior que uma fração da largura média dos glifos.
- Linhas: glifos com baseline parecida (tolerância proporcional ao tamanho da fonte) e sobreposição vertical.
- Blocos: linhas consecutivas com espaçamento regular, alinhamento compatível e tipografia parecida.

**4. Ordem de leitura**
Mesmo descartando o layout, **é preciso detectar colunas**. Senão, um artigo em duas colunas sai com as linhas intercaladas. A abordagem inicial é procurar "corredores" verticais vazios (análise de projeção / XY-cut) e ler coluna por coluna.

**5. Limpar**
Texto que se repete em uma faixa de posição parecida (topo ou base) em muitas páginas é cabeçalho ou rodapé. Números de página: dígitos isolados na faixa de margem, em sequência ao longo das páginas.

**6. Classificar**
- **Corpo do texto:** o tamanho de fonte com mais caracteres no documento (moda ponderada).
- **Título:** maior que o corpo, ou do mesmo tamanho mas em negrito, curto, isolado, sem pontuação final. Os níveis saem do agrupamento dos tamanhos de título distintos. Uma numeração "2.3.1" reforça o nível.
- **Lista:** começa com marcador (`•`, `◦`, `▪`, `–`, `-`, `*`) ou enumerador (`1.`, `1)`, `a)`, `(i)`, `iv.`). O recuo indica o aninhamento. As linhas de continuação de um item ficam alinhadas ao texto, não ao marcador.
- **Código:** fonte monoespaçada (flag FixedPitch ou nome Courier, Mono, Consolas…) em várias linhas seguidas.
- **Tabela:**
  - *Com bordas:* grade formada por caminhos vetoriais (linhas e retângulos). As interseções definem as células.
  - *Sem bordas:* várias linhas com gaps verticais alinhados e consistentes (colunas de texto). É o caso mais difícil. Começar conservador: na dúvida, não é tabela.
- **Legenda:** bloco curto colado a uma imagem ou tabela, começando com "Figura", "Fig.", "Tabela", "Table"…
- **Nota de rodapé:** fonte menor na parte inferior, com marcador sobrescrito correspondente no texto.

**7. Hierarquia e fusões**
- Desfazer a hifenização: `infor-` + `mação` → `informação`, só quando a palavra termina em hífen no fim da linha e a próxima começa em minúscula. **(?)** Hifens legítimos ("bem-vindo") exigem cuidado.
- Um parágrafo que continua na próxima página ou coluna é juntado, desde que não termine em pontuação final e o próximo bloco comece em minúscula.

**Formatação inline:** negrito e itálico por trecho (não por linha inteira, onde seria ruído), links a partir das anotações, sobrescrito para chamadas de nota.

### Imagens

- Extrair as imagens nativas. JPEG é copiado sem recodificar; o resto vira PNG.
- Deduplicar por hash do conteúdo.
- Ignorar imagens minúsculas ou decorativas (abaixo de um limiar de área, ou linhas de 1px).
- Página sem texto, mas com uma imagem cobrindo tudo: provável página escaneada. Renderizar a página inteira e emitir um aviso.
- Figura vetorial (muitos caminhos numa região, sem imagem): renderizar a região como PNG **(?)**.

### Modelo de dados interno (rascunho)

```rust
struct Document { meta: Meta, pages: Vec<Page>, warnings: Vec<Warning> }
struct Page     { number: u32, blocks: Vec<Block> }
enum Block {
    Heading   { level: u8, spans: Vec<Span> },
    Paragraph { spans: Vec<Span> },
    List      { ordered: bool, items: Vec<ListItem> },
    Table     { rows: Vec<Vec<Cell>>, header_rows: usize },
    Code      { text: String },
    Image     { path: String, alt: Option<String>, w: u32, h: u32 },
    Footnote  { id: String, spans: Vec<Span> },
}
struct Span { text: String, bold: bool, italic: bool, link: Option<String> }
```

O mesmo modelo alimenta a saída Markdown e a JSON.

### Crates previstas

| Função | Crate |
|---|---|
| Motor PDF | `pdfium-render` |
| CLI | `clap` |
| JSON | `serde`, `serde_json` |
| Imagens (PNG) | `image` ou `png` |
| Hash para deduplicação | `blake3` ou `xxhash-rust` |
| MCP | `rmcp` (SDK oficial em Rust) |
| Testes de snapshot | `insta` |

## Testes e qualidade

- **Corpus de PDFs** em `tests/corpus/`, apenas com licença permissiva ou domínio público: artigos (arXiv com licença CC), documentos governamentais, manuais, PDFs gerados por LaTeX, Word, Google Docs, LibreOffice, navegadores e scanners.
- **Snapshots** (`insta`): a saída Markdown de cada PDF é versionada, e qualquer mudança aparece no diff da revisão.
- **Métricas** num subconjunto anotado à mão: precisão e recall de títulos (com nível), listas e tabelas.
- **Robustez:** PDFs corrompidos ou maliciosos não podem causar pânico nem travar. Fuzzing com `cargo-fuzz` mais adiante.
