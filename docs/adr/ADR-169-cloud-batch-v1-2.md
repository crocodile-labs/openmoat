# ADR-169: Protocol v1.2: check time, held answers and cache writes, and enrol's analytics question

Status: proposed · Date: 2026-12-17 · Decided by the maintainer · Builds on ADR-081, ADR-152,
ADR-153, ADR-163, ADR-167; amends ADR-152 decision 3 and ADR-163 §3

## Context

ADR-167 gave the Cloud sink readers for protocol v1.1's groups: session starts and ends,
taint steps, repository hashes, and Claude Code's token totals per session and model. A
workspace's analytics need three things v1.1 has no field for:
- how long OpenMoat took to decide each call;
- how held calls were answered, through which channel, and how fast;
- of a model's input tokens, how many were written to the prompt cache. ADR-167's totals
  count them inside `input`, so a page cannot price them apart.

There is also no way to turn the groups on at enrolment. A sink `openmoat cloud enrol` writes
shares nothing (`share: []`), and the only way to share more is to edit `delivery.yaml`.

What the machine holds today:
- **Check time.** Every audit event carries `latency_us`, the guard's decision time, measured
  with `Instant`, a monotonic clock (`guard/record.rs`). It is in the hash chain and in the
  delivered record. Writers that decide no call record 0: the approvals listener and
  delivery's own rows.
- **Answers.** `openmoat approvals listen` records an audit row for each answer and each
  expiry. The row's reason names the approver's id on the channel. Nothing records the
  request's own fields beside it: the held time, the rules and the channel.
- **Cache writes.** Each line of Claude Code's transcript gives
  `cache_creation_input_tokens` beside `input_tokens`. ADR-167's reader adds the first into
  `input`.

## Decision

1. **Protocol v1.2, additive.** Within a major version, a receiver now reads its own minor
   and every older one, because an older message is always a valid newer one. A sender
   writes the receiver's minor when the receiver is older, by leaving out what came after it.
   This amends ADR-152 decision 3 ("the current and the previous minor"), which would have
   cut off a Cloud at 1.0 as soon as machines moved to 1.2. A newer minor and another major
   are still refused. `Message::written_for` takes out 1.2's fields for a 1.1 receiver, and
   1.1's and 1.2's fields for a 1.0 receiver. Each new field is optional, and each is also
   behind a group of `share:`.

2. **Cache writes (with group `usage`).** `SessionUsage.cache_write` is, of `input`, the
   tokens written to a cache. `input` keeps counting them, as at 1.1, so a 1.1 reader's totals
   do not change. Like ADR-167's other counts it is a running total per session and model.
   The reader's saved state gains the field without a default: a state saved before it does
   not read, and the transcripts are read again from the start, so the total covers the
   whole session. A resent total counts nothing twice.

3. **Check time (group `check_time`).** `MetadataEvent.check_us` is the event's `latency_us`
   in microseconds. It is absent when the value is 0, as for rows no guard decided. Older
   records carry the same column, so no audit migration is needed.

4. **Answers given on the machine (group `answers`).**
   - *Where they are kept.* The approvals listener records each answer and each expiry
     beside its audit row: table `held_answers`, audit schema 17. The answer is written in
     the row's own transaction, outside the hash chain, as the package marks and ADR-167's
     session marks are. A row holds the request's id, the channel's registered name, the
     outcome, the held time and the rules.
   - *What is sent.* Each `HeldAnswer` carries:
     - the request as a keyed hash (`RequestHash`, domain `openmoat-cloud-request-v1`);
     - the session hash and the agent;
     - the channel from a closed list: `terminal`, `telegram`, `slack`, `console`, or `other`
       for any other name;
     - the outcome: `approved`, `denied` or `expired`;
     - `held_ms` and `answered_ms`, the time of the answer's own event;
     - the rule ids.
   - *What is never sent.* The approver's id on the channel. The channel is all Cloud learns
     of who answered. A refused answer (someone who is not an approver, a forged button, an
     answer after expiry) is no answer and records none.
   - *Scope.* Answers in the agent's own prompt never reach OpenMoat and are not counted.

5. **Consent: one question at enrolment.** Every group is still off until its name is in the
   sink's `share:`, and a change to `delivery.yaml` still takes `openmoat doctor --accept`
   (ADR-153).
   - *The question.* `openmoat cloud enrol` asks one question, `Share analytics? [y/N]`. No
     is the default, and only `y` or `yes` answers yes. On yes, the sink it writes lists
     `share: [sessions, usage, check_time, answers]`: never `taint`, `identities`, names or
     full text, which stay an edit of the file.
   - *With `--pair`.* This is the one question `--pair` asks, which amends ADR-163 §3 ("no
     question"). With no terminal to answer on, it takes its default, no. A sink `--pair`
     accepts is therefore metadata only unless the person typed yes at the machine.

## Threat model

| Threat | Defence |
| --- | --- |
| An answer identifies the approver | No approver field exists. The channel is a closed list, and the request id is a keyed hash. Unknown fields are refused by the types and the schema. |
| A Cloud at 1.0 or 1.1 rejects the batch | `written_for` strips 1.2's fields, and contract tests check each receiver. |
| Cache writes are counted twice in a price | `input` counts them and `cache_write` says how many of `input` they are; a page subtracts, it never adds. |
| A reader upgrade loses the cache writes already read | A state saved before the field does not read; the transcripts are read again from the start. |
| A machine shares analytics without consent | Groups stay off unless listed. The enrol question defaults to no and accepts only `y` or `yes`. A pair run with no terminal answers no. |
| The held answers table is forged locally | It is outside the chain, like the package marks. Whoever writes the audit database can also write its rows. The answers are analytics, never a decision input, and each row is bound to an event that is in the chain. |

## Consequences

- Cloud can show check-time percentiles, answers by channel with their times, and token cost
  with cache writes priced apart, for machines that said yes.
- A Cloud at 1.0 or 1.1 keeps working with machines at 1.2.
- The audit database moves to schema 17. An older build refuses to open it, as for every
  schema step.
