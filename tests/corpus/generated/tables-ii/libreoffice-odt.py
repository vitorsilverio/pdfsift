"""Post-processes the .odt that pandoc writes for tables-ii, before LibreOffice exports it.

Run by scripts/gen-corpus.sh (only for documents that have this file):
    python libreoffice-odt.py document.odt        # rewrites it in place

pandoc 3.14's ODT writer cannot express what this document needs, and its cell styles
are automatic styles in content.xml, which a reference .odt cannot override. So:

1. Covered cells: pandoc omits <table:covered-table-cell/> for the positions a
   rowspan/colspan covers, and gives each cell the paragraph style of its *position in
   the row*, so after a rowspan the next cells take the alignment of the column to
   their left (achado 006). Every table gets its covered cells back, and every cell the
   alignment of its grid column (read from a body row without spans).
2. <!--fios--> (written by tabelas.lua before a table): every cell of that table gets a
   0.5 pt black border on all sides.
3. <!--abaixo-->: the caption paragraph moves below the table and gets the literal
   prefix "Tabela N: " (N = the table's position in the document, as in LaTeX, Typst and
   chrome.css). A <text:sequence> field is not used: LibreOffice would renumber it
   counting only the numbered captions.
4. The <text:section text:style-name="SecaoDuasColunas"> elements that tabelas.lua
   writes get their automatic style: two balanced columns, 0.5 cm apart.

Stdlib only. The XML is edited as text: pandoc's output is regular (one cell per
<table:table-cell>, one <text:p> per cell in this document), and this keeps comments and
attribute order intact.
"""

import re
import sys
import zipfile

STYLES = """
    <style:style style:name="CelulaFio" style:family="table-cell">
      <style:table-cell-properties fo:padding="0.05cm" fo:border="0.5pt solid #000000" />
    </style:style>
    <style:style style:name="SecaoDuasColunas" style:family="section">
      <style:section-properties text:dont-balance-text-columns="false">
        <style:columns fo:column-count="2" fo:column-gap="0.5cm" />
      </style:section-properties>
    </style:style>
"""

CELL = re.compile(r"<table:table-cell ([^>]*?)(/>|>(.*?)</table:table-cell>)", re.S)
PSTYLE = re.compile(r'(<text:p text:style-name=")([^"]+)(")')


def auto_alignments(content: str) -> dict:
    """Automatic paragraph style name -> (parent, fo:text-align)."""
    out = {}
    for m in re.finditer(
        r'<style:style style:name="([^"]+)" style:family="paragraph" '
        r'style:parent-style-name="([^"]+)">\s*<style:paragraph-properties fo:text-align="([^"]+)"',
        content,
    ):
        out[m.group(1)] = (m.group(2), m.group(3))
    return out


def fix_table(table: str, aligns: dict, new_styles: dict, borders: bool) -> str:
    ncols = len(re.findall(r"<table:table-column ", table))
    rows = list(re.finditer(r"<table:table-row>(.*?)</table:table-row>", table, re.S))

    # Alignment per grid column, from a body row that has every cell and no span.
    col_align = None
    for r in rows:
        cells = CELL.findall(r.group(1))
        if len(cells) == ncols and not any("spanned" in c[0] for c in cells):
            names = [PSTYLE.search(c[2]).group(2) for c in cells]
            col_align = [aligns.get(n, ("Table_20_Contents", None))[1] for n in names]
    if col_align is None:
        sys.exit("libreoffice-odt.py: a table has no body row without spans")

    def style_for(parent: str, align):
        if align is None:
            return parent
        name = f"TabII_{parent.split('_')[-1]}_{align}"
        new_styles[name] = (
            f'<style:style style:name="{name}" style:family="paragraph" '
            f'style:parent-style-name="{parent}"><style:paragraph-properties '
            f'fo:text-align="{align}" style:justify-single-word="false" /></style:style>'
        )
        return name

    pending = [0] * ncols  # rows still covered by a rowspan from above, per column
    out, last = [], 0
    for r in rows:
        new_cells, c = [], 0

        def cover():
            nonlocal c
            while c < ncols and pending[c] > 0:
                pending[c] -= 1
                new_cells.append("<table:covered-table-cell />")
                c += 1

        for m in CELL.finditer(r.group(1)):
            cover()
            attrs, body = m.group(1), m.group(3) or ""
            rs = int((re.search(r'number-rows-spanned="(\d+)"', attrs) or [0, 1])[1])
            cs = int((re.search(r'number-columns-spanned="(\d+)"', attrs) or [0, 1])[1])
            head = "TableHeaderRowCell" in attrs
            parent = "Table_20_Heading" if head else "Table_20_Contents"
            body = PSTYLE.sub(lambda p: p.group(1) + style_for(parent, col_align[c]) + p.group(3), body)
            if borders:
                attrs = re.sub(r'table:style-name="[^"]+"', 'table:style-name="CelulaFio"', attrs)
            new_cells.append(f"<table:table-cell {attrs}>{body}</table:table-cell>")
            for k in range(c, c + cs):
                pending[k] = rs - 1
            # The positions a colspan covers in this row.
            new_cells.extend(["<table:covered-table-cell />"] * (cs - 1))
            c += cs
        cover()
        if c != ncols:
            sys.exit(f"libreoffice-odt.py: a row fills {c} of {ncols} columns")
        out.append(table[last : r.start(1)])
        out.append("\n    " + "\n    ".join(new_cells) + "\n  ")
        last = r.end(1)
    out.append(table[last:])
    return "".join(out)


def patch(content: str) -> str:
    aligns = auto_alignments(content)
    new_styles: dict = {}
    table_re = re.compile(
        r'(<!--fios-->\s*)?(<!--abaixo-->\s*)?(<text:p text:style-name="TableCaption">.*?</text:p>\s*)?'
        r'(<table:table table:name="Table(\d+)".*?</table:table>)',
        re.S,
    )

    def one(m):
        fios, abaixo, caption, table, n = m.groups()
        table = fix_table(table, aligns, new_styles, bool(fios))
        if abaixo and caption:
            caption = caption.strip().replace(
                '<text:p text:style-name="TableCaption">',
                f'<text:p text:style-name="TableCaption">Tabela {n}: ',
                1,
            )
            return table + "\n" + caption
        return (caption or "") + table

    content = table_re.sub(one, content)
    extra = STYLES + "".join(f"    {s}\n" for _, s in sorted(new_styles.items()))
    return content.replace("</office:automatic-styles>", extra + "  </office:automatic-styles>", 1)


def main() -> None:
    path = sys.argv[1]
    with zipfile.ZipFile(path) as z:
        items = [(i, z.read(i.filename)) for i in z.infolist()]
    with zipfile.ZipFile(path, "w") as z:
        # ODF requires "mimetype" first and uncompressed; keep each entry's method.
        for info, data in items:
            if info.filename == "content.xml":
                data = patch(data.decode("utf-8")).encode("utf-8")
            z.writestr(info, data, compress_type=info.compress_type)


if __name__ == "__main__":
    main()
