### Changed
- `SessionUsage` counts are a session's running totals per model, not the counts since its last report, so a batch sent again counts nothing twice (ADR-167 amends ADR-153 §5) ([#984](https://github.com/crocodile-labs/openmoat/pull/984)).
