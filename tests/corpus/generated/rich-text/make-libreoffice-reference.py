"""Builds libreoffice-reference.odt from pandoc's default reference.odt.

Changes made to styles.xml:
  - page layout: A5, 1.5 cm margins, single column (same page as the other producers);
  - default paragraph style: pt-BR, hyphenation on (so "Hifenização" has typesetter
    hyphens in this producer too);
  - "Text body": justified, like the LaTeX, Typst and Chrome output.

Footnote numbering stays continuous (pandoc's default); only the LaTeX output
restarts it per section.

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
    sub('fo:language="en" fo:country="US"', 'fo:language="pt" fo:country="BR"')
    sub('fo:hyphenate="false"', 'fo:hyphenate="true"')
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
