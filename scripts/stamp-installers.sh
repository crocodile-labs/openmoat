#!/bin/sh
# The installers a release attaches: scripts/install.sh and scripts/install.ps1
# with the release's version written in, and their SHA256SUMS.
#
#   scripts/stamp-installers.sh v0.33.0 artifacts/
#
# The copies in git install the latest release (`builtin_version=latest`,
# `$BuiltinVersion = 'latest'`). A copy this writes installs its own release
# unless OPENMOAT_VERSION names another, so releases/download/vX.Y.Z/install.sh
# stays the same script, for the same release, after later releases; its
# SHA256SUMS line and the release's build attestation (release.yml attests every
# file it attaches) let a person check it before running it (docs/INSTALL.md
# "A pinned, verified install").
#
# Each installer must hold its marker line exactly once, or nothing is written.
# POSIX sh.
set -eu

fail() {
    printf 'stamp-installers: %s\n' "$*" >&2
    exit 1
}

[ $# -eq 2 ] || fail "usage: stamp-installers.sh <tag, e.g. v0.33.0> <out-dir>"
version=${1#v}
out=$2
# A release version: digits and dots, then an optional pre-release (0.33.0-rc.1).
case "$version" in
    "" | *[!0-9A-Za-z.-]* | [!0-9]* | *[!0-9A-Za-z]) fail "not a release version: $1" ;;
esac
case "$version" in
    *.*.*) ;;
    *) fail "not a release version: $1" ;;
esac
[ -d "$out" ] || fail "no directory $out"

here=$(cd "$(dirname "$0")" && pwd)

# Everything is written beside its place first and moved there only when all of
# it was made, so a failure leaves nothing behind.
trap 'rm -f "$out/install.sh.tmp" "$out/install.ps1.tmp" "$out/SHA256SUMS.tmp"' EXIT

# stamp SOURCE MARKER STAMPED DEST: SOURCE with its one MARKER line replaced by
# STAMPED, written to DEST.tmp; fails unless MARKER is there exactly once.
stamp() {
    awk -v marker="$2" -v stamped="$3" '
        $0 == marker { print stamped; n++; next }
        { print }
        END { if (n != 1) exit 3 }
    ' "$1" >"$4.tmp" || fail "$1 must hold the line \`$2\` exactly once"
}

# sha256 FILE: its SHA-256 in hex.
if command -v sha256sum >/dev/null 2>&1; then
    sha256() { sha256sum "$1" | cut -d ' ' -f 1; }
elif command -v shasum >/dev/null 2>&1; then
    sha256() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
else
    fail "needs sha256sum or shasum"
fi

stamp "$here/install.sh" "builtin_version=latest" "builtin_version=$version" "$out/install.sh"
stamp "$here/install.ps1" "\$BuiltinVersion = 'latest'" "\$BuiltinVersion = '$version'" "$out/install.ps1"

# The checksums, in the format `sha256sum -c` and `shasum -a 256 -c` read.
{
    printf '%s  install.sh\n' "$(sha256 "$out/install.sh.tmp")"
    printf '%s  install.ps1\n' "$(sha256 "$out/install.ps1.tmp")"
} >"$out/SHA256SUMS.tmp"
mv "$out/install.sh.tmp" "$out/install.sh"
mv "$out/install.ps1.tmp" "$out/install.ps1"
mv "$out/SHA256SUMS.tmp" "$out/SHA256SUMS"
printf 'stamped install.sh and install.ps1 with %s; wrote %s/SHA256SUMS\n' "$version" "$out"
