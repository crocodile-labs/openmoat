#!/bin/sh
# Sample for a device management tool: OpenMoat and your team's rules for every account of
# a Mac or Linux computer (docs/TEAM.md, "Rules for every account, installed as root").
#
# Copy it, fill in the values, and run it as root on a schedule: it changes nothing
# that is as it should be, puts back what is not, and exits 1 or 64 when it cannot.
set -eu

# A folder your tool delivers: the `openmoat` program of a release, and the bundle.
DELIVERED="/path/your/tool/delivers/to"
# SHA-256 of that program (`shasum -a 256 openmoat`), so a changed one is never run.
PROGRAM_SHA256="<64 hex digits>"
# Your team's key, as one line: a name, the key's type, the key.
SIGNER="security@example.com ssh-ed25519 <base64>"
# The lowest serial this computer may have. Raise it with every bundle you publish.
SERIAL=1
# Set for one bundle that is meant to loosen the rules: "--allow-widening <its serial>".
ALLOW_WIDENING=""
# Set to "--hooks" to install OpenMoat's hook in Claude Code and GitHub Copilot CLI for every
# account too. From then on an account OpenMoat was never set up for is denied every call of
# these agents, so name the accounts that use them: each is set up first.
HOOKS=""
ACCOUNTS=""

# Nothing of the caller's: root runs only the system's programs and the one below.
PATH=/usr/bin:/bin:/usr/sbin:/sbin
export PATH
umask 022

[ "$(id -u)" -eq 0 ] || { echo "run this as root" >&2; exit 64; }

# Where only root can write. Never a Homebrew folder or one in somebody's home: whoever
# can write the program root runs is root. OpenMoat refuses to run from such a place, but
# a program that was swapped would not check.
BIN=/opt/openmoat/bin
mkdir -p "$BIN"

sha256() {
  if [ -x /usr/bin/shasum ]; then /usr/bin/shasum -a 256 "$1"; else sha256sum "$1"; fi | cut -d' ' -f1
}

# Copy first and check the copy: the delivered file could change in between.
if [ ! -f "$BIN/openmoat" ] || [ "$(sha256 "$BIN/openmoat")" != "$PROGRAM_SHA256" ]; then
  new="$BIN/.openmoat.new"
  rm -f "$new"
  cp "$DELIVERED/openmoat" "$new"
  if [ "$(sha256 "$new")" != "$PROGRAM_SHA256" ]; then
    rm -f "$new"
    echo "the delivered openmoat does not have the expected SHA-256" >&2
    exit 64
  fi
  chown 0:0 "$new"
  chmod 0755 "$new"
  mv -f "$new" "$BIN/openmoat"
fi

if [ -n "$HOOKS" ]; then
  for account in $ACCOUNTS; do
    # As that account, with its own home; nothing changes in one that is set up already.
    # One that cannot be set up is denied, and does not keep the others waiting.
    sudo -n -H -u "$account" /bin/sh -c 'cd || exit 1; [ -e .moat ] || exec "$1" init --yes' \
      sh "$BIN/openmoat" || echo "$account was not set up" >&2
  done
fi

# shellcheck disable=SC2086 # no word, one or two
"$BIN/openmoat" managed install "$DELIVERED/bundle" --signer "$SIGNER" $ALLOW_WIDENING $HOOKS
# shellcheck disable=SC2086
"$BIN/openmoat" managed status --check --signer "$SIGNER" --serial "$SERIAL" $HOOKS
