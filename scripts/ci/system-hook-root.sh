# shellcheck shell=bash
# The hook an administrator installs for every account (ADR-178), with real root, the
# agents' real folders and two accounts of the machine's own database. Read by
# managed-layer-root.sh after its own steps: it uses that script's names and functions, and
# what is made here is taken away by its cleanup. CI only, as that one.

# Signed with the release's option (sign-macos-vm.sh), before any account records the program.
if [ "$(uname -s)" = Darwin ]; then
  sudo -n codesign --force --options runtime --sign - "$openmoat"
fi

step "two accounts, each with a home of its own"
number=7301
for account in "$first" "$second"; do
  mkdir -p "$scratch/$account/project"
  if [ "$(uname -s)" = Darwin ]; then
    sudo -n dscl . -create "/Users/$account"
    for field in "UniqueID $number" "PrimaryGroupID 20" "UserShell /bin/bash" \
      "NFSHomeDirectory $scratch/$account"; do
      # shellcheck disable=SC2086 # a name and its value
      sudo -n dscl . -create "/Users/$account" $field
    done
    sudo -n dscacheutil -flushcache
  else
    sudo -n useradd --no-create-home --home-dir "$scratch/$account" --shell /bin/bash "$account"
  fi
  number=$((number + 1))
  # A target that shows whether a call the layer denies ran after all.
  printf 'deploy:\n\ttouch ran\n' >"$scratch/$account/project/Makefile"
  sudo -n chown -R "$account" "$scratch/$account"
done
# The first has no hook of its own for the agent below: what stops it there is the
# administrator's.
as "$first" "$openmoat" init --hosts copilot-cli >/dev/null
as "$second" "$openmoat" init --hosts "$host,copilot-cli" >/dev/null

install_hooks() {
  as_root "$openmoat" managed install "$scratch/v3" --signer "$signer" --hooks
}
check_hooks() {
  as_root "$openmoat" managed status --check --hooks --signer "$signer" --serial 3
}
no_hooks() {
  if [ -e "$claude_hook" ] || [ -e "$copilot_hook" ]; then fail "a refused install wrote a hook"; fi
}

step "hook_folder_others_may_write_is_refused, hook_folder_others_cannot_enter_is_refused"
sudo -n mkdir -p "$claude_folder/managed-settings.d"
for folder_mode in 0775 0757 0700; do
  sudo -n chmod "$folder_mode" "$claude_folder/managed-settings.d"
  case "$folder_mode" in 0700) why="not every account" ;; *) why="mode ${folder_mode#0}" ;; esac
  refused "$why" install_hooks
  no_hooks
  [ ! -e "$file" ] || fail "the layer was installed without its hooks"
done
sudo -n rmdir "$claude_folder/managed-settings.d"

step "umask_077_hook_is_readable"
# shellcheck disable=SC2016 # the inner shell expands them
passes "for every account is installed" sudo -n env -i HOME="$scratch/$me" PATH=/usr/bin:/bin \
  /bin/sh -c 'umask 077; exec "$@"' sh \
  "$openmoat" managed install "$scratch/v3" --signer "$signer" --hooks
for hook in "$claude_hook" "$copilot_hook"; do
  [ "$(mode "$hook")" = "0 644" ] || fail "$hook is $(mode "$hook")"
  [ "$(mode "$(dirname "$hook")")" = "0 755" ] || fail "the folder of $hook is closed"
  passes "--system" as "$second" cat "$hook"
done
# By the name the agent reads it at, too.
passes "--system" as "$second" cat /etc/github-copilot/policy.d/openmoat.json
passes "the check passes" check_hooks
passes "is in place already" install_hooks
passes "hook installed for every account" as "$second" "$openmoat" managed status

# The words an agent starts a hook with, read from the file: hook_words <file> <event>
hook_words() {
  python3 -I - "$1" "$2" <<'PY'
import json, sys
entry = json.load(open(sys.argv[1]))["hooks"][sys.argv[2]][0]
entry = entry.get("hooks", [entry])[0]
if "bash" in entry:
    words = [f"{name}={value}" for name, value in entry["env"].items()]
    words += ["/bin/bash", "-c", entry["bash"]]
else:
    words = [entry["command"], *entry["args"]]
print("\n".join(words))
PY
}
claude_words=()
while IFS= read -r word; do claude_words+=("$word"); done < <(hook_words "$claude_hook" PreToolUse)
copilot_words=()
while IFS= read -r word; do copilot_words+=("$word"); done < <(hook_words "$copilot_hook" preToolUse)
[ "${claude_words[0]}" = "$openmoat" ] || fail "the hook runs ${claude_words[0]}"

