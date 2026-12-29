# ADR-176: Hook-failure facts that differ on Windows

Status: proposed · Date: 2026-12-28 · Amends ADR-149 decisions 1 and 4 (each agent's state,
and where a version-gated agent is closed) · Builds on ADR-060 (Claude Code's Windows
advisories), ADR-079 (each agent's hook-failure facts), ADR-109 (the hook command's own
block)

## Context

ADR-149 gives each agent one hook-failure state, and strict mode (`sandbox.strict: true`)
lets an agent that fails closed run outside `openmoat run`. One state for every system is
wrong for two agents on native Windows:

- **The Antigravity CLI.** ADR-149 records it as blocking a failed hook's call, from a run
  of 2026-11-12. `agy` 1.5.31 and later run the call after a hook that exits non-zero
  without output, so OpenMoat's hook command prints a deny itself, on Linux and macOS
  only: the shell that runs hooks on Windows is not documented. There a missing or killed
  guard leaves the call to `agy`, and strict mode trusted it.
- **Claude Code.** `onFailure: "block"` is read from 2.1.295. On Windows without Git for
  Windows or Git Bash, a hook's block, its exit 2 included, could still let the call
  through before 2.1.310 (its changelog: 2.1.299, 2.1.309, 2.1.310). `status` and `doctor`
  warned about such a version (ADR-060), and strict mode trusted it.

## Decision

1. **An optional Windows override.** `HookFailure::windows` holds the two outcomes, a
   failed hook and a timed-out one, where they are not the same on native Windows; `None`
   says they are. `HookFailure::state` and `open_cases` take the platform, so no caller can
   read a state without saying for which system. Linux under WSL is Linux.
2. **The Antigravity CLI fails open on Windows.** What it does there was not observed, so
   it is taken to run the call. Strict mode refuses it outside `openmoat run`.
3. **Claude Code fails closed on Windows from 2.1.310.** Whether Git Bash is there is not
   asked: the guard does not know which shell Claude Code found.
4. **The flag's version stays its own fact.** `openmoat init` writes `onFailure` from
   2.1.295 on every system (`HookFailure::flag_since`): it is read from then on, and it
   helps wherever the shell is not the problem. Strict mode asks the later version of every
   copy found, as well as the flag on OpenMoat's entry.
5. **The docs say which system.** The table in `docs/LIMITS.md` has a second row for an
   agent with an override, and `docs/PROTECTION.md` reads each system's facts. No cell
   gains evidence: the Windows ones still say `no evidence yet`.

## Consequences

- On Windows, strict mode now denies every call of the Antigravity CLI outside `openmoat
  run`, which has no command for it yet, and of Claude Code before 2.1.310 until it is
  updated. `status` and `doctor` name both as failing open there. Without strict mode no
  call is decided differently, and nothing changes on Linux and macOS.
- ADR-149's text about the Antigravity CLI is history; its spec and `HOST.md` hold what is
  true now.
- When a Windows run shows that `agy` blocks, or its hook command gets a deny there, its
  override goes.
