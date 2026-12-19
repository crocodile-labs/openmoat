# ADR-170: Hosted MCP in the agents: `openmoat cloud mcp connect` and `status`

Status: proposed · Date: 2026-12-18 · Decided by the maintainer · Builds on ADR-026, ADR-117,
ADR-137, ADR-152, ADR-153, ADR-166

## Context

OpenMoat Cloud runs a Hosted MCP server: an MCP server, reached over HTTP, whose tools read
the metadata an organisation's machines sent (ADR-166 decision 6 left those tools to it).
Each agent reads its MCP servers from its own file, in its own layout. Adding the server by
hand means finding each agent's file, its key for a remote server (`url`, `httpUrl`,
`serverUrl`), and the kind it wants (`"type": "http"`, `"transport": "streamable-http"`, or
none), for every agent on the machine.

OpenMoat already knows all of that: each agent's spec names its user-level MCP file and how a
remote entry is written there (`McpRemoteForm`, ADR-137). `openmoat mcp wrap` already
rewrites those files with a backup, a record for `uninstall`, and a re-pin of its own change.

A Cloud may be OpenMoat's own or self-hosted. The machine knows which one it enrolled with
(`cloud.enrolment.json`), not where that Cloud's Hosted MCP server is.

## Decision

1. **Two commands.** `openmoat cloud mcp connect [<agent>…]` adds the Hosted MCP server to
   each agent present on the machine, or to the agents named. `openmoat cloud mcp status`
   says, per agent, `connected` (an entry reaches the address in use), `not set up` (none
   does) or `can't tell` (the file cannot be read, or OpenMoat does not read that agent's
   remote servers), with the address and where it came from.
2. **The address, in this order.**
   1. `OPENMOAT_CLOUD_MCP`, when set: an https origin (no path, query or user).
   2. Else the Cloud the machine is enrolled with (else the one `OPENMOAT_CLOUD_API`
      names) is asked, with no token: `GET <api>/v1/discovery` answers
      `{"version": 1, "mcp": "https://…" | null}`. The shape is `openmoat-protocol`'s
      `discovery::Discovery`, with its schema in `spec/protocol/v1/discovery.schema.json`;
      it carries its own whole-number `version` instead of `v`, because a machine reads it
      before it knows which protocol that Cloud speaks, and a machine ignores fields it
      does not know. The answer must be an https origin; `null` means that Cloud runs no
      Hosted MCP server, an error that names `OPENMOAT_CLOUD_MCP`, and nothing is written.
   3. `https://mcp.openmoat.dev` when no Cloud is named, or when OpenMoat's own Cloud
      (`https://api.openmoat.dev`) cannot be asked. A self-hosted Cloud that cannot be
      asked is an error that says how to set `OPENMOAT_CLOUD_MCP`: its address is never
      guessed.

   The request goes through the client audit delivery uses (`openmoat-proxy`, which gains a
   `GET` beside its `POST`), with the same timeouts.
3. **One entry, no token.** `connect` adds one entry named `openmoat` in the object the
   file's reader names (`McpReader::adds_at`: `mcpServers`, `mcp_servers`, `mcp.servers`,
   `mcp`), written in the agent's form for Streamable HTTP
   (`McpRemoteForm::streamable`, checked by reading it back). It writes no header and no
   token: the agent signs in through the browser (OAuth) the first time it uses the server.
4. **Never over a person's entry.** An `openmoat` entry that reaches the address already is
   `already connected`, and nothing is written. One that reaches anything else (the local
   `openmoat mcp serve` of ADR-166, another address) is refused and left as it is. A
   definition with a change nobody accepted is refused with `openmoat mcp accept`; a file
   the lock pins whole that changed since it was accepted, with `openmoat doctor --accept`.
5. **What is not rewritten.** YAML (Hermes Agent) and JSON5 with comments are never
   rewritten: the person gets the exact lines to add. goose's extensions need fields
   OpenMoat does not write, so goose is pointed at its own settings with the address.
6. **Like `mcp wrap`.** Each file is backed up before its first change, `hosts.json`
   records the entry (file, pointer, address) so `openmoat uninstall` takes it out while it
   still reaches that address, and the lock re-pins `hosts.json`, this entry alone, and a
   file it pins whole (the agents whose MCP file is the hook file).
7. **A person's command.** `connect` refuses without a terminal or with an agent among its
   parents, asks for the authenticator code when the gate is on (ADR-117), and the default
   policy's `kernel-self` denies it to agents. `status` changes nothing and only shows what
   the agents' own files say, so agents may run it.

## Consequences

- One command puts the organisation's Hosted MCP server in every agent on the machine, a
  self-hosted Cloud's included, without the person knowing each agent's layout.
- No token is written to an agent's file; revoking the person's sign-in in Cloud is enough.
- An agent cannot point itself, or other agents, at a server of its choosing through
  OpenMoat: `kernel-self` denies the command, and an entry it wrote by hand is still a new
  definition held until a person accepts it (ADR-026).
- The entry's name, `openmoat`, is the one ADR-166's local server suggests; a machine that
  has that one keeps it and gets a refusal naming it.
- A Cloud reports nothing about which agents are connected yet: that is a later protocol
  change.
