"""Writes out/handmade.pdf for the `blank-columns` corpus document (stdlib only, deterministic).

A wide report the way report generators (JasperReports) draw it: a landscape page with
/Rotate 90, every cell a filled rectangle of its own with its borders, two-line headers,
cells centred vertically, and columns that have no value on some pages (achado 059). All
the data is invented. `source.md` is the ground truth (not a pandoc source:
`scripts/gen-corpus.sh` runs this script instead of the producers). Text is Helvetica
(standard 14, not embedded) with WinAnsiEncoding.

Pages (A4, /Rotate 90, content drawn upright):
  1  a short table (less than half of the page) whose column `LACRE` is empty: the empty
     filled cells must not make the table a figure
  2  a full page: `LACRE` and `DATA DE ENCERRAMENTO` empty
  3  a table without fills or borders whose last column, `Visto`, is empty, and a row of
     totals with empty filled cells, which is text and not a figure
  4  a full page with values in `LACRE` (the control: a grid before achado 059 too; not
     next to page 2, or the two would be analysed as one table, achado 027)

Usage: python make-handmade.py   (writes out/handmade.pdf next to this script)
"""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
W, H = 842.0, 595.0  # as displayed

# Helvetica advance widths (1/1000 em) of the characters used, for centring.
WIDTHS = {
    " ": 278, "-": 333, ",": 278, ".": 278, "/": 278, ":": 278,
    **{c: 556 for c in "0123456789"},
    **dict(zip("ABCDEFGHIJKLMNOPQRSTUVWXYZ", [
        667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
        722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611])),
    **dict(zip("abcdefghijklmnopqrstuvwxyz", [
        556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833,
        556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500])),
}
PLAIN = str.maketrans("ÁÂÃÇÉÊÍÓÔÕÚáâãçéêíóôõú", "AAACEEIOOOUaaaceeiooou")


def width(s, size):
    return sum(WIDTHS[c] for c in s.translate(PLAIN)) * size / 1000


def esc(s):
    b = s.encode("cp1252")
    return b.replace(b"\\", b"\\\\").replace(b"(", b"\\(").replace(b")", b"\\)")


class Page:
    """Display coordinates (top-origin, landscape); the page's `cm` maps them to the
    portrait MediaBox that /Rotate 90 shows upright."""

    def __init__(self):
        self.ops = []
        # Running title and foot: without them the header row of a table at the top of
        # the page is the page's edge row, which repeats (page furniture, achado 008).
        self.text(30, 30, "Relatório da oficina", 9)
        self.text(30, 570, "Valores em reais", 9)

    def text(self, x, y, s, size=10, font="F1"):
        self.ops.append(f"BT /{font} {size} Tf 1 0 0 1 {x:.2f} {H - y:.2f} Tm (".encode()
                        + esc(s) + b") Tj ET")

    def rect(self, x, y, w, h, gray):
        self.ops.append(f"{gray} g {x:.2f} {H - y - h:.2f} {w:.2f} {h:.2f} re f 0 g".encode())

    def cell(self, x, y, w, h, lines, size, font="F1", gray=1):
        """A filled cell with its four borders; lines centred both ways. As in
        JasperReports, a border runs 1 pt past the cell on each side, so the borders of two
        neighbours overlap by 2 pt instead of touching at the column boundary."""
        self.rect(x, y, w, h, gray)
        for bx, by, bw, bh in [(x - 1, y - 0.5, w + 2, 1), (x - 1, y + h - 0.5, w + 2, 1),
                               (x - 0.5, y - 1, 1, h + 2), (x + w - 0.5, y - 1, 1, h + 2)]:
            self.rect(bx, by, bw, bh, 0.6)
        lead = size * 1.2
        base = y + h / 2 - lead * (len(lines) - 1) / 2 + 0.35 * size
        for i, s in enumerate(lines):
            self.text(x + (w - width(s, size)) / 2, base + i * lead, s, size, font)


COLS = [
    (["ORDEM"], 50), (["DATA DE", "ABERTURA"], 70), (["DATA DE", "ENCERRAMENTO"], 80),
    (["SETOR"], 80), (["SERVIÇO"], 120), (["HORAS"], 50), (["PEÇAS"], 60),
    (["LACRE"], 60), (["VALOR", "TOTAL"], 70), (["SITUAÇÃO"], 90),
]
SETORES = ["CALDEIRAS", "PRENSAS", "MOINHOS"]
SERVICOS = [["LUBRIFICAÇÃO"], ["TROCA DE CORREIA"], ["AJUSTE DE PRESSÃO", "E TEMPERATURA"],
            ["INSPEÇÃO VISUAL"]]


