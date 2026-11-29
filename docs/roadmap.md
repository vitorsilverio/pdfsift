# Roadmap

Cada fase termina com algo verificável. A ordem prioriza **aprender com PDFs reais antes de decidir as heurísticas**.

## Fase 0: fundação
- [x] Escolher o nome ([decisão 0001](decisoes/0001-nome.md))
- [x] Documentar visão, uso, arquitetura, distribuição e adoção
- [ ] Criar o repositório no GitHub
- [ ] Reservar o nome: crates.io, npm (`pdfsift` + organização `@pdfsift`) e PyPI
- [ ] Decidir a licença ([decisão 0003](decisoes/0003-licenca.md))

## Fase 1: spike, olhar os dados
- [ ] Projeto Cargo com `pdfium-render`
- [ ] Comando de depuração `pdfsift dump`: lista cada linha com fonte, tamanho, peso, bbox e render mode; imagens com bbox e filtro; caminhos vetoriais
- [ ] Verificar o link estático do PDFium nos alvos principais
- [ ] Montar o corpus inicial (10 a 20 PDFs variados, com licença ok)
- [ ] Analisar os dumps juntos e **revisar as heurísticas da arquitetura com base no que aparecer**

## Fase 2: texto estruturado (MVP)
- [ ] Glifos → palavras → linhas → blocos
- [ ] Ordem de leitura com detecção de colunas
- [ ] Remoção de cabeçalhos, rodapés e números de página
- [ ] Títulos (outline → tags → tipografia) com níveis
- [ ] Parágrafos, hifenização, fusão entre páginas
- [ ] Ênfase inline e links
- [ ] Marcadores de página; `--pages`
- [ ] Testes de snapshot no corpus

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
- [ ] Tabelas sem bordas (alinhamento), de forma conservadora
- [ ] Fallback em HTML para células mescladas

## Fase 6: interface para agentes
- [ ] `info`, `toc`, `--json`
- [ ] Avisos acionáveis e códigos de saída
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
