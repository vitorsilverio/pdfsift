# Roadmap

Cada fase termina com algo verificável. A ordem prioriza **aprender com PDFs reais antes de decidir as heurísticas**.

## Fase 0: fundação
- [x] Escolher o nome ([decisão 0001](decisoes/0001-nome.md))
- [x] Documentar visão, uso, arquitetura, distribuição e adoção
- [x] Criar o repositório no GitHub
- [x] Decidir a licença: MIT OR Apache-2.0 ([decisão 0003](decisoes/0003-licenca.md))
- [x] Definir a estratégia de corpus de testes ([corpus.md](corpus.md))

O nome **não** é reservado agora: ele só será publicado nos registros junto com o primeiro alfa funcional (fim da fase 2), para não deixar pacotes vazios caso o projeto pare. O risco aceito é alguém registrar `pdfsift` antes.

## Fase 1: spike, olhar os dados
- [x] Projeto Cargo com `pdfium-render`
- [x] Comando de depuração `pdfsift dump`: objetos de texto com fonte, tamanho, peso, bbox e render mode; imagens com bbox e filtro; caminhos; links; outline; árvore de tags com MCIDs
- [x] Primeira análise: [achado 001](achados/001-kitchen-sink.md) (o mesmo documento em 4 produtores)
- [x] `dump --chars --region`: nível de caractere de uma região ([achado 002](achados/002-caracteres-e-tabela.md))
- [ ] Abrir issue/PR no `pdfium-render`: `has_unicode_map_error()` invertido, iterador de chars que para no primeiro erro, `structure_tree()` sem travessia
- [ ] Relatar ao PDFium: `FPDFPageObjMark_GetParamStringValue` decodifica bytes crus como UTF-8 (achado 007; contorno: `GetParamBlobValue`)
- [ ] Relatar ao pandoc: o writer ODT não escreve células cobertas e erra o alinhamento após rowspan (achado 006)
- [ ] Verificar o link estático do PDFium nos alvos principais
- [ ] Corpus inicial: ~10 PDFs gerados por nós a partir de fontes conhecidas, mais ~10 de terceiros com licença clara, com o manifesto ([corpus.md](corpus.md)). Hoje: 3 gerados × 4–5 produtores; 4 de terceiros (arXiv CC BY, USGS), `MANIFEST.toml` e `THIRD_PARTY_LICENSES` ([achado 010](achados/010-colunas-pdfs-reais.md))
- [ ] Analisar os dumps juntos e **revisar as heurísticas da arquitetura com base no que aparecer**

