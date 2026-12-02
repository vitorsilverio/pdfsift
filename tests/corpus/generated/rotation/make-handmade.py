"""Writes out/handmade.pdf for the `rotation` corpus document (stdlib only, deterministic).

Every page exercises one way a page or its text can be turned or shifted; the ground
truth is `source.md` (not a pandoc source: `scripts/gen-corpus.sh` runs this script
instead of the producers when it is present). The PDF is written by hand because no producer we have emits
/Rotate 180/270, an offset MediaBox or a CropBox smaller than the MediaBox (achado 037).
Text is Helvetica (standard 14, not embedded) with WinAnsiEncoding.

Pages (A4 portrait MediaBox unless stated):
  1  /Rotate 0: heading and paragraph, plus an arXiv-like stamp rotated 90 degrees in the
     left margin (Tm 0 1 -1 0) and a "Preprint" label rotated 270 degrees in the right one
  2  /Rotate 90, content drawn rotated so the page displays upright as landscape
     (what pdflscape does): heading, wide table, paragraph
  3  /Rotate 180, content drawn upside down so the page displays upright
  4  /Rotate 270, content drawn rotated so the page displays upright as landscape
  5  /Rotate 90 with ordinary horizontal content: the page displays sideways
     (a page rotated in a viewer and saved, `qpdf --rotate=+90`)
  6  MediaBox [100 50 695 892]: origin away from (0,0)
  7  CropBox [60 120 535 722] inside the MediaBox; text outside the CropBox
     (printer slug, crop note) must not come out
  8  table whose header cells are rotated 90 degrees (rotatebox-style), upright page
  9  MediaBox [30 40 625 882] + CropBox [50 60 605 862] + /Rotate 270, upright content
 10  no /Rotate, content turned 90 degrees counter-clockwise by a `cm` (what lscape and
     otatebox around a whole table do): the page displays sideways and the text
     matrices are upright, only the CTM turns it

Usage: python make-handmade.py   (writes out/handmade.pdf next to this script)
"""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
A4 = (595.0, 842.0)


def esc(s: str) -> bytes:
    b = s.encode("cp1252")
    return b.replace(b"\\", b"\\\\").replace(b"(", b"\\(").replace(b")", b"\\)")


