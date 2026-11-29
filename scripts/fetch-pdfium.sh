#!/usr/bin/env sh
# Downloads a prebuilt PDFium (bblanchon/pdfium-binaries) into .pdfium/<platform>/
# for local development, and verifies its build provenance attestation.
#
# Requires: gh (GitHub CLI), tar.
# Usage: scripts/fetch-pdfium.sh [platform]   e.g. win-x64, linux-x64, mac-arm64
set -eu

TAG="chromium/8179"
root=$(cd "$(dirname "$0")/.." && pwd)

if [ $# -ge 1 ]; then
    platform=$1
else
    case "$(uname -s)-$(uname -m)" in
        MINGW*-x86_64|MSYS*-x86_64|CYGWIN*-x86_64) platform=win-x64 ;;
        MINGW*-aarch64|MSYS*-aarch64)              platform=win-arm64 ;;
        Darwin-arm64)                              platform=mac-arm64 ;;
        Darwin-x86_64)                             platform=mac-x64 ;;
        Linux-aarch64)                             platform=linux-arm64 ;;
        Linux-x86_64)                              platform=linux-x64 ;;
        *) echo "error: unknown platform; pass it explicitly" >&2; exit 1 ;;
    esac
fi

dl="$root/.pdfium/dl"
mkdir -p "$dl" "$root/.pdfium/$platform"
asset="pdfium-$platform.tgz"
gh release download "$TAG" --repo bblanchon/pdfium-binaries -p "$asset" -D "$dl" --clobber
gh attestation verify "$dl/$asset" --repo bblanchon/pdfium-binaries >/dev/null
tar -xzf "$dl/$asset" -C "$root/.pdfium/$platform"
echo "PDFium $TAG ($platform) installed in .pdfium/$platform"
