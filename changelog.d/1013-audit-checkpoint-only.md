### Added
- The `openmoat-audit` crate can be built without its SQLite store (`default-features = false`): only the signed checkpoint format, consistency proofs and witness cosignatures, so a witness service that already links another SQLite can depend on it (ADR-180) ([#1013](https://github.com/crocodile-labs/openmoat/pull/1013)).
