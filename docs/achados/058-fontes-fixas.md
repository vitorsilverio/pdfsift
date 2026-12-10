# 058 — Fontes não embutidas: métrica fixa (Foxit embutida no PDFium) em todas as plataformas

## Estado

- **Feito (branch `agent/fontes-fixas`):** causa medida; protótipo implementado e validado em Windows e Linux (Docker). Com o protótipo, os três PDFs de fontes não embutidas dão **saída byte a byte igual** no Windows e no Linux (Markdown inteiro e dump de chars da p. 27), e `cargo test --test snapshots` passa no Linux **sem a lista `SYSTEM_FONTS`** (removida).
- **Não verificado:** macOS (a CI de macOS não rodou; o mecanismo é o mesmo do Windows, fontes do sistema, e o protótipo o desliga, mas não medi); o runner `ubuntu-22.04` do GitHub (aqui só Debian bookworm, sem e com `fonts-liberation`/`fonts-dejavu`); Linux com Arial/Times New Roman de verdade instalados (`ttf-mscorefonts`).
- **Data:** 2026-12-10. PDFium chromium/8179 (Windows x64 e Linux x64 de `scripts/bundle-pdfium.sh`), `rust:1-bookworm`, pdfium-render 0.9.6.
- **Decisão que cabe ao usuário:** adotar o protótipo (muda 6 arquivos de snapshot, ver "Efeito nos snapshots"); nenhum custo de pacote ou licença novo.

## 1. O que o PDFium toma da fonte substituta

Comparação char a char (`dump --chars`, todas as páginas) com fontes do sistema (Windows: GDI, Arial e Times New Roman reais) contra o protótipo (Foxit embutida), mesmo PDF, mesma máquina. Fração dos chars com diferença > 0,015 pt:

| Grandeza (por char) | NASA (30 201 chars) | KLM (122 726) | NOAA-N (34 753) |
|---|---|---|---|
| Origem x e linha de base | **0** | **0** | **0** |
| Caixa frouxa, y (e `h`) | 0 (`h` 7 chars, ≤ 0,10) | 0 | **34 437** (99 %), `h` até 2,92 pt |
| Caixa frouxa, x | 882 (máx 1,77) | 2 486 (máx 0,41) | 960 (máx 0,39) |
| Caixa frouxa, largura | 3 743 (12,4 %, máx 2,41) | 14 291 (11,6 %, máx 1,13) | 4 194 (12,1 %, máx 0,77) |
| Tinta (`tight`) x0 / x1 | 22 330 / 17 698 (máx 4,4 / 6,7) | 87 181 / 75 182 (máx 0,83 / 1,06) | 23 109 / 21 606 |

Fatos observados:

1. **Origem e linha de base não mudam.** Vêm do fluxo de conteúdo (e das larguras que o PDFium usa para avançar a caneta, iguais nos dois casos). Quem agrupa por linha de base e por origem (`BASELINE_TOL`, `WORD_GAP` contado entre origens) não vê a fonte.
2. **Altura da caixa frouxa depende da fonte só quando o PDF não traz `/FontDescriptor` com `/Ascent`/`/Descent`.** NASA (24 `FontDescriptor`) e KLM: 0 diferenças de altura. NOAA-N (`Times-Roman`, `Helvetica`, `Helvetica-Bold` sem descritor; 5 `Ascent` para 16 fontes Type1): 100 % dos chars de `Times-Roman` (32 811, até 0,23 pt) e de `Helvetica-Bold` (1 261, até 2,92 pt) mudam. É o mecanismo do achado 047 (altura vertical da caixa frouxa = ascendente + descendente da substituta). Os `ArialMS`/`Arial-ItalicMS` do NOAA-N, com descritor, não mudam (0 em 299).
3. **Largura e x da caixa frouxa mudam só em glifos que passam do avanço** (`f`, `r`, `p`, `d`: 1 570 `r`, 838 `p`, 778 `f`, 679 `d` dos 3 743 da NASA; `f` de Times: 5,35 pt na Times New Roman do Windows contra 4,71 na Foxit, a 11,1 pt). Conclusão (inferência pelos números, não li o código do PDFium): a caixa frouxa usa o maior entre o avanço e a extensão da tinta do glifo da fonte efetivamente usada.
4. **Tinta muda sempre** (outros desenhos: Arial contra Foxit Sans), em média na casa de 0,1 a 0,25 pt (p99 0,24 em x0, 0,64 em x1 na NASA).

