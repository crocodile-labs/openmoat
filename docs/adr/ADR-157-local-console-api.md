# ADR-157: The local console: `openmoat-api` and the console embedded in `openmoat serve`

Status: accepted · Date: 2026-12-04 · Amends ADR-066 (`openmoat serve`) · Builds on
ADR-151 (one console, two modes; migration steps 4 and 5), ADR-152 (metadata only by
default), ADR-153 (protocol v1.1) · Closes #932

## Context

ADR-151 moves `openmoat serve` from pages built in Rust to the `@openmoat/console`
build in local mode, over a new crate, `openmoat-api`. The console reads everything
through one interface, `ConsoleData`; the local one needs an HTTP API on this machine
that answers each of its reads from the audit log, the inventory, the held calls, the
policy and the MCP pins. ADR-066's protections stay: loopback only, a token for the run,
the `Host` and `Origin` checks, a person's command, `kernel-self`. What changes is that
the page now runs a script (the console), which ADR-066's pages did not, and that the
token has to reach that script.

## Decision

1. **`crates/openmoat-api`: the API, without I/O.** It parses and checks a request head
   (moved from `commands/serve/request.rs`, unchanged in what it refuses), routes it, and
   builds each answer from a `Source` trait the caller implements: the audit log's
   events (`since`, `before`, `after`) and the machine's `Facts` (agents and their
   protection and score, MCP servers and pins, the lock, the policy, the team bundle, the
   signed held calls). `openmoat serve` fills it with the readers `openmoat inventory`
   and `show` use, the audit log opened read-only per request and the rest kept for 30
   seconds. The crate opens no file or socket, so every endpoint is unit-tested over an
   in-memory audit log, and the request path is a fuzz target (`fuzz/api_request`).
   - Endpoints, all `GET` under `/api/v1/`: `shell`, `inbox`, `findings`, `analytics`,
     `usage`, `machines`, `machines/local`, `fleet`, `inventory`, `sessions`,
     `sessions/{hash}`, `decisions` (pages, or `after=<id>` for live activity),
     `live-summary`, `approvals`, `policies`, `mcp-servers`, `prompt-checks`, `secrets`,
     `search`, `enrolment`. Each answers the shape `ConsoleData` reads
     (`packages/console/src/data/types.ts`).
   - The OpenAPI 3.1 document is generated from the Rust types (`schemars`, as
     `openmoat-protocol`'s schemas are) and committed as `crates/openmoat-api/openapi.json`;
     a test fails when they differ.
2. **Metadata only by default, as Cloud.** A call, a session and an MCP server are
   keyed hashes of `openmoat-protocol`'s shape, under a key made at random for the run and
   held only in memory: equal calls group within a run, and a hash means nothing after
   it. The call's masked text, the tool's name and MCP servers' names are shown only with
   `openmoat serve --full-text`, which the person types. What the machine does not record
   (taint steps, shadow matches, model and token usage, repository identities) is `null`,
   never 0 or an empty chain the console would read as "none".
3. **The token, in the fragment and a header.** The link is
   `http://127.0.0.1:<port>/#token=<64 hex>`. A browser never sends a fragment to a
   server or in a `Referer`; the page reads it, takes it out of the address
   (`history.replaceState`) and keeps it in the tab's `sessionStorage` so a reload works.
   Every API request carries it as `Authorization: Bearer`; a `token` query parameter on
   an API path is refused (400), so it never lands in a history or a log. The console's
   own files (public code, the same for everyone) need no token, but pass the `Host`,
   `Origin` and `Sec-Fetch-Site` checks like every request. `serve` opens the browser by
   handing the opener the path of an owner-only redirect file in the state directory,
   not the link: a program's arguments are visible to every user (`ps`). The file has its
   own random name and is removed after 30 seconds and at the next start; `--no-open`
   only prints the link.
4. **The console is embedded in the binary.** `openmoat-api`'s `build.rs` includes every
   file of `packages/console/dist-local` (`pnpm --filter @openmoat/console build`, a
   `vite` build of `local/index.html`) with `include_bytes!`, only the types a browser
   needs (no source maps, `.woff2` fonts only), capped at 6 MiB. Embedding, not serving
   from disk: files on disk could be replaced by any program running as the person,
   agents included, and a replaced script would run with the token; files in the binary
   are covered by the binary's own integrity check (the lock records it, ADR-071). The
   build is about 0.7 MiB (Latin font subsets only), against a binary of tens of MiB. A
   build without the files (a `cargo install` from crates.io, or a checkout where the
   console was not built) serves a page that says how to build them, and the API as
   usual.
5. **Headers.** Every response: `Content-Security-Policy: default-src 'none';
   script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self'; connect-src
   'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`, with ADR-066's
   `no-store`, `nosniff`, `no-referrer`, `X-Frame-Options: DENY`, COOP and CORP; never an
   `Access-Control-*` header, never a cookie. The build inlines nothing as a `data:`
   address so the policy holds.
6. **Read-only.** No endpoint changes anything, and the local `ConsoleData` refuses every
   change with `forbidden`. Answering a held call from the browser is not offered: ADR-066
   requires a person-at-the-terminal confirmation for any change, which a browser cannot
   give, and approvals keep going through `openmoat allow` and the approval channels.
7. **ADR-066's server-rendered views are removed** (`/status`, `/show`, `/report`, `/why`
   and their `/api/` JSON). They printed each call's full text whatever the person chose;
   the same JSON stays one command away (`openmoat show --format json` and the others).

## Consequences

- The local console shows the same screens as Cloud, on this machine's data, with no
  network and no install beyond `openmoat`.
- The release builds the JavaScript packages before the Rust binary, so the release
  archives embed the console. CI's Rust jobs build without it and test the fallback page;
  the e2e test checks the API either way.
- A page script now runs on the token's origin. The script is the binary's own, the
  policy allows no other, and every value is rendered as text (the console's own lint
  rules and tests); an injection would still reach only what the token reads, which is
  read-only.
- Another program running as the same user can already read `~/.moat/audit.db`; the
  server adds no access for it. Another user, another site and another machine get
  nothing without the token. Threats and tests: `docs/THREAT_MODEL.md` §7, "Local
  console".
- Not done: answering a held call from the browser (a later ADR, with a terminal-side
  confirmation), live updates pushed by the server (the console polls every 2 seconds),
  and the per-agent configuration file and lock manifest in the inventory (`null`).
