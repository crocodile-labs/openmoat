# ADR-166: OpenMoat's own MCP server: `openmoat mcp serve`

Status: proposed · Date: 2026-12-17 · Decided by the maintainer · Builds on ADR-026, ADR-045,
ADR-066, ADR-114

## Context

An agent learns what OpenMoat's policy decides only when a call is refused. It then retries
another way, or stops and asks. An agent that could ask first would plan around the policy
instead of into it.

The agent can already ask: `openmoat policy check` is allowed to agents
(`openmoat-readonly`), and the policy is readable. But it has to know the command exists and
build a shell line for it. An MCP server is how agents find tools in 2026.

What such a server may show is bounded by what agents may already read. The default policy's
`kernel-self` denies agents reads of the audit log, the approvals, the trust records and the
MCP pins, and `openmoat serve`, whose link reads the audit log, refuses agents (ADR-066,
THREAT_MODEL T9). A local server started by the agent's host runs as the agent does, so it
must not read any of them.

## Decision

1. **One command.** `openmoat mcp serve` is an MCP server over stdio, added to an agent's
   MCP configuration (`claude mcp add openmoat -- openmoat mcp serve`). People don't run it.
2. **Policy only.** It has three tools, each marked read-only, idempotent and closed-world:
   - `check_call {kind, action}`: `openmoat policy check`'s decision (`verdict`, `rules`,
     `reasons`, `context`) for one call, from the policy in force in the server's working
     directory, the repository policy included. The kinds are `policy check`'s `--kind`
     values. Every answer says it is decided on the policy alone: the session's taint,
     approvals and decoys, which `guard` adds, are not consulted, so the call itself can
     still be held.
   - `list_rules {}`: every rule with its list (`deny`, `allow`, `review`, `defer`), title
     and the kinds it matches.
   - `explain_rule {id}`: one rule as the policy writes it.

   It never reads the audit log, approvals, pins, trust records or decoys, and writes
   nothing. The policy is read again for every call, so an edit applies without a restart.
3. **The lock first.** With the lock broken, `check_call` answers the `kernel-integrity`
   deny `guard` answers to every call, and the rule tools answer an error naming it.
4. **Both revisions.** It speaks the revisions the gateway speaks (ADR-114): a 2025
   `initialize` handshake (a known `protocolVersion` is kept, another gets the newest), and
   2026-07-28's `server/discover`, with `resultType` and `_meta` `serverInfo` on every result
   of a request naming that revision. No batches, no requests to the host.
5. **No special trust.** A server named `openmoat` is a server like any other. The gateway
   doesn't exempt it, its results taint the session like any MCP result, and `doctor` names
   it when it starts outside the gateway. A project could plant a server with that name, so
   the name can't be what OpenMoat trusts.
6. **History belongs to Cloud.** Tools that read history, such as searching sessions,
   explaining a deny that already happened, or usage, belong to a hosted server that reads
   metadata a person consented to, with a token they can revoke. They are not part of this
   server.

## Consequences

- An agent can check a call, or read a rule, before it acts, without a shell command.
- Nothing an agent couldn't already read becomes readable.
- A `check_call` allow is not a promise. The answer says so, and `guard` still decides the
  call.

## Tests

- `commands::mcp::serve::tests`: both handshakes, the 2026-07-28 stamp, read-only tool
  annotations, invalid params and JSON-RPC errors.
- `e2e::mcp_serve`: `check_call` matches `openmoat policy check`, `list_rules` and
  `explain_rule` show the installed policy, and a broken lock answers `kernel-integrity`.
