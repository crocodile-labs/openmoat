### Added
- With `identities` in the Cloud sink's `share:`, each MCP call sent to OpenMoat Cloud carries a keyed hash of its server's name; with `share_names: true` too, also the name, when a policy rule on `mcp__<name>__*` matches the call. Both stay off by default, and a Cloud that reads protocol 1.0 gets neither (ADR-153) ([#1019](https://github.com/crocodile-labs/openmoat/pull/1019)).
