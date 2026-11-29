#!/usr/bin/env sh
# Puts the pinned PDFium build for a Rust target into <outdir>/ (library, LICENSE,
# licenses/, VERSION), for shipping next to the pdfsift executable: dist archives
# (pdfium/ next to the binary) and PyPI wheels.
#
# Integrity: the archive's sha256 must match the pin below (taken from builds whose
# provenance attestation was verified). When gh is available and authenticated, the
# attestation is verified as well.
#
# Requires: curl, tar, sha256sum or shasum.
# Usage: scripts/bundle-pdfium.sh <rust-target> <outdir>
#   e.g. scripts/bundle-pdfium.sh x86_64-unknown-linux-gnu pdfium
set -eu

TAG="chromium/8179"

if [ $# -ne 2 ]; then
    echo "usage: $0 <rust-target> <outdir>" >&2
    exit 2
fi
target=$1
out=$2

# platform, sha256 of pdfium-<platform>.tgz, library path inside the archive
case "$target" in
    x86_64-unknown-linux-gnu)
        platform=linux-x64
        sum=b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b
        lib=lib/libpdfium.so ;;
    aarch64-unknown-linux-gnu)
        platform=linux-arm64
        sum=18bb6d568257b28d14f6c3b8bfb48caf73d4615b319ca4d43b424c2a03431d9f
        lib=lib/libpdfium.so ;;
    x86_64-apple-darwin)
        platform=mac-x64
        sum=b29bbfe37efcad5b443fa3556c0485ec96fc1992d5b19d84df49d48fbed1d0d2
        lib=lib/libpdfium.dylib ;;
    aarch64-apple-darwin)
        platform=mac-arm64
        sum=44b7c6f55dd33454d0909728bd0adf6c86a8e141b36f07a6b6f50e228e1dfb46
        lib=lib/libpdfium.dylib ;;
    x86_64-pc-windows-msvc)
        platform=win-x64
        sum=836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6
        lib=bin/pdfium.dll ;;
    aarch64-pc-windows-msvc)
        platform=win-arm64
        sum=9c659bf0cd9bdefcbf7ec0e4b1675c2961e0fdfd4ce097b411efd9742832fe06
        lib=bin/pdfium.dll ;;
    *)
        # musl: a static musl executable cannot dlopen() a shared library, so these
        # targets need a static PDFium first (see docs/release-0.1.0.md).
        echo "error: no pinned PDFium build for target $target" >&2
        exit 1 ;;
esac

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
asset="pdfium-$platform.tgz"
url="https://github.com/bblanchon/pdfium-binaries/releases/download/$TAG/$asset"
curl --proto '=https' --tlsv1.2 -fsSL "$url" -o "$tmp/$asset"

if command -v sha256sum >/dev/null 2>&1; then
    got=$(sha256sum "$tmp/$asset" | cut -d' ' -f1)
else
    got=$(shasum -a 256 "$tmp/$asset" | cut -d' ' -f1)
fi
if [ "$got" != "$sum" ]; then
    echo "error: sha256 mismatch for $asset: expected $sum, got $got" >&2
    exit 1
fi
if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
    gh attestation verify "$tmp/$asset" --repo bblanchon/pdfium-binaries >/dev/null
    echo "attestation verified for $asset"
fi

mkdir -p "$tmp/x" "$out"
tar -xzf "$tmp/$asset" -C "$tmp/x"
cp "$tmp/x/$lib" "$out/"
cp "$tmp/x/LICENSE" "$tmp/x/VERSION" "$out/"
cp -R "$tmp/x/licenses" "$out/"
echo "PDFium $TAG ($platform) bundled in $out"