def row(i, closed=True, seal=False):
    """Row number i: every value is a function of i, no real data."""
    day, month = 1 + (7 * i) % 28, 1 + i % 12
    return [
        [str(i)],
        [f"{day:02d}/{month:02d}/2031"],
        [f"{day:02d}/{month:02d}/2032"] if closed else [],
        [SETORES[i % 3]],
        SERVICOS[i % 4],
        [f"{1 + i % 9},{(5 * i) % 10}0"],
        [f"{10 + 3 * i},{10 + i}"],
        [str(700 + i)] if seal else [],
        [f"{100 + 11 * i},{20 + i}"],
        ["ENCERRADA" if closed else "ABERTA"],
    ]


def table(p, y, rows):
    cells = [(c, 30, "F2", 0.85) for c in [[h for h, _ in COLS]]]
    cells += [(r, 24, "F1", 1 if i % 2 else 0.95) for i, r in enumerate(rows)]
    for r, h, font, gray in cells:
        x = 30.0
        for lines, (_, w) in zip(r, COLS):
            p.cell(x, y, w, h, lines, 7, font, gray)
            x += w
        y += h
    return y


def pages():
    out = []
    p = Page()
    p.text(30, 60, "Ordens de manutenção", 16, "F2")
    p.text(30, 82, "As ordens deste mês foram encerradas sem lacre.")
    table(p, 100, [row(i) for i in range(1, 7)])
    out.append(p)

    p = Page()
    table(p, 60, [row(i, closed=False) for i in range(7, 23)])
    out.append(p)

    p = Page()
    p.text(30, 60, "Conferência", 16, "F2")
    p.text(30, 82, "A última coluna é preenchida à mão.")
    for j, r in enumerate([["Setor", "Ordens", "Responsável", "Visto"],
                           ["Caldeiras", "12", "Equipe A", ""],
                           ["Prensas", "15", "Equipe B", ""],
                           ["Moinhos", "17", "Equipe C", ""]]):
        for x, s in zip([30, 180, 300, 460], r):
            if s:
                p.text(x, 110 + 16 * j, s, 10, "F2" if j == 0 else "F1")
    x = 30.0
    for lines, (_, w) in zip([["TOTAL:"], [], [], [], [], ["44,00"], ["990,00"], [], ["4.840,00"], []],
                             COLS):
        p.cell(x, 220, w, 30, lines, 7, "F2", 0.9)
        x += w
    out.append(p)

    p = Page()
    table(p, 60, [row(i, seal=i % 2 == 0) for i in range(23, 39)])
    out.append(p)

    return out


def build(path):
    objs = {1: b"<< /Type /Catalog /Pages 2 0 R >>", 3: b"<< /F1 4 0 R /F2 5 0 R >>"}
    for k, name in ((4, "Helvetica"), (5, "Helvetica-Bold")):
        objs[k] = (f"<< /Type /Font /Subtype /Type1 /BaseFont /{name} "
                   f"/Encoding /WinAnsiEncoding >>").encode()
    kids = []
    for i, p in enumerate(pages()):
        n = 6 + 2 * i
        # Landscape (x, y) -> portrait (H - y, x): upright once /Rotate 90 is applied.
        content = b"q 0 1 -1 0 %g 0 cm\n" % H + b"\n".join(p.ops) + b"\nQ"
        objs[n] = (f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {H:g} {W:g}] /Rotate 90 "
                   f"/Resources << /Font 3 0 R >> /Contents {n + 1} 0 R >>").encode()
        objs[n + 1] = b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream"
        kids.append(f"{n} 0 R")
    objs[2] = f"<< /Type /Pages /Count {len(kids)} /Kids [{' '.join(kids)}] >>".encode()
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


def source(path):
    """The ground truth, from the same rows."""
    def md(rows):
        rows = [[" ".join(c) for c in r] for r in rows]
        rows.insert(1, ["---"] * len(rows[0]))
        return "\n".join("| " + " | ".join(r) + " |" for r in rows)

    head = [h for h, _ in COLS]
    parts = [
        "---\n# Ground truth of out/handmade.pdf; both are written by make-handmade.py.\nlang: pt-BR\n---",
        "# Ordens de manutenção", "As ordens deste mês foram encerradas sem lacre.",
        md([head] + [row(i) for i in range(1, 7)]),
        md([head] + [row(i, closed=False) for i in range(7, 23)]),
        "# Conferência", "A última coluna é preenchida à mão.",
        md([[["Setor"], ["Ordens"], ["Responsável"], ["Visto"]],
            [["Caldeiras"], ["12"], ["Equipe A"], []],
            [["Prensas"], ["15"], ["Equipe B"], []],
            [["Moinhos"], ["17"], ["Equipe C"], []]]),
        "TOTAL: 44,00 990,00 4.840,00",
        md([head] + [row(i, seal=i % 2 == 0) for i in range(23, 39)]),
    ]
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n\n".join(parts) + "\n")


if __name__ == "__main__":
    build(os.path.join(HERE, "out", "handmade.pdf"))
    source(os.path.join(HERE, "source.md"))
