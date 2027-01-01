# OpenMoat Cloud protocol, v1

This page describes every message an OpenMoat machine may send to OpenMoat Cloud, or
read from it. The decision behind it is
[ADR-152](../../docs/adr/ADR-152-cloud-protocol-v1.md); the code is the
`openmoat-protocol` crate (`crates/openmoat-protocol`).

**Status:** the messages of v1.0 to v1.5, their schemas and their tests exist.
`openmoat cloud enrol`, `cloud leave` and `cloud status` use the enrolment messages and
`machine-leave`; the `console` approvals channel uses the approval messages (ADR-181);
`openmoat team join` and `team update --from <url>` read the team bundle descriptor and send
`team-apply-report` ([Open items](#open-items) says what each command sends today).

Terms used below:

- **Machine:** one computer where OpenMoat guards agents.
- **Cloud:** the optional control plane of ADR-148. It receives what machines send and
  relays approvals. It never decides a call.
- **Message:** one unit a machine sends to Cloud, or reads from it.
- **Metadata:** what tells a console that a call happened and how it was decided,
  without what the call did.
- **Keyed hash:** HMAC-SHA-256 of a value under a secret key. The same value gives the
  same hash under the same key, so a console can group equal commands. Without the key,
  nobody can test a guess against a hash.
- **Organisation key:** the 32-byte HMAC key the keyed hashes are made under. For
  Personal and Teams (`cloud_held`), Cloud makes it, keeps it encrypted and never uses
  it, and sends it to each machine at enrolment; for Business and Enterprise
  (`customer_held`), the organisation makes it and Cloud never has it (ADR-156).

## Where the definition is

The Rust types in `openmoat-protocol` are the definition. These files are generated
from those types and committed:

| File | Message |
|---|---|
| [`v1/decision-batch.schema.json`](v1/decision-batch.schema.json) | decision events, from `openmoat audit deliver` |
| [`v1/inventory-snapshot.schema.json`](v1/inventory-snapshot.schema.json) | one machine's state, from `openmoat inventory --deliver` |
| [`v1/enrol-start.schema.json`](v1/enrol-start.schema.json), [`enrol-started`](v1/enrol-started.schema.json), [`enrol-poll`](v1/enrol-poll.schema.json), [`enrol-poll-result`](v1/enrol-poll-result.schema.json) | enrolment |
| [`v1/approval-request.schema.json`](v1/approval-request.schema.json), [`approval-answer`](v1/approval-answer.schema.json) | approvals of held calls |
| [`v1/team-bundle-descriptor.schema.json`](v1/team-bundle-descriptor.schema.json) | a team bundle's files, for `openmoat team update --from <url>` |
| [`v1/team-apply-report.schema.json`](v1/team-apply-report.schema.json), [`check-diff-report`](v1/check-diff-report.schema.json), [`machine-leave`](v1/machine-leave.schema.json) | v1.1: a team bundle's apply result, the merge check's result, a machine leaving |
| [`v1/discovery.schema.json`](v1/discovery.schema.json) | what a Cloud answers to `GET <api>/v1/discovery`, asked with no token: where its Hosted MCP server is, or `null` (ADR-170), and optionally `protocol`, the newest message version the Cloud reads (`"1.3"`), which an enrolled machine raises the version it writes to, never above its own and never down (ADR-173). It carries its own whole-number `version` (1) instead of `v`, and a machine ignores fields it does not know |

The witness request and answer are C2SP text, not JSON, so they have no schema (see
[Checkpoints and witnesses](#checkpoints-and-witnesses)).

[`v1/examples/`](v1/examples/) holds one example or more for each message. A file's name
before its first `.` is the message it shows (`decision-batch.metadata-only.json`). The
hashes, ids and tokens in the examples are made up; they have the right shape and
nothing more.

The crate's tests keep these files true to the types:

- every committed schema must equal the one the types generate;
- every example must fit its schema, read into its type and write back to the same
  JSON;
- every message the client builds must fit its schema.

A server in any language can be built from the schemas alone. After a change to a type,
regenerate the schemas and review the diff:

```bash
OPENMOAT_TEST_UPDATE_SCHEMAS=1 cargo test -p openmoat-protocol
```

## Versions

Every JSON message has a `v` field, `"major.minor"`; this version is `"1.5"`, and a
receiver at 1.5 reads `"1.4"`, `"1.3"`, `"1.2"`, `"1.1"` and `"1.0"` too.

- Within a major version, a change only adds things: a new optional field or a new
  message. Nothing is removed, renamed or retyped. A change lands in this repository
  first, with an ADR, and is released before Cloud uses it.
- A receiver reads its own minor version and every older one of the same major: an older
  message is always a valid newer one (ADR-169, amending ADR-152's "the one before it").
  A minor newer than the receiver's is refused.
- A sender newer than its receiver writes the receiver's version: it leaves out what that
  version lacks (`Version::negotiate`, `Message::written_for`).
- A message of another major version is refused. Its `v` is read before anything else
  in it (`Version::check_message`).
- Every object refuses fields it does not define. A receiver therefore never reads a
  field it did not expect, such as a command added to a metadata-only event.

## Decision events

`openmoat audit deliver` sends a `DecisionBatch`: the machine's id, the time sent, the
events in the log's order, and the gaps. A gap is a run of events the receiver will
never get, for example because the sink fell too far behind. Each gap is named in the
next batch so that it is not left out unseen. The events are all of one form.

### Metadata only (the default)

`events: {"metadata_only": [...]}`. Each event carries:

| Field | What it is |
|---|---|
| `id` | the event's id in the machine's audit log (hex, as `openmoat show <id>` takes it) |
| `ts_ms` | when it was recorded |
| `call.agent` | the agent's OpenMoat id (`claude-code`) |
| `call.tool_kind` | the kind of tool, as policy files name it (`shell`, `fs.read`, `mcp`); `null` for a tool OpenMoat does not govern |
| `call.session` | the keyed hash of the agent's session id |
| `call.command` | the keyed hash of the call's action as OpenMoat records it: a command line, a file's path, a URL, an MCP call's name and the paths and hosts it names; `null` for an ungoverned tool |
| `verdict` | `allow`, `defer`, `review` or `deny` |
| `rules` | the ids of the rules that decided it |

It never carries the command text, a path, a host name, a file's contents, a secret, the
environment or the decision's reasons, which can name a path or a host. The session id
is hashed too, because the agent's host chose it. The local audit log keeps everything,
for `openmoat why`, `replay` and `serve`.

The types enforce this, not a convention:

- the command and the session are a `CommandHash` and a `SessionHash`, which a machine
  can make only by hashing under the organisation key;
- the agent is an `AgentId`, which can only be built from a host spec's fixed id (a
  `&'static str`), never from text read at run time;
- the other fields are numbers, enums and rule ids. Rule ids come from the policy, which
  a person or OpenMoat writes, never an agent.

The tests build events from calls of every action shape. Each call carries a made-up
token, a path and a host name, and the tests check that none of them, nor the session
id, appears in the JSON sent.

### Full text (opt-in per machine)

`events: {"full_text": [...]}`. Each event is the same metadata plus a `text` object
holding the tool's name, the working directory, the action and the reasons.

A machine sends full text only when its own accepted `~/.moat/delivery.yaml` says so for
the Cloud sink. That file is pinned by the policy lock, so turning full text on needs a
person's `openmoat doctor --accept`. Cloud cannot turn it on.

Before any text is sent, every string passes the machine's masking: the audit log's
secret patterns and the brokered secrets' values (`FullText::masked`, through the `Mask`
trait). The session id stays hashed.

## Inventory

`openmoat inventory --deliver` sends an `InventorySnapshot`, which carries:

- the machine's id (not its computer name), the OpenMoat version, the operating system
  and the architecture;
- each agent: whether it is present, its version, whether OpenMoat's hook is installed,
  its protection tier and score, and whether it meets the level the policy requires;
- the policy: its digest, whether it loads, local or team, the team bundle's name,
  serial and manifest digest, the packs, and the rule counts;
- the policy lock, the audit log and its newest checkpoint, and from 1.4 the public key
  that checks its checkpoints;
- MCP servers and the foreign-hook ledger, as counts.

It leaves out what could name a path, a host or a person: MCP server names, files and
packages, the policy's error text, and the machine's name.

## Checkpoints and witnesses

A witness is a service that cosigns a log's checkpoints (ADR-110, ADR-142). Cloud is one
more witness, and the request and answer are C2SP `tlog-witness` text, the format any
witness reads:

```text
POST <witness URL>/add-checkpoint

old <size the witness last cosigned>
<consistency proof hash, base64>        (one line per hash, at most 63)

<the signed checkpoint note>
```

A `200` answer is one to 16 cosignature lines, `— <witness name> <base64 signature>`.
The machine checks each line against the witness keys a person configured. Neither
message carries an event of the log, only sizes, hashes and the signed checkpoint. The
request's head carries the machine token only for the enrolled Cloud's own witness
([Version 1.4](#version-14)).

Cloud's witness is at `<API>/v1/witness`, and `GET <API>/v1/witness/key`, with the machine
token, answers its public key as one `text/plain` line, the C2SP verifier key a person
adds (`<name>+<key id>+<base64(0x04 || key)>`), or `404` when that Cloud runs no witness.
`openmoat audit witness add <name> --cloud` adds it, pinned from then on, and
`openmoat audit checkpoint --witness cloud` asks that witness
([ADR-182](../../docs/adr/ADR-182-the-cloud-witness-key-from-the-enrolled-cloud.md)).
Examples: [`witness-request.txt`](v1/examples/witness-request.txt),
[`witness-response.txt`](v1/examples/witness-response.txt).

## Enrolment

Enrolment is how a machine gets its token. It uses the device-code flow (OAuth 2.0
Device Authorization Grant, RFC 8628), a sign-in for a machine without a browser:

1. A person runs `openmoat cloud enrol <org>` at a terminal. It is never part of
   `openmoat init`, and agents are denied it. The machine sends `EnrolStart`: the
   organisation, the OpenMoat version, the operating system, the architecture and,
   optionally, the machine's own computer name (`hostname`, see below).
2. Cloud answers `EnrolStarted`: a device code, which the machine keeps and never shows,
   a short user code, the URL to open, how long the codes last, and how often to poll.
   The URL is `https://`, or plain `http://` to the machine itself (`localhost`,
   `127.0.0.1`, `[::1]`) for a Cloud a developer runs locally (`HttpsUrl`).
3. The person opens the URL on any device, signs in and enters the user code.
4. Meanwhile the machine sends `EnrolPoll` with the device code every `interval`
   seconds. Each `EnrolPollResult` status is one of:
   - `pending`: wait and poll again;
   - `slow_down`: wait the new interval it gives;
   - `denied` or `expired`: stop;
   - `enrolled`: the machine's id, its token and the API URL; in v1.1 also `key_mode`
     (`cloud_held` or `customer_held`; absent means `customer_held`), `org_key` (64 hex
     digits, `cloud_held` only, never shown in `Debug`), and `account_email` and
     `org_name` for the terminal to show. Example:
     [`enrol-poll-result.cloud-held.json`](v1/examples/enrol-poll-result.cloud-held.json).
5. The machine takes the organisation key from `--org-key`, from the system file an
   administrator installed, or, for `cloud_held`, from the answer; a `customer_held`
   answer with no key on the machine stops the enrolment. It stores the token and the
   key owner-only under `~/.moat/delivery/`, where agents can neither read nor write
   them, and adds the Cloud sink to `delivery.yaml`. Every agent
   call is denied until a person accepts the new sink with `openmoat doctor --accept`.

### From the onboarding page: the pairing code

Cloud's onboarding page shows a command with a pairing code,
`openmoat cloud enrol <org> --pair 7KQM-4TXD` (ADR-163). The machine sends the code in
`EnrolStart.pair_code`: 4 to 16 uppercase letters, digits and `-` (a `PairCode`; the page
makes the form `XXXX-XXXX`). The field is optional and absent without `--pair`; a
`PairCode`'s `Debug` output shows no part of it.

- Cloud made the code for a person signed in to that page. It works once, for ten
  minutes, and is used up by the first `EnrolStart` that names it.
- Cloud answers `EnrolStarted` as before, and the polling is the same. The machine opens
  no browser: it shows `user_code` and its own computer name.
- Cloud must show, on that onboarding page, the `user_code` and `hostname` of the machine
  that claimed the pairing code, and approve it only when the signed-in person says so
  there: never because the code was claimed (ADR-174). Until then a poll answers
  `pending`, with no token and no key.
- Cloud refuses a start whose code is unknown, used or expired with an HTTP `4xx` other
  than `404` (`404` stays "no such workspace"), and no detail. The machine then says the
  code expired and names both ways on: copy the command again from the page, or enrol
  without `--pair` in a browser. A Cloud that predates the field refuses the start too,
  as every object refuses fields it does not define, and the browser way still works.
- After `enrolled`, the machine keeps the token, the key and the sink as above, and
  accepts the sink itself: the person saw what is sent, compared the code and
  approved it on the page.
  Only `delivery.yaml` is re-pinned, and only when the file matched its pin before
  enrolment; any other change stays for `openmoat doctor --accept`.

The token is the machine's alone and can be revoked from the console. Cloud answers a
revoked or expired token with HTTP 401; the machine then pauses its Cloud sink, and
`openmoat cloud status` names the token as refused, with `cloud leave` and `cloud enrol`
as the next step. `openmoat cloud status --check` asks at once: `POST <api>/v1/machines/check`
with the token and no body, answered by its status alone (`204` accepted, `401` refused);
it carries no message. In the protocol
types, the device code's and the token's `Debug` output shows no part of them.

### The computer name

`EnrolStart.hostname` is the machine's own computer name: 1 to 63 lowercase letters,
digits, `-` and `.` (a `MachineName`; the machine lower-cases it, and a receiver takes
only the lower-cased form). The consent page in the browser shows it, so the person
can check that the sign-in they are approving is their own machine's.

It defends against device-code phishing. In that attack, someone else starts a sign-in
for their own machine and sends the person the code and link. The person would then
approve a machine that is not theirs, and the consent page would show its name, not
theirs.

It is the one host name that leaves the machine, and it leaves only in this message.
It is never a host an agent connects to: those are only ever hashed into a command
hash, or sent in full text when the machine opted in. A test checks that no other
message's schema carries it.

When the computer is renamed, the new name reaches Cloud with the next enrolment. A
rename message of its own is planned for later.

## Approvals

Cloud is one more approval channel of ADR-078, with the same rules.

- **The request.** For a call held for review, the machine sends an `ApprovalRequest`:
  the request id, the call digest (a hash of everything OpenMoat decides the call on),
  the time held, the expiry, the rules that held it, and the call's metadata, as in a
  metadata-only event. The call's masked text (`text`) is included only when the machine
  sends full text. Under metadata only, the approver decides from the agent, the tool
  kind and the rules. A request has no verdict: a `deny` is never sent for approval.
- **The answer.** Cloud relays an `ApprovalAnswer` back: the request id, the call digest,
  `approve` or `deny`, the approver, and the time. `ApprovalAnswer::answers` checks the
  id and the digest.
- **What the machine checks.** The machine's own listener accepts an answer only from an
  approver its signed settings allow, for a rule its configuration lets be approved
  remotely. It records the answer signed under the machine's approval key, which never
  leaves the machine. The guard then checks that record as for every channel: bound to
  the exact call digest, unexpired, and used once. The machine decides; Cloud only
  relays.
- **From 1.5** ([Version 1.5](#version-15)): a request says `deny_only` when the machine
  will use no approval for it, and Cloud returns its answers to a machine's open requests
  as one `ApprovalAnswers` list, one entry per member, so the machine can count four eyes.

## Team bundles

A team bundle is a manifest, its OpenSSH signature, and the rule files the manifest
names with their SHA-256 (ADR-119). The team signs it on its own side with its own key;
Cloud stores and serves the files and never holds that key.

`openmoat team update --from <url>` reads a `TeamBundleDescriptor`: the team, the serial,
and each file's path (relative to the descriptor's URL) and digest. It fetches the files
and then follows `team update`'s path unchanged: verify the signature and every digest,
refuse a lower serial, the never-widen check, and a person's accept. The descriptor
itself is not trusted: a file whose digest the signed manifest does not state is
refused.

Cloud serves the descriptor at `GET <api>/v1/team-bundle/descriptor.json`, so a file is at
`GET <api>/v1/team-bundle/<path>`, both with the machine's token. `404` for the descriptor
means that this machine is offered no bundle. Write the descriptor's `v` as `1.0`, the
version that defined it: a machine refuses a minor version newer than its own. The machine
answers with `POST <api>/v1/team-reports`, a `TeamApplyReport`, when its `share:` lists
`team`. About a bundle that is current it says `accepted` at every fetch, so a report that
was lost is made good.

## Formats of live delivery

Live delivery to a person's own sinks (ADR-081, [DELIVERY.md](../../docs/DELIVERY.md))
predates this protocol and keeps its own format names: `openmoat-delivery-v1`,
`openmoat-inventory-delivery-v1`, `openmoat-inventory-v1` and OCSF 1.3.0. They are
defined once in `openmoat-protocol` (`formats.rs`), together with the gap reasons, the
witness request's layout and the remote approval verdict, so everything that leaves a
machine is named in one crate.

## Open items

These are known gaps and planned changes; each is done in its own change.

- **One event id and gap type.** Live delivery's `Gap` and `EventId` (in
  `openmoat-audit`) and the protocol's have the same JSON. Only `GapReason` is shared so
  far, because the audit log's `EventId` parses with the audit store's own error.
- **Local approval records.** The CLI's signed `remote::request::Request` and
  `remote::answer::Answer` are records kept on the machine, not Cloud messages. Only
  their `Verdict` is shared with the protocol. The `console` channel turns each
  `ApprovalAnswer` into such a record through the listener (ADR-181).
- **The inventory snapshot from `openmoat inventory`.** The CLI's inventory document uses
  the CLI's own types. A conversion to `InventorySnapshot` comes with the Cloud sink of
  `--deliver`.
- **A `Mask` over the audit log's masking.** An implementation of `Mask` over
  `openmoat_audit::KnownSecrets` comes with the Cloud sink.
- **A rename message.** A renamed computer's new name reaches Cloud only with the next
  enrolment for now.
- **The commands.** Built: `openmoat cloud enrol`, `cloud leave` and `cloud status`
  (enrolment and `machine-leave`) and the Cloud sink of `openmoat audit deliver`, with
  the readers of the `sessions`, `taint`, `identities` (repository and MCP server
  hashes, and with `share_names` the MCP server's name) and `usage` groups (ADR-167),
  at 1.2 `check_time` and `answers` (ADR-169), and at 1.5 the `console` approvals
  channel (ADR-181). Still to be built: `injected_input` taint steps,
  a repository's display name, and shadow matches
  ([ADR-155](../../docs/adr/ADR-155-team-bundles-from-cloud.md) decision 6).

## Version 1.1

[ADR-153](../../docs/adr/ADR-153-cloud-protocol-v1-1-opt-in-additions.md) adds, each as
an optional field or a new message, and each off until the Cloud sink's `share:` in the
machine's accepted `delivery.yaml` lists its group:

| Group | What it adds |
|---|---|
| `taint` | `MetadataEvent.taint`: `{kind, rule}` for a call that made its session stricter; `kind` is `secret_read`, `untrusted_content` or `injected_input` |
| `sessions` | `DecisionBatch.sessions`: a session's start or end, its cause from a closed list, `under_run` and `strict` |
| `usage` | `DecisionBatch.usage`: one per model a session used, with that model's (`ModelName`) token totals so far, so a resent batch counts nothing twice (ADR-167); a count the host does not report is absent, never zero |
| `identities` | `CallMetadata.repository` and `.repository_previous` (`RepositoryHash`), `.mcp_server` (`McpServerHash`), `InventorySnapshot.mcp.servers_hashed` |
| `team` | `MetadataEvent.shadow`, `InventorySnapshot.policy.team.pending_serial`, and the `team-apply-report` message |
| `local_state` | `InventorySnapshot.grants` and `.broker`: counts and booleans only |
| `check_diff` | the `check-diff-report` message, sent from CI |

`share_names: true` (which needs `identities`) adds `CallMetadata.names`: the
repository's path on its host and the MCP server's configured name, each a
`DisplayName` (1 to 100 characters: words of letters, digits, `_`, `@`, `+`, `~` and
`-` joined by single `.`, `/` or `:`), masked by the machine first; a name of another
shape is left out. `machine-leave` belongs to no group: leaving is always possible.

**Writing for a 1.0 receiver.** Every object refuses fields it does not define, so a
1.0 receiver would refuse a 1.1 field rather than half-read it. A 1.1 sender writing for
1.0 (`Message::written_for`) leaves out every field above and holds the new messages
(`Share::sends`) until the receiver reads 1.1. `Limit::limit` takes out what each group
that is off would add; a sink calls both before it sends.

**Repository hashes.** A repository is hashed under the repository key, never under
the organisation key, so CI can make the same hash without holding the organisation key:

```text
repository key  = HKDF-SHA-256(input key = organisation key,
                               salt = the organisation's repository salt (32 bytes),
                               info = "openmoat/ci/repository/v1")
repository hash = HMAC-SHA-256(repository key,
                               "openmoat-cloud-repository-v1\n" || identity)
identity        = the origin remote's host and path, lower-cased, without scheme,
                  user, password, port or ".git": github.com/acme/api
```

A remote without a host (a local path, `file://`) gets no hash; the working directory's
path is never hashed. MCP server hashes are HMAC-SHA-256 under the organisation key with
the prefix `openmoat-cloud-mcp-server-v1\n`. The crate's tests hold the derivation to
RFC 5869's first test vector and to a vector computed outside the crate.

## Version 1.2

[ADR-169](../../docs/adr/ADR-169-cloud-batch-v1-2.md) adds, each optional and each
off until its group is listed:

| Group | What it adds |
|---|---|
| `check_time` | `MetadataEvent.check_us`: how long the guard took to decide the call, in microseconds on a monotonic clock; absent for a row no guard decided |
| `answers` | `DecisionBatch.answers`: one `HeldAnswer` per held call answered or expired on the machine: `request` (`RequestHash`, HMAC-SHA-256 of the request id under the organisation key with the prefix `openmoat-cloud-request-v1\n`), `session`, `agent`, `channel` (`terminal`, `telegram`, `slack`, `console` or `other`), `outcome` (`approved`, `denied` or `expired`), `held_ms`, `answered_ms` and `rules`. No field names who answered. |
| `usage` | `SessionUsage.cache_write`: tokens written to a cache |

**Writing for an older receiver.** A 1.2 sender writing for 1.1 leaves out the three
fields above; writing for 1.0 it leaves out 1.1's too. `openmoat cloud enrol` asks once,
no by default, whether to list `sessions`, `usage`, `check_time` and `answers`.
[`v1/examples/decision-batch.v1-2.json`](v1/examples/decision-batch.v1-2.json) shows a
batch with every 1.2 field.

## Version 1.3

[ADR-172](../../docs/adr/ADR-172-inventory-protocol-1-3.md) adds to each agent of an
`InventorySnapshot`, each field optional:

| Field | What it is |
|---|---|
| `hook` | the state of OpenMoat's hook in the agent's hook file: `installed`, `missing`, `stale`, `unreadable`, `unapproved`, `fails_open` or `turned_off` |
| `hook_trust` | `trusted`, `not_trusted` (the agent asks a person to trust the hook first) or `not_applicable` |
| `liveness` | `ran`, `not_since_change` (the hook has not run since its file changed) or `unknown` |
| `hosted_mcp` | the Cloud's Hosted MCP entry in the agent's MCP file: `connected`, `missing` or `unknown`; absent when the Cloud runs no Hosted MCP server or the agent reads no MCP file |
| `mcp_pinned` | the agent's MCP server definitions the lock pins |
| `foreign_hooks` | other programs' hooks in the agent's files, when the machine can tell them apart per agent |
| `configs` | at most 16 `ConfigFile`s, one per file the agent's host spec names |

A `ConfigFile` carries `kind` (`hook_config`, `mcp_config`, `sandbox_config`, `plugin`,
`consent` or `system_settings`), `scope` (`user` or `system`), `file`, `moved`, `exists`,
`parse` (`ok`, `invalid`, `unreadable` or `absent`), `mcp_servers` (a count, for a file
that defines MCP servers), `openmoat_entry`, `managed_by` (`none`, `openmoat` or
`administrator`), `pin` (`pinned`, `drifted` or `not_pinned`), `modified_ms` and, with
the `identities` group on, `digest`.

- **No path.** `file` is the base name the host spec writes (`settings.json`,
  `.claude.json`), a `SpecFileName`: built only from a host spec's constant, 1 to 64
  letters, digits, `.`, `_` and `-`, never `.` or `..`, and never a `/` or `\`. A config
  directory moved by a variable or a recorded choice is said by `moved: true`, never by
  where it went. A project's files are not sent.
- **Keyed digest.** `digest` is HMAC-SHA-256 under the organisation key, with the
  prefix `openmoat-cloud-config-file-v1\n`, of the file's bytes as the policy lock
  digests them (a `ConfigDigest`). It says a file is the same as on other machines, or
  changed, and nobody without the key can confirm a guess of what is in it. It is sent
  only with `identities` on.
- **Edit times to the minute.** `modified_ms` is rounded down to the minute
  (`ConfigFile::minute`).
- **Sizes.** A snapshot lists at most 64 agents (`MAX_AGENTS`) of at most 16 files each
  (`MAX_CONFIGS_PER_AGENT`), and its edit times are on the minute; the sender and the
  receiver both check (`InventorySnapshot::validate`). A machine sends at most 64 KiB of
  JSON (`InventorySnapshot::encode`, `MAX_BYTES`); a typical one is 5 to 15 KiB.

**Writing for an older receiver.** `AgentState` refuses fields it does not define, so a
1.3 sender writing for 1.2 or older leaves out every field above (`Limit::before_1_3`).
A 1.2 receiver refuses a 1.3 message from its `v`, before reading the body.
[`v1/examples/inventory-snapshot.v1-3.json`](v1/examples/inventory-snapshot.v1-3.json)
shows six agents with every 1.3 field.

The approvals relay's messages are planned for 1.3 too (ADR-172 decision 1); until they
land, 1.3 adds only the inventory fields above.

## Version 1.4

Version 1.4 ([ADR-179](../../docs/adr/ADR-179-cloud-witnesses-its-machines-checkpoints.md))
lets the enrolled Cloud witness its machines' checkpoints. A witness checks a checkpoint
with the log's public key, which it must already hold: the witness request carries only
a signature and the key's 64-bit fingerprint in the origin, never the key.

- **`audit.verifier_key`** in the inventory: the public key that checks the machine's
  checkpoints, a C2SP `signed-note` verifier key, as `openmoat doctor` shows it:
  `openmoat.dev/audit/<16 hex>+<8 hex key id>+<base64 of 0x01 and the Ed25519 key>`
  (`AuditVerifierKey`). The name is the first 16 hex digits of the key's SHA-256 and the
  key id the first 4 bytes of `SHA-256(name || "\n" || 0x01 || key)`; a value whose name
  or key id is not the one its key gives is refused, so a key is never stored under
  another log's name. The schema's pattern checks the shape; the type checks the
  derivation too. Absent when the log has no signing key yet. It is a public key: nobody
  can sign with it. It belongs to no group of `share:`, since a Cloud that witnesses
  needs it and it says nothing about what agents did.

**Writing for an older receiver.** `AuditState` refuses fields it does not define, so a
1.4 sender writing for 1.3 or older leaves the key out (`Limit::before_1_4`). A 1.3
receiver refuses a 1.4 message from its `v`, before reading the body.
[`v1/examples/inventory-snapshot.v1-4.json`](v1/examples/inventory-snapshot.v1-4.json)
shows it. `compat/v1.3/` freezes 1.3's inventory.

**The witness request.** Its text does not change. A machine sends its token
(`Authorization: Bearer <machine token>`) on a witness request only when the witness URL
is on its enrolled Cloud's API: the same scheme, host and port as the API recorded at
enrolment, and a path under the API's own path, with no dot segment. Every other witness
receives no token.

## Version 1.5

Version 1.5 ([ADR-181](../../docs/adr/ADR-181-approvals-through-cloud.md)) lets a held
call be answered in the Cloud console.

- **`deny_only`** in `ApprovalRequest`: `true` when the machine will use no approval for
  this request, because part of the call's text was masked or cut. Cloud then offers Deny
  only. Left out when false. It belongs to no group of `share:`.
- **`ApprovalAnswers`** (`approval-answers`): `{ "v", "answers": [ApprovalAnswer, …] }`,
  what Cloud returns to `GET <api>/v1/approvals/answers`: the answers to the machine's
  open requests, one entry per member (`approver` is `console:<member id>`), possibly the
  same ones again on the next poll. An empty list is `"answers": []`. It carries no text
  and no group part. The machine counts different approvers itself when it asks for
  more than one (four eyes).

A request is sent with `POST <api>/v1/approvals/requests`; both requests carry the
machine token, only to the enrolled API (as for the witness, [Version 1.4](#version-14)).

**Writing for an older receiver.** A 1.5 sender writing for 1.4 or older leaves
`deny_only` out (`Limit::before_1_5`); a 1.4 receiver refuses `ApprovalAnswers` from its
`v`. The CLI's console channel refuses to open while Cloud reads a version before 1.5.
[`v1/examples/approval-request.v1-5.json`](v1/examples/approval-request.v1-5.json) and
[`v1/examples/approval-answers.json`](v1/examples/approval-answers.json) show them.
`compat/v1.4/` freezes 1.4's inventory.
