# ADR-163: Enrolment from the onboarding page with a pairing code

Status: accepted · Date: 2026-12-10 · Decided by the maintainer · Amends ADR-152
decision 6.3 ("every agent call is then denied until the person accepts the new sink with
`openmoat doctor --accept`") for an enrolment started with `--pair` · Builds on ADR-117
(the possession gate), ADR-148 (the optional control plane), ADR-152 (device-code
enrolment), ADR-153 (protocol v1.1, additive), ADR-156 (the organisation key), ADR-161
(the CLI text a Cloud may set)

## Context

`openmoat cloud enrol <org>` signs a machine in with the device-code flow (RFC 8628): the
terminal opens a browser on Cloud's approval page and shows a code, the person checks
the code and approves, the terminal then shows what Cloud receives and asks
`Continue? [Y/n]`, and finally tells the person to run `openmoat doctor --accept`, which
re-pins the policy lock over the changed `delivery.yaml` so that sending can start.

A person who has just created a workspace is already signed in on Cloud's onboarding
page, in the browser they use. For them that path has five steps and two windows: the
browser the system opens is often not the signed-in one, the code is checked twice, the
privacy screen repeats what the onboarding page shows, and `doctor --accept` is a second
command whose output is about the lock, not about Cloud. Terms used below:

- **Onboarding page:** the page Cloud shows a signed-in person after creating a
  workspace, until the first machine is connected.
- **Pairing code:** a short code (`7KQM-4TXD`) that page makes for its signed-in person.
  It works once, for ten minutes.

## Decision

1. **The page shows one command.** `openmoat cloud enrol <org> --pair <code>`, with
   `--api <url>` for a Cloud of one's own. The CLI checks the code's shape
   (`XXXX-XXXX`, a `PairCode`) while reading the command line, before anything is sent.
2. **A new optional field, additive within v1.** `EnrolStart.pair_code`: 4 to 16
   uppercase letters, digits and `-`, absent without `--pair`, never in `Debug` output.
   Cloud answers `EnrolStarted` as before and the machine polls as before; the person
   approves on the onboarding page, which shows this machine's name (as the device page
   does) and what Cloud receives. Cloud refuses a start whose code is unknown, used or
   expired with an HTTP `4xx` other than `404` and no detail; the machine says the code
   expired and names both ways on (copy the command again, or enrol without `--pair` in a
   browser). `404` keeps its meaning: no such workspace.
3. **No browser, no question.** With `--pair` the CLI opens no browser, shows a wait with
   the time the code has left, and asks nothing: the person saw what is sent and
   approved it on the page. The privacy screen's `Continue? [Y/n]` stays for the browser
   way.
4. **The sink is accepted by the command, and only the sink.** After `enrolled`, the CLI
   keeps the token, the organisation key and the record as the browser way does, writes
   the Cloud sink (metadata only, full text off, every v1.1 group off) and then accepts
   that change itself, so sending starts at once:
   - only when `delivery.yaml`, before the sink was added, was the file a person last
     accepted (the lock pinned those bytes, or pinned it as missing). Otherwise the new
     file holds changes no one saw: nothing is accepted, the terminal says so and names
     `openmoat doctor`;
   - only `delivery.yaml`'s pin moves, to exactly the bytes the command wrote, read back
     and refused if anything changed them since. Every other pin stays: drift in the
     policy, a hook file or anything else is left for `openmoat doctor --accept`, and
     the terminal says `openmoat doctor` has other changes to review;
   - after the possession code when the gate is on (ADR-117), and recorded in the
     policy-change ledger, as every re-pin is.
5. **What does not change.** `cloud enrol` with or without `--pair` refuses to run
   without a terminal or with an agent among its parent processes (AGENTS.md §7), and the
   default policy denies it to agents (`kernel-self`). The API is the one the person
   named; Cloud's `api` is never used. The organisation key rules of ADR-156 apply. What
   the sink sends is fixed by the CLI, not by Cloud: turning on full text or a v1.1 group
   is a change to `delivery.yaml` that needs `openmoat doctor --accept`. `openmoat cloud
   leave` stops sending and revokes the token. Without `--pair` the browser way stays,
   with its question and `doctor --accept`.

## Consequences

- A person on the onboarding page connects a machine with one pasted command and one
  click; the machine reports at once.
- The local consent for this one change is the person's approval on the page plus their
  running the command at their terminal, not a local `y`. The terminal names the
  workspace it connected to, and `cloud leave` undoes it.
- Someone tricked into running an attacker's `--pair` command joins the attacker's
  workspace and sends it metadata. That is the class of running any command someone else
  supplied; the pairing code adds no reach beyond it: the sink is metadata only, and a
  Cloud cannot widen it.
- A code in shell history is used up by the first start and expires after ten minutes,
  so it cannot connect another machine later.
- An agent cannot reach the accepting step: the command refuses before any request when
  an agent is among its parents or there is no terminal.
- A Cloud that predates the field refuses a start that carries it (every object refuses
  fields it does not define); the expired message names the browser way, which works
  there.

## Alternatives considered

- **Keep `doctor --accept` after a paired enrolment.** Rejected: the person approved
  exactly this change on the page, and the extra command re-pins every drifted file,
  which is more than enrolment changed.
- **Run `doctor --accept` from `enrol`.** Rejected: it would accept a changed policy or
  hook file along with the sink, unseen.
- **Pass the token instead of a code.** Rejected: a token in shell history would be the
  machine's identity; a code is used once and expires.

## Tests

`crates/openmoat-protocol` (`tests/metadata.rs`: optional, absent when none,
shape-checked, hidden in `Debug`; the `enrol-start.paired` example; the schema),
`fuzz/fuzz_targets/cloud_client.rs`, `crates/openmoat-cli/src/cli/cloud.rs` (a bad code
is refused while the command line is read), `commands/cloud/tests/pair.rs` (the code is
sent, no browser, no question, the sink accepted and nothing else; a `delivery.yaml` with
changes no one accepted is left; refused and expired codes keep nothing; without
`--pair` the question and `doctor --accept` stay), `integrity/absent.rs` (only the
written bytes are pinned), and `tests/e2e/cloud.rs` and `human_only.rs` (end to end,
sending at once; refused without a terminal and under an agent).