Heurísticas sensíveis (por leitura do código e pelos diffs): tudo o que compara **bordas da caixa frouxa ou da tinta com tolerância apertada** (`lay_flat`, alinhamento de colunas de tabela `ALIGN_MIN_PT` 0,5 pt, `ISOLATION`, vãos entre palavras medidos a partir da borda direita do char anterior, `Char::ink` dos sobrescritos). As páginas do corpus que mudam são camadas OCR invisíveis (`mode=Invisible`) de digitalizações: a tinta e a caixa nem correspondem a um desenho visível, então tolerâncias apertadas ali medem ruído da fonte.

## 2. Opções

| | (a) Liberation embutida (`FPDF_SetSystemFontInfo` devolvendo as TTF) | (b) heurística insensível (largura de `/Widths` + altura = tamanho) | (c) Foxit embutida no PDFium (protótipo) |
|---|---|---|---|
| Resolve | sim, mas muda também o que o Linux faz hoje | só em parte | sim |
| Igual ao Linux de hoje | **não**: Linux hoje usa a Foxit (ver 3) | n/a | **sim** |
| Pacote | +1,67 MB sem compressão (12 TTF Liberation 1.07.4: Sans, Serif, Mono × 4 estilos; 2 109 884 B somando também Sans Narrow) no binário | 0 | **0** (as fontes já estão em `pdfium.dll` 7,8 MB / `libpdfium.so` 8,3 MB) |
| Licença | SIL OFL 1.1 (texto em `THIRD_PARTY_LICENSES`; vale para o binário, crates.io, wheels, npm, Homebrew, pois tudo leva o executável); `cargo publish` leva os 1,7 MB junto do código | sem | sem nova: as fontes já viajam dentro do binário do PDFium (licença BSD-3 do PDFium em `licenses/pdfium.txt`, já distribuída; que não haja termo à parte para os dados das fontes Foxit **não verifiquei**) |
| Complexidade | callbacks `FPDF_SYSFONTINFO` que casam nome, peso, itálico e devolvem bytes (MapFont, GetFont, GetFontData...) | refazer a geometria de char em cima de larguras que o PDFium não expõe por char (só via `FPDFFont_GetGlyphWidth`, experimental) | 72 linhas em `src/tags.rs` (tabela com callbacks que devolvem nulo/0) + 1 chamada em `engine::load` |
| Efeito em PDFs com fonte embutida | nenhum | risco de mudar | nenhum (medido: o corpus inteiro, ver 4) |

(b) foi descartada para esta rodada: as origens e linhas de base já são estáveis (fato 1); o que varia é o que o PDFium calcula por dentro (caixa frouxa e tinta), e trocar as heurísticas para outras grandezas toca todas as rodas de agrupamento e muda saída de PDFs com fonte embutida. Pode voltar como endurecimento (ex. vãos entre palavras pela origem e `next_origin`, não pela caixa) se aparecer PDF com fonte padrão que a Foxit não cobre.

## 3. Por que (c) funciona: o que o PDFium faz sem fontes

Sem fonte de sistema que case o nome, o PDFium cai nas fontes Foxit embutidas (Sans, Serif, Fixed, Symbol, Dingbats, mais as multiple-master), métricas compatíveis com as 14 padrão. No Linux isso é o que acontece **hoje** para esses nomes: medido em Docker (`rust:1-bookworm`), a saída com o PDFium padrão é idêntica a `PDFSIFT_SYSTEM_FONTS=1`... e também idêntica depois de instalar `fonts-liberation` e `fonts-dejavu` (fontes do sistema 6 → 38): o PDFium do Linux só casa pelo nome (Arial, Times New Roman...), e Liberation/DejaVu têm outros nomes. Resumo dos hashes do Markdown (caminhos de imagem normalizados), por PDF:

| Configuração | NASA | KLM | NOAA-N |
|---|---|---|---|
| Windows, fontes do sistema (antes) | 3329903f | 92b8ed1c | d3ffbf8a |
| Linux, sem fontes, padrão (= o que a CI viu) | 5d62c3ff | e3cfeab3 | 8cb78b31 |
| Linux, com Liberation e DejaVu | 5d62c3ff | e3cfeab3 | 8cb78b31 |
| Linux com o protótipo | 5d62c3ff | e3cfeab3 | 8cb78b31 |
| **Windows com o protótipo** | **5d62c3ff** | **e3cfeab3** | **8cb78b31** |

Linhas diferentes (Markdown) Windows-antes contra Linux: 6 (NASA), 13 (KLM), 4 (NOAA-N). O dump de chars da p. 27 também é idêntico (hash por PDF igual nas 4 linhas com Foxit). A CI do 1.1.0 viu exatamente a diferença "Windows com GDI contra Linux com Foxit": o snapshot foi feito no Windows.

