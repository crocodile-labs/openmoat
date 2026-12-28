### Security
- Antigravity CLI: on Linux and macOS a call is blocked when OpenMoat's hook crashes, is killed or is missing. Antigravity CLI 1.5.31 and later run a call whose hook fails without an answer, so the hook command now answers a deny itself. Run `openmoat init` again to update an existing hook ([#997](https://github.com/crocodile-labs/openmoat/pull/997)).
