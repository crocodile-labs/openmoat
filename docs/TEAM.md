# Team mode

A team can give every machine the same OpenMoat rules and settings, and see what each
machine has, without a server of any kind. Three pieces do it, all local:

- a **team bundle**: a folder with the team's rules and required settings, signed with
  the team's SSH key, kept in a repository or at a path your MDM tool manages;
- **`openmoat team join`**, which a person runs once to install the bundle as a managed
  layer over their own policy, and `openmoat team update` for newer bundles;
- **`openmoat inventory`**, one machine's state as JSON or OCSF, with `--check` to exit 1
  when the machine differs from what the bundle requires, and `--deliver` to send it to
  the collector you already deliver the audit log to.

Nothing leaves the machine unless you configure a sink for it. The design is
[ADR-119](adr/ADR-119-team-mode-without-a-service.md).

This mode is complete without any service and stays that way. An optional service run
by Crocodile Labs may later receive the same delivery and inventory output from the
machines a person enrols in it, as one more sink you accept with `openmoat doctor
--accept`; it can make a machine's rules stricter, never looser, and never decides a
call ([ADR-148](adr/ADR-148-optional-control-plane.md)). Every message it would
exchange with a machine is defined in this repository, metadata only by default, so any
compatible server works too ([ADR-152](adr/ADR-152-cloud-protocol-v1.md)). Both are
planned, not built.

## Try it in two minutes

Play both roles on one machine, with a throwaway key and folder. Run it in your own
terminal: agents are denied `openmoat team`. The last step removes everything.

```bash
# The team: a key, a bundle with one rule, its manifest, its signature
ssh-keygen -t ed25519 -N "" -f ~/demo-team-key -C demo@team
mkdir -p ~/demo-bundle && cd ~/demo-bundle
cat > policy.yaml <<'EOF'
version: 1
deny:
  - id: no-publish
    title: publishing a package
    shell: ["npm publish", "cargo publish"]
EOF
sum=$(shasum -a 256 policy.yaml 2>/dev/null || sha256sum policy.yaml)
cat > openmoat-team.yaml <<EOF
format: openmoat-team-bundle-v1
name: demo
serial: 1
policy:
  path: policy.yaml
  sha256: ${sum%% *}
EOF
ssh-keygen -Y sign -f ~/demo-team-key -n openmoat-team-bundle openmoat-team.yaml

# A person joins it, with the team's public key as one allowed-signers line
openmoat team join ~/demo-bundle --signer "demo@team $(cut -d' ' -f1,2 ~/demo-team-key.pub)"
openmoat policy check "npm publish"         # deny [team:demo:policy:no-publish]
openmoat inventory --check ~/demo-bundle; echo "exit $?"   # 0: this machine has what the bundle requires

# Undo
openmoat team leave
rm -rf ~/demo-bundle ~/demo-team-key ~/demo-team-key.pub
```

