"""Writes the PDFs of the `edge-rows` corpus document (stdlib only, deterministic).

Tables with padded rows (18 pt apart at 8 pt) and reach the first and the last row of the
page (achado 060). Every such row is as isolated as a running head, and the last one of a
page repeats on the next with other digits. All the data is invented. `source.md` is the
ground truth, written from the same rows (not a pandoc source: `scripts/gen-corpus.sh`
runs this script instead of the producers). Text is Helvetica (standard 14, not embedded)
with WinAnsiEncoding, A4 portrait.

PDFs, 3 pages of table and a last page with a heading and a line of text each:
  out/wide.pdf   a table in 5 columns from the top to the bottom of every page, its header
                 repeated, no running head or foot: every row stays
  out/narrow.pdf a table in 2 columns, without a header row: every row stays
  out/heads.pdf  the table of wide.pdf between a real head (three segments, `Página 3 de
                 4` among them) and a real foot: the head and the foot go, every row stays
  out/close.pdf  the same with the head and the foot only one row pitch away from the table,
                 and the head on its columns: they go too, every row stays

Usage: python make-handmade.py   (writes out/*.pdf and source.md next to this script)
"""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
W, H = 595.0, 842.0
PITCH = 18.0
PAGES = 3
TITLE = "Observações"
NOTE = "As linhas das tabelas deste documento são inventadas."


def esc(s):
    b = s.encode("cp1252")
    return b.replace(b"\\", b"\\\\").replace(b"(", b"\\(").replace(b")", b"\\)")


class Page:
    def __init__(self):
        self.ops = []

    def text(self, x, y, s, size=8, font="F1"):
        self.ops.append(f"BT /{font} {size} Tf 1 0 0 1 {x:.2f} {H - y:.2f} Tm (".encode()
                        + esc(s) + b") Tj ET")


WIDE = [50, 120, 220, 330, 450]
HEAD = ["Ordem", "Abertura", "Setor", "Horas", "Situação"]


def wide_row(i):
    """Row number i: a function of i. The setor and the situação of the last rows are the
    same on every page, as the rows of a real report often are."""
    return [str(100 + i), f"{1 + (7 * i) % 28:02d}/{1 + i % 12:02d}/2031",
            ["Caldeiras", "Prensas", "Moinhos"][i % 3], f"{10 + (5 * i) % 80},{10 + i}",
            "Encerrada"]


def wide_pages(n):
    return [[wide_row(1 + p * n + k) for k in range(n)] for p in range(PAGES)]


def narrow_pages(n):
    return [[[f"Medidor {201 + p * n + k}", f"{300 + 17 * (p * n + k)},{10 + p * n + k}"]
             for k in range(n)] for p in range(PAGES)]


def grid(p, y, xs, rows, head=None):
    for r in ([head] if head else []) + rows:
        for x, cell in zip(xs, r):
            p.text(x, y, cell, font="F2" if r is head else "F1")
        y += PITCH


def last_page(p):
    p.text(50, 110, TITLE, 16, "F2")
    p.text(50, 140, NOTE, 10)
    return p


def documents():
    wide = []
    for rows in wide_pages(40):
        p = Page()
        grid(p, 50, WIDE, rows, HEAD)
        wide.append(p)
    narrow = []
    for rows in narrow_pages(40):
        p = Page()
        grid(p, 60, [50, 330], rows)
        narrow.append(p)
    heads = []
    for k, rows in enumerate(wide_pages(36) + [None]):
        p = Page()
        p.text(50, 30, "Oficina Central")
        p.text(250, 30, "Ordens de 2031")
        p.text(480, 30, f"Página {k + 1} de {PAGES + 1}")
        grid(p, 75, WIDE, rows, HEAD) if rows else last_page(p)
        p.text(50, 800, "Emitido em 05/01/2032")
        p.text(530, 800, str(k + 1))
        heads.append(p)
    close = []
    for k, rows in enumerate(wide_pages(36) + [None]):
        p = Page()
        for x, s in zip([WIDE[0], WIDE[2], WIDE[4]],
                        ["Oficina Central", "Ordens de 2031", f"Página {k + 1} de {PAGES + 1}"]):
            p.text(x, 75 - PITCH, s)
        grid(p, 75, WIDE, rows, HEAD) if rows else last_page(p)
        foot = 75 + 37 * PITCH
        p.text(50, foot, "Emitido em 05/01/2032")
        p.text(530, foot, str(k + 1))
        close.append(p)
    wide.append(last_page(Page()))
    narrow.append(last_page(Page()))
    return {"wide": wide, "narrow": narrow, "heads": heads, "close": close}


def build(path, pages):
    objs = {1: b"<< /Type /Catalog /Pages 2 0 R >>", 3: b"<< /F1 4 0 R /F2 5 0 R >>"}
    for k, name in ((4, "Helvetica"), (5, "Helvetica-Bold")):
        objs[k] = (f"<< /Type /Font /Subtype /Type1 /BaseFont /{name} "
                   f"/Encoding /WinAnsiEncoding >>").encode()
    kids = []
    for i, p in enumerate(pages):
        n = 6 + 2 * i
        content = b"\n".join(p.ops)
        objs[n] = (f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W:g} {H:g}] "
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
    def md(rows):
        return "\n".join("| " + " | ".join(r) + " |" for r in rows)

    parts = ["---\n# Ground truth of out/*.pdf: the rows of each one, by page, then the "
             "last page of all. Written by make-handmade.py.\nlang: pt-BR\n---"]
    for name, pages, head in [("wide", wide_pages(40), HEAD), ("narrow", narrow_pages(40), None),
                              ("heads", wide_pages(36), HEAD),
                              ("close", wide_pages(36), HEAD)]:
        parts.append(f"<!-- {name}.pdf -->")
        parts += [md(([head] if head else []) + rows) for rows in pages]
    parts += ["<!-- last page of every PDF -->", f"# {TITLE}", NOTE]
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n\n".join(parts) + "\n")


if __name__ == "__main__":
    for name, pages in documents().items():
        build(os.path.join(HERE, "out", f"{name}.pdf"), pages)
    source(os.path.join(HERE, "source.md"))
