# ADR-181: Held calls answered through OpenMoat Cloud

Status: proposed · Date: 2026-12-30 · Builds on ADR-078, ADR-093, ADR-148, ADR-152,
ADR-157, ADR-169, ADR-173, ADR-179

## Context

A call the policy holds for review can be answered from a phone through an approvals
channel (ADR-078): the guard writes a request signed with the machine's approval key,
`openmoat approvals listen` shows it to the allowed approvers, and an answer becomes a
file signed with the same key that the guard uses once. ADR-152 decision 7 says OpenMoat
Cloud may become such a channel: Cloud shows the held call to the members who may answer
it and relays one answer for one exact call. The machine still decides. Cloud never allows
by itself, and nothing on the machine listens for Cloud.

Teams want two more things that the phone channel does not have. Four eyes: a call runs
only after two different people approved it, so one taken-over account cannot run it
alone. And metadata only: a team that sends Cloud no command text (ADR-158) must still be
able to answer, at least with a deny.

## Decision

1. **A channel named `console`.** The Cloud console is one more channel in the registry
   (`remote/channels/console.rs`), connected with `openmoat approvals connect console` and
   listened on by the same `openmoat approvals listen`. It has no secret of its own: it
   opens only on a machine enrolled with `openmoat cloud enrol` whose Cloud sink a person
   accepted, and it uses that enrolment. `openmoat cloud leave` revokes the token and so
   stops the channel. Off unless connected, as every channel is.

2. **What is sent.** A channel spec can say that it relays whole requests (`relays`). For
   such a channel the listener hands each held call over once (`Channel::relay`) instead
   of sending a prompt to each approver. The console sends it as the protocol's
   `ApprovalRequest`, `POST /v1/approvals/requests`:
   - the machine, the request id, the call digest, the times and the rule ids;
   - the call as `CallMetadata`: the agent, the tool kind, and the session and the action
     as keyed hashes under the organisation key, equal to the ones in the delivered
     events;
   - the call's text, masked by the audit log's patterns, only when the Cloud sink says
     `full_text: true`;
   - `deny_only: true` when the machine will not use an approval for it (part of the text
     was masked or cut, as for every channel);
   - limited by the sink's `share:` and written for the protocol version Cloud reads.
   To carry the call's metadata, the signed request file now keeps the call's action,
   masked as the audit log masks it.