class Page:
    """Content written in a 'display' frame (top-origin, as the reader sees the page),
    mapped to user space for the page's /Rotate and MediaBox."""

    def __init__(self, media=(0.0, 0.0) + A4, rotate=0, crop=None, upright=True, cm=None):
        self.media = media
        # cm: content laid out on a landscape page of this (width, height) and turned onto
        # the portrait page by one `cm` around the whole stream.
        self.cm = cm
        self.rotate = rotate
        self.crop = crop
        # upright: content is drawn so it reads upright once the viewer applies /Rotate.
        # Otherwise content is drawn as on an unrotated page (it displays sideways).
        self.upright = upright
        self.ops = []

    # Display size of the box the content is laid out in (the CropBox when present).
    def box(self):
        return self.crop if self.crop else self.media

    def display_size(self):
        if self.cm:
            return self.cm
        x0, y0, x1, y1 = self.box()
        w, h = x1 - x0, y1 - y0
        r = self.rotate if self.upright else 0
        return (h, w) if r in (90, 270) else (w, h)

    def to_user(self, X, Yt):
        """Display point (top-origin) -> user space."""
        x0, y0, x1, y1 = self.box()
        W, H = self.display_size()
        Yb = H - Yt
        if self.cm:
            return X, Yb  # landscape space; the cm turns it
        r = self.rotate if self.upright else 0
        if r == 0:
            return X + x0, Yb + y0
        if r == 90:
            return x1 - Yb, X + y0
        if r == 180:
            return x1 - X, y1 - Yb
        return Yb + x0, y1 - X  # 270

    def dirs(self, extra=0):
        """User-space (right, up) unit vectors of display text turned `extra` degrees
        counter-clockwise."""
        r = 0 if self.cm else (self.rotate if self.upright else 0)
        vecs = {0: ((1, 0), (0, 1)), 90: ((0, 1), (-1, 0)), 180: ((-1, 0), (0, -1)),
                270: ((0, -1), (1, 0))}
        right, up = vecs[r]
        for _ in range((extra // 90) % 4):
            right, up = up, (-right[0], -right[1])
        return right, up

    def text(self, X, Yt, s, size=11, font="F1", extra=0, gray=None):
        x, y = self.to_user(X, Yt)
        (a, b), (c, d) = self.dirs(extra)
        g = f"{gray} g " if gray is not None else ""
        self.ops.append(
            f"BT {g}/{font} {size} Tf {a} {b} {c} {d} {x:.2f} {y:.2f} Tm (".encode()
            + esc(s)
            + b") Tj ET"
            + (b" 0 g" if gray is not None else b"")
        )

    def lines(self, X, Yt, rows, size=11, lead=None, font="F1"):
        lead = lead or size * 1.3
        for i, s in enumerate(rows):
            self.text(X, Yt + i * lead, s, size, font)
        return Yt + len(rows) * lead

    def table(self, X, Yt, cols, rows, size=10, lead=14, bold_header=True):
        """cols: x offsets; rows: list of cell lists (first row = header)."""
        for i, row in enumerate(rows):
            for cx, cell in zip(cols, row):
                f = "F2" if (i == 0 and bold_header) else "F1"
                self.text(X + cx, Yt + i * lead, cell, size, f)
        return Yt + len(rows) * lead


PROSA = [
    "Este parágrafo existe para medir o que o PDFium entrega quando a página",
    "tem uma rotação. A ordem de leitura esperada é a de quem lê a página em",
    "pé, de cima para baixo e da esquerda para a direita, sem letras soltas.",
]

TABELA = [
    ["Produtor", "Rotação", "Caixa", "Resultado"],
    ["LaTeX", "90 graus", "MediaBox", "em pé"],
    ["Typst", "nenhuma", "CropBox", "sem rotação"],
    ["LibreOffice", "180 graus", "deslocada", "de cabeça para baixo"],
    ["Chrome", "270 graus", "MediaBox", "em pé"],
]


def pages():
    out = []

    # 1: upright page with rotated margin labels.
    p = Page()
    p.text(72, 90, "Páginas giradas", 18, "F2")
    y = p.lines(72, 130, PROSA)
    p.lines(72, y + 10, [
        "Na margem esquerda há um carimbo girado de noventa graus, como o do arXiv,",
        "e na margem direita um rótulo girado no sentido contrário. Nenhum dos dois",
        "faz parte do texto corrido.",
    ])
    # arXiv: Times 20 pt gray, x = 18, reading bottom to top (achado 010, finding 7).
    p.text(36, 600, "arXiv:2612.00001v1  [cs.DL]  1 Dec 2026", 20, "F3", extra=90, gray=0.5)
    p.text(560, 200, "Preprint - não revisado", 10, "F1", extra=270, gray=0.5)
    out.append(p)

    # 2: landscape, /Rotate 90, upright content.
    p = Page(rotate=90)
    p.text(72, 72, "Tabela em paisagem", 16, "F2")
    p.lines(72, 104, ["A tabela abaixo é larga e por isso foi posta numa página em paisagem."])
    y = p.table(72, 140, [0, 160, 300, 440], TABELA)
    p.lines(72, y + 20, ["Depois da tabela, um parágrafo curto fecha a página em paisagem."])
    out.append(p)

    # 3: /Rotate 180.
    p = Page(rotate=180)
    p.text(72, 90, "Página de cabeça para baixo", 16, "F2")
    p.lines(72, 124, PROSA)
    out.append(p)

    # 4: /Rotate 270, landscape.
    p = Page(rotate=270)
    p.text(72, 72, "Rotação de 270 graus", 16, "F2")
    p.lines(72, 106, PROSA)
    out.append(p)

    # 5: /Rotate 90 over ordinary content: displays sideways.
    p = Page(rotate=90, upright=False)
    p.text(72, 90, "Página girada pelo leitor", 16, "F2")
    p.lines(72, 124, [
        "Esta página foi girada num visualizador e salva assim: o conteúdo é o de",
        "uma página comum, e só a entrada Rotate mudou. Quem a abre vê o texto de",
        "lado, mas o texto em si continua em pé no seu próprio sistema.",
    ])
    out.append(p)

    # 6: MediaBox away from the origin.
    p = Page(media=(100.0, 50.0, 695.0, 892.0))
    p.text(72, 90, "Caixa deslocada", 16, "F2")
    p.lines(72, 124, [
        "A MediaBox desta página começa em cem pontos à direita e cinquenta acima",
        "da origem. As coordenadas do texto não começam em zero.",
    ])
    out.append(p)

    # 7: CropBox smaller than the MediaBox, text outside it.
    p = Page(crop=(60.0, 120.0, 535.0, 722.0))
    p.text(30, 50, "Área recortada", 16, "F2")
    p.lines(30, 84, [
        "Só o que está dentro da CropBox aparece na tela e na impressão.",
        "As marcas de corte e a etiqueta da gráfica ficam fora dela.",
    ])
    # Outside the CropBox (display coordinates relative to the CropBox may be negative).
    p.text(30, -60, "GRÁFICA: prova 3 - não imprimir", 9)
    p.text(30, 660, "Rodapé fora da área: lote 42", 9)
    p.text(-50, 300, "fora", 9)
    out.append(p)

    # 8: rotated table headers.
    p = Page()
    p.text(72, 90, "Cabeçalhos girados", 16, "F2")
    p.lines(72, 124, ["Os cabeçalhos das colunas numéricas estão girados de noventa graus."])
    heads = ["Precisão", "Revocação", "Medida F"]
    p.text(72, 230, "Método", 10, "F2")
    for i, h in enumerate(heads):
        p.text(232 + i * 50, 230, h, 10, "F2", extra=90)
    rows = [["Lexical", "0,71", "0,65", "0,68"], ["Posição", "0,80", "0,73", "0,76"],
            ["Faixas", "0,90", "0,86", "0,88"]]
    for j, r in enumerate(rows):
        p.text(72, 248 + j * 14, r[0], 10)
        for i, v in enumerate(r[1:]):
            p.text(222 + i * 50, 248 + j * 14, v, 10)
    p.lines(72, 320, ["O parágrafo depois da tabela volta ao texto horizontal."])
    out.append(p)

    # 9: everything at once.
    p = Page(media=(30.0, 40.0, 625.0, 882.0), crop=(50.0, 60.0, 605.0, 862.0), rotate=270)
    p.text(72, 72, "Tudo junto", 16, "F2")
    p.lines(72, 106, [
        "MediaBox deslocada, CropBox menor e rotação de 270 graus na mesma página.",
    ])
    p.text(72, -30, "fora da CropBox", 9)
    out.append(p)

    # 10: landscape content turned by the CTM on a portrait page without /Rotate.
    p = Page(cm=(A4[1], A4[0]))
    p.text(72, 72, "Paisagem pelo cm", 16, "F2")
    p.lines(72, 104, ["Uma tabela larga girada sem a entrada Rotate: só a matriz do conteúdo gira."])
    y = p.table(72, 140, [0, 160, 300, 440], TABELA)
    p.lines(72, y + 20, ["O leitor precisa virar a cabeça para ler esta página."])
    out.append(p)
    return out


def build(path):
    objs = {}
    fonts = {"F1": "Helvetica", "F2": "Helvetica-Bold", "F3": "Times-Roman"}
    objs[3] = (b"<< /F1 4 0 R /F2 5 0 R /F3 6 0 R >>")
    for i, name in enumerate(fonts.values()):
        objs[4 + i] = (f"<< /Type /Font /Subtype /Type1 /BaseFont /{name} "
                       f"/Encoding /WinAnsiEncoding >>").encode()
    kids = []
    n = 7
    for p in pages():
        content = b"\n".join(p.ops)
        if p.cm:
            # Landscape (u, v) -> portrait (W - v, u): the text reads bottom to top.
            content = b"q 0 1 -1 0 %g 0 cm\n" % A4[0] + content + b"\nQ"
        objs[n + 1] = b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream"
        d = (f"<< /Type /Page /Parent 2 0 R /MediaBox [{' '.join(f'{v:g}' for v in p.media)}] "
             f"/Resources << /Font 3 0 R >> /Contents {n + 1} 0 R")
        if p.crop:
            d += f" /CropBox [{' '.join(f'{v:g}' for v in p.crop)}]"
        if p.rotate:
            d += f" /Rotate {p.rotate}"
        objs[n] = (d + " >>").encode()
        kids.append(n)
        n += 2
    objs[2] = (f"<< /Type /Pages /Count {len(kids)} /Kids [{' '.join(f'{k} 0 R' for k in kids)}] >>"
               ).encode()
    objs[1] = b"<< /Type /Catalog /Pages 2 0 R >>"
    out = bytearray(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets = {}
    for k in sorted(objs):
        offsets[k] = len(out)
        out += b"%d 0 obj\n" % k + objs[k] + b"\nendobj\n"
    xref = len(out)
    size = max(objs) + 1
    out += b"xref\n0 %d\n0000000000 65535 f \n" % size
    for k in range(1, size):
        out += b"%010d 00000 n \n" % offsets[k]
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (size, xref)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(out)


if __name__ == "__main__":
    build(os.path.join(HERE, "out", "handmade.pdf"))
