"""Builds libreoffice-reference.odt from pandoc's default reference.odt.

Changes made to styles.xml:
  - page layout: A4, 2 cm margins (pandoc's default is US Letter, 1 in);
  - default paragraph style: pt-BR (hyphenation stays off, as in pandoc's default,
    so justified lines keep their wide word gaps);
  - "Text body": justified, like the LaTeX, Typst and Chrome output. Table cells use
    "Table Contents", whose parent is "Standard", so they are not justified.

Usage (stdlib only):
  pandoc -o default.odt --print-default-data-file reference.odt
  python make-libreoffice-reference.py default.odt libreoffice-reference.odt
"""

import sys
import zipfile


def patch(styles: str) -> str:
    def sub(old: str, new: str) -> None:
        nonlocal styles
        if old not in styles:
            sys.exit(f"pattern not found in styles.xml: {old!r}")
        styles = styles.replace(old, new, 1)

    sub('fo:page-width="8.5in"', 'fo:page-width="21cm"')
    sub('fo:page-height="11in"', 'fo:page-height="29.7cm"')
    for side in ("top", "bottom", "left", "right"):
        sub(f'fo:margin-{side}="1in"', f'fo:margin-{side}="2cm"')
    sub('fo:language="en" fo:country="US"', 'fo:language="pt" fo:country="BR"')
    sub(
        '<style:paragraph-properties fo:margin-top="0.0598in"',
        '<style:paragraph-properties fo:text-align="justify" fo:margin-top="0.0598in"',
    )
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
