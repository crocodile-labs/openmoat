#!/bin/sh
# Install OpenMoat on macOS or Linux, then offer to run `openmoat init`.
#
#   curl --proto '=https' --tlsv1.2 -LsSf https://raw.githubusercontent.com/crocodile-labs/openmoat/main/scripts/install.sh | sh
#
# What it does, in order (docs/INSTALL.md "Install"):
#   1. Downloads the release's own installer (openmoat-installer.sh, built by
#      cargo-dist), which picks the build for this system, checks the archive's
#      SHA-256 against the value written into it, and puts `openmoat` and `moat`
#      in ~/.cargo/bin (or $CARGO_HOME/bin).
#   2. Changes no shell startup file unless you answer yes. Without a person at a
#      terminal it changes none and prints the line to add yourself.
#   3. Asks whether to run `openmoat init` now (Enter is yes). `init` asks again,
#      per agent, before it changes anything, and `openmoat uninstall` undoes it.
#      Without a person at a terminal it runs nothing and prints the command.
#
# Options (after `sh -s --` when piped):
#   --no-init          do not offer to run `openmoat init`
#   --no-modify-path   do not offer to change shell startup files
# Environment:
#   OPENMOAT_VERSION=0.30.0   install that release instead of the latest one
#
# POSIX sh. Installs nothing else and needs no root.
set -eu

repo="https://github.com/crocodile-labs/openmoat/releases"
offer_init=1
offer_path=1

for arg in "$@"; do
    case "$arg" in
        --no-init) offer_init=0 ;;
        --no-modify-path) offer_path=0 ;;
        -h | --help)
            echo "usage: install.sh [--no-init] [--no-modify-path]"
            echo "  --no-init          do not offer to run openmoat init"
            echo "  --no-modify-path   do not offer to change shell startup files"
            echo "  OPENMOAT_VERSION=0.30.0 installs that release instead of the latest"
            exit 0
            ;;
        *)
            echo "openmoat install: unknown option $arg (try --help)" >&2
            exit 64
            ;;
    esac
done

say() { printf '%s\n' "$*"; }
fail() {
    printf 'openmoat install: %s\n' "$*" >&2
    exit 1
}

case "$(uname -s)" in
    Darwin | Linux) ;;
    *) fail "this script is for macOS and Linux; on Windows use scripts/install.ps1 (docs/INSTALL.md)" ;;
esac

if [ -n "${OPENMOAT_VERSION:-}" ]; then
    case "$OPENMOAT_VERSION" in
        *[!0-9A-Za-z.-]* | "") fail "OPENMOAT_VERSION must look like 0.30.0" ;;
    esac
    url="$repo/download/v${OPENMOAT_VERSION#v}/openmoat-installer.sh"
else
    url="$repo/latest/download/openmoat-installer.sh"
fi

# A person can answer only through the terminal: under `curl | sh` the script's
# own stdin is the download, so questions are read from /dev/tty. In CI, a
# container without a terminal or an agent's tool call, /dev/tty cannot be
# opened and nothing is asked.
if (: </dev/tty) 2>/dev/null; then
    person=1
else
    person=0
fi

# ask QUESTION DEFAULT(y|n): 0 for yes, 1 for no.
ask() {
    if [ "$2" = y ]; then hint='[Y/n]'; else hint='[y/N]'; fi
    printf '%s %s ' "$1" "$hint" >/dev/tty
    answer=
    IFS= read -r answer </dev/tty || answer=
    case "$answer" in
        [Yy] | [Yy][Ee][Ss]) return 0 ;;
        "") [ "$2" = y ] ;;
        *) return 1 ;;
    esac
}

# Where the release installer puts the binaries: $OPENMOAT_INSTALL_DIR/bin when
# set, else $CARGO_HOME/bin, else ~/.cargo/bin.
if [ -n "${OPENMOAT_INSTALL_DIR:-}" ]; then
    dir="$OPENMOAT_INSTALL_DIR/bin"
else
    dir="${CARGO_HOME:-$HOME/.cargo}/bin"
fi
bin="$dir/openmoat"
case ":$PATH:" in
    *":$dir:"*) on_path=1 ;;
    *) on_path=0 ;;
esac

# The release installer adds ~/.cargo/bin to PATH by editing shell startup
# files unless INSTALLER_NO_MODIFY_PATH=1. Only a person's yes lets it.
no_modify_path=1
if [ "$on_path" = 0 ] && [ "$offer_path" = 1 ] && [ "$person" = 1 ]; then
    say "OpenMoat installs into $dir, which is not on your PATH."
    if ask "Add it to PATH in your shell startup files (~/.profile, ~/.bashrc, ~/.zshrc and the like)?" y; then
        no_modify_path=0
    fi
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/openmoat-install.XXXXXX") || fail "cannot make a temporary folder"
trap 'rm -rf "$tmp"' EXIT
trap 'exit 130' INT TERM
installer="$tmp/openmoat-installer.sh"

say "Downloading $url"
if command -v curl >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -fsSL -o "$installer" "$url" || fail "download failed: $url"
elif command -v wget >/dev/null 2>&1; then
    wget --https-only -q -O "$installer" "$url" || fail "download failed: $url"
else
    fail "needs curl or wget"
fi

# The release installer verifies the archive's SHA-256 before it installs.
INSTALLER_NO_MODIFY_PATH=$no_modify_path sh "$installer" </dev/null ||
    fail "the release installer stopped; nothing else was changed"

[ -x "$bin" ] || fail "expected $bin after the install, but it is not there"
say ""
say "Installed: $("$bin" --version 2>/dev/null || echo "$bin")"

# Two installs (Homebrew and this one, say) leave the hooks on whichever binary
# `openmoat init` ran from last; say which one a new shell would start.
found=$(command -v openmoat 2>/dev/null || true)
if [ -n "$found" ] && [ "$found" != "$bin" ]; then
    say "Note: $found comes first on your PATH. Keep one install (docs/INSTALL.md \"Upgrading\")."
fi

if [ "$on_path" = 0 ] && [ "$no_modify_path" = 1 ]; then
    say ""
    say "$dir is not on your PATH. To add it for this shell:"
    say "    export PATH=\"$dir:\$PATH\""
elif [ "$on_path" = 0 ]; then
    say ""
    say "A new shell finds \`openmoat\` on its PATH; until you open one, use $bin."
fi

if [ "$offer_init" = 1 ] && [ "$person" = 1 ]; then
    say ""
    say "Next, \`openmoat init\` writes the default policy to ~/.moat, then asks before it"
    say "protects each agent it finds. It backs up every file first; \`openmoat uninstall\` undoes it."
    if ask "Run openmoat init now?" y; then
        say ""
        rm -rf "$tmp"
        exec "$bin" init </dev/tty
    fi
fi

say ""
say "Next: run this in your own terminal (not from inside an agent):"
if [ "$on_path" = 1 ] && [ "$found" = "$bin" ]; then
    say "    openmoat init"
else
    say "    $bin init"
fi
