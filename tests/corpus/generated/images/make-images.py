"""Generates the images of the `images` corpus document (stdlib only, deterministic).

Outputs (next to this script):
  foto.jpg        photo-like raster (sky gradient, sun, hills, noise), 480x320,
                  baseline YCbCr JPEG written by jpeg_enc.py (stdlib)
  selo.png        RGBA seal with soft edges, a fully transparent hole and a
                  semi-transparent ring (alpha channel -> SMask in the PDF)
  ornamento.png   grayscale decorative divider, repeated on several pages
  icone-ok.png    32x32 RGB icons used inside a table cell
  icone-erro.png
  grafico.svg     vector bar chart with text labels (Chrome, Typst, LibreOffice)
  grafico.figpdf  the same chart as a hand-written one-page PDF (LuaLaTeX cannot
                  include SVG without rsvg-convert/Inkscape); Helvetica, not embedded.
                  Not named .pdf: the tests take every *.pdf in the corpus as a document

  --scan IN OUT   the scanned page: a gray PGM rendered by make-assets.sh gets a
                  paper tone and noise and is written as a 1-component JPEG

Usage: python make-images.py   (normally through make-assets.sh)
"""

import math
import os
import struct
import zlib

import jpeg_enc

HERE = os.path.dirname(os.path.abspath(__file__))


def path(name: str) -> str:
    return os.path.join(HERE, name)


def write_png(name: str, width: int, height: int, color_type: int, rows: list) -> None:
    """rows: list of bytes, already packed for the colour type (8 bits per sample)."""

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(
            ">I", zlib.crc32(tag + data) & 0xFFFFFFFF
        )

    raw = b"".join(b"\x00" + r for r in rows)
    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, color_type, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    with open(path(name), "wb") as f:
        f.write(png)


def clamp(v: float) -> int:
    return max(0, min(255, int(round(v))))


class Lcg:
    """Tiny deterministic PRNG (no dependence on Python's random implementation)."""

    def __init__(self, seed: int) -> None:
        self.s = seed

    def next(self) -> float:
        self.s = (self.s * 1103515245 + 12345) & 0x7FFFFFFF
        return self.s / 0x7FFFFFFF


def foto() -> None:
    w, h = 480, 320
    rnd = Lcg(2026)
    out = bytearray()
    for y in range(h):
        t = y / h
        for x in range(w):
            # Sky: deep blue at the top to warm orange at the horizon.
            r, g, b = 40 + 200 * t, 80 + 110 * t, 170 - 60 * t
            # Soft sun.
            d = math.hypot(x - 340, y - 130)
            sun = max(0.0, 1 - d / 60) ** 1.5
            r, g, b = r + 120 * sun, g + 90 * sun, b + 20 * sun
            # Two hill layers.
            h1 = 210 + 25 * math.sin(x / 55) + 10 * math.sin(x / 13)
            h2 = 250 + 18 * math.sin(x / 80 + 1.3) + 6 * math.sin(x / 9)
            if y > h2:
                k = (y - h2) / (h - h2 + 1)
                r, g, b = 30 + 20 * k, 90 - 30 * k, 40
            elif y > h1:
                r, g, b = 70, 120 - 20 * (y - h1) / 60, 70
            n = (rnd.next() - 0.5) * 28
            out += bytes((clamp(r + n), clamp(g + n), clamp(b + n)))
    with open(path("foto.jpg"), "wb") as f:
        f.write(jpeg_enc.encode(w, h, jpeg_enc.rgb_to_ycbcr(out), quality=60))


def selo() -> None:
    n = 160
    c = (n - 1) / 2
    rows = []
    for y in range(n):
        row = bytearray()
        for x in range(n):
            d = math.hypot(x - c, y - c)
            outer = max(0.0, min(1.0, 76 - d))  # anti-aliased outer edge
            hole = max(0.0, min(1.0, d - 22))  # fully transparent centre
            ring = 0.45 if 52 < d < 60 else 1.0  # semi-transparent ring
            a = outer * hole * ring
            t = d / 76
            row += bytes((clamp(200 - 60 * t), clamp(40 + 80 * t), clamp(60 + 40 * t), clamp(255 * a)))
        rows.append(bytes(row))
    write_png("selo.png", n, n, 6, rows)


def ornamento() -> None:
    w, h = 360, 24
    rows = []
    for y in range(h):
        row = bytearray()
        for x in range(w):
            v = 255
            dx, dy = abs(x - w / 2), abs(y - h / 2 + 0.5)
            if dx + dy < 10:  # central diamond
                v = 60
            elif dy < 1.2 and 16 < dx < 170:  # thin line on each side
                v = 90 + int(dx / 2)
            elif math.hypot(dx - 22, dy) < 3:  # small dots next to the diamond
                v = 60
            row.append(v)
        rows.append(bytes(row))
    write_png("ornamento.png", w, h, 0, rows)