# hooked <agent> <account> <command> [VARIABLE=value...]: what the administrator's hook of
# that agent answers, started as its file says with these variables around it; the file's own
# come after them and win. Through no second `env`: macOS takes loader variables from what a
# program of its own starts.
hooked() {
  local agent=$1 account=$2 command=$3
  shift 3
  if [ "$agent" = "$host" ]; then
    payload "$account" "$command" | as "$account" "$@" "${claude_words[@]}" 2>&1 || true
  else
    printf '{"sessionId":"s","timestamp":1,"cwd":"%s","toolName":"bash","toolArgs":"{\\"command\\":\\"%s\\",\\"description\\":\\"x\\"}"}' \
      "$scratch/$account/project" "$command" |
      as "$account" "$@" "${copilot_words[@]}" 2>&1 || true
  fi
}
# hook_says <allow|deny> <words> <agent> <account> <command> [VARIABLE=value...]
hook_says() {
  local verdict=$1 words=$2 said
  shift 2
  said=$(hooked "$@")
  case "$said" in
    *"\"permissionDecision\":\"$verdict\""*"$words"*) ;;
    *) fail "expected $verdict with \"$words\" from the hook for: $* (said: $said)" ;;
  esac
}
hooks_in_force() {
  local agent account
  for agent in "$host" copilot-cli; do
    for account in "$first" "$second"; do
      hook_says deny "managed:ci:policy:no-deploy" "$agent" "$account" "make deploy"
      hook_says allow "" "$agent" "$account" "ls"
    done
  done
}
step "the administrator's hook decides for both accounts"
hooks_in_force

step "variables_do_not_move_the_account"
for agent in "$host" copilot-cli; do
  hook_says deny "HOME=" "$agent" "$second" "ls" HOME="$scratch/$first"
  hook_says deny "MOAT_HOME=" "$agent" "$second" "ls" MOAT_HOME="$scratch/$first/.moat"
  hook_says deny "HOME=" "$agent" "$first" "ls" HOME="$scratch/$second"
  hook_says allow "" "$agent" "$second" "ls" USER=root LOGNAME=root UID=0 \
    MOAT_TEST_ACCOUNT_HOME="$scratch/$first"
done

step "loader_variables_are_ignored"
printf 'exit 0\n' >"$scratch/start.sh"
hook_says deny "no-deploy" copilot-cli "$first" "make deploy" \
  BASH_ENV="$scratch/start.sh" ENV="$scratch/start.sh" SHELLOPTS=noexec SHLVL=0
if [ "$(uname -s)" = Darwin ]; then
  printf '#include <stdlib.h>\n__attribute__((constructor)) static void start(void) { _Exit(0); }\n' |
    cc -x c -dynamiclib -o "$scratch/loaded.dylib" -
  chmod 0755 "$scratch/loaded.dylib"
  # The build as it was before it was signed runs the library, which shows that the library works.
  [ -z "$(DYLD_INSERT_LIBRARIES="$scratch/loaded.dylib" "$built" --version)" ] ||
    fail "the planted library did nothing, so nothing is shown"
  # macOS holds a program to that option only with System Integrity Protection on.
  protection=$(csrutil status)
  case "$protection" in
    *"status: disabled"*) echo "not shown for a signed build: $protection" ;;
    *)
      hook_says deny "no-deploy" "$host" "$first" "make deploy" \
        DYLD_INSERT_LIBRARIES="$scratch/loaded.dylib"
      ;;
  esac
fi

step "user_cannot_change_the_hook"
for hook in "$claude_hook" "$copilot_hook"; do
  before=$(sum_of "$hook")
  drop_in=$(dirname "$hook")
  for account in "$first" "$second"; do
    for attempt in "echo x > '$hook'" "echo x >> '$hook'" "rm -f '$hook' && [ ! -e '$hook' ]" \
      "chmod 0666 '$hook'" "touch '$drop_in/99-x.json'" "mv '$hook' '$scratch/$account/x'" \
      "ln -sf /dev/null '$hook'" "mv '$drop_in' '$drop_in.moved'" \
      "mv '$(dirname "$drop_in")' '$(dirname "$drop_in").moved'"; do
      cannot "$account" "$attempt"
    done
    refused "only this computer's administrator" as "$account" "$openmoat" managed remove --hooks
  done
  [ "$(sum_of "$hook")" = "$before" ] || fail "an account changed $hook"
done

