#!/usr/bin/env sh
# Installs pdfsift from a GitHub release (Linux and macOS).
#
#   curl -LsSf https://github.com/vitorsilverio/pdfsift/releases/latest/download/install.sh | sh
#
# The release archive holds the pdfsift executable and pdfium/ (the PDFium library it
# loads at runtime), so the whole archive is kept in PDFSIFT_HOME and only a symlink
# goes on the PATH. The archive's sha256 is checked against the release's .sha256 file.
#
# Environment:
#   PDFSIFT_VERSION   release to install, e.g. 0.1.0 (default: latest)
#   PDFSIFT_HOME      where the archive is unpacked (default: ~/.local/share/pdfsift)
#   PDFSIFT_BIN_DIR   where the pdfsift symlink goes (default: ~/.local/bin)
#   PDFSIFT_BASE_URL  download base URL, for mirrors and testing
set -eu

repo="https://github.com/vitorsilverio/pdfsift"
if [ -n "${PDFSIFT_BASE_URL:-}" ]; then
    base=$PDFSIFT_BASE_URL
elif [ -n "${PDFSIFT_VERSION:-}" ]; then
    base="$repo/releases/download/v${PDFSIFT_VERSION#v}"
else
    base="$repo/releases/latest/download"
fi
home=${PDFSIFT_HOME:-$HOME/.local/share/pdfsift}
bin_dir=${PDFSIFT_BIN_DIR:-$HOME/.local/bin}

err() {
    echo "pdfsift installer: error: $*" >&2
    exit 1
}

case "$(uname -s)" in
    Linux)
        os=unknown-linux-gnu
        # The Linux builds link glibc; musl systems (Alpine) cannot load them.
        if ldd --version 2>&1 | grep -qi musl; then
            err "musl-based systems (e.g. Alpine) are not supported yet; use cargo install pdfsift"
        fi ;;
    Darwin) os=apple-darwin ;;
    *) err "unsupported OS $(uname -s); on Windows use install.ps1" ;;
esac
case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    aarch64 | arm64) arch=aarch64 ;;
    *) err "unsupported architecture $(uname -m)" ;;
esac
# A shell under Rosetta reports x86_64 on Apple silicon; prefer the native build.
if [ "$os" = apple-darwin ] && [ "$arch" = x86_64 ] &&
    [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then
    arch=aarch64
fi
archive="pdfsift-$arch-$os.tar.xz"

download() {
    if command -v curl >/dev/null 2>&1; then
        curl --proto '=https,file' --tlsv1.2 -fsSL "$1" -o "$2"
    elif command -v wget >/dev/null 2>&1; then
        wget -q "$1" -O "$2"
    else
        err "needs curl or wget"
    fi
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
echo "downloading $base/$archive"
download "$base/$archive" "$tmp/$archive" || err "download failed: $base/$archive"
download "$base/$archive.sha256" "$tmp/$archive.sha256" || err "download failed: $base/$archive.sha256"

want=$(cut -d' ' -f1 <"$tmp/$archive.sha256")
if command -v sha256sum >/dev/null 2>&1; then
    got=$(sha256sum "$tmp/$archive" | cut -d' ' -f1)
elif command -v shasum >/dev/null 2>&1; then
    got=$(shasum -a 256 "$tmp/$archive" | cut -d' ' -f1)
else
    err "needs sha256sum or shasum to verify the download"
fi
[ "$want" = "$got" ] || err "sha256 mismatch for $archive (expected $want, got $got)"

mkdir -p "$tmp/x"
tar -xJf "$tmp/$archive" -C "$tmp/x" --strip-components 1 ||
    err "cannot unpack $archive (does tar support xz?)"
[ -x "$tmp/x/pdfsift" ] || err "pdfsift missing from $archive"

rm -rf "$home"
mkdir -p "$(dirname "$home")" "$bin_dir"
mv "$tmp/x" "$home"
ln -sf "$home/pdfsift" "$bin_dir/pdfsift"

echo "installed $("$home/pdfsift" --version) in $home"
echo "linked $bin_dir/pdfsift"
case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) echo "note: $bin_dir is not on your PATH; add it, e.g. export PATH=\"$bin_dir:\$PATH\"" ;;
esac
