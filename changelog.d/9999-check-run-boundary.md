### Fixed
- `openmoat inventory --check` exits 1 on a machine that cannot meet `require.run: full-boundary`, which it did not look at before: a `run-boundary` line for what the system lacks, for which `openmoat run` refuses to start, and one for each local MCP server left unprotected ([#9999](https://github.com/crocodile-labs/openmoat/pull/9999)).
