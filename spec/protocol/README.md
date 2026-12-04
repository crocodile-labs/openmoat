# OpenMoat Cloud protocol, v1

This page describes every message an OpenMoat machine may send to OpenMoat Cloud, or
read from it. The decision behind it is
[ADR-152](../../docs/adr/ADR-152-cloud-protocol-v1.md); the code is the
`openmoat-protocol` crate (`crates/openmoat-protocol`).

**Status:** the messages, their schemas and their tests exist. No OpenMoat command sends
them yet. `openmoat cloud enrol`, the Cloud sink of `openmoat audit deliver` and the
Cloud approval channel are still to be built.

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
- **Organisation key:** the 32-byte HMAC key an organisation makes on its own side. A
  person installs it on each machine at enrolment. Cloud never receives it.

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

Every JSON message has a `v` field, `"major.minor"`; this version is `"1.0"`.

- Within a major version, a change only adds things: a new optional field or a new
  message. Nothing is removed, renamed or retyped. A change lands in this repository
  first, with an ADR, and is released before Cloud uses it.
- A receiver reads its own minor version and the one before it. A machine more than one
  minor version behind is told to upgrade, and it keeps enforcing its policy locally
  meanwhile.
- A sender one minor version newer than its receiver writes the receiver's version: it
  leaves out what that version lacks (`Version::negotiate`).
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
- the policy lock, the audit log and its newest checkpoint;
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
message carries an event of the log, only sizes, hashes and the signed checkpoint.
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
3. The person opens the URL on any device, signs in and enters the user code.
4. Meanwhile the machine sends `EnrolPoll` with the device code every `interval`
   seconds. Each `EnrolPollResult` status is one of:
   - `pending`: wait and poll again;
   - `slow_down`: wait the new interval it gives;
   - `denied` or `expired`: stop;
   - `enrolled`: the machine's id, its token and the API URL.
5. The machine stores the token owner-only under `~/.moat/delivery/`, where agents can
   neither read nor write it, and adds the Cloud sink to `delivery.yaml`. Every agent
   call is denied until a person accepts the new sink with `openmoat doctor --accept`.

The token is the machine's alone and can be revoked from the console. In the protocol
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
  their `Verdict` is shared with the protocol. The Cloud channel will turn an
  `ApprovalAnswer` into such a record.
- **The inventory snapshot from `openmoat inventory`.** The CLI's inventory document uses
  the CLI's own types. A conversion to `InventorySnapshot` comes with the Cloud sink of
  `--deliver`.
- **A `Mask` over the audit log's masking.** An implementation of `Mask` over
  `openmoat_audit::KnownSecrets` comes with the Cloud sink.
- **A rename message.** A renamed computer's new name reaches Cloud only with the next
  enrolment for now.
- **The commands.** Still to be built: `openmoat cloud enrol`, the Cloud sink, the Cloud
  approval channel, and `openmoat team update --from <url>`, whose decision is
  [ADR-155](../../docs/adr/ADR-155-team-bundles-from-cloud.md).
- **Version 1.1.** [ADR-153](../../docs/adr/ADR-153-cloud-protocol-v1-1-opt-in-additions.md)
  decides the next additions, each off until a machine's `delivery.yaml` turns its group
  on: taint steps, session start and end, model and token usage, repository and MCP
  server hashes, the team bundle's apply result, local-grant and secret-broker counts,
  the merge check's result, and `cloud leave`. None is in the crate yet; this page
  describes v1.0.
