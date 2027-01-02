#!/usr/bin/env bash
# Signs the macOS release binaries (`openmoat`, `moat`) with the entitlement
# Virtualization.framework requires, `com.apple.security.virtualization`, so
# `openmoat run --isolate` can start its Linux guest (ADR-146). The signature
# is ad hoc (`-`): the entitlement is not one Apple restricts to identified
# developers. `--options runtime` turns on the hardened runtime: macOS then
# ignores `DYLD_*` variables, which could load other code into the guard before
# it decides (ADR-178). Runs on the release's macOS runner after `dist build`, which has
# already archived the binaries: each `*apple-darwin.tar.xz` in
# target/distrib is unpacked, signed, checked, packed again, and its
# `.sha256` file rewritten. dist's manifest (the first argument, the
# `dist build` output) names each archive's SHA-256, and the global job builds
# the Homebrew formula and `sha256.sum` from it, so every place it gives the old
# digest gets the new one. Exits non-zero on any failure, so an unsigned binary
# is never published.
#
#     scripts/ci/sign-macos-vm.sh dist-manifest.json
set -euo pipefail

manifest="${1:?usage: sign-macos-vm.sh <dist-manifest.json>}"
[ -f "$manifest" ] || { echo "no dist manifest at $manifest" >&2; exit 1; }
entitlements="crates/openmoat-cli/macos/openmoat.entitlements"
shopt -s nullglob
archives=(target/distrib/*apple-darwin.tar.xz)
if [ "${#archives[@]}" -eq 0 ]; then
    echo "no macOS archive in target/distrib" >&2
    exit 1
fi
for archive in "${archives[@]}"; do
    old="$(shasum -a 256 "$archive" | cut -d' ' -f1)"
    work="$(mktemp -d)"
    tar -xJf "$archive" -C "$work"
    top="$(basename "$archive" .tar.xz)"
    # `grep -q` would stop reading at the first match, and `pipefail` then fails the
    # script when codesign writes on.
    for binary in openmoat moat; do
        path="$work/$top/$binary"
        codesign --force --sign - --options runtime --entitlements "$entitlements" "$path"
        codesign --verify --strict "$path"
        codesign -d --entitlements - "$path" 2>/dev/null | grep "com.apple.security.virtualization" >/dev/null
        codesign -d --verbose "$path" 2>&1 | grep -E '^CodeDirectory .*flags=0x[0-9a-f]+\([^)]*runtime' >/dev/null
    done
    # No AppleDouble (`._*`) entries or extended attributes in the archive.
    COPYFILE_DISABLE=1 tar --no-mac-metadata -cJf "$archive" -C "$work" "$top"
    (cd target/distrib && shasum -a 256 "$(basename "$archive")" > "$(basename "$archive").sha256")
    new="$(shasum -a 256 "$archive" | cut -d' ' -f1)"
    rm -rf "$work"
    # The digest is 64 hex digits, so a plain replacement touches nothing else.
    OLD="$old" NEW="$new" perl -0pi -e 's/\Q$ENV{OLD}\E/$ENV{NEW}/g' "$manifest"
    if grep -q "$old" "$manifest"; then
        echo "the manifest still names $archive's old SHA-256" >&2
        exit 1
    fi
    echo "signed $archive ($old -> $new)"
done