For a real team, the bundle lives in a repository the team owns, and everyone joins it
with the key line the team publishes ([Join, update, leave](#join-update-leave)).

## The layer only narrows

The bundle's rules can deny and hold for review; they cannot allow. Your own policy can
make them stricter and never wider:

| The bundle says | Your policy says | What happens |
|---|---|---|
| deny `npm publish` | allow `npm publish` | denied: a deny wins over every allow |
| review `terraform apply` | allow `terraform apply`, or `openmoat allow` for it | held for review: the team's review rules are tried before your allow rules |
| `sandbox.strict: true` | nothing, or `strict: false` | strict: the stricter of the two |
| `hooks.foreign: hold` | `warn` | hold |
| `mcp.allow_sampling: false` | `true` | off |
| nothing about `curl` | allow `curl https://example.com` | your rule decides: the team said nothing |

A rule file with an allow rule, or a setting given its weaker value (`sandbox.strict:
false`), does not parse: it would read as a requirement and require nothing. A team that
wants to allow something ships a [policy pack](POLICY.md#11-signed-policy-packs), which
each person installs, or asks people to add it to their own policy.

Team rules show up in decisions and the audit log as `team:<team>:<file>:<id>`
(`team:acme:policy:no-publish`).

## A bundle in a repository

```text
acme-openmoat/                  # a repository the team owns, cloned on each machine
├── openmoat-team.yaml          # the manifest
├── openmoat-team.yaml.sig      # its signature
├── policy.yaml                 # the team's main rule file
└── packs/
    └── cloud.yaml              # more rule files of the same shape
```

The manifest names every file with its SHA-256, so the one signature covers them all:

```yaml
format: openmoat-team-bundle-v1
name: acme                     # lowercase letters, digits, - and _
serial: 3                      # raise it with every bundle you publish
policy:
  path: policy.yaml
  sha256: 9f2c…                # sha256sum policy.yaml
packs:
  - name: cloud
    path: packs/cloud.yaml
    sha256: 41ab…
settings:                      # each only its stricter value
  sandbox.strict: true
  sandbox.package_min_release_age_days: 7
  hooks.foreign: hold
  unattended: review
  mcp.trust_first_sight: false
  mcp.allow_sampling: false
require_hooks: [claude-code, codex]   # checked by `openmoat inventory --check`
```

A rule file has a repository policy's shape without `allow`
([POLICY.md](POLICY.md#10-repository-policy)): `version`, `deny`, `review`, `require`
(the least protection level an agent must have, §9.2) and `requests:` deny lists:

```yaml
version: 1
deny:
  - id: no-publish
    title: publishing a package
    shell: ["npm publish", "cargo publish", "twine upload"]
review:
  - id: infra-apply
    shell: ["terraform apply", "kubectl apply", "kubectl delete"]
require:
  protection: hook-only          # every agent: an agent without the hook is denied every call
```

To keep an agent inside `openmoat run`, ask for the level `openmoat-run` and the full
boundary together. Update OpenMoat on every machine before you publish it: an older release
does not know the level and refuses the bundle, so the one before stays in force
([POLICY.md §9.2](POLICY.md#92-required-protection-level-require)).

```yaml
require:
  run: full-boundary
  agents:
    gemini-cli: openmoat-run     # its calls are denied outside `openmoat run`
```

Whoever maintains the bundle signs the manifest in the team namespace:

```bash
sha256sum policy.yaml packs/cloud.yaml        # put the digests in openmoat-team.yaml
ssh-keygen -Y sign -f ~/.ssh/acme_ed25519 -n openmoat-team-bundle openmoat-team.yaml
git add -A && git commit -m "openmoat bundle 3" && git push
```

and publishes the public key as an allowed-signers line, for example in the
repository's README:

```text
security@acme.example ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA…
```

## Join, update, leave

Each person, once, from their own terminal:

```bash
git clone https://git.acme.example/acme-openmoat ~/src/acme-openmoat
openmoat team join ~/src/acme-openmoat \
  --signer "security@acme.example ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA…"
```

`team join` trusts that key for team bundles only (namespace `openmoat-team-bundle`;
it signs no pack or repository policy here), verifies the signature and every file,
shows what the bundle changes, installs a copy of the exact bytes that verified under
`~/.moat/team/` and re-pins the lock. It takes a folder, so clone a repository first; a
bundle on a web server or in OpenMoat Cloud is [fetched with `--from`](#fetch-a-bundle-over-https).

When the team publishes a newer bundle:

```bash
git -C ~/src/acme-openmoat pull
openmoat team update            # reads the folder `team join` used; or give another
```

`team update` verifies the bundle against the key you joined with, refuses another
team's bundle and a serial that is not above the installed one (so an old bundle
cannot be put back to undo a newer rule), and shows what changes. A bundle that only
adds rules or raises settings installs at once; one that removes a rule or drops a
setting widens your policy, and waits for your `y`, and for a code from your
authenticator app when the [possession gate](adr/ADR-117-loosening-possession-gate.md) is on.

`openmoat team leave` shows what leaving widens, asks (with the gate, for a code too), and
removes the layer.

All three must be run by you from a terminal, refuse while the lock shows drift, and
are denied to agents. The installed files are pinned by the lock, so a change to them
is drift: every call is denied until you look (`openmoat doctor`).

## Fetch a bundle over HTTPS

`--from` takes the address of the bundle's descriptor instead of a folder. On a machine
enrolled in OpenMoat Cloud ([ADR-155](adr/ADR-155-team-bundles-from-cloud.md)):

```bash
openmoat team join --from https://api.openmoat.dev/v1/team-bundle/descriptor.json \
  --signer "security@acme.example ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA…"
openmoat team update --from https://api.openmoat.dev/v1/team-bundle/descriptor.json
```

What is fetched goes through the same checks as a folder. **The team's key never comes from
the server:** get it from your team another way. A server that is taken over can keep a new
bundle from you; it cannot sign one, or put an older one back.

- Only `https://` is used and no redirect is followed. A file is at most 1 MiB, a bundle at
  most 32 rule files, and the whole download at most 3 minutes.
- The machine's Cloud token goes only to the Cloud it is enrolled with. Any other address gets
  no token.
- When a check fails, nothing is installed and the rules in force stay. If the team published
  while you were downloading, the files do not fit together: run the command again.

**On a schedule.** With `--fetch-only`, a cron job, launchd or an MDM tool can look for a newer
bundle as you. It needs no terminal and changes no rule:

```bash
openmoat team update --from https://api.openmoat.dev/v1/team-bundle/descriptor.json --fetch-only
```

A newer bundle is verified and kept in `~/.moat/team/pending/`. `openmoat inventory` shows its
serial as `policy.team.pending_serial`. `openmoat team update` in your terminal, with no
argument, verifies it again, shows what it changes and installs it.

**What Cloud is told.** When the Cloud sink in your accepted `~/.moat/delivery.yaml` lists `team`
in `share:`, these commands tell Cloud what became of a bundle that Cloud served: the machine's
id, the time, the team's name, the serial, the manifest's digest, and one of `fetched`,
`pending_acceptance`, `accepted`, `drifted` or `failed` with a reason code. Never an error's
text, a path or a rule. Without `team`, and for a bundle from anywhere else, nothing is sent.

**From your own web server.** Any folder served over HTTPS works: put `descriptor.json` beside
the bundle's files. Each path in it is relative to the descriptor's address:

```json
{
  "v": "1.0",
  "team": "acme",
  "serial": 3,
  "manifest": { "path": "openmoat-team.yaml", "sha256": "a1b2…" },
  "signature": { "path": "openmoat-team.yaml.sig", "sha256": "0f1e…" },
  "files": [{ "path": "policy.yaml", "sha256": "9f2c…" }]
}
```

It must name exactly the files the signed manifest names. A path fetched this way has only
lowercase letters, digits, `-`, `_` and `.` in its names.

## Rules for every account, installed as root

On macOS and Linux the administrator of a computer can put a bundle in force for every
account on it, with no person accepting it. It is the same signed folder, installed as root
instead of joined ([ADR-177](adr/ADR-177-administrator-managed-policy-layer.md), what it does
to a decision: [POLICY.md §13](POLICY.md#13-the-administrators-layer)):

```bash
sudo /opt/openmoat/bin/openmoat managed install /path/to/acme-openmoat \
  --signer "security@acme.example ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA…"
openmoat managed status      # any account, and agents: what is in force, and whose it is
```

An account that is not root cannot change or remove it, and nothing in a person's own setup
lifts its rules. **Read what it does not stop first:**

- **It holds an agent only while OpenMoat's hook is in place.** The hook `openmoat init`
  writes is in the developer's own files, and they can take it out. For Claude Code and GitHub
  Copilot CLI you can [install a hook they cannot take out](#a-hook-for-every-account); for
  every other agent the layer sets what the hook decides, not whether there is one.
  `openmoat inventory` reports a hook that is gone.
- **Where developers have sudo, a change is detected, not prevented.** Root can edit or
  remove the layer. The scheduled check below reports it and the next install puts it back,
  as long as the tool that runs them is not the developer's to change.

### From a device management tool

Run two commands as root on a schedule. [`scripts/managed/install-layer.sh`](../scripts/managed/install-layer.sh)
is a sample that does both and keeps the program itself in place:

```bash
/opt/openmoat/bin/openmoat managed install "$BUNDLE" --signer "$SIGNER"
/opt/openmoat/bin/openmoat managed status --check --signer "$SIGNER" --serial 7
```

The first does nothing when that bundle is in force, and repairs or puts back one that was
damaged or removed. The second exits 1, with one line (or `--format json`) for each thing it
finds:

| Finding | When |
|---|---|
| `missing` | there is no layer |
| `unusable` | it is damaged, open to others or unreadable for some account: agents' calls are denied |
| `writable` | another account can change the layer or a folder above it, by mode or by any macOS access list entry; looked at with or without a layer |
| `serial` | an older bundle than `--serial` is installed |
| `signature` | that key did not sign it: root edited it, or installed another key's |
| `program` | run as root, from a program another account can change |

What to get right:

- **Run a program only root can write**, such as one in `/opt/openmoat/bin`. Never run a
  Homebrew, cargo or per-user `openmoat` as root: whoever can write that file becomes root.
  OpenMoat refuses to install from such a place, but a program that was swapped would not
  check. The same holds for the script that calls it.
- **Update the program on every machine before you publish a bundle that uses a newer rule.**
  An older OpenMoat that cannot read the layer denies every agent call.
- **Put every rule you rely on in the bundle**, OpenMoat's default ones too. The layer holds
  what the bundle says and no more, and a developer may delete a default rule from their own
  policy.
- **The serial only rises.** To go back, publish the old rules under a new, higher serial.
- **A bundle that loosens anything is refused**, with a list of what it no longer holds. A
  deny or review rule that is gone, lists less or has a new exception counts, and so do a
  lower required level, a dropped setting and a dropped `require_hooks` agent. Rules are
  compared as text, so one that was rewritten to mean the same counts too. If you mean it, add
  `--allow-widening <serial>` with that bundle's serial. It is good for that bundle alone:
  left in the script, it lets no later one through.
- **A new signing key** needs `--replace-signer` once. Another team's bundle needs `openmoat
  managed remove` first.

`openmoat managed remove`, as root, takes the hooks of every account away, where there are any,
and then the layer. The next install then starts anew, with no serial or rules to compare with.
The empty folder and its lock file stay.

Both commands refuse to run with an agent among their parents, and the default policy denies
them to agents. A person's own bundle ([`team join`](#join-update-leave)) can be there too; both
apply. Windows has no such layer yet.

### A hook for every account

With `--hooks` the same command also puts OpenMoat's hook where Claude Code and GitHub Copilot
CLI load an administrator's hooks from ([ADR-178](adr/ADR-178-system-wide-hook.md)):

```bash
sudo /opt/openmoat/bin/openmoat managed install /path/to/acme-openmoat --signer "$SIGNER" --hooks
sudo /opt/openmoat/bin/openmoat managed status --check --hooks --signer "$SIGNER" --serial 7
```

| Agent | File |
|---|---|
| Claude Code | `managed-settings.d/50-openmoat.json` in `/Library/Application Support/ClaudeCode/` (macOS) or `/etc/claude-code/` (Linux, WSL) |
| GitHub Copilot CLI | `/etc/github-copilot/policy.d/openmoat.json` |

An account without administrator rights cannot remove, change or redirect these files, and
`disableAllHooks` in its own settings or a project's does not turn them off. **That is not the
same as "no developer can run an agent unchecked".** What still works, and what your own
settings can close:

| What a developer can do | What you can do |
|---|---|
| Use sudo to remove or edit the hook | nothing stops root; `--check --hooks` reports it and the next install puts it back |
| Run another agent, a changed copy of one, or one in a container or a cloud session | application control; the hook is in the two agents' own settings on this machine |
| Run Claude Code older than 2.1.295 and break the hook: it then runs the call | set `requiredMinimumVersion` to `2.1.295` or later in your own managed settings. A version older than 2.1.163 does not know that key |
| Stop the guard until GitHub Copilot CLI's time limit is over: it then runs the call, policy hooks included | nothing yet |
| Sign in to Claude Code with an organisation of their own whose server settings replace the file | set `forceLoginOrgUUID`, in the device profile if you use one. It does not cover every kind of credential |
| Start `claude --bare` (or set `CLAUDE_CODE_SIMPLE`) | **not promised**: its documentation says hooks are skipped and does not say whether an administrator's are; 2.1.318 ran it in our tests on macOS and Linux. It also says that `--bare` will become what `claude -p` does. Do not count on the hook there |
| Add a hook or plugin of their own that rewrites a call after OpenMoat checked it | **not known** either; `allowManagedHooksOnly` in your managed settings stops their hooks, and keeps OpenMoat's |

GitHub's documentation says that policy hooks are loaded for the whole machine and cannot be
turned off, and does not say so of `copilot -p` by name.

**Roll it out in this order.** In any other, agents are blocked until the step that is missing:

1. the program, at a path that stays the same across updates: the hook names the program that
   ran the install;
2. `openmoat init` as each account that uses one of the two agents. The hook decides with the
   account's own `~/.moat`, and an account without one is **denied every call**. There is no list
   of exceptions: services and build accounts count too. An administrator's script can run it as
   each account, as the [sample](../scripts/managed/install-layer.sh) does;
3. `managed install … --hooks`.

What to know before you do:

- **The account's home comes from the system's account database**, not from `HOME`. A call with
  a `HOME` or `MOAT_HOME` that names another directory is denied, with both named. Some build
  jobs and containers change `HOME`.
- **A file that holds anything else is refused**, before the layer or any hook is written. Keep
  your own managed settings in other files of the same folder. A hook that one person installed
  there with `openmoat init --managed` is replaced: it would deny everyone else.
- **Claude Code applies one managed source.** Server-managed settings, or a device profile, make
  it ignore the file. Set `"managedSourcesBehavior": "merge"` in the highest source you use (and
  in the device profile, for a machine that gets no server settings), from Claude Code 2.1.242,
  or copy the file's `hooks` into that source. `--check --hooks` reads the macOS profile; a
  server's settings cannot be seen from the machine, so look at `/status` in a session.
- **Without the layer the hook denies every call.** That is why both come from one command.
- **Use the release program.** macOS releases ignore variables that load other code into the
  guard while System Integrity Protection is on (`csrutil status`), and Linux releases have no
  loader. One you built yourself is not protected so.
- **One OpenMoat per machine.** An account whose own, newer copy has upgraded its audit log
  leaves the administrator's program unable to open it, and every call is denied.

`--check --hooks` adds these findings, for each agent:

| Finding | When |
|---|---|
| `hook-missing` | there is no file |
| `hook-changed` | it is not what this program installs, or not every account can read it |
| `hook-writable` | another account can change the file or a folder above it |
| `hook-program` | another account can change the program it names, or not every account can run it |
| `hook-off` | another managed file sets `disableAllHooks` |
| `hook-replaced` | a macOS device profile is applied instead of the file |

`managed install` without `--hooks` leaves the hooks as they are. **The way back:** `openmoat
managed remove --hooks`, as root, takes the hooks away and keeps the layer; agents run with each
person's own hook again. It asks nothing of any account.

Keep each account's own hook in place too. In Claude Code it gives way call by call, once the
administrator's hook has decided the call, so there is one decision and one row in the
log. Where a server's settings have replaced the file, nothing says so and it decides itself;
`openmoat doctor` then says that the administrator's hook did not answer. GitHub Copilot CLI
documents no id for a call, so both hooks decide there: the stricter answer counts, there are
two rows, and an approval from another device lets only one of them pass.

## Checking a joined team with an MDM tool

For a bundle that each person joins, an MDM tool can keep the bundle's folder up to date (a managed path such as
`/Library/Application Support/Acme/openmoat-team` or `C:\ProgramData\Acme\openmoat-team`)
and run the check on a schedule as the person:

```bash
openmoat inventory --check "/Library/Application Support/Acme/openmoat-team" --format json
echo $?      # 0: the machine has what the bundle requires; 1: it differs; 64: usage error
```

It cannot accept a joined team's bundle for the person: only `openmoat team update` from their
terminal installs it, so a newer bundle in the folder is reported as drift
("serial 4 is published, 3 is installed") until they do.

`--check` exits 1 for each of these, one line each (or `{"drift": [...]}` with
`--format`):

| Check | When |
|---|---|
| `team` | no team is joined, or the folder is another team's bundle |
| `bundle` | the folder holds a newer or another bundle than the installed one |
| `lock` | a pinned file changed: every call is denied |
| `policy` | the policy does not load: every call is denied |
| `setting` | a setting the bundle requires is not in force |
| `rule` | a rule of the bundle is not in force |
| `hook` | an agent of `require_hooks` has no current hook, or ran without it (liveness `missing` or `unchecked`) |
| `required-level` | an agent is below the level the policy requires. One whose sandboxed-start shim is in place, unchanged since `openmoat confine` or `init` wrote it, is not: started another way, its calls are denied. The check reads OpenMoat's own record of the shim, not `PATH`, so a scheduled job gets the same answer |
| `run-boundary` | the policy has `require.run: full-boundary` ([POLICY.md §9.3](POLICY.md#93-requiring-openmoat-runs-full-boundary-requirerun)) and part of it does not hold: one line for what this system lacks, for which `openmoat run` refuses to start, and one for each local MCP server left unprotected, which `openmoat run` cannot refuse |

A bundle whose signature does not verify against the joined team's key is a usage error
(64), not drift: it says nothing about what the machine should be.

## Inventory

```bash
openmoat inventory                     # JSON, format openmoat-inventory-v1
openmoat inventory --format ocsf       # OCSF 1.3.0 events
openmoat inventory --format ocsf > /var/tmp/openmoat-inventory.json   # a file for the MDM tool to collect
```

It reads files only and prints. What it holds:

| Key | What |
|---|---|
| `machine` | the `machine:` of your accepted delivery configuration (never the host name), OS and architecture |
| `agents[]` | id, name, whether its configuration directory is here, the version its program reports, hook installed, hook liveness (`reported`, `not-yet`, `missing`, `unchecked`), the hook's state (`installed`, `missing`, `stale`, `unreadable`, `unapproved`, `fails_open`, `turned_off`) and whether the agent trusts it (`trusted`, `not_trusted`, `not_applicable`, or none when OpenMoat cannot read the agent's own record), level, tier (`hook-and-os-sandbox`, `openmoat-run`, `hook-only`, `none`) and score (`openmoat run`'s for `openmoat-run`, 0 for the hook alone, none for an agent's own sandbox), whether it meets the required level |
| `agents[].files[]` | for an agent whose directory is here, each config file its spec names: `path`, `kind` (`hook_config`, `mcp_config`, `sandbox_config`, `plugin`, `consent`, `system_settings`), `scope` (`user`, `system`), `file` (the base name the spec gives it), `moved` (its directory is not the spec's default), `exists`, `parse` (`ok`, `invalid`, `unreadable`, `absent`), `mcp_servers` (for a file that defines them), `openmoat_entry` (it holds OpenMoat's hook, Hosted MCP entry, plugin, consent or, for a sandbox file, settings the lock pins), `managed_by` (`none`, `openmoat`, `administrator`), `pin` (`pinned`, `drifted`, `not_pinned`), `modified_ms` (to the minute). A file two entries name is listed once, as the first kind that names it |
| `run_tiers[]` | each tier `openmoat run` can start here and its protection score |
| `foreign_hooks` | `hooks.foreign` in force and the ledger's counts: recorded, waiting for `openmoat hooks accept`, holding calls |
| `mcp_servers[]` | host, name, file, pinned or not, the pin's digest prefix, the package release it records, protected or not |
| `mcp_proxied[]` | servers `openmoat mcp proxy` pinned the tools of: tool and held counts |
| `policy` | SHA-256 of `policy.yaml`, schema version, `source` (`team` or `local`), the team's name, serial, signer, manifest digest and, when a fetched newer bundle waits, `pending_serial`, packs, rule counts, why it does not load; `managed`, the same four facts of the administrator's layer, not sent to Cloud |
| `lock` | present, intact, pinned and drifted file counts |
| `audit` | event count, the checkpoint signing key's fingerprint, the latest checkpoint's size and whether the log still holds it |

It never holds a file's contents, a command line, an MCP server's arguments or a secret.
Paths are written with your home as `~`, and every text passes the audit log's
redaction. What an OpenMoat Cloud sink with `inventory: true` sends of it (protocol
v1.3, ADR-172, [DELIVERY.md](DELIVERY.md#the-inventory)) leaves out every path, name and
text: a config file there is only its `file`, `moved` flag and the facts above, with a
digest keyed under your organisation's key when `identities` is shared.

### OCSF

`--format ocsf` prints an array of OCSF 1.3.0 events, all in the Discovery category
(5) with activity `Collect` (2), so `type_uid` is `class_uid × 100 + 2`:

| OCSF class | One per | Mapped | OpenMoat's own facts |
|---|---|---|---|
| [Software Inventory Info](https://schema.ocsf.io/1.3.0/classes/software_info) (5020) | agent whose directory is here | `package.name` the agent id, `package.version` its version (`unknown` when it cannot be read), `product.name` its name | `unmapped.openmoat`: the agent's entry above |
| [Device Config State](https://schema.ocsf.io/1.3.0/classes/config_state) (5002) | machine | `severity_id` 1, or 4 when the lock drifted or the policy does not load | `unmapped.openmoat`: policy, lock, audit, foreign hooks, MCP servers, run tiers |

Every event has `metadata` (`version` 1.3.0, `product` OpenMoat and its version,
`log_name` `openmoat-inventory`), `time` (ms) and a
[`device`](https://schema.ocsf.io/1.3.0/objects/device): `type_id` 0 (OpenMoat does not
tell a laptop from a server), `name` the delivery configuration's `machine:` or
`unnamed`, and `os` with its [type](https://schema.ocsf.io/1.3.0/objects/os) (100
Windows, 200 Linux, 300 macOS). The classes list `cloud` and `osint` as required only
under the Cloud and OSINT profiles, which these events do not declare. [Device Inventory
Info](https://schema.ocsf.io/1.3.0/classes/inventory_info) (5001) describes the device
itself, which OpenMoat does not inventory.

### Send it to your collector

Off by default. Add `inventory: true` to a sink of `~/.moat/delivery.yaml`
([DELIVERY.md](DELIVERY.md)), accept the file (`openmoat doctor --accept`), then run
the inventory on a schedule:

```yaml
version: 1
machine: dev-laptop-17
sinks:
  - id: collector
    otlp: https://otel.acme.example/v1/logs
    headers:
      - name: Authorization
        prefix: "Bearer "
        value: { file: "~/.moat/delivery/otel-token" }
    inventory: true
```

```bash
openmoat inventory --deliver        # e.g. daily from cron, launchd or a scheduled task
```

An OTLP sink gets one logs request (scope `openmoat.inventory`, one record per OCSF
event, its body the event's JSON); a webhook sink gets one signed body with `format:
openmoat-inventory-delivery-v1` and the events. They are masked as delivered audit
events are: your policy's brokered secrets and the sink's own key and header values.
A sink without `inventory: true` gets nothing. The command exits 64 when a sink does
not take it. The guard never sends an inventory.

## Limits

- Updates of a joined team wait for a person. Neither an MDM tool nor a script can accept a
  bundle for them: `inventory --check` can only report that one waits. The administrator's
  layer is updated by whoever is root.
- The administrator's layer decides what OpenMoat's hook answers. It does not keep the hook in
  place, and it does not hold against root
  ([above](#rules-for-every-account-installed-as-root)).
- `--signer` is trusted as you give it: a wrong key trusts the wrong team. Take the line
  from a place the team controls, and read the signer and rules `team join` prints.
- One joined team per machine, beside the administrator's layer. A second team's rules go in a pack.
- A bundle cannot allow anything, and cannot set the settings it does not list.
- The inventory is what this machine reports about itself: a machine whose owner turns
  OpenMoat off reports nothing, and an absent report is the signal. An MDM tool that
  runs `inventory --check` sees exit 64 or no answer there.
- OpenMoat refuses the calls of any agent whose hook runs outside the required boundary. It
  reports, but cannot stop, an agent started without the hook. The person can leave the
  team or uninstall OpenMoat, and an agent's real program still starts by its own path.
  Blocking that needs your organisation's own controls, such as application control in your
  MDM tool. [LIMITS.md](LIMITS.md#what-a-required-level-cannot-do) has the full list.
- More in [LIMITS.md](LIMITS.md#team-mode).
