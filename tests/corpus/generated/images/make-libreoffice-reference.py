"""Builds libreoffice-reference.odt from pandoc's default reference.odt.

Changes made to styles.xml:
  - page layout: A4 with 2.5 cm margins, like the LaTeX output;
  - a paragraph style "Digitalizada" with a page break before and after and no
    spacing, used by digitalizada.lua for the scanned page.

Usage (stdlib only):
  pandoc -o default.odt --print-default-data-file reference.odt
  python make-libreoffice-reference.py default.odt libreoffice-reference.odt
"""

import sys
import zipfile

STYLE = (
    '<style:style style:name="Digitalizada" style:family="paragraph" '
    'style:parent-style-name="Standard">'
    '<style:paragraph-properties fo:break-before="page" fo:break-after="page" '
    'fo:margin-top="0cm" fo:margin-bottom="0cm" fo:text-align="center"/>'
    "</style:style>"
)


def patch(styles: str) -> str:
    def sub(old: str, new: str) -> None:
        nonlocal styles
        if old not in styles:
            sys.exit(f"pattern not found in styles.xml: {old!r}")
        styles = styles.replace(old, new, 1)

    sub('fo:page-width="8.5in"', 'fo:page-width="21cm"')
    sub('fo:page-height="11in"', 'fo:page-height="29.7cm"')
    for side in ("top", "bottom", "left", "right"):
        sub(f'fo:margin-{side}="1in"', f'fo:margin-{side}="2.5cm"')
    sub("</office:styles>", STYLE + "</office:styles>")
    return styles


def main() -> None:
    src, dst = sys.argv[1], sys.argv[2]
    with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w") as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if item.filename == "styles.xml":
                data = patch(data.decode("utf-8")).encode("utf-8")
            # ODF requires "mimetype" first and uncompressed; keep each entry's method.
            zout.writestr(item, data, compress_type=item.compress_type)


if __name__ == "__main__":
    main()
