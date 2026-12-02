# Achado 036: PDFs criptografados (senha vazia, senha de usuário, permissões)

## Estado
- **Feito (0.6.0-c):** corpus `tests/corpus/encrypted/` (11 PDFs, `make.sh` reprodutível); o PDFium abre todas as variantes (RC4 40/128, AES-128, AES-256 R5 e R6) com a mesma saída do arquivo original, byte a byte depois da linha `source=`; senha errada num arquivo que abre sem senha é descartada com aviso; permissão "sem cópia" gera aviso e a conversão segue; `info` diz se precisa de senha e se a cópia é restrita (texto e JSON) e repete `--password <password>` nos próximos comandos; `dump` e `blocks` ganharam `--password`; `dump` mostra revisão e permissões. Testes: `tests/encrypted.rs` (5 testes) e unitários em `engine.rs` e `mcp.rs`.
- **Não feito:** handlers não padrão (`/Filter` diferente de `/Standard`, p. ex. Adobe.PubSec com certificado) e arquivos com `/EncryptMetadata false` ou crypt filter `/Identity` não estão no corpus; só o caminho do erro `UnsupportedSecurity` existe (sem teste com arquivo real).
- **Próximo sugerido:** revisar a frase do aviso de permissão junto com as outras mensagens na 0.7.0 (contrato de mensagens); se aparecer PDF com handler de certificado, medir o erro do PDFium (`FPDF_ERR_SECURITY`?).

Data: 2026-12-02. Arquivos: `tests/corpus/encrypted/*.pdf`, cópias de `tests/corpus/generated/two-columns/out/pandoc-typst.pdf` (Typst 0.15.1, com tags e outline) feitas pelo `make.sh` com qpdf ≥ 11 (`--static-id --static-aes-iv`, saída idêntica a cada execução). Ferramentas: pdfsift (este ramo), PDFium chromium/8179 via pdfium-render 0.9.6, `pdftotext` 4.00 (Xpdf) para comparação.

## O corpus

Senha de dono `dono` em todos; senha de usuário `usuario` nos `-user`, vazia nos demais.

| Arquivo | Handler | Cifra | Senha de usuário | Permissões |
|---|---|---|---|---|
| `rc4-40-owner` | R2 | RC4 40 bits | vazia | todas |
| `rc4-40-user` | R2 | RC4 40 bits | `usuario` | todas |
| `rc4-40-noextract` | R2 | RC4 40 bits | vazia | nenhuma |
| `rc4-128-owner` / `-user` | R3 | RC4 128 bits | vazia / `usuario` | todas |
| `aes-128-owner` / `-user` | R4 | AES-128 (AESV2) | vazia / `usuario` | todas |
| `aes-256-owner` / `-user` | R6 | AES-256 (AESV3, PDF 2.0) | vazia / `usuario` | todas |
| `aes-256-noextract` | R6 | AES-256 | vazia | sem cópia, impressão, edição (acessibilidade fica) |
| `aes-256-r5-user` | R5 | AES-256 (Acrobat 9, obsoleto) | `usuario` | todas |

Proveniência: só derivados do nosso próprio corpus gerado; nada de terceiros, nenhuma entrada no `MANIFEST.toml`.

## Achados

### 1. O PDFium abre todas as revisões do handler padrão, e o texto sai idêntico
Observado: com a senha certa (ou sem senha, quando a de usuário é vazia), os 11 arquivos convertem com saída igual à do original em todas as linhas menos a primeira (`source=<nome>`). Isso vale também para as marcas e a árvore de estrutura (tags, ActualText): a segunda alça crua (`tags::RawDoc`) aberta com a mesma senha lê tudo. `info` relata as mesmas 6 entradas de outline e `tagged: yes`.

Consequência: nada na extração precisa saber de criptografia; só a abertura.

### 2. Senha vazia é tentada automaticamente; uma senha dada **não** cai para a vazia
Observado (`FPDF_LoadDocument`):

| Arquivo | sem senha | `usuario` | `dono` | `errada` |
|---|---|---|---|---|
| `*-owner`, `*-noextract` | abre | **falha** (PasswordError) | abre | **falha** |
| `*-user` | falha | abre | abre | falha |

O PDFium testa a senha dada como de usuário e como de dono, mas não tenta a vazia quando recebe outra. Um agente que passa `--password` "por via das dúvidas" para um arquivo que nem precisa dela levaria `error: wrong password`.

