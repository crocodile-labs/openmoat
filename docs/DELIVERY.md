# Audit delivery to a SIEM

[README](../README.md) · [Docs index](README.md) · [openmoat.dev/docs](https://openmoat.dev/docs/)

> [!NOTE]
> **Read this when** you want every OpenMoat decision on this machine in your SIEM or log collector as it happens, not only when someone runs `openmoat audit export`.

**On this page:** [How it works](#how-it-works) · [Set it up](#set-it-up) · [The configuration](#the-configuration) · [What is sent](#what-is-sent) · [OpenMoat Cloud](#openmoat-cloud) · [Check it](#check-it) · [Collectors](#collectors) · [When a sink fails](#when-a-sink-fails) · [Limits](#limits)

OpenMoat can send each decision to up to four places ("sinks"): an OpenTelemetry
(OTLP/HTTP) logs endpoint, or an HTTPS webhook whose bodies it signs. Delivery never
slows or changes a decision, everything is masked before it leaves, and a sink that
cannot keep up is told exactly what it missed. The design is
[ADR-081](adr/ADR-081-live-audit-delivery.md).

## How it works

- The audit log is the queue. Each sink keeps its place in the log
  (`~/.moat/delivery/<sink>.json`); nothing is copied anywhere else on disk.
- `openmoat guard` sends nothing. After it has answered the agent it starts
  `openmoat audit deliver flush --background` in the background, if no run is going and
  a sink is due. That run sends the events after each sink's place, in batches.
- A sink that is down is tried again later, waiting longer each time (5 s doubling to
  15 min). A sink that answers with an error trying again soon cannot fix (`401`,
  `404`, …) is paused for an hour, then tried once more by itself; while it still
  refuses, it is tried once an hour. Its place in the log stays where it was, so nothing
  is lost. `openmoat audit deliver flush` tries it at once, but you never need to run it.
- `openmoat cloud enrol --pair` starts a run as soon as it has accepted the Cloud sink,
  so the first batch goes out without waiting for an agent's call.
- A sink more than `max_backlog` events behind skips the oldest. The skip is recorded in
  the audit log as its own event (rule `audit-delivery-overflow`) and sent to the sink
  with its next request. The skipped events stay in the local log.

## Set it up

1. Put the key or token the sink needs in a file inside `~/.moat/delivery/`, readable
   by you only (the agent can neither read nor change files there):

   ```bash
   mkdir -p ~/.moat/delivery
   openssl rand -hex 32 > ~/.moat/delivery/webhook.key
   chmod 600 ~/.moat/delivery/webhook.key
   ```

2. Write `~/.moat/delivery.yaml` (below).
3. Accept it from your terminal. Until you do, every agent call is denied: the file
   decides where your audit log goes, so the policy lock pins it as it pins the policy.

   ```bash
   openmoat doctor --accept
   ```

4. Check it:

   ```bash
   openmoat audit deliver test
   openmoat audit deliver status
   ```

Any later change to `delivery.yaml` stops every call again until you run
`openmoat doctor --accept`.

## The configuration

```yaml
version: 1
machine: alice-laptop      # host.name in OTLP, "machine" in webhook bodies
start: new                 # new (default): from when you accepted the file; all: the whole log
max_backlog: 100000        # how far a sink may fall behind (100 to 10000000)
batch_bytes: 524288        # the most bytes of events per request (4 KiB to 8 MiB)
sinks:
  - id: collector                              # 1-32 of a-z, 0-9, -
    otlp: https://otel.example.com:4318/v1/logs
    headers:                                   # optional
      - name: Authorization
        prefix: "Bearer "
        value: { file: ~/.moat/delivery/collector.token }
    ca_file: ~/.moat/delivery/internal-ca.pem  # optional; else the system's roots
  - id: siem
    webhook: https://siem.example.com/openmoat
    secret: { file: ~/.moat/delivery/webhook.key }   # required for a webhook
```

- `otlp:` takes `https://`, or `http://` to `localhost`, `127.0.0.1` or `[::1]` only (a
  collector on this machine). `webhook:` takes `https://` only.
- A value (`secret:`, a header's `value:`) is `{ file: <path> }` inside the state
  directory's `delivery/` (the agent can read some other files of the state directory,
  never this one) or `{ keychain: { service: …, account: … } }`. `{ env: … }` is refused: the
  background run starts from the agent's hook, in the agent host's environment.
- `ca_file:` must be inside the state directory too.
- `inventory: true` (optional, off by default) also lets `openmoat inventory --deliver` send
  this sink the machine's inventory as OCSF events ([TEAM.md](TEAM.md#send-it-to-your-collector)).
  A Cloud sink is sent a snapshot instead, by each delivery run
  ([The inventory](#the-inventory)).
- Addresses that are link-local, cloud metadata or not unicast are refused whatever the
  name; private and loopback addresses are allowed. No redirect is followed and no
  `HTTPS_PROXY` is read.

## What is sent

Each event of the audit log becomes one record: its id, time, agent (`host`), session,
call id, working directory, tool, action, verdict, rules, reasons, decision time, and
its chain hash and the previous one. Every text is masked again before sending: the
patterns the audit log uses, the values of the policy's brokered secrets with a file
source, and the sink's own key and header values, each with and without its `prefix`
(and, for `Basic`, decoded, as `user:password` and the password alone). After masking, a record over the
batch size or 256 KiB has its long texts cut to fit, each ending with `…[openmoat trimmed
N bytes]`; the whole event stays in `openmoat audit export`. The chain hash lets you match a SIEM
row with `openmoat audit export`; the chain itself is checked with `openmoat audit
verify` on an export, not in the SIEM.

The records still say which commands ran, which files were read and which hosts were
reached. Send them only where you would keep the audit log itself.

**OTLP** (`Content-Type: application/json`): one `ExportLogsServiceRequest` per batch,
resource `service.name: openmoat`, `service.version`, `host.name`; one log record per
event, severity `INFO` (allow, defer), `INFO2` (review), `WARN` (deny), body
`deny Bash [rule]`, attributes `openmoat.event.id`, `openmoat.host`, `session.id`,
`openmoat.tool`, `openmoat.verdict`, `openmoat.rules`, `openmoat.reasons`,
`openmoat.action` (JSON text), `openmoat.latency_us`, `openmoat.cwd`,
`openmoat.call_id`, `openmoat.hash`, `openmoat.prev_hash`. A skip is an `ERROR` record
with `openmoat.gap.first`, `.last` and `.count`.

**Webhook** (`Content-Type: application/json`):

```json
{"format": "openmoat-delivery-v1", "machine": "alice-laptop", "version": "0.19.0",
 "sent_ms": 1762790400000,
 "events": [{"id": "1f", "ts_ms": 1762790399120, "host": "claude-code",
             "session_id": "…", "call_id": "…", "cwd": "/home/alice/proj",
             "tool": "Bash", "action": {"shell": {"command": "git status"}},
             "verdict": "allow", "rules": ["dev-shell"], "reasons": ["…"],
             "latency_us": 950, "hash": "…", "prev_hash": "…"}],
 "gaps": []}
```

with these headers:

| Header | Value |
|---|---|
| `X-OpenMoat-Timestamp` | the time the request was made, ms since the epoch |
| `X-OpenMoat-Signature` | `v1=` and the hex HMAC-SHA-256, under the key, of `<timestamp>.<body>` |
| `X-OpenMoat-Delivery` | `<sink>-<first id>-<last id>`: drop a batch you already stored |

Check a body as a receiver, for example in Python:

```python
import hmac, hashlib
def valid(key: bytes, timestamp: str, body: bytes, signature: str) -> bool:
    mac = hmac.new(key, timestamp.encode() + b"." + body, hashlib.sha256).hexdigest()
    return hmac.compare_digest("v1=" + mac, signature)
```

Refuse a timestamp far from your own clock to refuse a replayed body. A gap in a webhook
body is `{"first": "1", "last": "a0", "count": 160, "reason": "backlog_full"}`.

## OpenMoat Cloud

OpenMoat Cloud is your organisation's console for the machines that use OpenMoat
(ADR-148). A machine joins it with one command, and sends it **metadata only** unless
you turn more on: which agent made a call, the kind of tool, the verdict, the rule ids,
the time, and keyed hashes of the session and of the action. A keyed hash is an
HMAC-SHA-256 under your organisation's key, so Cloud can count equal commands without
reading them. Who holds that key depends on your edition ([below](#the-organisation-key),
ADR-156). The messages are defined in [spec/protocol/README.md](../spec/protocol/README.md)
(ADR-152, ADR-153).

### Join from the onboarding page

After you create a workspace, Cloud's onboarding page shows the command to run, with a
pairing code made for you (ADR-163). Copy it into a terminal on the machine:

```console
$ openmoat cloud enrol acme-labs --pair 7KQM-4TXD
Your code   KQ7M-WDJB
Approve only if your onboarding page shows the same code and this computer, maya-mbp.

⠋ Waiting for approval on your onboarding page… 9:41
  ctrl+c cancel

  Analytics
    sessions, tokens per model, check time, answers to held calls; never text

Share analytics? [y/N]

✓ maya-mbp is connected to Acme Labs
  Sending decision metadata now. Never your code, prompts or file contents.
  Stop any time with openmoat cloud leave.
```

No browser opens. The page shows what Cloud receives, and the code and the computer's name
of the machine that used the pairing code: approve there only when both are the ones in
your terminal, and deny anything else (ADR-174). Nothing is approved for you, and until you
approve, the machine gets no token and no organisation key.

The one question is whether to share analytics too (ADR-169); Enter is no,
and only `y` or `yes` turns on the four groups `sessions`, `usage`, `check_time` and
`answers` (see [The Cloud sink](#the-cloud-sink)). The machine then keeps the same files as
below and starts sending at once, metadata only unless you said yes: the command starts the
first delivery run itself, without waiting for an agent's call. There is no
`openmoat doctor --accept` for
this change: the command accepts the Cloud sink it wrote, and nothing else. If
`delivery.yaml` held other changes you had not accepted, it accepts nothing and says so;
if other files changed (the policy, a hook file), they stay for `openmoat doctor
--accept`, and the terminal says `openmoat doctor` has changes to review. With the
possession gate on, it asks for your code first.

The code works once, for ten minutes. Refused on the page, the terminal says `Refused on
the onboarding page. Nothing was connected.`; a used or expired code says so and names
both ways on: copy the command again from the page, or run `openmoat cloud enrol
acme-labs` to approve in a browser. If the page asks you to approve a machine while your
terminal says the code expired, deny it: someone else used the code first. An older
`openmoat` shows no code to compare: update it. A self-hosted Cloud's page adds
`--api <its API>`.
Like every `cloud enrol`, it refuses to run from an agent or without a terminal.

### Join in a browser

For a second machine, or a server you reach over SSH:

```bash
openmoat cloud enrol acme-labs
```

1. Your browser opens the sign-in page; the terminal shows its full address, a code and
   this computer's name. Check that the page shows the same two: a code someone else
   sent you would show their machine, not yours. Use the browser where you are signed in
   to OpenMoat; if a different browser opened, copy the address there.
2. After you confirm, the terminal shows what Cloud receives and asks `Continue? [Y/n]`.
   `n` keeps nothing and revokes the token Cloud just issued. Then it asks `Share
   analytics? [y/N]`: Enter is no; `y` or `yes` lists the four analytics groups in the sink.
3. The machine token goes to `~/.moat/delivery/cloud.token` and the organisation key to
   `~/.moat/delivery/cloud-org.key`, both readable by you only; agents can read neither.
   A Cloud sink is added to `delivery.yaml`.

`--no-browser` prints the page's address instead of opening it; `--org-key <file>` uses
the key in that file (64 hex digits) instead of the one below.

**A Cloud of your own.** By default the machine talks to the shared service's API,
`https://api.openmoat.dev`. A self-hosted or dedicated Cloud's console shows the command
with `--api <its API>` (its console address with `/api`); copy it as shown, or set it once
in your shell:

```bash
openmoat cloud enrol acme-labs --api https://openmoat.acme.internal/api
OPENMOAT_CLOUD_API=https://openmoat.acme.internal/api openmoat cloud enrol acme-labs
```

`--api` wins over `OPENMOAT_CLOUD_API`. The API must be https; a debug build of
`openmoat` also talks plain http to this machine (`http://localhost:5193/api`), for a Cloud
you run locally. `leave`, `status --check` and the sink use the API recorded at
enrolment, never the variable.

### Check, and leave

```bash
openmoat cloud status --check   # and: --format json
openmoat cloud leave
```

`status` reads files only; `--check` also asks the API this machine enrolled with whether it
still accepts the token (one request carrying the token, no body). It answers `accepted by
Cloud just now`, `refused by Cloud: revoked or expired` (someone revoked it under Machine
tokens in the console, or it expired) with the next steps, or `not checked: <why>` when
Cloud could not be reached. `leave` tells Cloud to revoke the token, takes
the Cloud sink out of `delivery.yaml` and deletes the token, the key and the enrolment
record; if Cloud cannot be reached, everything on the machine is still removed and it says
the token stays valid until someone revokes it in the console.

### The organisation key

| Edition | Who holds the key | What you do |
|---|---|---|
| Personal, Teams (`cloud_held`) | OpenMoat Cloud makes it when the organisation is created, keeps it encrypted under a cloud key-management key, never uses it, and sends it to each machine when it signs in | nothing |
| Business, Enterprise (`customer_held`) | your company; Cloud never has it | your admin installs it, owner-only for your account, at `/Library/Application Support/OpenMoat/org.key` (macOS), `/etc/openmoat/org.key` (Linux) or `C:\ProgramData\OpenMoat\org.key` (Windows), usually through device management |

With `cloud_held`, OpenMoat Cloud could in principle use the key to test guesses against
your command hashes (hash a guessed command and compare). It is encrypted at rest and no
service of Cloud uses it; an organisation that must rule this out uses `customer_held`.
The privacy screen says which one applies. For `customer_held`, a sign-in without the key
on the machine stops, revokes the token it got, and says: "Ask your admin to install the
organisation key, or run with --org-key <file>." Agents can read none of these files:
`kernel-self` denies the macOS and Linux paths, and `org-key-windows` denies
`C:\ProgramData\OpenMoat\` on Windows. The Windows rule is applied by the hook only
(`hook_only`), because the agents' OS sandbox rules take Unix paths only; a program a
sandboxed command starts is kept from the key there by the folder's access list, which is
your administrator's.

Joined in a browser, nothing is sent yet: the changed `delivery.yaml` stops every agent
call until you run

```bash
openmoat doctor --accept
```

which starts sending (and asks for your possession code when the gate is on).

### The Cloud sink

```yaml
sinks:
  - id: cloud
    cloud: https://api.openmoat.dev
    org: acme-labs
    full_text: false          # true: each event's masked text too (ADR-152)
    share: []                 # the groups this machine also sends
    share_names: false        # display names of repositories and MCP servers
    inventory: true           # which agents are installed and how they are protected
    repository_salt: …        # optional: 64 hex digits your console gives, for repository hashes
```

`share:` lists groups by name: `sessions` (session start and end), `taint` (which calls
made a session stricter, as rule id and kind), `usage` (model name and token counts),
`identities` (keyed hashes of each call's repository and MCP server), `team` (team bundle
results), `local_state` (counts of local grants and brokered secrets), `check_diff`
(sent from CI only), and, from protocol 1.2, `check_time` (how long OpenMoat took to decide
each call) and `answers` (how held calls were answered on this machine). `share_names: true`
needs `identities`. An unknown or repeated
group is refused, and the file then sends nothing. Each change is accepted with
`openmoat doctor --accept`, which names each group turned on or off (and `share_names`
and `full_text`) before it re-pins:

```console
$ openmoat doctor --accept
…
Cloud delivery: metadata + sessions · full text off → api.openmoat.dev (acme-labs)
  + sessions: when each session started and ended
✔ lock re-pinned for 9 files
```

Cloud cannot turn a group on. Each group's part is worked out only when the group is on
(ADR-167):

- `sessions`: the start and end of each Claude Code session (and Cursor running its
  hooks), with the cause from a closed list, `under_run` and `strict`, as the guard
  marked them in the audit log;
- `taint`: for each call that ran and read a secret (`secret_read`, rule
  `secrets-paths`) or untrusted content (`untrusted_content`, the rule that decided it),
  classified as the guard's session taint is;
- `identities`: with `repository_salt` set, each call's repository hash, made from its
  `origin` remote, which is read as text from the repository's git configuration; and
  for a call of an MCP tool, a keyed hash of the server's name as the agent's
  configuration names it (for a server that is not in the lock, the server part of
  `mcp__<server>__<tool>`). `share_names: true` adds that name itself, masked, when it
  has the protocol's shape (1 to 100 characters) and a policy rule on `mcp__<name>__*`
  matches the call; otherwise only the hash goes. The tool's name is never sent
  as metadata;
- `usage`: each Claude Code session's token totals per model, read from its transcript.
  The sink takes only each answer's model and numbers and keeps how far it read in
  `~/.moat/delivery/usage.json`. Totals are running totals, so a resent batch counts
  nothing twice. No other agent's tokens are sent. At protocol 1.2 each total also
  says how many of its input tokens were written to the prompt cache (`cache_write`,
  ADR-169); `input` counts them too, as it does at 1.1.
- `check_time` (protocol 1.2, ADR-169): each call's decision time in microseconds,
  measured by the guard on a monotonic clock; none for rows no guard decided;
- `answers` (protocol 1.2, ADR-169): each answer `openmoat approvals listen` recorded
  beside its row: a keyed hash of the request, the channel (`terminal`, `telegram`,
  `slack`, `console` or `other`), approved, denied or expired, when it was held and
  answered, and the rule ids; never who answered.

Not sent yet: `injected_input` taint steps, a repository's display name, shadow rule
matches and a model for Codex or Cursor.

Each batch is a `DecisionBatch` sent to `<cloud>/v1/decisions` with `Authorization:
Bearer <machine token>`, through the same client, retries and gap handling as every
sink. An event OpenMoat itself recorded (no agent's call) is not sent. A Cloud that reads
protocol 1.0 is sent none of 1.1's or 1.2's fields, and one at 1.1 none of 1.2's.

**When your Cloud is upgraded.** The version Cloud reads is recorded at enrolment
(`~/.moat/delivery/cloud.enrolment.json`, `protocol`). While it is older than the version
this `openmoat` writes, a delivery run asks Cloud once a day which version it reads now
(`GET <cloud>/v1/discovery`, with no token) and raises the record to the newest both read
(ADR-173). `openmoat audit deliver flush` and `openmoat inventory --deliver` ask at once.
The record is never raised above this `openmoat`'s version and never lowered; an answer
that names no version, or no answer, changes nothing and does not hold up a delivery.
`share:` still decides what is sent: a newer version only adds fields of the groups you
accepted. `openmoat cloud status --format json` shows the version in use (`protocol`).

### The inventory

With `inventory: true`, which `openmoat cloud enrol` writes, the sink also sends Cloud
which agents this machine has and how each is protected (ADR-172): for each agent,
whether it is installed, its version, whether OpenMoat's hook is in place and ran, its
protection tier, and its config files by name (`settings.json`), with counts and edit
times. No path, no file content, no MCP server name, no machine name. With `identities`
on, a config file also carries a keyed hash of its pinned content and MCP servers are
sent as keyed hashes.

It is an `InventorySnapshot` sent to `<cloud>/v1/inventory` with the machine token:

- A delivery run reads the inventory at most every 10 minutes and sends it when it
  changed, or once a day when it did not. `openmoat audit deliver flush` and `openmoat
  inventory --deliver` send it at once; so does `openmoat cloud enrol --pair`, at its end.
- `408`, `429` and `5xx` answers back off as decisions do. A `413` sends it again without
  the config files; when that is too large too, it waits until the inventory changes. Any
  other refusal waits a day. Only a `401`, the token refused, pauses the sink, as it does
  for decisions. Nothing else about the inventory stops or delays decisions.
- The Hosted MCP entry of each agent is checked for the address `openmoat cloud mcp
  connect` recorded; before it runs, none is sent.

A sink enrolled before the inventory existed sends none. To turn it on, add
`inventory: true` to the sink and run `openmoat doctor --accept`, which names it:

```console
$ openmoat doctor --accept
…
Cloud delivery: metadata only · full text off → api.openmoat.dev (acme-labs)
  + inventory: which agents are installed and how they are protected; config file names, counts, times; no path, no content
✔ lock re-pinned for 9 files
```

### See it, leave it

```bash
openmoat cloud status                 # enrolled? which organisation, what is shared, last sent
openmoat cloud status --format json
openmoat cloud leave                  # revoke the token, remove the sink, the token and the key
```

```console
$ openmoat cloud status
✓ maya-mbp is enrolled in acme-labs

  Machine         m_01hx
  Key             held by OpenMoat Cloud, encrypted, never used
  Sends           metadata only · full text off
  Accepted        yes
  Last sent       2026-12-04 14:21:07 UTC · 12 s ago
  Stop any time   openmoat cloud leave

Nothing changed on the machine: it keeps checking every call and keeps reporting.
A machine token is not a browser session.
```

The machine token is not a browser session: signing out of the console, or out of every
browser, leaves the machine enrolled and sending. When Cloud refuses the token (`HTTP
401`: someone revoked the machine in the console, or the token expired), the sink pauses
and `cloud status` says so instead of "✓". The machine asks again once an hour with the
same events, and a refused token gets the same `401` each time; nothing is accepted
until it leaves and enrols again. Any other refusal shows as `Paused          HTTP 404
· tries again at <time>`.

```console
$ openmoat cloud status
✗ maya-mbp is enrolled in acme-labs, but Cloud refuses its token: it was revoked or has expired
…
  Last error      token revoked or expired (HTTP 401)
  Stop any time   openmoat cloud leave

This machine keeps checking every call; Cloud refuses only its reports.
Next: stop sending, then join again if you should:
  openmoat cloud leave
  openmoat cloud enrol acme-labs
```

`cloud leave` re-pins `delivery.yaml` only when it matched what you accepted before; if
Cloud cannot be reached, everything is still removed here and the token stays valid until
someone revokes it in the console. Agents may run `cloud status`; `cloud enrol` and `cloud
leave` are yours only, at a terminal (the default policy denies them to agents).

### Hosted MCP in your agents

OpenMoat Cloud's Hosted MCP server is an MCP server, reached over HTTP, whose tools read
what your machines sent. One command adds it to every agent on this machine (ADR-170):

```bash
openmoat cloud mcp connect            # every agent on this machine
openmoat cloud mcp connect codex      # only the agents named
openmoat cloud mcp status             # connected, not set up, or can't tell
```

```console
$ openmoat cloud mcp connect
Hosted MCP  https://mcp.openmoat.dev  (your Cloud)

✔ Claude Code      added `openmoat` to /Users/maya/.claude.json
✔ Codex            added `openmoat` to /Users/maya/.codex/config.toml
! Hermes Agent     set up by hand:
/Users/maya/.hermes/config.yaml is YAML, which OpenMoat does not rewrite; add these lines by hand:
  mcp_servers:
    openmoat:
      url: https://mcp.openmoat.dev

Next: open each agent; it asks you to sign in to the Hosted MCP server in your browser.
`openmoat cloud mcp status` shows which agents are connected.
```

- **No token is written.** Each agent signs you in through your browser the first time it
  uses the server.
- **The address** is `OPENMOAT_CLOUD_MCP` when you set it (https only); else the one the
  Cloud this machine is enrolled with names (it is asked, with no token); else
  `https://mcp.openmoat.dev`. A self-hosted Cloud that cannot be asked, or that runs no
  Hosted MCP server, is an error and nothing is written: set `OPENMOAT_CLOUD_MCP` to its
  address (your Cloud's admin has it).
- **What changes.** One entry named `openmoat` in each agent's own MCP file, in that
  agent's form. The file is backed up first (`<file>.moat-mcp-backup`), and `openmoat
  uninstall` takes the entry out. A second run says `already connected` and writes
  nothing. An `openmoat` entry of your own (`openmoat mcp serve`, or another address) is
  left as it is, and the command says so. YAML files and JSON5 files with comments are
  never rewritten: you get the lines to add.
- **Who may run it.** `connect` is yours only, at a terminal, and asks for your
  authenticator code when the gate is on; the default policy denies it to agents. Agents
  may run `status`.

## Check it

```console
$ openmoat audit deliver test
✔ collector: accepted
✔ siem: accepted
$ openmoat audit deliver status
✔ collector (otlp) → https://otel.example.com:4318/v1/logs
   1204 delivered, 0 behind, 0 skipped (backlog full or too large)
   last accepted 2026-11-10 14:02:11 UTC
```

`test` sends one record marked `audit-delivery-test` (host `audit-delivery`), not an
agent's call, and moves no sink's place. `flush` delivers now, and tries a paused sink
at once instead of at its next hourly try. All three take `--format json`; a failed test, a stopped flush and a configuration
that is not honoured exit 64.

## Collectors

What the tests show: OpenMoat's own tests run a local HTTP server as an OTLP endpoint
and a local HTTPS server (with its own CA in `ca_file`) as a webhook, and check the
body, the signature, a retry after a `503`, a pause after a `401` and the try once its hour is over, and the gap after a
full backlog. No vendor's service and no OpenTelemetry Collector build is run by those
tests. The examples below follow the vendors' documented OTLP intake; run `openmoat
audit deliver test` against yours before you rely on it.

**OpenTelemetry Collector on this machine** (the simplest start, and the way to reach
any vendor the Collector exports to):

```yaml
# otelcol config
receivers:
  otlp:
    protocols:
      http:
        endpoint: 127.0.0.1:4318
exporters:
  debug: {}
service:
  pipelines:
    logs:
      receivers: [otlp]
      exporters: [debug]
```

```yaml
# ~/.moat/delivery.yaml
version: 1
machine: alice-laptop
sinks:
  - id: otelcol
    otlp: http://127.0.0.1:4318/v1/logs
```

Replace `debug` with your vendor's exporter (Splunk HEC, Datadog, Elasticsearch, …) as
the Collector's documentation describes; OpenMoat then needs no vendor key at all.

**Splunk, Datadog, Elastic directly.** Each documents an OTLP/HTTP logs intake with its
own URL and authentication header. Put the URL in `otlp:` and the header under
`headers:`, with the token in a file inside `~/.moat/delivery/`. OpenMoat sends JSON-encoded OTLP;
an intake that accepts protobuf only will refuse it (OpenMoat pauses the sink and
`status` shows the answer).

**A webhook receiver of your own**, or a SIEM's generic HTTP input: use `webhook:` and
check the signature as above.

## When a sink fails

| What happened | What OpenMoat does | `status` shows |
|---|---|---|
| network error, TLS error, `408`, `429`, `5xx` (not `501`, `505`) | waits 5 s, doubling to 15 min, or the `Retry-After` it got (up to 1 h), then sends the same events again | `✗`, the last failure and the next try |
| `413` (request too large) | sends half as many events per request; one event alone that still gets `413` is skipped, recorded as `audit-delivery-too-large`, and sent as a gap with the next request (the sink is never paused for it) | `N skipped (backlog full or too large)` |
| an OTLP collector answers `2xx` with `partial_success` rejecting records | moves on, as the OTLP specification says such records must not be sent again; records the loss as `audit-delivery-partial` with the count and the collector's message (masked, at most 300 characters), and sends a gap spanning that request with the next one. A request of only OpenMoat's own delivery rows that is rejected again is counted but not recorded again | `N skipped (backlog full or too large)` and the collector's message as the last failure |
| any other answer (`3xx`, `400`, `401`, `403`, `404`, …), a refused address | pauses the sink for an hour (up to 12 min more, so machines refused together come back apart), then sends the same events once; a refusal pauses it for another hour. Nothing else is sent to it in between, and its place in the log does not move ([ADR-168](adr/ADR-168-paused-sinks-retry-hourly.md)) | `paused: HTTP 401 · tries again at 2026-11-10 15:02:11 UTC` |
| the sink falls more than `max_backlog` events behind | skips the oldest to nine tenths of the bound, records `audit-delivery-overflow`, and sends the gap with the next request | `N skipped (backlog full or too large)` |
| `delivery.yaml` changed, or no person accepted it | every agent call is denied (`kernel-integrity`) and nothing is sent | `✗ nothing is sent: …` |

A paused sink you fixed is tried again within the hour by itself; run `openmoat audit
deliver flush` only if you want it tried now.

## Limits

- Delivery runs when an agent's hook runs, when `openmoat cloud enrol --pair` accepts
  the Cloud sink, or when you run `flush`; a paused sink's hourly try also waits for one of
  these. A machine where no agent runs sends nothing new; the egress proxy's own rows go with the next call.
- A host that ended every process its hook started, even in another process group, would
  stop a run early; the next call starts another. No host is known to; this is not
  tested with real agents.
- OTLP over protobuf or gRPC, HTTP proxies and more than four sinks are not supported.
- Values in the keychain are read by the background run as well; on macOS the first read
  may ask you to allow it, so run `openmoat audit deliver test` once from your terminal.
