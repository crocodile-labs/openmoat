# ADR-175: A required level that only `openmoat run` meets

Status: proposed · Date: 2026-12-28 · Builds on ADR-028, ADR-064, ADR-070, ADR-077,
ADR-106, ADR-119 and ADR-147 · Amends ADR-064 (what `status` calls met)

## Context

`require:` (ADR-064) has two levels. The stricter one, `hook-and-os-sandbox`, is met by
`openmoat run` or by the sandbox settings OpenMoat writes for Claude Code, Codex and
Cursor. Those agents' own sandboxes hold the shell commands they run. They do not hold
the agent's file tools, its web tool or its MCP servers (ADR-064 "Limits").

`require.run: full-boundary` (ADR-077) asks for more of a run, but says nothing about an
agent started without one. So a team that wants every agent wholly inside `openmoat run`
had no way to say so.

## Decision

1. **A third level, `openmoat-run`, above the other two.**

   ```yaml
   require:
     run: full-boundary
     agents:
       gemini-cli: openmoat-run
   ```

   It is opt-in: no default policy names it. It goes wherever `require:` goes (a person's
   policy, a repository policy, a pack, a team bundle), and the strictest source still
   wins, so no source lowers another's.

2. **Only a call that `openmoat run` relayed meets it.** That is the test the guard already
   makes for "inside the run": the run's relay started the guard (`--relayed`, an argument,
   which an agent's settings cannot set) and named the run's session. The session variable
   alone does not count. A call from inside a run meets every level, so the guard asks for
   no level there. Outside a run no agent meets this one, whatever its own sandbox. The
   deny is `protection-required`, as for the other levels.

3. **`openmoat run` refuses as it does for `hook-and-os-sandbox`:** where it has no OS
   sandbox, for a program that is no agent OpenMoat knows, and for an agent whose hook does
   not run. It also refuses a project that turns the hook off, even with
   `sandbox.project_hook_off: start` (ADR-098): in that run no call would be checked. That
   setting works as before under the other two levels.

4. **Pair it with `require.run: full-boundary`; it does not imply it.** Alone, the level
   accepts any run that starts, which includes Linux's Lightweight tier (network held by
   port only) and Windows' write-restricted tier. `full-boundary` refuses those. They stay
   two settings because `full-boundary` applies to every program a run starts and changes
   which variables reach it (ADR-077), which a level for one agent should not switch on
   unseen.

5. **Ask for it per agent first.** What it costs differs:

   | Agents | Under `openmoat-run` |
   |---|---|
   | GitHub Copilot CLI, Gemini CLI, pi, goose, Hermes Agent, Qwen Code, Crush | start with the command `openmoat status` prints, or through their sandboxed-start shim |
   | OpenClaw | its Gateway starts in a run on Linux; on macOS and Windows every call is denied |
   | Claude Code, Codex, Cursor | start with `openmoat run`, with their own sandbox off, since sandboxes do not nest (SANDBOX.md); they have no shim, and no weekly run of the real agent inside `openmoat run` is recorded |
   | Cline CLI, OpenCode, the Antigravity CLI | every call is denied: `openmoat run` has no command for them (ADR-147) |

   `protection: openmoat-run` asks it of all of them at once.

6. **The names stay apart.** `openmoat-run` is a level a policy can require. The levels
   `openmoat status` gives an agent do not change, nor does the inventory message
   (ADR-172), whose `tier` already has a value of that name for an agent with a shim.

7. **`status`, `doctor` and `inventory --check` count a sandboxed-start shim as met.** They
   said "not met" for a hook-only agent under `hook-and-os-sandbox` even when typing its
   name starts it in `openmoat run`, so a machine set up as asked was always drift. Now
   such an agent is "met when it starts through its shim; every call of any other start is
   denied" (`by_shim` in the JSON), when its hook runs, the shim is as the record
   `openmoat confine` or `init` wrote and the lock pins, its program is there, and `openmoat
   run` can start the agent here. `PATH` is not read: a scheduled job's differs from the
   person's. The guard does not read any of this and decides each call as before. The
   inventory message keeps its fields; `required_met` is true for such an agent.

## Older OpenMoat versions

A release without the level does not know the word, and a policy with an unknown level does
not parse. It fails closed:

- a repository policy that names it: every governed call in that project is denied
  (`kernel-error`), and a tool OpenMoat does not govern is decided by the agent;
- a team bundle that names it: `openmoat team join` and `team update` refuse the bundle, so
  the one installed before stays in force, and `openmoat inventory --check` exits 64;
- a person's policy, or a bundle already installed when OpenMoat is downgraded: the policy
  does not load, so every governed call is denied.

So update OpenMoat on every machine first, then publish the level.

## Alternatives

- **Make `hook-and-os-sandbox` stricter.** Every policy that names it would start denying
  Claude Code, Codex and Cursor in their own sandboxes.
- **A switch under `require.run`.** `require.run` is about what a run must have, for every
  program. Whether an agent must be in one is a level, and levels are already per agent.
- **Imply `full-boundary`.** Decision 4.

## Limits

- An agent whose hook does not run sends no call to deny. Starting an agent by its real
  program's path skips the shim; its hook then denies every call, but only if the hook runs.
- Any program inside a run's sandbox can ask the run's relay (ADR-070). The level says a
  call came from inside a run, not that the agent made it.
- The person owns the installation. They can leave the team, uninstall OpenMoat, or change
  `~/.moat` from a program outside any sandbox (LIMITS.md "Team mode").
- "Met through its shim" says how the agent starts when its name is typed in a shell that
  finds the shim, not how it was last started. Whether the person's `PATH` has the shim
  first is reported apart, as the agent's score.
- A run is as wide as its flags: `--write` paths the person adds are open to the agent.
