#!/usr/bin/env sh
# Regenerates the PDFs in tests/corpus/generated/ from their Markdown sources,
# using several PDF producers so we can compare how each one writes a PDF.
#
# Requires: pandoc, lualatex (TeX Live or MiKTeX), typst, LibreOffice, Chrome/Chromium.
# Missing producers are skipped with a warning.
#
# Usage: scripts/gen-corpus.sh [corpus-dir ...]   (default: all of tests/corpus/generated/*)
#
# Per-document producer options (all optional; documents without them get the defaults):
#   <producer>.yaml        pandoc defaults file appended after the standard flags, so its
#                          values override them. <producer> is pandoc-lualatex,
#                          pandoc-typst, libreoffice (the .odt step) or chrome (the .html step).
#   libreoffice-tagged.xcu LibreOffice registrymodifications.xcu with PDF export settings.
#                          When present, an extra out/libreoffice-tagged.pdf is exported
#                          from the same .odt, using a throwaway LibreOffice profile that
#                          contains this file. LibreOffice 7.2 ignores JSON filter options
#                          on --convert-to (they arrived in 7.4), so the profile is the
#                          only way to turn on UseTaggedPDF from the command line there.
#   libreoffice-odt.py     Python script run on the .odt (path as its only argument, edited
#                          in place) between pandoc and LibreOffice, for what pandoc's ODT
#                          writer cannot express (e.g. cell borders; see tables-ii).
#   make-handmade.py       The document is written by hand (no producer emits what it tests,
#                          e.g. /Rotate 180 or an offset CropBox; see rotation): this script
#                          writes out/handmade.pdf, source.md is only the ground truth, and
#                          the producers are skipped.
#   chrome.html            Hand-written HTML (CSS that pandoc's HTML cannot carry, e.g. a
#                          Google Docs look; see loose-layout): Chrome prints it to
#                          out/chrome.pdf without its header and footer, source.md is only
#                          the ground truth, and the other producers are skipped.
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

# Prints "--defaults=<producer>.yaml" when the current document has that file.
defaults_for() { if [ -f "$1.yaml" ]; then echo "--defaults=$1.yaml"; fi; }

gen() {
    dir=$1
    name=$(basename "$dir")
    out="$dir/out"
    mkdir -p "$out"
    echo "== $name"
    cd "$dir"

    if [ -f make-handmade.py ]; then
        echo "   handmade (make-handmade.py)"
        # The first Python that runs (on Windows, python3 may be the Store stub).
        PYTHON=""
        for p in python3 python; do
            if "$p" -c "" >/dev/null 2>&1; then PYTHON=$p; break; fi
        done
        [ -n "$PYTHON" ] || { echo "error: make-handmade.py needs Python" >&2; exit 1; }
        "$PYTHON" make-handmade.py
        cd "$root"
        return
    fi

    if [ -f chrome.html ]; then
        [ -n "$CHROME" ] || { echo "error: chrome.html needs Chrome/Chromium" >&2; exit 1; }
        echo "   chrome (chrome.html)"
        "$CHROME" --headless --disable-gpu --no-first-run --no-default-browser-check \
            --no-pdf-header-footer --print-to-pdf="$(native "$out/chrome.pdf")" \
            "file:///$(native "$dir/chrome.html" | sed 's|\\|/|g')" >/dev/null 2>&1
        cd "$root"
        return
    fi

    if command -v lualatex >/dev/null 2>&1; then
        echo "   pandoc + lualatex"
        "$PANDOC" source.md -o "$out/pandoc-lualatex.pdf" --pdf-engine=lualatex \
            -V papersize=a4 -V geometry:margin=2.5cm -V pagestyle=headings -V colorlinks=true \
            $(defaults_for pandoc-lualatex)
    else echo "   skip: lualatex not found" >&2; fi

    if command -v typst >/dev/null 2>&1; then
        echo "   pandoc + typst"
        "$PANDOC" source.md -o "$out/pandoc-typst.pdf" --pdf-engine=typst -V papersize=a4 \
            $(defaults_for pandoc-typst)
    else echo "   skip: typst not found" >&2; fi

    if [ -n "$SOFFICE" ]; then
        echo "   pandoc -> odt -> libreoffice"
        tmp=$(mktemp -d)
        "$PANDOC" source.md -o "$tmp/libreoffice.odt" $(defaults_for libreoffice)
        if [ -f libreoffice-odt.py ]; then
            # The first Python that runs (on Windows, python3 may be the Store stub).
            PYTHON=""
            for p in python3 python; do
                if "$p" -c "" >/dev/null 2>&1; then PYTHON=$p; break; fi
            done
            [ -n "$PYTHON" ] || { echo "error: libreoffice-odt.py needs Python" >&2; exit 1; }
            "$PYTHON" libreoffice-odt.py "$(native "$tmp/libreoffice.odt")"
        fi
        "$SOFFICE" --headless --convert-to pdf --outdir "$(native "$out")" "$(native "$tmp/libreoffice.odt")" >/dev/null
        if [ -f libreoffice-tagged.xcu ]; then
            echo "   pandoc -> odt -> libreoffice (tagged, own profile)"
            cp "$tmp/libreoffice.odt" "$tmp/libreoffice-tagged.odt"
            mkdir -p "$tmp/profile/user"
            cp libreoffice-tagged.xcu "$tmp/profile/user/registrymodifications.xcu"
            profile=$(native "$tmp/profile" | sed 's|\\|/|g')
            case $profile in /*) profile="file://$profile" ;; *) profile="file:///$profile" ;; esac
            "$SOFFICE" "-env:UserInstallation=$profile" \
                --headless --convert-to pdf \
                --outdir "$(native "$out")" "$(native "$tmp/libreoffice-tagged.odt")" >/dev/null
        fi
        rm -rf "$tmp"
    else echo "   skip: LibreOffice not found" >&2; fi

    if [ -n "$CHROME" ]; then
        echo "   pandoc -> html -> chrome"
        tmp=$(mktemp -d)
        "$PANDOC" source.md -o "$tmp/chrome.html" --standalone --embed-resources \
            $(defaults_for chrome)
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