## 0.1.0: alfa (publicada em 2026-11-29)
- [x] Glifos → palavras → linhas → blocos (`src/layout`, `pdfsift blocks`, [achado 004](achados/004-agrupamento-linhas-blocos.md))
- [x] Ordem de leitura com detecção de colunas: medianizes como faixas verticais vazias, detectadas **antes** da formação de linhas; linha justificada não é cortada ([achado 005](achados/005-colunas-ordem-de-leitura.md))
- [x] Corpus: PDFs reais em 2 e 3 colunas (LaTeX IEEE/ACM, Word, InDesign; [achado 010](achados/010-colunas-pdfs-reais.md))
- [x] Colunas robustas em PDFs reais: texto de figuras, recuo de lista, `table*` por intrusão e réguas ([achado 012](achados/012-colunas-robustas.md)). Pendentes: grade de autores (ACM), intrusão pela coluna da direita, réguas/marcadores dentro de forms, preenchimento só em linhas de prosa. Proposta original do achado 010: cortar a medianiz onde o texto passa da borda dominante da coluna (`table*`; réguas confirmam); excluir da detecção as palavras de forms/figuras; recuo pendente de lista (< ~1,5 em só com marcadores) não limita a coluna; preenchimento medido só em linhas de prosa
- [x] Trocar as bandas globais por decomposição recursiva (XY-cut pela medianiz mais longa) para layouts aninhados (USGS)
- [x] Corpus com duas colunas, hifenização e ligaduras, mais saída LibreOffice com tags ([achado 003](achados/003-colunas-hifenizacao-ligaduras.md))
- [x] Tratar U+0002/U+00AD como especiais e normalizar U+FB00–FB06 na extração ([achado 009](achados/009-extracao-sinais.md)); o hífen de fim de linha voltou ao texto
- [x] `dump --marks`: marcas de marked content e ActualText ([achado 007](achados/007-actualtext.md))
- [x] Extração: por caractere o objeto de origem, MCID, ActualText (marca e árvore) e artefato; por página o mapa MCID → ActualText (achado 009)
- [x] `/Artifact` de paginação como sinal de mobília, inferido pela presença de `/Subtype` (o nome não é legível; achado 009)
- [x] Remoção de cabeçalhos, rodapés e números de página, antes das colunas: 77/77 no corpus gerado, 0 remoções falsas ([achado 008](achados/008-cabecalhos-rodapes.md))
- [x] Títulos (outline → tags → tipografia) com níveis: 100 % no corpus gerado (achado 011). Pendente: negrito também por sufixos (`Medi`, `TB`, `TBO`) e peso relativo (achado 010)
- [x] `Word` carregar o intervalo dos seus caracteres e ligar `hyphen::decide` (achado 009: 0 erros no Typst, LibreOffice e Chrome; 5/64 no LaTeX) às linhas em ordem de leitura, depois da mobília
- [x] Primeira saída Markdown: `pdfsift <arquivo.pdf>`, parágrafos com fusão entre colunas e páginas, listas simples, código, texto de figura como comentário ([achado 011](achados/011-primeira-saida-markdown.md)); melhor que `pdftotext` em ordem de leitura, hífens, mobília e estrutura, pior em tabelas
- [x] Marcadores de página; `--pages`, `-o`, `--no-page-markers`, `-q`
- [x] Tabelas mínimas: GFM quando a grade é certa, bloco de layout quando incerta; 0 tabelas falsas ([achado 013](achados/013-tabelas-minimas.md))
- [x] **Alfa 0.1.0:** publicada em 2026-11-29 no GitHub Releases, crates.io, PyPI, npm (`@vitorsilverio/pdfsift`) e Homebrew ([release-0.1.0.md](release-0.1.0.md))

## Versões

Cada versão tem um tema e é publicada quando todos os itens estão feitos e verificados no corpus (milestones no GitHub com o mesmo nome; a fonte da verdade é este arquivo). Critério geral: a LLM deve entender a informação sem interpretar a estrutura do PDF.

### 0.1.1: correção (publicada em 2026-11-29)
- [x] README certo nas páginas do crates.io, PyPI e npm (o da 0.1.0 diz "not released yet")
- [x] Primeira publicação por trusted publishing (npm e crates.io; 0.1.1 publicada em 2026-11-29); depois apagar `NPM_TOKEN` e o token local do crates.io
- [x] Marcador de nota colado ao texto no Typst (`1Notas`), sem implementar notas ainda: separar a chamada

Microtarefas (agentes em paralelo):
- [x] **0.1.1-a** (`agent/nota-sobrescrito`): chamada de nota sobrescrita como dígitos sobrescritos Unicode (`frase.¹`) e início da nota separado (`¹ Notas…`); validação no corpus inteiro
- [x] **0.1.1-b** (coordenador): versão 0.1.1 no `Cargo.toml`/`pyproject.toml`, `CHANGELOG.md`, release por trusted publishing, conferir os canais, apagar os tokens antigos

