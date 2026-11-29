"""Builds libreoffice-reference.odt from pandoc's default reference.odt.

pandoc cannot express page columns for ODT, so the two-column layout lives in the
reference document's page style. Changes made to styles.xml:
  - page layout: A5, 1.5 cm margins, 2 columns with a 0.5 cm gap;
  - default paragraph style: pt-BR, hyphenation on, font Carlito (OFL, metric
    clone of Calibri, has fi/fl/ff/ffi/ffl ligatures; the default Times New Roman
    produced no ligatures in LibreOffice 7.2);
  - "Text body": justified, like the LaTeX and Typst output.

pandoc's own Title/Abstract styles are left alone, so in this producer the title
and abstract sit inside column 1 (page columns cannot be spanned).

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

    sub('fo:page-width="8.5in"', 'fo:page-width="14.8cm"')
    sub('fo:page-height="11in"', 'fo:page-height="21cm"')
    for side in ("top", "bottom", "left", "right"):
        sub(f'fo:margin-{side}="1in"', f'fo:margin-{side}="1.5cm"')
    sub(
        '<style:footnote-sep ',
        '<style:columns fo:column-count="2" fo:column-gap="0.5cm" />'
        '<style:footnote-sep ',
    )
    sub('fo:language="en" fo:country="US"', 'fo:language="pt" fo:country="BR"')
    sub('fo:hyphenate="false"', 'fo:hyphenate="true"')
    sub('style:font-name="Times New Roman" fo:font-size="12pt"',
        'fo:font-family="Carlito" fo:font-size="12pt"')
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
