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

## Fase 2: texto estruturado (MVP)
- [x] Glifos → palavras → linhas → blocos (`src/layout`, `pdfsift blocks`, [achado 004](achados/004-agrupamento-linhas-blocos.md))
- [ ] Usar as tags (`Note`, `LI`) quando a geometria não basta (ex.: chamada de nota no Typst)
- [ ] Varrer marcadores vetoriais dentro de form XObjects
- [x] Ordem de leitura com detecção de colunas: medianizes como faixas verticais vazias, detectadas **antes** da formação de linhas; linha justificada não é cortada ([achado 005](achados/005-colunas-ordem-de-leitura.md))
- [x] Corpus: PDFs reais em 2 e 3 colunas (LaTeX IEEE/ACM, Word, InDesign; [achado 010](achados/010-colunas-pdfs-reais.md))
- [x] Colunas robustas em PDFs reais: texto de figuras, recuo de lista, `table*` por intrusão e réguas ([achado 012](achados/012-colunas-robustas.md)). Pendentes: grade de autores (ACM), intrusão pela coluna da direita, réguas/marcadores dentro de forms, preenchimento só em linhas de prosa. Proposta original do achado 010: cortar a medianiz onde o texto passa da borda dominante da coluna (`table*`; réguas confirmam); excluir da detecção as palavras de forms/figuras; recuo pendente de lista (< ~1,5 em só com marcadores) não limita a coluna; preenchimento medido só em linhas de prosa
- [x] Trocar as bandas globais por decomposição recursiva (XY-cut pela medianiz mais longa) para layouts aninhados (USGS)
- [ ] Ordem das tags × ordem geométrica: comparar antes de preferir uma (Word confiável, InDesign não)
- [ ] Corpus: barra lateral e colunas de larguras diferentes
- [x] Corpus com duas colunas, hifenização e ligaduras, mais saída LibreOffice com tags ([achado 003](achados/003-colunas-hifenizacao-ligaduras.md))
- [x] Tratar U+0002/U+00AD como especiais e normalizar U+FB00–FB06 na extração ([achado 009](achados/009-extracao-sinais.md)); o hífen de fim de linha voltou ao texto
- [x] `dump --marks`: marcas de marked content e ActualText ([achado 007](achados/007-actualtext.md))
- [x] Extração: por caractere o objeto de origem, MCID, ActualText (marca e árvore) e artefato; por página o mapa MCID → ActualText (achado 009)
- [x] `/Artifact` de paginação como sinal de mobília, inferido pela presença de `/Subtype` (o nome não é legível; achado 009)
- [x] Remoção de cabeçalhos, rodapés e números de página, antes das colunas: 77/77 no corpus gerado, 0 remoções falsas ([achado 008](achados/008-cabecalhos-rodapes.md))
- [ ] Mobília: cabeçalho de duas linhas, título corrente sem número, `twoside`, numeração romana → arábica (corpus e regra)
- [x] Títulos (outline → tags → tipografia) com níveis: 100 % no corpus gerado (achado 011). Pendente: negrito também por sufixos (`Medi`, `TB`, `TBO`) e peso relativo (achado 010)
- [x] `Word` carregar o intervalo dos seus caracteres e ligar `hyphen::decide` (achado 009: 0 erros no Typst, LibreOffice e Chrome; 5/64 no LaTeX) às linhas em ordem de leitura, depois da mobília
- [ ] Idioma (`/Lang`) para ligar as pistas de português da desifenização
- [x] Primeira saída Markdown: `pdfsift <arquivo.pdf>`, parágrafos com fusão entre colunas e páginas, listas simples, código, texto de figura como comentário ([achado 011](achados/011-primeira-saida-markdown.md)); melhor que `pdftotext` em ordem de leitura, hífens, mobília e estrutura, pior em tabelas
- [ ] Ênfase inline e links
- [x] Marcadores de página; `--pages`, `-o`, `--no-page-markers`, `-q`
- [x] Tabelas mínimas: GFM quando a grade é certa, bloco de layout quando incerta; 0 tabelas falsas ([achado 013](achados/013-tabelas-minimas.md))
- [ ] Tabelas: spans das tags (`/ColSpan`, `/RowSpan`) por caractere, tabela que continua na página seguinte (cabeçalho repetido), réguas como confirmação, legenda ligada
- [ ] `dump`/`blocks` sem pânico com pipe quebrado
- [ ] Testes de snapshot no corpus
- [x] **Alfa 0.1.0:** publicada em 2026-11-29 no GitHub Releases, crates.io, PyPI, npm (`@vitorsilverio/pdfsift`) e Homebrew ([release-0.1.0.md](release-0.1.0.md))

## Fase 3: imagens
- [ ] Extração nativa (JPEG direto, resto em PNG), deduplicação, filtro de decorativas
- [ ] Detecção de páginas escaneadas, renderização e aviso
- [ ] Uso da camada OCR invisível quando existir
- [ ] Legendas como texto alternativo

## Fase 4: listas e código
- [ ] Listas ordenadas e não ordenadas, aninhamento, continuação de item
- [ ] Blocos de código (fonte monoespaçada)

## Fase 5: tabelas
- [ ] Tabelas com bordas (grade vetorial)
- [ ] Tabelas sem bordas: colunas por "faixas x vazias em todas as linhas do bloco" (regra proposta no [achado 002](achados/002-caracteres-e-tabela.md)), de forma conservadora
- [ ] Medir falsos positivos da detecção de colunas no corpus inteiro (parágrafos justificados, páginas sem tabela)
- [x] Corpus: tabela difícil ([achado 006](achados/006-tabelas-dificeis.md))
- [ ] Colunas de tabela com alinhamento testado por coluna (esquerda/direita/centro), exigindo ≥ 3 linhas lógicas e rejeitando alinhamento só nas margens do bloco (achado 006)
- [ ] Linhas lógicas da tabela por sobreposição vertical das células (rowspan e células centradas na vertical)
- [ ] Ler `/ColSpan`, `/RowSpan` e `/Scope` das tags e reconstruir a grade com células vazias
- [ ] Usar os segmentos de fio (Chrome) como fronteiras exatas de coluna e de span
- [ ] Fallback em HTML para células mescladas

## Fase 6: interface para agentes
- [ ] `info`, `toc`, `--json`
- [ ] Avisos acionáveis e códigos de saída
- [ ] Tratar *broken pipe* sem pânico: agentes usam muito `pdfsift … | head`, e hoje o `println!` entra em pânico quando o pipe fecha
- [ ] `--help` revisado com foco em LLMs
- [ ] Modo `mcp`

## Fase 7: distribuição
- [ ] `dist`: releases, instaladores, crates.io, Homebrew tap
- [ ] npm com pacotes por plataforma
- [ ] PyPI via maturin
- [ ] Scoop, winget, AUR, Docker

## Fase 8: adoção
- [ ] README com comparação contra `pdftotext` e benchmarks
- [ ] Skill e trecho para AGENTS.md
- [ ] Registro MCP, listas awesome
- [ ] Experimento com agentes ([adocao.md](adocao.md#validação-testar-com-agentes-de-verdade))
- [ ] 1.0: congelar o formato de saída