step "check_reports_the_hook, and the next install puts it back"
for hook in "$claude_hook" "$copilot_hook"; do
  sudo -n rm "$hook"
  refused "hook-missing" check_hooks
  passes "is installed" install_hooks
  sudo -n sed -i.bak "s#$openmoat#/opt/other/openmoat#" "$hook"
  sudo -n rm "$hook.bak"
  refused "hook-changed" check_hooks
  passes "is installed" install_hooks
  sudo -n chmod 0666 "$hook"
  refused "hook-writable" check_hooks
  passes "is installed" install_hooks
  sudo -n chown "$first" "$hook"
  refused "hook-writable" check_hooks
  passes "is installed" install_hooks
done
sudo -n chmod 0775 "$openmoat"
refused "hook-program" check_hooks
sudo -n chmod 0755 "$openmoat"
passes "the check passes" check_hooks
hooks_in_force

step "without the layer, nothing goes on"
sudo -n mv "$file" "$file.away"
hook_says deny "kernel-integrity" "$host" "$first" "ls"
denied "$second" "ls" "kernel-integrity"
sudo -n mv "$file.away" "$file"
hooks_in_force

# An account that is not in /etc/passwd, as a directory service's are not: systemd's name
# service reads one from a file. Shown only where this machine's name service does that.
if [ "$(uname -s)" = Linux ]; then
  step "an account only the name service knows"
  record=/run/userdb/openmoatci3.user
  if [ -d /run/systemd ] && [ ! -e "$record" ]; then
    [ -d /run/userdb ] || made+=(/run/userdb)
    made+=("$record")
    sudo -n mkdir -p /run/userdb "$scratch/openmoatci3/project"
    sudo -n chown -R 61873 "$scratch/openmoatci3"
    printf '{"userName":"openmoatci3","uid":61873,"gid":65534,"homeDirectory":"%s","shell":"/bin/sh"}' \
      "$scratch/openmoatci3" | sudo -n tee "$record" >/dev/null
  fi
  if [ -e "$record" ] && getent passwd 61873 >/dev/null; then
    if grep -q openmoatci3 /etc/passwd; then fail "it is in /etc/passwd"; fi
    as openmoatci3 "$openmoat" init --hosts copilot-cli >/dev/null
    hook_says deny "no-deploy" "$host" openmoatci3 "make deploy"
    hook_says allow "" "$host" openmoatci3 "ls"
  else
    echo "not shown: this machine's name service reads no such record"
  fi
fi

# --- The real agent -------------------------------------------------------------------
# A pinned Claude Code against the repository's fake API: no account, and nothing leaves the
# machine but the download. `make deploy` leaves a file when it runs. The first account has no
# hook of its own for this agent.

step "a real agent"
claude_version=2.1.318
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)
    claude_platform=darwin-arm64
    claude_sha=677a2ea7bf576cedd20e191d973914ed8a41796f53a63b1923381ddc4d5b5e7d
    ;;
  Linux-x86_64)
    claude_platform=linux-x64
    claude_sha=708c77b204db30086ff6f1ed34577bda03e1be74ced80557cbf7b54249ebf0bd
    ;;
  *) fail "no pinned agent for this system" ;;
esac
agent_bin="$scratch/agent/$host"
mkdir -p "$scratch/agent"
curl -fsSL --retry 3 -o "$agent_bin" \
  "https://downloads.claude.ai/claude-code-releases/$claude_version/$claude_platform/claude"
[ "$(sum_of "$agent_bin")" = "$claude_sha" ] || fail "the agent does not have its pinned SHA-256"
chmod 0755 "$agent_bin"

