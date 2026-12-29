#!/usr/bin/env bash
# The administrator's policy layer (ADR-177) with real root, the real paths and a second
# account: what the end-to-end tests cannot show, since there the test's own account
# stands in for root under a folder of its own.
#
# CI only: it writes the policy of every account of the machine it runs on. It refuses to
# start unless CI is set and no layer is there, and takes away what it made on every way
# out. Never run it on a machine you use.
set -euo pipefail

fail() {
  echo "managed-layer-root: $*" >&2
  exit 1
}

[ -n "${CI:-}" ] || fail "runs in CI only (CI is not set)"
[ "$(id -u)" -ne 0 ] || fail "run it as an account that is not root; it calls sudo itself"
case "$(uname -s)" in
  Darwin)
    folder="/Library/Application Support/OpenMoat Managed"
    programs="/Library/OpenMoatCI"
    ;;
  Linux)
    folder="/etc/openmoat-managed"
    programs="/var/lib/openmoat-ci"
    ;;
  *) fail "no layer on this system" ;;
esac
file="$folder/policy.json"
for path in "$folder" "$folder.moved" "$programs"; do
  if [ -e "$path" ] || [ -L "$path" ]; then
    fail "$path is there already; nothing was changed"
  fi
done
sudo -n true || fail "sudo asks for a password here"

root_dir=$(cd "$(dirname "$0")/../.." && pwd)
# In /tmp, not TMPDIR: on macOS only its owner can enter that one.
scratch=$(mktemp -d /tmp/openmoat-managed.XXXXXX)
cleanup() {
  local code=$?
  trap - EXIT
  # Only what this script makes, each by its name; none was there when it started.
  sudo -n rm -rf -- "$folder" "$folder.moved" "$programs" "$scratch" || code=1
  exit "$code"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

step() { echo "== $*"; }

# The build people run: without debug assertions there is no stand-in for root or for a
# person in it. Only this crate is built again; `cargo test` made the rest.
step "build"
(cd "$root_dir" && cargo build --locked -p openmoat --all-features --bin openmoat \
  --config 'profile.dev.package.openmoat.debug-assertions=false')
built="${CARGO_TARGET_DIR:-$root_dir/target}/debug/openmoat"
if grep -q MOAT_TEST_SYSTEM_ROOT "$built"; then fail "this build has the tests' stand-ins"; fi
openmoat="$programs/openmoat"
sudo -n mkdir -m 0755 "$programs"
sudo -n install -m 0755 "$built" "$openmoat"

# The agent the guard answers here; `guard` below writes its hook input.
host="claude-code"
me=$(id -un)
other=nobody
chmod 0755 "$scratch"
for account in "$me" "$other"; do
  mkdir -p "$scratch/$account/project"
done
sudo -n chown -R "$other" "$scratch/$other"

# Run a command as an account, with an environment of its own.
as() {
  local account=$1
  shift
  (cd "$scratch/$account/project" 2>/dev/null || cd /
    sudo -n -u "$account" env -i HOME="$scratch/$account" PATH=/usr/bin:/bin "$@")
}
as_root() { sudo -n env -i HOME="$scratch/$me" PATH=/usr/bin:/bin "$@"; }

# refused <words> <command...>: it fails, and says why with these words.
refused() {
  local words=$1 said
  shift
  if said=$("$@" 2>&1); then fail "went through: $* ($said)"; fi
  case "$said" in
    *"$words"*) ;;
    *) fail "expected \"$words\" from: $* (said: $said)" ;;
  esac
}
# passes <words> <command...>: it succeeds, and says these words.
passes() {
  local words=$1 said
  shift
  said=$("$@" 2>&1) || fail "failed: $* ($said)"
  case "$said" in
    *"$words"*) ;;
    *) fail "expected \"$words\" from: $* (said: $said)" ;;
  esac
}
# cannot <account> <shell command>: the system stops that account.
cannot() {
  if as "$1" /bin/sh -c "$2" >/dev/null 2>&1; then fail "$1 could: $2"; fi
}

