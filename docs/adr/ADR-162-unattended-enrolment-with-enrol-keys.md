# ADR-162: Unattended enrolment of CI runners and servers with enrol keys

Status: proposed, design only (no protocol or CLI change yet; the protocol change lands
with its own pull request and schema update) · Date: 2026-12-04 · Decided by the
maintainer · Builds on ADR-148 (the optional control plane), ADR-152 (device-code
enrolment), ADR-153 (protocol v1.1, additive), ADR-156 (the organisation key), ADR-158
(private hosting), ADR-161 (the CLI text a Cloud may set)

## Context

`openmoat cloud enrol <org>` is a person's command (AGENTS.md §7): it refuses without a
terminal, prints a code and waits while a person approves the machine in a browser.
A CI runner or a server has no person at a terminal, so it cannot enrol today. Such
machines are a large part of an organisation's fleet, and `openmoat policy check-diff`
already runs in CI.

Terms used below:

- **Enrol key:** a secret an organisation's administrator creates in Cloud, scoped to
  that organisation, a machine kind and optional labels, with an expiry and a use limit.
- **Machine kind:** `workstation` (a person's machine, today's only kind), `ci` (a
  short-lived runner) or `server`.

## Decision

1. **A new opt-in field, additive within v1.** `EnrolStart` gains `enrol_key` (a shaped
   secret, never logged) and `kind` (`ci` or `server`; absent means `workstation`). A
   Cloud that has not seen the key, or a key that is expired, used up, revoked or of
   another organisation or kind, answers with the same refusal and no detail.
2. **No device code with a key.** A valid key answers the enrolment directly with the
   machine token, as the device flow's final poll does. The key never becomes the
   machine's token, and it is never written to `delivery.yaml` or the audit log.
3. **The key reaches the CLI only from the environment or a file:**
   `openmoat cloud enrol <org> --kind ci --enrol-key-file <path>` or the
   `OPENMOAT_ENROL_KEY` variable, never a command-line value (which other processes and
   shell history can read). The terminal check is skipped only when a key is given; the
   parent-process check still refuses when an agent is among the parent processes, so an
   agent cannot enrol the machine it runs on into an organisation of its choosing.
4. **Never wider than a person's enrolment.** The same `share:` rules, metadata only by
   default, and the same never-widen check for a team bundle (ADR-155). A `ci` machine
   accepts no bundle that widens its policy without a person; it records and reports. A
   `ci` machine's token expires with the key's run limit, and `cloud leave` revokes it.
5. **Organisation key.** For `customer_held` organisations (ADR-156) the key is read
   from the same fixed system path or `--org-key`, and enrolment refuses without it, as
   for a person.
6. **Private hosting.** It works the same against any Cloud named by `--api`; an
   air-gapped CI fleet enrols to its own Cloud without reaching Crocodile Labs.

## Consequences

- CI runners and servers can enrol without a person, and the key is an organisation
  administrator's decision, auditable in Cloud.
- A stolen key enrols machines into its organisation until it expires or is revoked;
  the use limit, the kind scope and the expiry bound that, and Cloud lists the machines
  each key enrolled.
- A new message field means a schema change, frozen compatibility examples for the new
  minor version, and a `### Added` changelog line, in the implementing pull request.

## Alternatives considered

- **A long-lived machine token baked into CI secrets.** Rejected: it cannot be scoped
  to one kind or counted, and it would be the machine's identity forever.
- **OIDC workload identity (GitHub Actions' `id-token`).** Kept for later: it removes
  the stored key on providers that support it, but not on servers or self-hosted CI.

## Tests

None yet: design only. The implementing pull request adds protocol shape tests, examples,
a frozen-corpus entry, and end-to-end tests that the key is refused from argv and when
an agent is a parent process.
