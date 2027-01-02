#!/usr/bin/env bash
# Checks the release's digests after the global dist build, before anything is
# published: every file `sha256.sum` names is there and matches, every archive
# is named in it, and every `sha256 "…"` in the Homebrew formula is one of its
# digests. The macOS archives are signed and packed again after `dist build`
# (sign-macos-vm.sh), so a digest dist recorded before that would install
# nothing for Homebrew users; this stops the release instead.
#
#     scripts/ci/check-release-checksums.sh target/distrib
set -euo pipefail

dir="${1:?usage: check-release-checksums.sh <distrib dir>}"
sums="$dir/sha256.sum"
formula="$dir/openmoat.rb"
[ -f "$sums" ] || { echo "no sha256.sum in $dir" >&2; exit 1; }
[ -f "$formula" ] || { echo "no Homebrew formula (openmoat.rb) in $dir" >&2; exit 1; }

# GNU sha256sum on the Linux runner; shasum reads the same format on macOS.
if command -v sha256sum >/dev/null; then
    (cd "$dir" && sha256sum --strict --check sha256.sum)
else
    (cd "$dir" && shasum -a 256 --strict --check sha256.sum)
fi

shopt -s nullglob
for archive in "$dir"/*.tar.xz "$dir"/*.zip; do
    name="$(basename "$archive")"
    if ! grep -Eq "^[0-9a-f]{64} [ *]?${name//./\\.}\$" "$sums"; then
        echo "sha256.sum does not name $name" >&2
        exit 1
    fi
done

found=0
while read -r digest; do
    found=$((found + 1))
    if ! grep -Eq "^$digest " "$sums"; then
        echo "the Homebrew formula names $digest, which is in no line of sha256.sum" >&2
        exit 1
    fi
done < <(grep -Eo 'sha256 "[0-9a-f]{64}"' "$formula" | grep -Eo '[0-9a-f]{64}')
[ "$found" -gt 0 ] || { echo "the Homebrew formula names no sha256" >&2; exit 1; }
echo "checksums ok: sha256.sum and the Homebrew formula ($found digests) match the archives"