guard() {
  local payload
  payload=$(printf '{"session_id":"s","cwd":"%s","hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"%s"},"tool_use_id":"t"}' \
    "$scratch/$1/project" "$2")
  printf '%s' "$payload" | as "$1" "$openmoat" guard --host "$host" 2>&1 || true
}
# denied <account> <command> <rule>
denied() {
  local said
  said=$(guard "$1" "$2")
  case "$said" in
    *'"permissionDecision":"deny"'*"$3"*) ;;
    *) fail "$1's \`$2\` was not denied by $3: $said" ;;
  esac
}
allowed() {
  local said
  said=$(guard "$1" "$2")
  case "$said" in
    *'"permissionDecision":"allow"'*) ;;
    *) fail "$1's \`$2\` was not allowed: $said" ;;
  esac
}
in_force() {
  local account
  for account in "$me" "$other"; do
    denied "$account" "make deploy" "managed:ci:policy:no-deploy"
    allowed "$account" "ls"
  done
}

mode() {
  if [ "$(uname -s)" = Darwin ]; then stat -f '%u %Lp' "$1"; else stat -c '%u %a' "$1"; fi
}
sum_of() { openssl dgst -sha256 "$1" | sed 's/.* //'; }

# bundle <folder> <serial> <key>
bundle() {
  mkdir -p "$1"
  printf 'version: 1\ndeny:\n  - id: no-deploy\n    shell: ["make deploy*"]\n' >"$1/policy.yaml"
  printf 'format: openmoat-team-bundle-v1\nname: ci\nserial: %s\npolicy: { path: policy.yaml, sha256: %s }\n' \
    "$2" "$(sum_of "$1/policy.yaml")" >"$1/openmoat-team.yaml"
  ssh-keygen -q -Y sign -f "$3" -n openmoat-team-bundle "$1/openmoat-team.yaml"
}
for name in team stranger; do ssh-keygen -q -t ed25519 -N "" -C "" -f "$scratch/$name"; done
signer="ci@openmoat.test $(cut -d' ' -f1,2 "$scratch/team.pub")"
stranger="ci@openmoat.test $(cut -d' ' -f1,2 "$scratch/stranger.pub")"
bundle "$scratch/v3" 3 "$scratch/team"
bundle "$scratch/v4" 4 "$scratch/stranger"

install_layer() { as_root "$openmoat" managed install "$scratch/v3" --signer "$signer"; }
check() { as_root "$openmoat" managed status --check --signer "$signer" --serial "${1:-3}"; }

step "where the layer goes"
ls -ld / "$(dirname "$folder")" "$programs" /usr/bin/ssh-keygen
for account in "$me" "$other"; do as "$account" "$openmoat" init --hosts "$host" >/dev/null; done
allowed "$me" "ls"
refused "missing" check

step "needs_administrator, variable_does_not_move_the_path"
mkdir "$scratch/elsewhere"
for account in "$me" "$other"; do
  for variable in A=b MOAT_TEST_SYSTEM_ROOT="$scratch/elsewhere" MOAT_ASSUME_TTY=1; do
    refused "only this computer's administrator" as "$account" "$variable" \
      "$openmoat" managed install "$scratch/v3" --signer "$signer"
  done
done
[ ! -e "$folder" ] || fail "a refused install made $folder"

step "writable_program_refused"
mkdir "$scratch/bin"
cp "$built" "$scratch/bin/openmoat"
refused "not safe to run as administrator" as_root "$scratch/bin/openmoat" \
  managed install "$scratch/v3" --signer "$signer"
sudo -n mkdir "$programs/open"
sudo -n install -m 0755 "$built" "$programs/open/openmoat"
sudo -n chmod 0775 "$programs/open"
refused "mode 775" as_root "$programs/open/openmoat" \
  managed install "$scratch/v3" --signer "$signer"
[ ! -e "$folder" ] || fail "a refused install made $folder"

