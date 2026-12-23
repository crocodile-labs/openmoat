# ADR-173: The Cloud sink raises its protocol version when Cloud reads a newer one

Status: proposed · Date: 2026-12-21 · Decided by the maintainer · Builds on ADR-152,
ADR-153, ADR-169, ADR-170, ADR-172

## Context

`openmoat cloud enrol` records the protocol version of Cloud's enrolment answer in
`cloud.enrolment.json` (`protocol`). The Cloud sink writes every message for that version
(ADR-169 decision 1): the decision batches and, since ADR-172, the inventory snapshot. Nothing
ever updated the record. A machine enrolled while its Cloud read 1.2 kept leaving out 1.3's
inventory fields (each agent's hook state, trust, liveness and config files) after the Cloud
was upgraded to read 1.3, and would keep leaving out every later minor version's fields the
same way. The only way out was to leave and enrol again.

Cloud's discovery document (ADR-170, `GET <api>/v1/discovery`) is already asked with no
token and read by every machine that runs `openmoat cloud mcp connect`, and older machines
ignore fields they do not know.

## Decision

1. **Discovery names the version Cloud reads.** `Discovery` gains an optional `protocol`,
   the newest message version the Cloud reads, written as `"1.3"`. The document's own
   `version` stays 1: the field is additive, an older machine ignores it, and a document
   without it reads as before. A Cloud that names none changes nothing.

2. **The sink raises the record, and only raises it.** Before a Cloud sink's run reads the
   record, while the recorded version is below this build's (`CURRENT`), the sink asks the
   discovery document of the API it sends to, with the client audit delivery uses. When
   Cloud names a newer version, the record becomes the newest both sides read
   (`CURRENT.negotiate(cloud)`): never above this build's, never across a major version.
   It is written back owner-only by the same writer as enrolment (`Record::save`). An older
   version, the same version, no version, an answer that does not read, or no answer
   leaves the record as it was. The record is never lowered automatically; a person who
   must go back leaves and enrols again.

3. **When.** A run no person asked for asks at most once a day: the sink's state keeps when
   it last asked (`protocol_asked_ms`), set whether the answer read or not, so a Cloud that
   does not answer is not asked on every run. A person's `openmoat audit deliver flush` or
   `openmoat inventory --deliver` asks at once, so a person who just upgraded Cloud sees the
   effect. A record at this build's version is never asked about.

4. **Never in the way of a delivery.** The refresh never fails a run and changes no
   decision field of the sink's state. A failure is the outcome of the step; the run goes on
   with the version it had. The request is bounded by the discovery client's timeout, and
   is made at most once a day by runs no person asked for.

5. **Shown where the version already is.** `openmoat cloud status --format json` reads the
   record, so its `protocol` is the raised version.

## Security

- **Raising is safe.** The sink's `share:` groups, which a person accepted with
  `openmoat doctor --accept`, still decide what is sent (ADR-153). A newer version adds only
  fields inside those groups, or fields of no group that the version defines as always sent
  (ADR-172 decisions 4 and 5), each reviewed in its own ADR. A Cloud cannot turn on a group
  by naming a version.
- **Lowering is never automatic.** A Cloud's answer cannot make a machine write an older,
  less checked form of a message, and a stale or replayed answer naming an old version
  cannot undo a newer one. Cloud also cannot raise the machine past what this build writes:
  the version comes from `negotiate`, whose result is at most `CURRENT`.
- **No token is sent.** The discovery request carries no `Authorization` header and no
  cookie: it is the same request `openmoat cloud mcp connect` makes. It goes only to the API
  the sink already sends to, which the person named at enrolment (Cloud cannot choose it),
  through the same client: https, plain http only to this machine in a debug build, no
  link-local or metadata addresses.
- **What a hostile Cloud can do** is name the newest version this build writes, which it
  could already have done at enrolment. It gains no data a person did not accept.

## Consequences

- A machine enrolled while Cloud read an older version sends the newer version's fields
  within a day of Cloud's upgrade, or at once after a person's `audit deliver flush` or
  `inventory --deliver`, without enrolling again. The same holds for every later minor
  version.
- A Cloud must name `protocol` in its discovery document for machines to raise; until it
  does, nothing changes.
- A Cloud that is downgraded to read an older version refuses the newer messages a machine
  sends (ADR-169 decision 1) until the person leaves and enrols again. A downgrade is rare,
  and an automatic lowering would let any answer weaken a machine.
- One more request a day per enrolled machine whose version is behind; none once it has
  caught up.