def seg(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    """Distance from point p to segment ab."""
    vx, vy = bx - ax, by - ay
    t = max(0.0, min(1.0, ((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy)))
    return math.hypot(px - ax - t * vx, py - ay - t * vy)


def icone(name: str, rgb: tuple, check: bool) -> None:
    n = 32
    rows = []
    for y in range(n):
        row = bytearray()
        for x in range(n):
            inside = math.hypot(x - 15.5, y - 15.5) < 15
            if check:
                mark = seg(x, y, 8, 16, 14, 23) < 2.2 or seg(x, y, 14, 23, 24, 9) < 2.2
            else:
                mark = seg(x, y, 9, 9, 22, 22) < 2.2 or seg(x, y, 22, 9, 9, 22) < 2.2
            px = (255, 255, 255) if not inside else ((250, 250, 250) if mark else rgb)
            row += bytes(px)
        rows.append(bytes(row))
    write_png(name, n, n, 2, rows)


# Bar chart, shared by the SVG and the PDF. Units: px in the SVG, pt in the PDF.
W, H = 400, 250
BARS = [("LaTeX", 42, "#4e79a7"), ("Typst", 35, "#f28e2b"), ("LibreOffice", 27, "#59a14f"), ("Chrome", 19, "#e15759")]
TITLE = "Páginas por segundo, por produtor"
X0, Y0, MAXV, PLOT_H, STEP, BAR_W = 50, 200, 50, 150, 85, 50


def chart_shapes():
    """(kind, args) in top-down coordinates."""
    s = [("text", (X0, 24, 14, TITLE))]
    s.append(("line", (X0, Y0, W - 20, Y0)))  # x axis
    s.append(("line", (X0, Y0, X0, Y0 - PLOT_H)))  # y axis
    for v in (0, 25, 50):
        y = Y0 - PLOT_H * v / MAXV
        s.append(("line", (X0 - 4, y, X0, y)))
        s.append(("text", (X0 - 26, y + 4, 10, str(v))))
    for i, (label, v, color) in enumerate(BARS):
        x = X0 + 15 + i * STEP
        bh = PLOT_H * v / MAXV
        s.append(("rect", (x, Y0 - bh, BAR_W, bh, color)))
        s.append(("text", (x + 15, Y0 - bh - 5, 10, str(v))))
        s.append(("text", (x, Y0 + 16, 10, label)))
    s.append(("text", (X0, Y0 + 40, 9, "Valores fictícios, só para o teste.")))
    return s


def grafico_svg() -> None:
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">',
        f'<rect x="0" y="0" width="{W}" height="{H}" fill="#ffffff"/>',
    ]
    for kind, a in chart_shapes():
        if kind == "line":
            parts.append(f'<line x1="{a[0]}" y1="{a[1]}" x2="{a[2]}" y2="{a[3]}" stroke="#333333" stroke-width="1"/>')
        elif kind == "rect":
            parts.append(f'<rect x="{a[0]}" y="{a[1]}" width="{a[2]}" height="{a[3]}" fill="{a[4]}"/>')
        else:
            parts.append(
                f'<text x="{a[0]}" y="{a[1]}" font-family="Helvetica, Arial, sans-serif" '
                f'font-size="{a[2]}" fill="#222222">{a[3]}</text>'
            )
    parts.append("</svg>\n")
    with open(path("grafico.svg"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(parts))


def grafico_pdf() -> None:
    def esc(t: str) -> bytes:
        b = t.encode("cp1252")
        return b.replace(b"\\", b"\\\\").replace(b"(", b"\\(").replace(b")", b"\\)")

    def hexrgb(c: str) -> str:
        return " ".join(f"{int(c[i:i + 2], 16) / 255:.3f}" for i in (1, 3, 5))

    ops = [b"0.2 0.2 0.2 RG 1 w"]
    for kind, a in chart_shapes():
        if kind == "line":
            ops.append(b"%.2f %.2f m %.2f %.2f l S" % (a[0], H - a[1], a[2], H - a[3]))
        elif kind == "rect":
            ops.append(f"{hexrgb(a[4])} rg {a[0]:.2f} {H - a[1] - a[3]:.2f} {a[2]:.2f} {a[3]:.2f} re f".encode())
        else:
            ops.append(b"0.133 0.133 0.133 rg BT /F1 %d Tf %.2f %.2f Td (" % (a[2], a[0], H - a[1]) + esc(a[3]) + b") Tj ET")
    content = b"\n".join(ops) + b"\n"
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 %d %d] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>" % (W, H),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        b"<< /Length %d >>\nstream\n" % len(content) + content + b"endstream",
    ]
    out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n"
    offsets = []
    for i, o in enumerate(objs, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % i + o + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
    out += b"".join(b"%010d 00000 n \n" % o for o in offsets)
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, xref)
    with open(path("grafico.figpdf"), "wb") as f:
        f.write(out)


def scan(src: str, dst: str) -> None:
    """Gives a rendered gray page (binary PGM) a paper tone and scanner noise."""
    with open(src, "rb") as f:
        data = f.read()
    parts = data.split(maxsplit=4)  # P5, width, height, maxval, pixels
    assert parts[0] == b"P5" and parts[3] == b"255", "expected an 8-bit binary PGM"
    w, h, px = int(parts[1]), int(parts[2]), parts[4]
    rnd = Lcg(7)
    out = bytearray(len(px))
    for i, v in enumerate(px):
        out[i] = clamp(28 + v * (236 - 28) / 255 + (rnd.next() - 0.5) * 18)
    with open(dst, "wb") as f:
        f.write(jpeg_enc.encode(w, h, [out], quality=50))


if __name__ == "__main__":
    import sys

    if sys.argv[1:2] == ["--scan"]:
        scan(sys.argv[2], sys.argv[3])
        sys.exit()
    foto()
    selo()
    ornamento()
    icone("icone-ok.png", (60, 150, 70), True)
    icone("icone-erro.png", (200, 60, 50), False)
    grafico_svg()
    grafico_pdf()