3. **How an answer comes back.** The listener polls; nothing listens on this machine.
   While a request it sent is open, it asks `GET /v1/approvals/answers` every few seconds
   (the listener's existing pause) and reads one `ApprovalAnswers`: Cloud's list of
   answers to this machine's open requests, each an `ApprovalAnswer` naming the request
   id, the call digest, the verdict and the approver `console:<member id>`. Cloud may give
   the same answers again on every poll; the channel hands each one to the core once.
   The guard's wait for an answer is the existing bounded wait (ADR-093): no new timeout.

4. **How it is checked on the machine.** Each relayed answer goes through the same core
   as a button press, and the checks do not depend on Cloud:
   - the request id names a request this machine signed with its approval key, still
     waiting, and not answered before;
   - the answer's call digest is that request's, compared in constant time; an answer
     for another call is refused and recorded as refused;
   - the approver is on the machine's allowlist (`openmoat approvals allow
     console:<member id>`);
   - the request has not expired;
   - an approval of a deny-only request is refused;
   - the listener then writes the answer signed with the machine's approval key, and the
     guard uses an approval once (the `used` marker), for that one call only.
   The machine token goes only to a URL on the enrolled API (scheme, host, port and a path
   under it), with the matcher of ADR-179 (`CloudCredential::bearer_for`), over the same
   client every request to Cloud uses.

5. **Four eyes on the machine.** The settings gain `approvals_needed`, 1 to 3. A channel
   spec names its default; the console's is 2, Telegram's 1, and `openmoat approvals
   require <n>` changes it (lowering it asks for the authenticator code when the gate is
   set up, ADR-117). The listener counts approvals per request from different allowed
   approvers and writes the answer only when there are enough; it names them all
   (`approver` and `also`). The guard counts again before it uses an approval and refuses
   one that names fewer different allowed approvers than the settings ask for, so a
   listener started under an older setting, or a file put there by hand, does not run a
   call. A deny from any one approver denies. On the wire four eyes is nothing new: two
   `ApprovalAnswer` entries for the same request from two members.

6. **What Cloud enforces, not the machine.** Who a member is, that they hold the
   `approvals.answer` permission, and that nobody answers their own held call are
   Cloud's checks: the machine sees an approver id, not a person. The machine's own
   checks above hold whatever Cloud does.

7. **Offline and timeout.** When Cloud cannot be reached, a request is not marked sent
   and is handed over again on the next round; a failed poll is an error the listener
   logs and backs off from (as for every channel). Nothing is approved meanwhile: the call
   stays held and the agent's person can still allow it at the terminal (`openmoat allow
   <call-id>`). A request expires on the machine after the settings' expiry whatever
   Cloud shows.

8. **Protocol v1.5.** `ApprovalRequest` gains `deny_only` (left out when false, and
   cleared for a receiver older than 1.5), and there is a new message `ApprovalAnswers {
   v, answers }`. The console channel refuses to open while Cloud reads a version before
   1.5. Older receivers are otherwise unchanged.

## Cloud's contract

| Call | Body | Answer |
| --- | --- | --- |
| `POST <api>/v1/approvals/requests`, `Authorization: Bearer <machine token>` | one `ApprovalRequest` (schema `approval-request`, v1.5 or the version Cloud reads) | any `2xx`; `401` when the token is not accepted |
| `GET <api>/v1/approvals/answers`, `Authorization: Bearer <machine token>` | none | `200` with one `ApprovalAnswers` (schema `approval-answers`): the answers to this machine's requests that are still open, approver `console:<member id>`, possibly repeated; `{"v":"1.5","answers":[]}` when there is none |
| `POST <api>/v1/machines/check` | empty | `2xx` when the token is accepted (used by `openmoat approvals test`) |

Cloud shows a request only to members of the machine's organisation holding
`approvals.answer`, keeps a member from answering a call held on a machine enrolled by
them, and returns an answer only to the machine whose request it answers.

## Threat model

| Threat | What stops it |
| --- | --- |
| A compromised Cloud approves a call the machine did not hold | The listener answers only requests this machine signed and still holds; the answer must name that request's call digest; the guard uses an answer signed with the machine's key, once, for that call only. |
| A compromised Cloud approves a call the machine did hold | Not stopped: Cloud is trusted to say who approved, as Telegram's server is (ADR-148). Bounded by the allowlist, the rule the call matched, the expiry, single use, and four eyes only if Cloud cannot make up two allowed member ids, which a compromised Cloud can. Approvals are refused for deny-only requests. |
| A compromised Cloud denies or delays | Possible, as for any channel; the person at the terminal can still allow the call. |
| A replayed answer | The request is forgotten once used; an answer for a used, answered or expired request is refused; the `used` marker stops a second guard. |
| An answer for another machine or organisation | Its request id is not one this machine signed, so it answers nothing; an approver id not on this machine's allowlist is refused. |
| One taken-over member account | With four eyes it cannot approve alone; a deny from it denies. |
| The machine token sent elsewhere | Sent only to a URL under the enrolled API; an error names the endpoint, never the token. |
| An approver sees a secret | Only masked text, and only under `full_text: true`; otherwise keyed hashes. |

## Consequences

- A team can answer held calls in the console, with four eyes by default, without a
  Telegram bot and without an inbound port.
- `approvals listen` (or its service) must run for answers to arrive, as for every
  channel.
- Approvals are as strong as Cloud's member checks: ADR-148's per-approver signatures,
  which would let the machine check who approved without trusting Cloud, are not built
  here.
- Every request file now carries the masked action; old request, answer and settings
  files still verify, as the new fields are left out when empty.
