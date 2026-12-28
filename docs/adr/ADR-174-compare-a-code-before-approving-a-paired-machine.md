# ADR-174: Compare a code before approving a paired machine

Status: proposed · Date: 2026-12-28 · Amends ADR-163
decisions 2 and 3 (what the terminal and the page show for `--pair`) · Builds on ADR-152
(device-code enrolment)

## Context

With `openmoat cloud enrol <org> --pair <code>` (ADR-163) the first machine that sends the
pairing code claims it. ADR-163 left the approval to the person on Cloud's onboarding page,
but the terminal showed nothing to compare with that page, and the protocol did not say
that a claim alone must not approve. A Cloud that approves on the claim enrols whoever runs
the code first: someone who reads it off a screen, a screenshot or a shared terminal gets a
machine token and, for a `cloud_held` organisation, the organisation key, in the person's
name.

`EnrolStarted` already carries a `user_code` for every sign-in, made by Cloud after the
claim and known only to the terminal that started it. The browser way shows it on both
sides for the same reason (RFC 8628 5.4).

## Decision

1. **The terminal shows it.** With `--pair` the CLI prints `Your code` with
   `EnrolStarted.user_code` and this computer's name, as the browser way does, and says to
   approve only if the onboarding page shows the same.
2. **The page shows the same, and a person answers.** Cloud shows, on the page that made
   the pairing code, the `user_code` and `hostname` of the machine that claimed it, with
   approve and deny. It approves only on that signed-in person's answer, never because the
   code was claimed. Until then a poll answers `pending`: no token, no organisation key.
3. **A refused start says what it may mean.** When Cloud refuses the pairing code, the
   terminal adds that a machine the page now asks about is not this one and is to be denied.
4. **No message changes shape.** The field exists since v1.0; only what is shown changes, so
   the protocol version stays.

## Compatibility

| Machine | Cloud | Result |
|---|---|---|
| with this ADR | with this ADR | the person compares the code and the name, then answers |
| older | with this ADR | the page still waits for the person's answer; the terminal shows no code, so the page has nothing to be compared with and says to update OpenMoat |
| with this ADR | older, approves on the claim | the terminal shows a code the page does not; the protection is Cloud's to add |

## Consequences

- One click and one comparison more than approving on the claim.
- A person who approves without comparing can still enrol someone else's machine, as in the
  browser way. The computer's name is whatever that machine sent, so the code, which Cloud
  makes, is the part to trust.

## Alternatives considered

- **Bind the code to the browser's own computer.** A web page cannot learn which computer it
  runs on, and the command is also meant for another machine, such as a server.
- **A new field for the code.** `user_code` is already there, unused by the paired way.
- **Type the terminal's code into the page.** Harder to approve unread, but it is the browser
  way with one more code; that way stays for whoever wants it.

## Tests

`commands/cloud/tests/pair.rs` (the code, the name and the refusal's advice),
`tests/e2e/cloud/pair.rs` (the same from the binary).
