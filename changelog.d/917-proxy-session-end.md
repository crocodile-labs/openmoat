### Security
- `openmoat proxy` stops accepting a Claude Code session's credential once the session ends: `openmoat init` adds a `SessionEnd` hook that records the end, after which a process the session left running, or anyone holding its credential, gets `407` and its open connections close, until a resume issues a new one (ADR-149) ([#917](https://github.com/crocodile-labs/openmoat/pull/917)).
