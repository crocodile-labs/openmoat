# ADR-172: Protocol v1.3: each agent's hook state and config files in the inventory

Status: proposed · Date: 2026-12-19 · Decided by the maintainer · Builds on ADR-108, ADR-119,
ADR-152, ADR-153, ADR-158, ADR-169, ADR-170

## Context

Cloud knows a machine's agents only from the calls they make. An agent that is installed
and hooked but has not yet made a call that reached Cloud does not exist for Cloud, and a
machine's protection is shown as a guess. The protocol has had an `InventorySnapshot`
since v1.0 (ADR-152 decision 1), but each agent in it says only whether it is present, its
version, whether the hook is installed, and its tier. What a console needs to say "this
agent is not protected, and why" is missing:
- whether the hook is stale, unreadable, waiting for the agent's approval, failing open or
  switched off;
- whether the agent trusts the hook, and whether the hook has run since its file changed;
- whether the agent is connected to the Cloud's Hosted MCP server (ADR-170);
- which config files the agent reads, whether each parses, holds OpenMoat's entry, is
  managed by an administrator, and matches the policy lock.

Comparable products list each config file with its full path and a plain SHA-256 of its
contents. Both would leave the machine with more than this protocol has ever sent: a path
can name a person or a client, and a plain digest of a small file lets whoever holds it
confirm a guess of what is in it.

A second change also wants the next minor: the approvals relay (answer tags on a request
and an answer, and the poll that fetches answers), on an unmerged branch that called
itself ADR-170 before that number went to `cloud mcp connect`.

## Decision

1. **One v1.3, shared with the approvals relay.** `V1_3` and `CURRENT = V1_3` are defined
   here, with the hook `Limit::before_1_3`, which `Message::written_for` calls for a
   receiver at 1.2 or older. The approvals relay adds its own fields and messages to the
   same 1.3 and its own `before_1_3` bodies; it takes a section of this ADR (or an ADR
   that amends it) instead of a number of its own. Both ship in the same OpenMoat release.
   If the relay misses that release, it becomes 1.4. Until it lands, 1.3 adds only the
   inventory fields below.

2. **What each agent gains.** Each field is optional and absent from an older sender:
   - `hook`: `installed`, `missing`, `stale`, `unreadable`, `unapproved`, `fails_open` or
     `turned_off`. The machine maps its own hook states onto this list and drops their
     text.
   - `hook_trust`: `trusted`, `not_trusted` or `not_applicable`.
   - `liveness`: `ran`, `not_since_change` or `unknown`.
   - `hosted_mcp`: `connected`, `missing` or `unknown`. Absent when the Cloud runs no
     Hosted MCP server or the agent reads no MCP file.
   - `mcp_pinned`: the agent's MCP server definitions the lock pins.
   - `foreign_hooks`: other programs' hooks in the agent's files, when the foreign-hook
     ledger can tell them apart per agent.
   - `configs`: one `ConfigFile` per file the agent's host spec names. Each holds `kind`
     (`hook_config`, `mcp_config`, `sandbox_config`, `plugin`, `consent`,
     `system_settings`), `scope` (`user` or `system`), `file`, `moved`, `exists`, `parse`,
     `mcp_servers`, `openmoat_entry`, `managed_by` (`none`, `openmoat`, `administrator`),
     `pin` (`pinned`, `drifted`, `not_pinned`), `modified_ms` and `digest`.

   Every new object refuses fields it does not define, as every object of the protocol
   does.

