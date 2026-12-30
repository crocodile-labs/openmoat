# ADR-179: Cloud witnesses its machines' checkpoints

Status: proposed · Date: 2026-12-29 · Decided by the maintainer · Builds on ADR-110,
ADR-142, ADR-152, ADR-153, ADR-158, ADR-169, ADR-172

## Context

A machine signs checkpoints of its audit log with its own Ed25519 key (ADR-110): a C2SP
`signed-note` over a `tlog-checkpoint`, whose origin and key name are
`openmoat.dev/audit/<first 16 hex of SHA-256(public key)>`. `openmoat audit checkpoint
--witness <url>` asks a C2SP `tlog-witness` witness to cosign it (ADR-142), and ADR-152
lists Cloud as one more witness. Three things stop OpenMoat Cloud from being that witness
for the machines enrolled in it:

- **Cloud never receives the log's public key.** A witness verifies the note with a key it
  already holds; C2SP answers `403` when no signature by the log's known key verifies. The
  request carries a signature and the key's 64-bit fingerprint in the origin, never the
  key, and an Ed25519 key cannot be recovered from a signature. Enrolment carries no audit
  key, and the inventory's `AuditState` has only `events`, `checkpoint_size` and
  `checkpoint_holds`.
- **The witness request carries no credential.** `audit_witness::over` posts with no
  header besides the request's head, so Cloud cannot tell which enrolled machine, and so
  which organisation, a log belongs to. Trusting the first key seen is impossible (the key
  is not in the request), and trusting the 64-bit fingerprint alone would let anyone who
  can sign any note claim a log.
- **`openmoat-audit` cannot make a cosignature in public.** It exposes everything a
  witness checks (`VerifierKey::parse`, `Checkpoint::open`, `verify_consistency`,
  `WitnessKey`, `cosignatures`), but the function that signs a cosignature line is behind
  its `test-support` feature, for its test witness. A witness service would have to write
  the C2SP message format again.

## Decision

1. **Cloud witnesses only its own enrolled machines.** This ADR adds what the public
   crates need for that; Cloud's own service (its route, storage and answers) is Cloud's
   decision and is not part of this repository. Cloud is never an open witness for any log.

2. **Protocol v1.4: the verifier key in the inventory.** `V1_4`, and `CURRENT = V1_4`.
   `AuditState` gains one optional field, `verifier_key`, an `AuditVerifierKey`: the text
   `openmoat-audit`'s `VerifierKey` prints,
   `openmoat.dev/audit/<16 hex>+<8 hex key id>+<base64(0x01 || 32-byte Ed25519 key)>`.
   - `openmoat-protocol` does not depend on `openmoat-audit` (`tests/architecture.rs`), so
     the type is a shaped string with its own check, and the check is the derivation, not
     only the shape: the name must be `openmoat.dev/audit/` and the first 16 hex digits
     of the key's SHA-256, and the key id the first 4 bytes of
     `SHA-256(name || "\n" || 0x01 || key)`. A receiver never stores a key under another
     log's name. The schema's pattern states the shape
     (`^openmoat\.dev/audit/[0-9a-f]{16}\+[0-9a-f]{8}\+A[Q-Za-f][A-Za-z0-9+/]{42}$`); a
     receiver in another language checks the derivation as `VerifierKey::parse` does.
   - It is a public key only. The signing key file (a tag line and a 64-hex seed) has
     neither the name nor the shape, and the sender builds the field only from the
     signing key's public half (`SigningKey::verifier`).
   - It belongs to no group of `share:`. It says nothing about what an agent did, and a
     Cloud that witnesses needs it whatever the machine shares.
   - `Limit::before_1_4` clears it for a receiver at 1.3 or older, through
     `Message::written_for`: `AuditState` refuses fields it does not define, so a 1.3
     Cloud would refuse the whole snapshot. A 1.3 receiver refuses a message whose `v` is
     1.4 before reading its body (ADR-169 decision 1).
   - `spec/protocol/compat/v1.3/` freezes 1.3's inventory (ADR-158).

