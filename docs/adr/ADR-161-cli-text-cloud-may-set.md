# ADR-161: The CLI text a Cloud may set

Status: accepted (an invariant; the verification-host warning is planned) · Date:
2026-12-04 · Decided by the maintainer · Builds on ADR-152 (enrolment), ADR-156 (the
answer names the account and the organisation), ADR-158 (private hosting)

## Context

A Cloud answers `openmoat cloud enrol` with text the terminal shows: the organisation's
name and the address where a person approves the machine (`verification_uri`). More
answers will follow (approvals, team bundles). A Cloud that could set any text the CLI
prints could reword a deny, hide a review prompt, or show a convincing page address on a
look-alike domain. That holds for Crocodile Labs' Cloud, for a privately hosted one, and
for anything that answers on the `--api` address.

Terms used below:

- **Shaped string:** a string the protocol type checks for length and characters before
  it is used (`openmoat-protocol`'s shapes), never markup and never a format string.
- **Verification host:** the host of the `verification_uri` an enrolment answer gives.

## Decision

1. **Only two pieces of Cloud text reach the CLI's output:** the organisation's display
   name and the verification host (with its path), each a shaped string the protocol
   checks. Every other line the CLI prints is the CLI's own.
2. **Never set by a Cloud:** every verdict line and review prompt; `openmoat why`; the
   `kernel-self` and other built-in denials; rule ids and their titles; the hook's answer
   to the agent; the names `openmoat` and `moat`; protocol constants. A Cloud's answer is
   data that the CLI words itself.
3. **The verification host is shown, not trusted.** The CLI prints the full address and
   the organisation name on their own lines. It warns (planned, protocol v1.1, additive)
   when the host's registrable domain is neither the `--api` host's nor in a list the
   enrolment answer's `verified_hosts` gives, so a privately hosted Cloud on
   `cloud.example.com` works with no setting, and a different domain is called out.
4. **Display only.** The organisation name never selects behaviour: no comparison of it
   decides anything.

## Consequences

- No Cloud setting, brand or plan can hide or reword a deny.
- A new message that carries text needs an ADR saying which of its strings may be shown
  and how they are shaped.

## Alternatives considered

- **Letting a Cloud localise or brand the CLI's messages.** Rejected: the messages are
  the security surface; a translation would come from this repository instead.

## Tests

The enrolment flow's tests (`crates/openmoat-cli/src/cloud/tests.rs`) print the name and
the address from a fake Cloud; the shapes are tested in `openmoat-protocol`.