### 0.2.0: imagens (publicada em 2026-11-30)
- [x] Extração nativa (JPEG sem recodificar, resto em PNG), deduplicação, filtro de decorativas
- [x] Caminhos e diretórios conforme a [decisão 0004](decisoes/0004-imagens-caminhos.md) (`--assets`, `--no-images`)
- [x] Legendas como texto alternativo (depois a tag `/Alt`)
- [x] Detecção de páginas escaneadas, renderização da página e aviso
- [x] Uso da camada OCR invisível quando existir
- [x] Texto de figura: hoje é um comentário; decidir com as imagens (questão 6b)
- [x] Corpus: documento com imagens (raster, vetorial, decorativa, escaneada)

Microtarefas, 1ª leva (agentes em paralelo):
- [x] **0.2.0-a** (`agent/corpus-imagens`, achado 014): documento `images` no corpus (raster JPEG e PNG, com transparência, figura vetorial, imagem decorativa, imagem repetida, página escaneada) nos 5 produtores
- [x] **0.2.0-b** (`agent/imagens-medidas`, achado 015): como cada produtor guarda imagens (filtros, máscaras, forms, repetição, `/Alt`, tamanho exibido × nativo, decorativas); `dump` mostra o que faltar
- [x] **0.2.0-c** (`agent/imagens-extracao`, achado 016): extração e gravação (JPEG sem recodificar, resto em PNG, deduplicação), caminhos da decisão 0004, `--assets`, `--no-images`, `![alt](…)` na posição de leitura
- [x] **0.2.0-d** (`agent/paginas-escaneadas`, achado 017): detectar página escaneada (imagem cobrindo a página, sem texto ou só com texto invisível de OCR), renderizar a página e avisar

- [x] **0.2.0-e** (`agent/scans-reais`, achado 017): scans reais do documento `images`: o LibreOffice põe o scan só dentro das margens (59 % da folha) com o número da página visível, e hoje sai como "has no text"; a camada OCR do LaTeX (p. 5) já é reconhecida. Teste positivo nos 5 PDFs

Microtarefas, 2ª leva (agentes em paralelo):
- [x] **0.2.0-f** (`agent/legendas`, achado 018): legenda geométrica como alt (abaixo/ao lado, prefixo `Fig.`/`Figura`/`Figure`, achado 015), depois `/Alt`; a legenda que virou alt não se repete como parágrafo; alt igual à legenda não duplica
- [x] **0.2.0-g** (`agent/decorativas`, achado 019): filtro de decorativas medido no documento `images` (ornamento repetido 5×, ícones) e nos terceiros: `/Artifact`, tamanho exibido, aspecto, repetição na mesma posição; ícones em tabela continuam conteúdo
- [x] **0.2.0-h** (`agent/figuras-render`, achado 020): form de figura com várias imagens ou texto (mapa USGS) e figuras vetoriais (ICASSP, Word, gráficos do Chrome/LibreOffice/Typst) renderizados como **uma** imagem; os rótulos internos deixam de virar parágrafos
- [x] **0.2.0-i** (`agent/alfa-scan-jpeg`): aplicar a SMask quando a máscara não é toda opaca (questão 9k); scan de uma imagem só copia o JPEG original em vez de renderizar
- [x] **0.2.0-z** (coordenador): README (`--assets`, `--no-images`, diretório das imagens, páginas escaneadas), CHANGELOG, release

Depois da 0.2.0 (achados 019 e 020): ícones inline na célula da tabela ou na frase; renderizar só os objetos da figura (sem texto vizinho); medir gráficos reais (matplotlib, Excel), tabelas zebradas e caixas de destaque; figuras vetoriais sem rótulo; legenda de tabela (`Tabela N`, acima) com `src/captions.rs`; páginas giradas (`/Rotate`).