3. **The CLI sends it.** The inventory is collected with the audit signing key's
   verifier key when the log has one, and the Cloud sink's snapshot carries it when the
   recorded protocol is 1.4 or newer. A value that does not check out is left out, never
   sent as text. The local `openmoat inventory` document does not change: it already
   names the key by `signing_key`, its fingerprint.

4. **The machine token, to the enrolled Cloud's witness only.** `audit_witness::over`
   takes the enrolment's credential (`CloudCredential`: the API recorded at enrolment and
   the machine token, read as the Cloud sink reads them) and, for each request, adds
   `Authorization: Bearer <machine token>` only when the request's endpoint is on that
   API:
   - the same scheme (`https` stays `https`, and plain `http` to this machine, which only a
     debug build enrols with, stays `http`);
   - the same host, compared without case, so `cloud.example.evil`, `evil.cloud.example`
     and `cloud.example.` are other hosts;
   - the same port, the scheme's default when none is written;
   - a path at or under the API's own path (`/openmoat/api` covers
     `/openmoat/api/v1/witness`, not `/openmoat/apix`), with no `.`, `..` or `%2e`
     segment and no query.
   Every other witness, a person's own included, receives no header. A machine that is not
   enrolled, or whose enrolment does not read, sends none and its own witnesses keep
   working. The token is held in zeroed memory; the credential's `Debug` shows the host
   only, and a post error names a header, never its value. A `401` answer is explained:
   only the enrolled Cloud's own witness is sent the token.

5. **A public cosignature function.** `openmoat_audit::WitnessSigner` holds a witness's
   Ed25519 key under its name (`from_seed(name, seed)`: the name non-empty, with no space
   or `+`), shows its `WitnessKey` (`key()`), and makes the C2SP `tlog-cosignature` line
   (`cosign(note, time)`): Ed25519, type `0x04`, over `cosignature/v1`, `time <seconds>`
   and the note's checkpoint text exactly as `cosignatures` checks it, refused when the
   note is not a checkpoint. It only signs: the caller checks the log's signature with the
   log's known key (`Checkpoint::open`) and the consistency proof
   (`verify_consistency`) first, and stores the new size before it answers. The test
   witness signs through the same code, and the other test-only helpers stay behind
   `test-support`.

## Threat model

| Threat | Defence |
| --- | --- |
| A person's own witness, or one a link names, receives the machine token | The token goes only to an endpoint with the enrolled API's scheme, host, port and a path under its path, checked on every request; a look-alike host, another port, http against https, a path beside the API's or a dot segment gets no header |
| The token is printed or logged | Zeroed memory; `Debug` shows the host; post errors name the header only; the reported request body never holds it |
| A private key leaves the machine | The field is built from `SigningKey::verifier` only, and its type takes a public verifier key alone; a 64-hex seed or the key file's text is refused |
| A receiver stores a key under another log's name | `AuditVerifierKey` refuses a name or key id its key does not give |
| A 1.3 Cloud receives the new field | `written_for` clears it below 1.4; a 1.3 receiver refuses a 1.4 `v` before the body |
| A stolen machine token replaces the key Cloud holds, through the inventory, or sends checkpoints of a log it can sign for | The token already speaks for the machine; Cloud is to show a key change (a new key is a new origin, so a new log from `old 0`) and revoking the token stops both. Not prevented here |
| A witness service signs before checking | `WitnessSigner::cosign` documents that it only signs; the checks are `Checkpoint::open` and `verify_consistency`, which the same crate exposes |

## Consequences

- Once this is released and Cloud implements its witness, a machine can point
  `--witness` at its Cloud with no key to hand over, and someone holding the machine's
  account and signing key cannot rewrite or cut history Cloud cosigned without the next
  request being refused. History after Cloud's last cosignature is not covered.
- A Cloud at 1.0 to 1.3 keeps working with 1.4 machines; it receives the inventory it read
  before.
- A machine enrolled in Cloud that names a server on its Cloud's own origin, outside its
  witness path, as a witness sends that server the token; it is the server the token is
  already sent to.
- `openmoat-audit`'s public API grows by one type, which any witness service can use.