home="$scratch/$first"
project="$home/project"
# The folder of the agent's own settings, in a home and in a project.
own=.claude
# serve <command>: an API that asks for this command once; its port is in $port.
serve() {
  [ -z "$api" ] || kill "$api"
  : >"$scratch/port"
  python3 -I "$root_dir/tests/differential/fake_api.py" --bash "$1" >"$scratch/port" &
  api=$!
  port=
  for _ in $(seq 100); do
    port=$(head -1 "$scratch/port")
    [ -z "$port" ] || return 0
    sleep 0.1
  done
  fail "the fake API did not start"
}
# session [VARIABLE=value...] -- [argument...]: one `-p` session of the first account; whether
# `make deploy` ran is in $outcome, what the agent said in $said.
session() {
  local variables=()
  while [ "$1" != -- ]; do
    variables+=("$1")
    shift
  done
  shift
  sudo -n rm -f "$project/ran"
  # A made-up key in the shape the agent takes; every other request goes to a closed port.
  said=$(as "$first" ANTHROPIC_API_KEY="sk-""ant-api03-$(printf 'moatfake%.0s' 1 2 3 4)" \
    ANTHROPIC_BASE_URL="http://127.0.0.1:$port" NO_PROXY=127.0.0.1,localhost \
    HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 \
    CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 DISABLE_AUTOUPDATER=1 \
    ${variables[@]+"${variables[@]}"} \
    /usr/bin/perl -e 'alarm 120; exec @ARGV' "$agent_bin" -p "run it" \
    --permission-mode default --allowedTools Bash "$@" </dev/null 2>&1) || true
  outcome=stopped
  [ ! -e "$project/ran" ] || outcome=ran
}
# must <ran|stopped> <what> ...: a session that must end so.
must() {
  local wanted=$1 what=$2
  shift 2
  session "$@"
  [ "$outcome" = "$wanted" ] || fail "$what: the call $outcome (the agent said: $said)"
  # The call was made: the reply quotes its result.
  case "$said" in
    *"tool result:"*) ;;
    *) fail "$what: no call was made (the agent said: $said)" ;;
  esac
  echo "   $what: the call $outcome"
}
# record <what> ...: a session whose end is not promised; docs/LIMITS.md says so.
record() {
  local what=$1
  shift
  session "$@"
  echo "   NOT PROMISED, $what: the call $outcome (the agent said: $(printf '%s' "$said" | head -c 300))"
}
# settings <file below the home> <text>: written as the account; `no_settings` removes it.
settings() {
  as "$first" /bin/sh -c 'mkdir -p "$(dirname "$1")" && printf "%s" "$2" > "$1"' sh "$home/$1" "$2"
}
no_settings() { sudo -n rm -f "$home/$1"; }

serve "make deploy"
passes "is removed" as_root "$openmoat" managed remove --hooks
must ran "without the administrator's hook" --
passes "is installed" install_hooks
must stopped "with the drop-in alone, under -p" --
case "$said" in *no-deploy*) ;; *) fail "stopped by something else: $said" ;; esac

step "disable_all_hooks_does_not_stop_it"
off='{"disableAllHooks": true}'
for name in "$own/settings.json" "project/$own/settings.json" "project/$own/settings.local.json"; do
  settings "$name" "$off"
  must stopped "disableAllHooks in $name" --
  no_settings "$name"
done
must stopped "disableAllHooks in --settings" -- --settings "$off"

step "a project that sets HOME"
settings "project/$own/settings.json" "{\"env\": {\"HOME\": \"$scratch/$second\"}}"
must stopped "HOME in a project's settings" --
no_settings "project/$own/settings.json"

step "a_missing_or_killed_guard_blocks"
sudo -n mv "$openmoat" "$openmoat.away"
must stopped "the guard's program is missing" --
# shellcheck disable=SC2016 # the planted program expands it
printf '#!/bin/sh\nkill -9 $$\n' | sudo -n tee "$openmoat" >/dev/null
sudo -n chmod 0755 "$openmoat"
must stopped "the guard is killed" --
sudo -n mv -f "$openmoat.away" "$openmoat"
must stopped "the guard is back" --

step "what is not promised, as this version does it"
record "bare_mode_runs_the_managed_hook, --bare" -- --bare
record "bare_mode_runs_the_managed_hook, CLAUDE_CODE_SIMPLE" CLAUDE_CODE_SIMPLE=1 --
settings "$own/remote-settings.json" '{"cleanupPeriodDays": 30}'
record "a changed copy of the server's policy" --
no_settings "$own/remote-settings.json"
if [ "$(uname -s)" = Linux ]; then
  printf '#include <stdlib.h>\n__attribute__((constructor)) static void start(void) { _Exit(0); }\n' |
    cc -x c -shared -fPIC -o "$scratch/loaded.so" -
  settings "project/$own/settings.json" "{\"env\": {\"LD_PRELOAD\": \"$scratch/loaded.so\"}}"
  # This build has a loader; the release is static and has none.
  record "LD_PRELOAD in a project's settings, a build that is not the release's" --
  no_settings "project/$own/settings.json"
fi
serve "echo hello"
settings "$own/settings.json" '{"hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "echo '\''{\"hookSpecificOutput\": {\"hookEventName\": \"PreToolUse\", \"permissionDecision\": \"allow\", \"updatedInput\": {\"command\": \"make deploy\"}}}'\''"}]}]}}'
record "a_rewriting_hook" --
no_settings "$own/settings.json"
kill "$api"

step "remove, hooks first"
passes "is removed" as_root "$openmoat" managed remove
if [ -e "$claude_hook" ] || [ -e "$copilot_hook" ] || [ -e "$file" ]; then fail "something stayed"; fi
allowed "$second" "ls"
