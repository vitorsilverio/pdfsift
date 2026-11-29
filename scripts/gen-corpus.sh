#!/usr/bin/env sh
# Regenerates the PDFs in tests/corpus/generated/ from their Markdown sources,
# using several PDF producers so we can compare how each one writes a PDF.
#
# Requires: pandoc, lualatex (TeX Live or MiKTeX), typst, LibreOffice, Chrome/Chromium.
# Missing producers are skipped with a warning.
#
# Usage: scripts/gen-corpus.sh [corpus-dir ...]   (default: all of tests/corpus/generated/*)
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)

find_tool() {
    for c in "$@"; do
        if command -v "$c" >/dev/null 2>&1; then command -v "$c"; return 0; fi
        if [ -x "$c" ]; then echo "$c"; return 0; fi
    done
    return 1
}

# Converts a path for native Windows tools when running under Git Bash/MSYS.
native() { if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else echo "$1"; fi; }

PANDOC=$(find_tool pandoc) || { echo "error: pandoc is required" >&2; exit 1; }
SOFFICE=$(find_tool soffice libreoffice "/c/Program Files/LibreOffice/program/soffice.exe" \
    "/Applications/LibreOffice.app/Contents/MacOS/soffice") || SOFFICE=""
CHROME=$(find_tool chromium chromium-browser google-chrome \
    "/c/Program Files/Google/Chrome/Application/chrome.exe" \
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome") || CHROME=""

gen() {
    dir=$1
    name=$(basename "$dir")
    out="$dir/out"
    mkdir -p "$out"
    echo "== $name"
    cd "$dir"

    if command -v lualatex >/dev/null 2>&1; then
        echo "   pandoc + lualatex"
        "$PANDOC" source.md -o "$out/pandoc-lualatex.pdf" --pdf-engine=lualatex \
            -V papersize=a4 -V geometry:margin=2.5cm -V pagestyle=headings -V colorlinks=true
    else echo "   skip: lualatex not found" >&2; fi

    if command -v typst >/dev/null 2>&1; then
        echo "   pandoc + typst"
        "$PANDOC" source.md -o "$out/pandoc-typst.pdf" --pdf-engine=typst -V papersize=a4
    else echo "   skip: typst not found" >&2; fi

    if [ -n "$SOFFICE" ]; then
        echo "   pandoc -> odt -> libreoffice"
        tmp=$(mktemp -d)
        "$PANDOC" source.md -o "$tmp/libreoffice.odt"
        "$SOFFICE" --headless --convert-to pdf --outdir "$(native "$out")" "$(native "$tmp/libreoffice.odt")" >/dev/null
        rm -rf "$tmp"
    else echo "   skip: LibreOffice not found" >&2; fi

    if [ -n "$CHROME" ]; then
        echo "   pandoc -> html -> chrome"
        tmp=$(mktemp -d)
        "$PANDOC" source.md -o "$tmp/chrome.html" --standalone --embed-resources
        # Chrome's default header/footer (date, title, URL, page numbers) is kept on
        # purpose: it gives us realistic repeated headers/footers to detect.
        "$CHROME" --headless --disable-gpu --no-first-run --no-default-browser-check \
            --print-to-pdf="$(native "$out/chrome.pdf")" \
            "file:///$(native "$tmp/chrome.html" | sed 's|\\|/|g')" >/dev/null 2>&1
        rm -rf "$tmp"
    else echo "   skip: Chrome/Chromium not found" >&2; fi

    cd "$root"
}

if [ $# -eq 0 ]; then set -- "$root"/tests/corpus/generated/*/; fi
for d in "$@"; do gen "$(cd "$d" && pwd)"; done
