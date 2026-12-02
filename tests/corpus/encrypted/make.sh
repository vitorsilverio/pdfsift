#!/bin/sh
# Regenerates the encrypted copies of two-columns/out/pandoc-typst.pdf (finding 036).
# Needs qpdf >= 11 (https://github.com/qpdf/qpdf/releases; Apache-2.0) on PATH or in
# $QPDF. --static-id and --static-aes-iv are qpdf's testing switches: they make the
# output byte-identical across runs (no random /ID or AES IVs), which is what a test
# corpus wants and what a real document must never use.
#
# Passwords: owner "dono", user "usuario" (when set). Names: <method>-<case>.pdf
#   owner   user password empty (opens without --password), owner password set
#   user    user password set
#   noextract  user password empty, every permission off (no copy, no print, no edit)
set -eu
cd "$(dirname "$0")"
QPDF="${QPDF:-qpdf}"
SRC=../generated/two-columns/out/pandoc-typst.pdf

enc() { # <out> <user> <bits> [extra qpdf options...]
  out=$1 user=$2 bits=$3
  shift 3
  "$QPDF" --static-id --static-aes-iv --allow-weak-crypto "$SRC" \
    --encrypt --user-password="$user" --owner-password=dono --bits="$bits" "$@" -- "$out"
}

# 40-bit RC4 (security handler revision 2).
enc rc4-40-owner.pdf "" 40
enc rc4-40-user.pdf usuario 40
enc rc4-40-noextract.pdf "" 40 --print=n --modify=n --extract=n --annotate=n
# 128-bit RC4 (revision 3).
enc rc4-128-owner.pdf "" 128 --use-aes=n
enc rc4-128-user.pdf usuario 128 --use-aes=n
# 128-bit AES (revision 4, crypt filter AESV2).
enc aes-128-owner.pdf "" 128 --use-aes=y
enc aes-128-user.pdf usuario 128 --use-aes=y
# 256-bit AES (revision 6, PDF 2.0 / ISO 32000-2; crypt filter AESV3).
enc aes-256-owner.pdf "" 256
enc aes-256-user.pdf usuario 256
enc aes-256-noextract.pdf "" 256 --print=none --modify=none --extract=n
# 256-bit AES with Acrobat 9's deprecated revision 5.
enc aes-256-r5-user.pdf usuario 256 --force-R5