### 0.3.0: interface para agentes (publicada em 2026-11-30)
- [x] `info` (metadados, páginas, se tem texto, se tem tags) e `toc` (sumário com páginas), para o agente ler só o que precisa com `--pages`
- [x] `--json` (espelho estruturado da saída)
- [x] Avisos acionáveis e códigos de saída (questão 7)
- [x] `--help` revisado com foco em LLMs
- [x] Modo `mcp`
- [x] Skill e trecho para AGENTS.md; avaliação de respondibilidade ([achado 021](achados/021-avaliacao-agentes.md)); experimento com agentes reais continua pendente ([adocao.md](adocao.md#validação-testar-com-agentes-de-verdade))

Microtarefas, 1ª leva (agentes em paralelo):
- [x] **0.3.0-a** (`agent/info`): `pdfsift info` (texto curto e `--json`)
- [x] **0.3.0-b** (`agent/toc`): `pdfsift toc` (outline, senão títulos detectados; texto curto e `--json`)
- [x] **0.3.0-c** (`agent/json`): `--json` na conversão (espelho estruturado: blocos, títulos, tabelas, imagens, avisos)
- [x] **0.3.0-d** (`agent/avisos`): avisos acionáveis e códigos de saída (criptografado, corrompido, sem texto; questão 7 → decisão 0007)
- [x] **0.3.0-e** (`agent/mcp`): `pdfsift mcp` por stdio (`pdf_to_markdown`, depois `pdf_info`/`pdf_toc` no merge)

2ª leva: **0.3.0-f** `--help` para LLMs, Agent Skill, trecho para AGENTS.md, experimento com agentes; **0.3.0-z** README, CHANGELOG, release.

### 0.4.0: texto rico (publicada em 2026-11-30)
- [x] Defeitos expostos pela avaliação (achado 021; resolvidos no achado 026, avaliação 95% → 97%; resta a tabela de layout cortada pela página no LaTeX): URL quebrada na linha com espaço (`usgs. gov`), item de lista que engole o parágrafo seguinte (arXiv 2509.09931), tabela de layout cortada por quebra de página, hífen não desfeito (`classifi-cation`, `submis-sions`)
- [x] Nota de rodapé do Chrome sai como lista ordenada (`1. Notas…↩︎`)
- [x] Ênfase inline (negrito, itálico) só no trecho; negrito por sufixos (`Medi`, `TB`, `TBO`) e peso relativo (achado 010)
- [x] Links das anotações `/Link`
- [x] Notas de rodapé conforme a [decisão 0005](decisoes/0005-notas-de-rodape.md); tags `Note` quando a geometria não basta
- [x] Citações em bloco
- [x] Listas que continuam em outra página (aninhamento preservado)
- [x] Idioma (`/Lang`) para ligar as pistas de português da desifenização

Microtarefas, 1ª leva (agentes em paralelo):
- [x] **0.4.0-a** (`agent/inline`, achado 022): ênfase inline (negrito, itálico, ambos; negrito por sufixo e peso relativo) e links das anotações `/Link`, no texto de parágrafos, listas, títulos e células
- [x] **0.4.0-b** (`agent/corpus-texto-rico`, achado 023): documento `rich-text` no corpus: várias notas (inclusive numeração que reinicia), citações (aninhadas), listas que atravessam página, links internos e externos, ênfase mista, URLs longas quebradas na linha
- [x] **0.4.0-c** (`agent/notas`, achado 024): notas de rodapé conforme a decisão 0005 (`[^n]` e definição no fim da página), tags `Note`; nota do Chrome que sai como lista
- [x] **0.4.0-d** (`agent/citacoes-listas`, achado 025): citações em bloco (`> `), listas que continuam em outra página, item de lista que engole o parágrafo seguinte (achado 021)
- [x] **0.4.0-e** (`agent/defeitos-021`, achado 026): URL quebrada na linha sem espaço, hífens não desfeitos (`classifi-cation`, `submis-sions`) com idioma pelo `/Lang`, tabela de layout cortada por quebra de página

Microtarefas, 2ª leva:
- [x] **0.4.0-f** (`agent/tabela-quebra`, achado 027): tabela que continua depois da quebra de página (juntar à parte anterior, cabeçalho repetido descartado; achado 026) e célula mono que sai da tabela (achado 022)
- [x] **0.4.0-g** (`agent/titulo-em-linha`, achado 028): título em linha que se separa quando a linha justificada já foi partida (ICASSP `Baseline Systems.`, `ABSTRACT`; achado 022)
- [x] **0.4.0-z** (coordenador): README, CHANGELOG, release

Adiados para depois da 0.4.0: campo `links` no JSON; experimento com agentes reais (adocao.md, vai para a fase de adoção da 1.0).

### 0.5.0: tabelas II (publicada em 2026-11-30)
- [x] Células mescladas conforme a [decisão 0006](decisoes/0006-celulas-mescladas.md), com spans das tags (`/ColSpan`, `/RowSpan`, `/Scope`) por caractere
- [x] Tabela que continua na página seguinte (cabeçalho repetido) — feito na 0.4.0-f (achado 027)
- [x] Legenda ligada à tabela (0.5.0-c, achado 031)
- [x] Fios vetoriais (Chrome, booktabs) como confirmação de fronteiras (0.5.0-b, achado 030; spans no corpo pelos fios sem caso no corpus)
- [x] Intrusão pela coluna da direita (0.5.0-d, achado 032)

Decisões: [0006](decisoes/0006-celulas-mescladas.md) aceita (achatar e repetir, cabeçalho com ` / `); [0009](decisoes/0009-spans-e-legendas-de-tabela.md) (spans pela geometria só no cabeçalho; legenda como parágrafo logo antes da tabela e `caption` no JSON).

Microtarefas, 1ª leva (agentes em paralelo):
- [x] **0.5.0-a** (`agent/tabela-tags`, achado 029): tags `Table/TR/TH/TD` com `/ColSpan`, `/RowSpan`, `/Scope` levadas por char (como `struct_heading`); grade com spans a partir das tags; emissão achatada (0006); tags mandam quando consistentes com a geometria
- [x] **0.5.0-b** (`agent/tabela-fios`, achado 030): fios vetoriais (booktabs, segmentos por coluna do Chrome, réguas do Typst/Word) como confirmação de fronteiras e de spans no corpo; colspan geométrico só no cabeçalho (0009; Table 1 do ICASSP)
- [x] **0.5.0-c** (`agent/legenda-tabela`, achado 031): legenda ligada à tabela (`Table N`, `Tabela N`, sem número com estilo/vão), parágrafo logo antes, `caption` no JSON
- [x] **0.5.0-d** (`agent/intrusao-direita`, achado 032): tabela larga que entra na medianiz pela coluna da direita (achado 012, limitação "intrusão só pela esquerda")
- [x] **0.5.0-e** (`agent/corpus-tabelas`, achado 033): documento `tables-ii` no corpus: cabeçalho em 2 níveis, rowspan/colspan no corpo, legendas acima/abaixo com e sem número, tabela larga em página de 2 colunas, com produtores com tags

Microtarefas, 2ª leva:
- [x] **0.5.0-f** (coordenador): validação no `tables-ii` (coluna "depois de 0.5.0-a+b+c+d" do achado 033) e nos terceiros; igual ou melhor que o `pdftotext -layout` em todas as tabelas
- [x] **0.5.0-z** (coordenador): README, CHANGELOG, release

Melhorias adiadas (decisão do usuário: publicar a 0.5.0 como estava; vão para depois da 1.0, por não mudarem o formato), medidas no `tables-ii` (achado 033):
- [ ] Typst T9: cabeçalho quebrado (`Popula-⏎ção`) sem mescla fica em layout; deixar as tags substituírem também um bloco de layout que não veio de mescla
- [ ] LibreOffice com tags T6/T7: palavra da prosa em duas colunas entra no candidato e as tags desistem (faixa de duas colunas, achado 033 §6)
- [ ] LaTeX e LibreOffice sem tags T2: rótulo de grupo `Matrículas` sobre a coluna do meio, não sobre as três
- [ ] Legenda abaixo e "(continued)" só com teste unitário; legenda em vários blocos; tags `Caption` não usadas (achado 031)

### 0.6.0: robustez e contrato
Caminho para a 1.0 (combinado com o usuário em 2026-12-01): a 1.0 congela o **formato** ([decisão 0010](decisoes/0010-contrato-de-saida.md)), não a qualidade das heurísticas; melhorias que não mudam o formato entram depois da 1.0. A 0.6.0 traz só o que a estabilidade exige.

- [x] Testes de snapshot (Markdown e JSON) em todo o corpus: toda mudança de saída aparece no diff
- [x] Fuzzing da extração e das heurísticas (sem pânico nem travamento com PDF não confiável)
- [x] PDFs criptografados (com senha vazia, e aviso claro nos outros)
- [x] Páginas giradas, CropBox deslocado, texto girado nas margens (questão 16)
- [x] `"schema": 1` no JSON e JSON Schema publicado (decisão 0010)

Microtarefas, 1ª leva (agentes em paralelo):
- [x] **0.6.0-a** (`agent/snapshots`, achado 034): snapshots de Markdown e `--json` de todo o corpus em arquivos versionados, com modo de atualização explícito
- [x] **0.6.0-b** (`agent/fuzz`, achado 035): fuzzing das etapas puras (layout, tabelas, listas) e da extração com PDFs mutados; corrigir pânicos e laços
- [x] **0.6.0-c** (`agent/criptografados`, achado 036): senha vazia (usuário) abre sem `--password`; corpus com RC4/AES-128/AES-256, só senha de dono, permissões; mensagens
- [x] **0.6.0-d** (`agent/rotacao`, achado 037): `/Rotate` 90/180/270, CropBox/MediaBox deslocados, texto girado nas margens (carimbo do arXiv), no corpus e na extração
- [x] **0.6.0-e** (`agent/schema-json`, achado 038): `schema: 1`, `docs/schema/pdfsift.schema.json`, teste que valida a saída de todo o corpus contra o schema; conferir `--no-images` e os comentários contra a decisão 0010

Relato de um colega (PDF do Google Docs, fora do repositório):
- [x] **0.6.0-f** (`agent/gdocs`, achado 039): entrelinha folgada medida nas quebras de linha (espaçamento 1,5); tabelas com fios e células com respiro, pelas tags ou por linhas encaixotadas; frações em destaque em forma linear; corpus `loose-layout`
- [x] Caracteres acima de U+FFFF (pares substitutos) e letras matemáticas como letras comuns (decisão 0010)
- Próximo (depois da 0.6.0): juntar pelas tags as tabelas que atravessam páginas; grades de tags com células vazias

- [x] **0.6.0-z** (coordenador): README, CHANGELOG, release.

### 0.7.0: 1.0 candidata (contrato escrito e benchmarks)
- [x] Contrato de saída completo em [usage.md](usage.md) (cada construção de Markdown e cada campo do JSON), revisado contra os snapshots
- [x] Corpus de terceiros maior com comparação automática contra o `pdftotext`; benchmarks (qualidade e velocidade) no README
- [x] Revisar mensagens de erro/aviso e `--help` como parte do contrato

Microtarefas, 1ª leva (agentes em paralelo; modelo escolhido pela complexidade, para economizar tokens):
- [x] **0.7.0-a** (`agent/contrato`, achado 040, Sonnet): contrato de saída completo em `usage.md`, cada construção de Markdown e cada campo do JSON, conferido contra os snapshots e o JSON Schema
- [x] **0.7.0-b** (`agent/corpus-terceiros`, achado 041, Sonnet): mais PDFs de terceiros com licença livre (Word, Google Docs, relatórios do governo, espaço duplo) e comparação automática com o `pdftotext` (`evals/`)
- [x] **0.7.0-c** (`agent/mensagens`, achado 042, Sonnet): revisar avisos, erros e `--help` como contrato (texto, códigos de saída, consistência entre CLI, JSON e MCP)
- [x] **0.7.0-d** (`agent/tabelas-paginas`, achado 043, Sonnet): juntar pelas tags as tabelas que atravessam páginas; grades de tags com células vazias (questão 21)
- [x] **0.7.0-e** (`agent/ci`, achado 044, Sonnet): CI a cada push e PR em Linux, macOS e Windows (fmt, clippy, testes com PDFium)
- [x] **0.7.0-f** (`agent/benchmark`, achado 045, Haiku): script de velocidade (pdfsift × `pdftotext`, build release) e tabela de tempos do corpus

- [x] **0.7.0-g** (`agent/json-paginas`, achado 046, Sonnet): decisões do usuário sobre o achado 040: no JSON, lista e citação continuam divididas por página com `"continued": true`, e o parágrafo de continuação de um item de lista fica no item; `alt` da página escaneada igual ao Markdown; `info` sugere OCR quando há páginas escaneadas

Achados da 2ª leva (achado 041, corpus de terceiros; o merge com d já juntou as tabelas "—Con." do Census, −6% de tamanho):
- Pontilhados (`| . | . |`) e legendas repetidas em tabelas largas; meta: Census ≤ 1,3× o `pdftotext`
- Cabeçalho e rodapé do Google Docs nunca removidos; itens numerados em negrito virando títulos (`# 1. 1. …`)
- Letra solta no início do parágrafo ("A") tomada como marcador
- Tabelas SE/ENTÃO de duas colunas (W-9) e caixas com rótulo (TIP do 1040-ES)
- ~~Determinismo entre plataformas~~: resolvido na 0.7.0-h (achado 047); risco restante: caixas soltas dependem da fonte substituta do sistema quando a fonte não vem embutida

- [x] **0.7.0-h** (`agent/determinismo`, achado 047, Sonnet): mesma saída em todas as plataformas (a CI achou a p. 8 da rotação diferente no Linux)

- [x] **0.7.0-z** (coordenador): benchmarks e contrato no README, CHANGELOG, release.

### 1.0.0: estável
- [x] Congelar o formato de saída (decisão 0010, `docs/usage.md`), 2026-12-03
- [x] Benchmarks no README (0.7.0: corpus de terceiros e velocidade)
- [ ] Registro MCP, listas awesome
- [ ] Experimento com agentes reais (adocao.md, passos 2–3): kit pronto (achado 048); rodada adiada para depois da 1.0 (não muda o formato)

Microtarefas para a 1.0 (2026-12-03; modelo pela complexidade):
- [ ] **1.0-a** (`agent/agentes-reais`, achado 048, Sonnet): kit do experimento com agentes reais (tarefas, prompts, pontuação); depois, rodada com agentes Haiku lançados pelo coordenador
- [x] **1.0-b** (`agent/gdocs-mobilia`, achado 049, Sonnet): Google Docs: cabeçalho e rodapé removidos, itens numerados que viram título, parágrafo partido
- [x] **1.0-c** (`agent/registro-mcp`, Sonnet): `context7.json`, `docs/usage.md` em inglês (o contrato de uso vira texto voltado ao usuário; o Context7 só indexa inglês), `server.json` do registro MCP oficial, lista de diretórios e listas "awesome" com textos prontos. Só prepara; o usuário submete
- [x] ~~Retorno dos colegas~~: o usuário decidiu seguir sem nova rodada (2026-12-03)

### 1.1.0: rota curta (mais acerto e menos tokens que o fluxo padrão do agente)
Critério de sucesso (usuário, 2026-12-07): numa rodada com agentes reais, o agente com pdfsift tem que **acertar mais e gastar menos tokens** que o mesmo agente no seu fluxo padrão (sem instrução: Read, pdftotext, pypdf). As duas metas juntas; se uma falhar, o objetivo não foi atingido. Origem: rodada Haiku de 2026-12-07 (empate em acerto, mediana 942 × 879 tokens), achados 048 e 050.

- [x] **1.1-0** (sessão principal): linhas de largura total fora da grade da tabela (achado 050; Census −44%)
- [ ] **1.1-a** (`agent/corpus-ampliado`, achado 051, Sonnet): mais PDFs de terceiros e perguntas com gabarito
- [ ] **1.1-b** (`agent/comparacao`, achado 052, Sonnet): `evals/compare.py`, onde o pdftotext ganha e por quê (sem LLM)
- [x] **1.1-c** (`agent/quebra-linhas`, achado 053, Sonnet): medido; uma frase por linha corta ~50% do grep, recomendação: opção explícita primeiro
- [ ] **1.1-d** (`agent/rodape-unico`, achado 054, Sonnet): rodapé repetido com conteúdo único (DOI) mantido na primeira ocorrência
- [ ] **1.1-e** (`agent/find`, Sonnet): `pdfsift find` e ferramenta MCP `pdf_search`: ocorrências com página, seção e cabeçalho da tabela
- [ ] **1.1-f** (`agent/frases`, Sonnet): `--line-breaks sentence` (e parâmetro no MCP), opção explícita
- [ ] **1.1-g** (depois de e): conduzir a rota: descrições das ferramentas MCP, dica no topo de saídas grandes, `next:` do `info`, skill e trecho para AGENTS.md, `llms.txt`
- [ ] **1.1-h** (depois de tudo): rodada com agentes: condição C (fluxo padrão, sem instrução) × A (pdfsift com a rota), Haiku + um modelo do OpenRouter pelo OpenCode; critério acima

### Depois da 1.0 (melhorias compatíveis, sem mudar o formato)
- [ ] Desempenho (achado 045: ~29 ms/página, 3× o `pdftotext`): medir com profiler (`samply`) antes de mexer. Medido em 2026-12-02: as heurísticas de layout custam menos de 3 ms/página; o gasto está na extração de caracteres (12–31 ms/página: muitas chamadas FFI por caractere, documento e camada de texto carregados duas vezes, passada extra de direções) e, em PDFs com figuras, na análise de imagens mesmo com `--no-images`. Ler o PDF em si não é o gargalo (`pdftotext`: 36 ms no PDF da USGS)
  - Cargas repetidas (medido em 2026-12-02, release): abrir o documento duas vezes custa <1 ms; o desperdício real é carregar cada página 2–3 vezes (pdfium-render e a página crua das tags, de novo em imagens e no `convert.rs`) e montar a camada de texto duas vezes (`char_objects`): ~20% do tempo no arXiv. Ordem: (1) uma página crua por página, reaproveitada; (2) uma camada de texto só, lendo os caracteres pela API direta; (3) documento único só com PR na pdfium-render (`handle()` é `pub(crate)`), ganho <1 ms
- [ ] Tabelas: itens adiados da 0.5.0 (seção 0.5.0 acima)
- [ ] Texto Type3 dentro de forms com coordenadas erradas (questão 15)
- [ ] Mobília: cabeçalho de duas linhas, título corrente sem número, `twoside`, numeração romana → arábica
- [ ] Colunas: grade de autores (ACM), barra lateral, colunas de larguras diferentes; réguas/marcadores dentro de forms; ordem das tags × geométrica (questão 9h)
- [ ] `cargo binstall` com PDFium; Scoop, winget, AUR, Docker; npm com pacotes por plataforma
- [ ] Instalador npm exige `xz` (arquivos `.tar.xz` do cargo-dist): falha em imagens mínimas como `node:22-slim` (visto em 2026-12-03 ao montar o Dockerfile do Glama). Publicar também `.tar.gz` ou documentar; o PyPI (`uv tool install pdfsift`) não tem o problema
- [ ] Logo da ferramenta (README, Glama, registros), pedido do usuário em 2026-12-03