3. **No path, ever.** A config file is named by three facts: the agent, the base name its
   host spec writes (`settings.json`, `.claude.json`, `config.toml`), and `moved: bool`.
   - The base name is a `SpecFileName`. A sender can build one only from a `&'static str`,
     a constant of the host specs fixed when OpenMoat is built, as `AgentId` is built. Text
     read at run time is never `'static`, so no directory, user name or client name can
     become one. Its shape is 1 to 64 letters, digits, `.`, `_` and `-`, never `.` or `..`:
     it has no `/` or `\`, so a receiver refuses a path too. Two host specs name a hook file
     in a subdirectory (`hooks/openmoat.json`, `extensions/openmoat.js`); only the base
     name is sent.
   - `moved` says the config directory is not the spec's default, because a variable or a
     recorded choice moved it. Where it went is never sent. A default path such as
     `~/.claude/settings.json` is not personal, but a moved one can be
     (`CLAUDE_CONFIG_DIR=/Users/alice/clients/acme/.claude`), and a sender cannot tell a
     safe path from a personal one without a rule someone will one day get wrong.
   - A project's config files are not sent in 1.3: they depend on where the agent ran and
     point at a repository. They may come later, as counts per keyed repository hash under
     `identities`. `ConfigScope` has no `project` until then.
   - Full text (ADR-152 decision 5) does not change this: full text is per event, and the
     inventory has no full-text form.

4. **A keyed digest, under `identities`.** `digest` is a `ConfigDigest`: HMAC-SHA-256 under
   the organisation key, with the prefix `openmoat-cloud-config-file-v1\n`, of the file's
   bytes as the policy lock digests them. It still answers "the same as on twelve other
   machines of this organisation" and "changed since yesterday", and nobody without the key
   can confirm a guess of a small file's contents (a known file plus a guessed key in an
   `env` block). It is sent only with the `identities` group on, as the MCP server hashes
   are (ADR-153 decision 6): `Limit::limit` clears every file's digest otherwise.

5. **Edit times to the minute, always on.** `modified_ms` is rounded down to the minute
   (`ConfigFile::minute`) and belongs to no group. It says when a person changed a config,
   to the minute, which a console needs to explain a drift.

6. **Sizes.** A snapshot lists at most 64 agents (`MAX_AGENTS`) of at most 16 files each
   (`MAX_CONFIGS_PER_AGENT`), with edit times on the minute; `InventorySnapshot::validate`
   refuses anything else, and the sender and the receiver both call it. A machine sends at
   most 64 KiB of JSON (`InventorySnapshot::encode`, `MAX_BYTES`). A typical snapshot is 5
   to 15 KiB. A Cloud may accept up to twice that, so a sender's limit is never the
   receiver's.

7. **Cadence.** This ADR fixes the wire only; the sender is a later change. Its intended
   schedule, so Cloud can plan for it: once at the end of a successful `openmoat cloud
   enrol`; then from the delivery run, collected at most every 10 minutes and sent when it
   changed or once a day; and on `openmoat inventory --deliver`. An inventory refusal never
   pauses decision delivery. New enrolments turn the sink's `inventory` on, named on the
   enrolment screen; existing enrolments stay off until a person turns it on and accepts
   the change.

8. **Writing for an older receiver.** `AgentState` refuses fields it does not define, so a
   1.2 Cloud would refuse a whole 1.3 snapshot rather than half-read it.
   `Limit::before_1_3` for `InventorySnapshot` clears the seven fields of every agent for a receiver at
   1.2 or older. A 1.2 receiver refuses a message whose `v` is 1.3 before reading its body
   (ADR-169 decision 1).

9. **The frozen corpus.** `spec/protocol/compat/v1.2/` freezes 1.2's decision batch (ADR-158),
   now that 1.2 is no longer the current version.

## Threat model

| Threat | Defence |
| --- | --- |
| A compromised Cloud learns where a machine's config files are, and from them a user or client name | No field holds a path. `file` is a `SpecFileName`, built only from host spec constants and shaped without `/` or `\`; a moved directory is a boolean. Unknown fields are refused. |
| A compromised Cloud confirms a guess of a config file's contents | The digest is keyed under the organisation key and domain-separated, and sent only with `identities` on. |
| A 1.2 Cloud receives 1.3 fields | `written_for` clears them for any receiver below 1.3; a 1.2 receiver refuses a 1.3 `v` before the body. |
| A hostile or broken snapshot exhausts the receiver | Closed lists, at most 64 agents of 16 files, and a sender limit of 64 KiB; the receiver calls `validate` too. |
| Edit times reveal when a person worked | Rounded down to the minute. Still open: they say, to the minute, when a person changed a config. |

## Consequences

- Cloud can list every installed agent on a machine, not only those that called, and say
  why one is unprotected, with the same rules as the local console.
- A Cloud at 1.0 to 1.2 keeps working with machines at 1.3; it receives the inventory it
  read before.
- Cloud's console shows a config file by its name, never its path, which is what the
  console's inventory row already promised.
- With `identities` off, a console shows no digest for a file and cannot say whether it
  matches other machines'.