step "umask_077_still_readable, with a planted ssh-keygen and temporary folder"
mkdir "$scratch/planted"
printf '#!/bin/sh\ntouch "%s"\n' "$scratch/planted-ran" >"$scratch/planted/ssh-keygen"
chmod 0755 "$scratch/planted/ssh-keygen"
# shellcheck disable=SC2016 # the inner shell expands them
passes "is installed" sudo -n env -i HOME="$scratch/$me" PATH="$scratch/planted:/usr/bin:/bin" \
  TMPDIR="$scratch/elsewhere" MOAT_TEST_SYSTEM_ROOT="$scratch/elsewhere" \
  /bin/sh -c 'umask 077; exec "$@"' sh \
  "$openmoat" managed install "$scratch/v3" --signer "$signer"
[ "$(mode "$folder")" = "0 755" ] || fail "$folder is $(mode "$folder")"
[ "$(mode "$file")" = "0 644" ] || fail "$file is $(mode "$file")"
[ "$(mode "$folder/.lock")" = "0 600" ] || fail "the lock file is $(mode "$folder/.lock")"
[ ! -e "$scratch/planted-ran" ] || fail "root ran a program from its PATH"
[ -z "$(ls -A "$scratch/elsewhere")" ] || fail "root wrote where a variable said"
in_force
passes "the check passes" check
passes "verifies" as "$other" "$openmoat" managed status
[ "$(ls -A "$folder" | sort | tr '\n' ' ')" = ".lock policy.json " ] ||
  fail "something was left in $folder"
passes "in force already" install_layer
# As a person types it: `sudo` waits above it with this program's name on its command line.
passes "in force already" sudo "$openmoat" managed install "$scratch/v3" --signer "$signer"

step "user_cannot_change"
before=$(sum_of "$file")
for account in "$me" "$other"; do
  for attempt in "echo x > '$file'" "echo x >> '$file'" "rm -f '$file' && [ ! -e '$file' ]" \
    "chmod 0666 '$file'" "touch '$folder/x'" "mv '$folder' '$folder.moved'" \
    "mv '$file' '$scratch/$account/x'" "cat '$folder/.lock'"; do
    cannot "$account" "$attempt"
  done
  refused "only this computer's administrator" as "$account" "$openmoat" managed remove
done
[ "$(sum_of "$file")" = "$before" ] || fail "an account changed the layer"
in_force

step "a file that is not root's alone denies, and is repaired"
sudo -n chown "$me" "$file"
denied "$me" "ls" "kernel-integrity"
denied "$other" "ls" "kernel-integrity"
refused "belongs to uid" check
passes "put back" install_layer
sudo -n chmod 000 "$file"
denied "$other" "ls" "kernel-integrity"
refused "not every account can read it" check
passes "put back" install_layer
in_force

if [ "$(uname -s)" = Darwin ]; then
  step "acl_grant_denies"
  sudo -n chmod +a "user:$other allow write,append" "$file"
  denied "$other" "ls" "kernel-integrity"
  # The other account's guard asks for its own rights only (a documented limit); the
  # administrator's check reads the whole list.
  allowed "$me" "ls"
  refused "writable" check
  passes "put back" install_layer
  in_force
  sudo -n chmod +a "user:$other allow add_file,delete_child" "$folder"
  denied "$other" "ls" "kernel-integrity"
  refused "writable" check
  passes "put back" install_layer
  in_force
  passes "the check passes" check
fi

step "check_reports_removed_edited_resigned"
refused "below 4" check 4
sudo -n rm "$file"
refused "missing" check
passes "is installed" install_layer
sudo -n sed -i.bak 's/serial: 3/serial: 9/' "$file"
sudo -n rm "$file.bak"
sudo -n chmod 0644 "$file"
refused "did not sign it" check
passes "is installed" install_layer
refused "another key" as_root "$openmoat" managed install "$scratch/v4" --signer "$stranger"
passes "replaces serial 3" as_root "$openmoat" managed install "$scratch/v4" \
  --signer "$stranger" --replace-signer
refused "did not sign it" check

step "remove"
passes "is removed" as_root "$openmoat" managed remove
allowed "$me" "ls"
case "$(guard "$me" "make deploy")" in
  *managed:ci*) fail "the removed layer still decides" ;;
esac
echo "ok"
