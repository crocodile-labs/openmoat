### Security
- The macOS release programs are signed with the hardened runtime, so macOS ignores `DYLD_*` variables that could load other code into the guard before it decides. A build you make yourself is not signed this way: use the release, or sign it as docs/SANDBOX.md shows (ADR-178) ([#9999](https://github.com/crocodile-labs/openmoat/pull/9999)).