Consequência: `engine::open` tenta de novo sem senha quando a dada falha; se abrir, segue com o aviso `the --password given is wrong, but x.pdf opens without one; omit --password`. Arquivo que precisa de senha continua com exit 3 e `rerun with the right --password`. (O `pdftotext` 4.00 falha com `Incorrect password` no mesmo caso.)

### 3. Permissões: o que o PDFium devolve
Observado (`FPDF_GetDocPermissions` = em vigor, `FPDF_GetDocUserPermissions` = como escrito no `/P`, `FPDF_GetSecurityHandlerRevision`):

| Arquivo | Revisão | Em vigor (sem senha / `usuario`) | Em vigor com `dono` | `/P` escrito |
|---|---|---|---|---|
| todas as `-owner`/`-user` | 2, 3, 4, 5, 6 | `0xFFFFFFFC` | `0xFFFFFFFC` | `0xFFFFFFFC` |
| `rc4-40-noextract` | 2 | `0xFFFFFFC0` | `0xFFFFFFFC` | `0xFFFFFFC0` |
| `aes-256-noextract` | 6 | `0xFFFFF2C0` | `0xFFFFFFFC` | `0xFFFFF2C0` |
| sem criptografia | −1 | `0xFFFFFFFF` | | `0xFFFFFFFF` |

- Aberto com a senha de dono, o PDFium concede tudo (`0xFFFFFFFC`: os bits 1–2 são reservados e ficam 0), como manda a norma.
- `0xFFFFF2C0` tem o bit 10 (extração para acessibilidade, `0x200`) ligado e o bit 5 (`0x10`, copiar texto e gráficos) desligado: o qpdf mantém o bit 10, que a ISO 32000-2 tornou obsoleto ("sempre ligado").
- O pdfium-render 0.9.6 (`PdfPermissions`) só conhece as revisões 2–4: nas 5 e 6 (AES-256) os métodos `can_*` devolvem erro (`UnknownPdfSecurityHandlerRevision`). Por isso `tags::RawDoc::security` lê os números crus pela API C, e `info` deixou de usar `security_handler_revision()` do crate.

Consequência: "cópia restrita" = arquivo criptografado com o bit 5 desligado nas permissões **em vigor** (`engine::Security::copy_restricted`). O bit 10 não é consultado.

### 4. Decisão: permissão de cópia gera aviso, não recusa
O PDFium não impõe permissões: elas são uma promessa que o leitor faz ao autor, e o texto já está decifrado na memória. Opções:

1. Recusar (exit 3), como faziam versões antigas do Xpdf: obriga o usuário a outra ferramenta ou ao `qpdf --decrypt`, que ignora o flag. Não protege nada (a "chave" é a senha vazia) e quebra o fluxo do agente.
2. Converter em silêncio (o `pdftotext` 4.00 medido aqui: extrai os dois `-noextract` sem dizer nada).
3. **Converter e avisar** (escolhida): o usuário tem o arquivo e a chave; o aviso deixa a restrição visível, como pede o princípio de avisos honestos (visao.md). Texto: `x.pdf: its permissions forbid copying text; converted anyway, so make sure you may use its content`. Some com `-q`, vai para `warnings` no `--json` e para a lista de avisos no MCP. Aberto com a senha de dono não há aviso (o dono concede tudo).

`info` mostra `encrypted: yes; its permissions forbid copying text (pdfsift converts anyway)` e, no JSON, `copy_restricted: true`.

### 5. `info` e os próximos comandos
`info --password usuario x.pdf` mostra `encrypted: yes; needs a password` (`password_required: true` no JSON) e os `next:` passam a terminar com `--password <password>`: um marcador, nunca a senha, porque o relatório pode ir para log. No MCP, isso vira `next: pdf_toc with the same "password"` / `pdf_to_markdown with "pages": "1-2" and the same "password"`. Saber se a senha é necessária custa uma segunda abertura sem senha (a senha de dono também abre os `-owner`), feita só quando uma senha não vazia foi dada.

## Limitações e bugs de ferramentas
- pdfium-render 0.9.6: `PdfPermissions` não cobre R5/R6 (achado 3).
- `FPDF_GetDocPermissions` devolve `c_ulong` (32 bits no Windows, 64 no Unix); o `/P` é de 32 bits, então o valor é truncado para `u32`.
- O PDFium não expõe a cifra (RC4 × AES) nem o tamanho da chave: só a revisão. R4 pode ser RC4 ou AES-128; o pdfsift não precisa distinguir.

## Próximos passos
- Handler de certificado (`Adobe.PubSec`) e `/EncryptMetadata false` quando aparecer um arquivo real.
- Revisar a frase dos avisos na revisão de mensagens da 0.7.0.