Consequência: **o Linux não muda** com o protótipo (nem com `ubuntu-22.04`, a menos que o runner tenha Arial/Times New Roman reais, que não medi); o que muda é o Windows (e, a verificar, o macOS) e, em qualquer sistema, quem tenha as fontes da Microsoft instaladas.

## 4. Protótipo

- `src/tags.rs::use_builtin_fonts`: `FPDF_SetSystemFontInfo` com uma tabela `FPDF_SYSFONTINFO` em que `MapFont` e `GetFont` devolvem nulo e `EnumFonts` não enumera nada ("a máquina não tem fontes"); chamada em `engine::load` logo após o bind, antes de qualquer documento. A tabela é vazada de propósito (o PDFium guarda o ponteiro pela vida do processo). Escape: `PDFSIFT_SYSTEM_FONTS=1` mantém as fontes do sistema (diagnóstico; não é configuração de usuário).
- `tests/snapshots.rs`: removidos `SYSTEM_FONTS` e a exceção fora do Windows. Os três PDFs passam a ser comparados em toda plataforma.
- `tests/fixed_fonts.rs`: na p. 27 da NASA, o `f` de `TimesNewRomanPSMT` tem caixa frouxa de 0,424 em (mediana; máx < 0,45, contra 0,482 da Times New Roman do Windows). Passa com as fontes do sistema ligadas no ambiente (o teste remove a variável).
- **Efeito nos snapshots** (única mudança de saída; regenerados no Windows): `third-party/nasa/tn-d-4349.{md,json}`, `third-party/noaa/klm-users-guide-sec3.{md,json}`, `third-party/noaa/noaa-n-booklet.{md,json}`. Os outros 104 arquivos de snapshot (de 110; corpus gerado e de terceiros) não mudam no Windows: nenhum PDF com fonte embutida é afetado.
  - NASA p. 27, referência 5: "Electron Spectroscopy. 109." separado de "Nucl. Instr. Methods ... pp. 65" (a página partida que a CI via no Linux; pior). p. 28: `AN D` → `A N D` (neutro).
  - KLM p. 19: linhas de status em outra ordem e a linha "Positive Electronics Calibration" cai no meio de uma tabela (pior: a ordem que a CI viu no Linux).
  - NOAA-N p. 9: a legenda "MHS" passa a ser o texto alternativo da imagem (melhor).
  Isto é, a saída "padrão" passa a ser a que o Linux já dava; a fragilidade desses PDFs (camada OCR, caixas de tinta de uma fonte que nem foi desenhada) continua e é outro problema (ver "Próximos passos").
- Validação: Windows `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test` completo; Linux (Docker, PDFium Linux de `bundle-pdfium.sh`) `cargo test --test snapshots` verde com os snapshots do Windows e sem exceção.

## Limites e riscos

- **Fontes não embutidas não latinas** (CJK sem fonte): o texto vem do mapa de caracteres do PDF, não do desenho, então a extração deve seguir igual; a caixa vem da Foxit em vez de uma fonte CJK. Não há CJK não embutido no corpus: **não testado**.
- **Fonte simbólica fora das 14** (Wingdings sem embutir): sem fonte do sistema, o mapeamento de código para Unicode pode diferir do que o Windows dava. Não há exemplo no corpus; no Linux já era assim.
- `PDFSIFT_SYSTEM_FONTS` é só diagnóstico; fica sem documentação de usuário (princípio de zero configuração).
- Aplicar em `engine::load` vale para a CLI inteira e para o servidor MCP (um processo, uma vez). Ninguém mais chama `FPDF_SetSystemFontInfo` no código.

## Próximos passos

1. Rodar a CI (ubuntu-22.04, macOS, Windows) e confirmar que os snapshots passam nos três sem exceção.
2. Decidir se o protótipo entra (ver "Estado"). Sem nenhuma exceção de teste, a regressão de métrica que a 1.1.0 escondeu volta a ser detectada.
3. Os três PDFs de camada OCR ficaram com saída pior que a do Windows antigo (NASA p. 27, KLM status): é a fragilidade das tolerâncias apertadas sobre caixas de tinta de texto invisível. Investigar à parte: camadas `mode=Invisible` não têm tinta visível, então a geometria confiável é origem, avanço e linha de base.
4. Opcional (b): vãos entre palavras pela origem do próximo char em vez da borda da caixa frouxa, para ficar imune a qualquer troca de fonte substituta.
