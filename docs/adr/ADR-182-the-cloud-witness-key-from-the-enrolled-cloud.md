# ADR-182: The Cloud witness key, from the enrolled Cloud

Status: proposed · Date: 2027-01-01 · Decided by the maintainer · Builds on ADR-142,
ADR-170, ADR-179

## Context

Since ADR-179 an enrolled machine can have its OpenMoat Cloud cosign its audit
checkpoints: the inventory sends Cloud the log's public key, and the witness request
carries the machine token only to the enrolled API. Two steps were still by hand:

- **The witness's key.** `openmoat audit verify` counts a cosignature only by a key the
  person added (`openmoat audit witness add <name> <key>`). Cloud's witness key was only
  in Cloud's start-up log, so a person had to get it from their Cloud's admin and paste
  it, and a private install's key differs from OpenMoat's own.
- **The witness's URL.** The person typed `--witness <API>/v1/witness`, with the API
  address they enrolled with.

The discovery document (ADR-170) is where a Cloud says things about itself, but it is
served by Cloud's web-facing service, while the witness's key is held by its
machine-facing one; publishing the key there would mean a second copy of the key, or a
setting that can drift from the key that signs.

## Decision

1. **Cloud answers its witness's public key at `GET <API>/v1/witness/key`**, to the
   machine token, as one line of `text/plain`: the text `witness add` takes,
   `<name>+<key id>+<base64(0x04 || key)>` (C2SP `signed-note` verifier key, signature
   type `0x04`). `404` when it runs no witness. The answer comes from the service that
   signs cosignatures, so it is the key that signs.

2. **`openmoat audit witness add <name> --cloud`** asks that URL under the API recorded
   at enrolment, with the machine token (only to that API, ADR-179 decision 4), and adds
   the key exactly as a pasted one: through the person-only gate (ADR-117), and read
   with `WitnessKey::parse`, so anything that is not a witness key, a signing key's text
   included, adds nothing. `--cloud` and a pasted key are exclusive.

3. **`openmoat audit checkpoint --witness cloud`** means `<API as enrolled>/v1/witness`.
   The URL is read before the checkpoint is signed, so a machine with no enrolment stops
   with nothing written. Every other value is a URL, as before.

4. **The key is pinned when added.** It is not fetched again on each checkpoint or
   verify: a key taken from the party that signs on every use would let a changed Cloud
   key pass silently. If Cloud's witness key changes (its admin rotates it), its new
   cosignatures fail until the person adds the new key; the old one still verifies old
   cosignatures.

No message shape changes and no protocol version is needed: the answer is a key's text,
and the URL is a path under the API.

## Threat model

| Threat | Defence |
| --- | --- |
| The machine token sent to another host while asking for the key | The request goes to a path under the enrolled API and the token is attached only by `CloudCredential::bearer_for`, the same scope check as the witness request |
| A look-alike server answers a key | The request goes only to the API recorded at enrolment, over https (plain http to this machine only in a debug build, as enrolment); the key is shown with its fingerprint, which the Cloud's admin can compare with the one Cloud logs at start |
| A changed or compromised Cloud swaps the key later | The key is pinned at `add`; nothing fetches it again, so a new key shows as cosignatures that do not verify |
| A private key, or other text, added as a witness key | `WitnessKey::parse` reads only a type `0x04` verifier key; anything else adds nothing |
| The token in an error or output | Errors name the host and status; the token is in zeroed memory and never formatted |

Tests: `audit_witness::cloud::tests::the_cloud_witness_key_is_asked_of_the_enrolled_api_with_the_token`,
`a_cloud_with_no_witness_or_an_answer_that_is_not_a_key_adds_nothing`,
`no_enrolment_has_no_cloud_witness`.

## Consequences

- An enrolled person gets Cloud cosignatures in two commands with nothing to copy:
  `openmoat audit witness add my-cloud --cloud`, then
  `openmoat audit checkpoint --witness cloud`.
- Trust in Cloud's witness key is trust in the enrolled Cloud at the moment it is added,
  the same trust enrolment already places in it. A person who wants more compares the
  fingerprint with the one the Cloud's admin publishes.
- A Cloud older than the key route answers `404`, and `add --cloud` says so; a pasted key
  still works.
