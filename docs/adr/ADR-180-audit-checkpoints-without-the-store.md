# ADR-180: The audit crate's checkpoint format without its SQLite store

Status: accepted · Date: 2026-12-30 · Decided by the maintainer · Builds on ADR-110,
ADR-142, ADR-179

## Context

ADR-179 made `openmoat_audit::WitnessSigner` public so that a witness service can check
and cosign a machine's checkpoints with the same code that writes them. OpenMoat Cloud is
that service, and it cannot link `openmoat-audit` as it stands: the crate always depends
on `rusqlite` with its bundled SQLite, which links the native `sqlite3` library, and Cloud
already depends on `sqlx`, whose own SQLite driver links `sqlite3` at another version.
Cargo allows one package per native library in a build, even when the second one is an
optional dependency nobody turns on, so the build stops before it starts. The witness
needs none of the store: it parses a signed note, checks a consistency proof, and signs a
cosignature line.

## Decision

`openmoat-audit` gains a `store` feature, on by default, that holds `rusqlite` and the
code built on it: the store, its queries, the audit key, redaction, live delivery, the
`Frontier` of the chain's leaves and `check_export`. With `default-features = false` the
crate is the checkpoint format only: `Checkpoint`, `SigningKey`, `VerifierKey`,
`WitnessKey`, `WitnessSigner`, `add_checkpoint_request`, `cosignatures`,
`cosignature_lines`, `with_cosignatures`, `consistency_proof`, `root_of` and
`verify_consistency`, with `ring`, `sha2` and `serde` and no native library of its own.
`test-support` turns `store` on. Nothing moves and nothing is renamed: every crate in this
workspace uses the default and builds as before.

## Threat model

No check changes. The witness keeps the code that writes checkpoints as its only verifier,
so a format change reaches both sides at once (ADR-179); a second implementation in Cloud
is what this avoids.

## Consequences

- OpenMoat Cloud depends on `openmoat-audit` with `default-features = false`, at its
  pinned commit like the other public crates.
- Without `store` the crate compiles with no warnings
  (`cargo clippy -p openmoat-audit --no-default-features --lib -- -D warnings`); Cloud's
  build is the place that uses it, so a break shows there first.
