# ADR-152: Cloud protocol v1

Status: accepted, planned (nothing below is built yet) · Date: 2026-12-02 · Decided by
the maintainer · Builds on ADR-031 (signed packs), ADR-078 (remote approvals), ADR-081
(live audit delivery), ADR-110 (signed checkpoints), ADR-119 (team mode), ADR-142
(witnessed checkpoints), ADR-148 (the optional control plane), ADR-151 (repository
layout)

## Context

ADR-148 allows an optional control plane, Cloud, that receives only what the client
already knows how to send, and requires that everything the client sends to it or reads
from it uses a format documented in this repository (invariant 6). ADR-151 puts those
formats in a new public crate, `openmoat-protocol`, which the proprietary service may
use only in released versions.

Today the pieces exist one by one: delivery v1 (OTLP/HTTP and the signed webhook,
[DELIVERY.md](../DELIVERY.md)), inventory v1 (OCSF), team bundle v1 (ADR-119), C2SP
`tlog-witness` for checkpoints (ADR-142), and the Telegram approval messages
(ADR-078). None of them says what "metadata only" means, how a machine enrols, or how
an approval travels through a service. This ADR fixes all of it as one protocol, before
the client or the service implements it.

Terms used below:

- **Message:** one unit the client sends to Cloud or reads from it.
- **Metadata:** what tells a console that a call happened and how it was decided,
  without what the call did: no command text, no path.
- **Keyed hash:** an HMAC-SHA-256 of a value under a secret key. The same value gives the
  same hash under the same key, so a console can group equal commands; without the key
  nobody can test a guess against the hash.
- **Device-code flow:** a sign-in for a device without a browser (OAuth 2.0 Device
  Authorization Grant, RFC 8628): the command prints a short code and a URL, the person
  opens the URL elsewhere, signs in and enters the code, and the command receives a token.
- **Call digest:** ADR-078's request digest: a hash of everything OpenMoat decides a call
  on, so two calls with the same digest are the same call.

## Decision

1. **What it covers.** Every message that may leave a machine for Cloud, and every one
   the machine reads from it, and nothing else:
   - **decision events**, from `openmoat audit deliver` (ADR-081);
   - **inventory**, from `openmoat inventory --deliver` (ADR-119);
   - **checkpoints and witness requests**, from `openmoat audit checkpoint --witness`
     (ADR-110, ADR-142), in C2SP `tlog-witness`;
   - **enrolment**: the device-code exchange and the per-machine token;
   - **approval requests and answers** for held calls (ADR-078);
   - **team bundle fetch**, by `openmoat team update --from <url>` (ADR-119).

   A message not defined here is not sent. A new kind of message is a protocol change
   (decision 3).

2. **Where it lives.** In `crates/openmoat-protocol`. The Rust types are the definition;
   JSON Schemas are generated from them and committed, and tests check that every
   schema matches its type, that examples in the documentation parse, and that a
   message built by the client validates against its schema. A server in any language,
   Crocodile Labs' or another, can be built from the schemas.

3. **Versioning.** Every message carries a `v` field, `major.minor`. Within a major
   version, changes are additive only: a new optional field or a new message kind, never
   a removed, renamed or retyped field. The server accepts the current and the previous
   minor version. A new major version is a new ADR. A change lands in this repository
   first, as an ADR written as a request for comments (ADR-151 §5), and is released
   before the service uses it.

4. **Metadata only, the default.** A decision event sent to Cloud carries:
   - the agent, the host id, the tool kind and the verdict;
   - the ids of the rules that decided it;
   - the time and the session id;
   - a keyed hash of the command: an HMAC-SHA-256 under a per-organisation key that the
     machine holds and Cloud never receives. The key is made on the organisation's side
     and installed on each machine by a person at enrolment, owner-only under
     `~/.moat/delivery/`, where `kernel-self` keeps agents from reading it.

   It does **not** carry the command text, paths, host names, file contents, secrets or
   the environment. The local log keeps everything, for `why`, `replay` and `serve`.

