# ADR-168: Paused delivery sinks try again hourly, and pairing sends at once

Status: accepted · Date: 2026-12-16 · Amends ADR-081 Decision 3 ("a person runs
`openmoat audit deliver flush` to deliver now, which also resumes a paused sink") and its
error table ("only a person's `flush` resumes it") · Builds on ADR-152 (the Cloud
protocol) and ADR-163 (enrolment from the onboarding page)

## Context

Live audit delivery (ADR-081) has no daemon. After each agent call the guard starts
`openmoat audit deliver flush --background` detached; that run sends each sink the events
after its cursor. Answers that may pass (a network error, `408`, `429`, most `5xx`) wait
5 s, doubling to 15 min. Every other answer (`3xx`, `400`, `401`, `403`, `404`, a refused
address) pauses the sink, and until now only a person's `openmoat audit deliver flush`
resumed it.

That rule made sense for a SIEM a person set up by hand and watches. It does not fit a
machine paired with OpenMoat Cloud, where nobody is expected to run a delivery command
at all:

- A refusal is often temporary in practice: a Cloud deployment that answers `404` for a
  minute, a proxy in front of a collector that answers `403` while it is reconfigured,
  a token an administrator rotates on the server side and restores. After any of them the
  machine stayed silent for good, and the console showed it as gone.
- Nobody on the machine sees the pause unless they run `status`.

Pairing had a similar gap. `openmoat cloud enrol --pair` (ADR-163) accepts the Cloud
sink and says "Sending decision metadata now", but the first batch left only at the next
agent call.

## Decision 1: a pause lasts an hour, then one try

A refusal sets the sink's `next_attempt_ms`, the same field the backoff after a failure
already sets, to one hour from now plus up to a fifth more (up to 12 minutes) from the
operating system's random source. The sink keeps its `paused` reason for `status`.

`State::due` no longer treats a paused sink as never due: a sink is due when its
`next_attempt_ms` has passed, whether it waits after a failure or after a refusal. So the
guard's hold file (`delivery/hold`, the earliest time any sink is due) now holds the guard
off until the paused sink's hour is over, instead of ignoring the paused sink.

When the hour is over, the next background run sends the sink the same events it was
refused, once:

- accepted: the cursor moves, the pause and the failure count are cleared, as after any
  accepted request;
- refused again: the sink pauses for another hour from then; nothing else is sent;
- a failure that may pass: the usual backoff from the failure count.

No new state, file, field or timer: the hourly try reuses `next_attempt_ms`, `due()`,
the hold file and the lock that already allow one run at a time.

## Decision 2: a person's flush still tries at once

`openmoat audit deliver flush` tries every sink now and lifts any pause, as before. It is
no longer needed to recover from a pause; the documentation says so.

## Decision 3: the cursor moves only on accept

Unchanged from ADR-081 and restated because the retry depends on it: a refusal never
moves the cursor, so the try after the hour sends the same events, and nothing the
machine recorded while paused is lost. The backlog bound (`max_backlog`, ADR-081
Decision 2) still applies while the sink is paused, and a skip is recorded and sent as a
gap, as before.

## Decision 4: status says when the next try is

`openmoat audit deliver status` prints a paused sink as

```
   paused: HTTP 401 · tries again at 2026-12-16 15:02:11 UTC
```

and, once that time has passed and no hook call has come yet, `paused: HTTP 401 · tries
again at the next hook call`. `openmoat cloud status` shows the same on its `Paused` line,
and its JSON gains the additive `sink.next_try_ms` while paused. A refused machine token
keeps its own wording there (revoked or expired, leave and enrol again).

## Decision 5: pairing starts the first run

After `openmoat cloud enrol` succeeds, and only when `delivery.yaml` is then honoured
(the `--pair` path accepted the sink, ADR-163), the command starts the same detached
background run the guard starts (`delivery::kick`). The kick never fails and never
waits: if the process cannot start, the next agent call starts it as before, and
`enrol`'s result and exit code do not change. Without `--pair` the sink is not accepted
until `openmoat doctor --accept`, so nothing is started; a run then would only be refused
and hold the guard off for five minutes.

## Threat model

What could an hourly retry of a refused request do that a permanent pause did not?

- **More data to the endpoint.** The retry goes to the same URL, with the same
  credentials, that a person accepted in the pinned `delivery.yaml` (ADR-081 Decision 4);
  a refusal never changes the destination. It carries the events the endpoint was
  already entitled to receive, masked again before sending. An agent still cannot
  change the configuration: drift denies every call and nothing is sent.
- **A revoked or expired Cloud token.** The machine sends one request an hour with that
  token, Cloud answers `401` each time, and the sink pauses again. Cloud accepts
  nothing, the cursor does not move, and no other request is made. The token is no more
  exposed than before: it was already sent on every request, to the same server over
  TLS, and the server already knows it was revoked. `openmoat cloud leave` stops it.
- **Load on the server.** At most one request per sink per hour per machine, spread by
  up to 12 minutes of jitter so a fleet refused at once (a Cloud outage answering `404`)
  does not come back at once. A run is also limited to one at a time by `run.lock` and
  by the hold file, so a burst of agent calls cannot multiply it. Before this change a
  person's `flush`, run by hand or by a script, had no such bound.
- **A server that refuses on purpose to stop the machine.** It still can: each try is
  refused and nothing more is sent. The retry only removes the need for a person on the
  machine to notice and run a command once the server accepts again.
- **The guard's path.** Unchanged: the guard still sends nothing and reads at most the
  hold file; the hourly try happens in the detached background run.

## Consequences

- A machine paired with Cloud, or with any sink, keeps delivering with nobody running a
  command: a temporary refusal costs at most about an hour of delay, and the events
  recorded meanwhile are delivered on the first accepted try.
- A sink that is refused for good (a wrong URL, a revoked token) gets one request an
  hour until a person fixes the configuration or leaves Cloud. `status` shows the reason
  and the time of the next try.
- A state file written by an earlier release with a pause has no hour set; the first
  background run after the upgrade tries it once, and a refusal then sets the hour.
- The hourly try still needs a run to start: an agent call, `cloud enrol --pair`, or a
  person's `flush`. A machine where no agent runs sends nothing new, as before (ADR-081).
- Tests: `delivery/state/tests.rs` (`a_pause_expires_after_an_hour_and_a_new_refusal_pauses_again`),
  `delivery/flush/tests.rs` (`a_refusing_sink_tries_once_an_hour_and_a_person_s_flush_at_once`),
  `delivery.rs` (the hold covers a paused sink), `commands/cloud/tests.rs` (the
  `Paused` line), and end to end `tests/e2e/deliver.rs`
  (`a_paused_sink_tries_again_by_itself_after_an_hour`,
  `a_person_s_flush_resumes_a_paused_sink_at_once`) and `tests/e2e/cloud/pair.rs` (the
  run `enrol --pair` starts).
