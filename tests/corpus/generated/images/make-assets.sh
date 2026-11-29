#!/usr/bin/env sh
# Regenerates every image of this document (run from anywhere).
#   1. make-images.py (stdlib) writes the PNGs, the SVG and PDF (.figpdf) chart and foto.jpg.
#      JPEGs are written by jpeg_enc.py (stdlib baseline encoder).
#   2. scan.md is typeset by pandoc + LuaLaTeX with the same page settings as
#      gen-corpus.sh (A4, 2.5 cm margins), rasterized by pdftoppm (Poppler, ships
#      with MiKTeX) at 100 dpi in gray, given a paper tone and noise by
#      make-images.py --scan, and saved as a 1-component JPEG (scan.jpg).
#      scan-texto.tex (the same text as LaTeX) feeds the invisible OCR layer that
#      only pandoc-lualatex.pdf gets (see source.md).
set -eu
cd "$(dirname "$0")"
python -B make-images.py
tmp=$(mktemp -d)
pandoc scan.md -o "$tmp/scan.pdf" --pdf-engine=lualatex \
    -V papersize=a4 -V geometry:margin=2.5cm
pdftoppm -gray -r 100 -singlefile "$tmp/scan.pdf" "$tmp/scan"
python -B make-images.py --scan "$tmp/scan.pgm" scan.jpg
pandoc scan.md -t latex -o scan-texto.tex
rm -rf "$tmp"