5. **Full text, opt-in per machine.** A machine sends command text and paths only when
   its own accepted `~/.moat/delivery.yaml` says so for the Cloud sink. That file is
   pinned by the policy lock, so the switch needs `openmoat doctor --accept` by a person
   (ADR-148 invariant 5); Cloud cannot turn it on. Brokered secrets and the audit log's
   secret patterns are masked as for every sink.

6. **Enrolment.**
   1. A person runs `openmoat cloud enrol <org>` at a terminal, on its own: it is never
      part of `openmoat init` (ADR-151 §1), and agents are denied it (ADR-148 §4.2). It
      runs the device-code flow against api.openmoat.dev for that organisation.
   2. Cloud returns a **per-machine token**, revocable from the console. The client
      stores it owner-only in `~/.moat/delivery/`, where agents can neither read nor
      write it, and writes the Cloud sink into `delivery.yaml`.
   3. Every agent call is then denied until the person accepts the new sink with
      `openmoat doctor --accept`. Cloud cannot enrol a machine, add a sink or change
      where data goes.

7. **Approvals.** Cloud is one more approval channel in ADR-078's architecture, with the
   same rules. The machine sends the request: its id, the call digest, the expiry, the
   rule ids that held it, and the call's metadata (decision 4); the command text only
   when the machine sends full text (decision 5), so under metadata only the approver
   decides from the agent, the tool kind and the rules. The answer names
   the request id and the digest, and the approver; the machine's own listener accepts it
   only from an approver its signed settings allow, for a rule its own configuration lets
   be approved remotely, with as many different approvers as it requires (ADR-148
   §4.3), and records it signed under the machine's approval key, which never leaves
   the machine. The guard then checks it as in ADR-078: bound to the exact call digest,
   unexpired, used once. **The machine decides; Cloud only relays.** A `deny` is never
   sent for approval.

8. **Team bundles.** A bundle is signed by the customer's own key, on the customer's
   side (ADR-119, as packs are signed, ADR-031); Cloud stores and serves it and never
   holds that key. A machine fetches it with `openmoat team update --from <url>`, which
   then follows `team update`'s verify, never-widen and accept path unchanged. That
   command's own ADR (ADR-148 §4.4) is still to be written.

## Security properties

| Property | How the protocol keeps it |
|---|---|
| Cloud never decides a call | No message carries a verdict to the machine; approvals pass the machine's own checks (decision 7) |
| Cloud cannot widen a machine | Bundles are signed by a key Cloud does not hold and only narrow; an approval answers one held call, once |
| Cloud does not see what agents did, by default | Metadata only (decision 4); full text needs a person's `doctor --accept` on that machine |
| Cloud cannot test a guessed command against a hash | The HMAC key stays on the organisation's machines. Anyone holding it can: so can every enrolled machine, which already sees its own commands |
| A stolen machine token cannot change the machine | It can send false events in the machine's name; it reads nothing back but approvals for that machine, which still pass the machine's checks; it is revocable, and a forged chain shows against the machine's own checkpoints (ADR-110, ADR-142) |
| Anyone can run a compatible server | The schemas and their tests are public in `openmoat-protocol` (decision 2) |

## Consequences

- Equal commands hash equal across an organisation's machines, so a console can count
  and group them without reading them. Equality is itself a little information: two
  machines ran the same command.
- Rotating the organisation's HMAC key makes old and new hashes incomparable. That is
  accepted.
- Two minor versions on the server let machines upgrade at their own pace; a machine more
  than one minor version behind is told to upgrade, and keeps enforcing locally.
- The client's metadata-only delivery setting (ADR-148 §4.1) is built to this
  definition and is usable with any sink, not only Cloud.
- Under metadata only, an approver in the Cloud console does not see the held command.
  A team that approves through Cloud turns on full text for those machines, or keeps
  approving on the machine or through a channel that shows the text (ADR-078).

## Tests

None in this ADR: it changes no code. `openmoat-protocol` brings the schema tests of
decision 2, and each client change brings the tests ADR-148 lists, plus: a metadata-only
event carries none of the fields decision 4 excludes; the HMAC key file is denied to
agents; a message with an unknown major version is refused.
