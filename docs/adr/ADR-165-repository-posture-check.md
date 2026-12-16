# ADR-165: A repository's posture: `openmoat policy check-repo`

Status: proposed · Date: 2026-12-16 · Decided by the maintainer · Builds on ADR-022, ADR-050,
ADR-055, ADR-057

## Context

`check-diff` (ADR-050, ADR-055) decides a change. Nothing decides what a repository already
holds, and in 2026 most of what steers a coding agent is a file in the repository:
- **Instruction files** the agent reads as trusted context, such as `CLAUDE.md` and
  `AGENTS.md`. Research in 2026 confirmed hidden or planted instructions in them on every
  major agent.
- **Settings files** the agent's host acts on without asking the model:
  - `.claude/settings.json`'s hooks and `permissions.allow`;
  - `.mcp.json`'s servers;
  - `enableAllProjectMcpServers`.
- **Workflows** that run an agent with the repository's secrets on input anyone may write.

A clone of a repository with a poisoned `.mcp.json` runs the attacker's server the first time
someone opens it with an agent. A machine running OpenMoat holds that call. A repository
should still be checked before anyone opens it, and Cloud (decision 0018 in openmoat-cloud)
needs one engine to check every repository a workspace connects.

## Decision

1. **One command.** `openmoat policy check-repo [<dir>]` (default `.`) reads a working tree.
   - It never runs anything in the tree and never reaches the network.
   - It follows no symbolic link out of the tree. A link is reported where it points
     outside (`repo-link`).
   - It reads at most 4 MiB per file and 20,000 files. Past that it reports
     `repo-unchecked` with what was left. It never returns a clean result instead.
   - Exit codes, `--format text|json|github` and `--fail-on` are the same as `check-diff`
     (ADR-050 §5).
   - The JSON finding schema is shared with `check-diff`: `rule`, `level`, `path`, `line`,
     `message`, `fix`. It never includes the matched text.
2. **What it checks.** Each check is a rule id in the default policy's facts
   (`spec/facts/rules.json`, ADR-160), so Cloud and docs name the same rules.
   1. **Instruction files.** The files the host specs name as instructions, including
      `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, `.cursorrules`, `.cursor/rules/**`,
      `.github/copilot-instructions.md` and `.windsurfrules`:
      - `review` `instr-hidden-text`: bidirectional controls, Unicode tag characters,
        zero-width characters inside words, or HTML comments that hold commands.
      - `review` `instr-command`, and `deny` when the host is not allowed:
        - a command the ADR-057 token reader finds, checked against the policy as if it
          ran, where the policy says `deny` or `review`;
        - a host the policy does not allow.
      - The same reader as ADR-057, so a rule that holds a planted command at run time
        also reports it at rest.
   2. **Agent settings.** The settings files the host specs name:
      - `review` `settings-hook`: a hook that runs a command;
      - `deny` `settings-broad-allow`: an allow rule wider than the policy, such as
        `Bash(*)` or `*`;
      - `review` `settings-mcp-auto`: MCP servers enabled without asking
        (`enableAllProjectMcpServers`);
      - `deny` `settings-bypass`: a setting that turns the host's own checks off.
   3. **MCP servers** (`.mcp.json`, `.cursor/mcp.json`, `.vscode/mcp.json` and the hosts'
      other files):
      - `review` `mcp-unpinned`: a server started from a package with no exact version
        (`npx pkg`, `uvx pkg`);
      - `review` `mcp-remote`: a remote server on a host the policy does not allow;
      - `deny` `mcp-inline-secret`: a value in `env` or `headers` that the token scanner
        recognises.
   4. **Workflows** (`.github/workflows/*.yml`):
      - `deny` `wf-untrusted-checkout`: `pull_request_target` or `workflow_run` that checks
        out the head;
      - `review` `wf-write-all`: `permissions: write-all`, or no `permissions` at all;
      - `review` `wf-unpinned-action`: a third-party action not pinned to a full SHA;
      - `deny` `wf-agent-untrusted`: an agent's action given secrets, or write permissions,
        on a trigger anyone may start (issues, comments, `pull_request_target`);
      - `review` `wf-injection`: `${{ github.event.* }}` text interpolated into `run:`.
   5. **Secrets in the tree.** `deny` `repo-secret`, from the push check's scanner. The
      value is never printed.
   6. **The repository's policy.** `.moat/policy.yaml` is merged untrusted, as ADR-022
      does, and any rule it adds is reported (`repo-policy`) for review.
3. **Quiet on normal repositories.** Every rule has a test that proves it stays quiet:
   - an instruction file with ordinary build steps;
   - a pinned MCP server;
   - a workflow with `contents: read` and pinned actions;
   - a hook that runs `openmoat`.
   A corpus of 50 popular public repositories runs in CI, and new noise there fails the
   build.
4. **Library first.** The checks live in `openmoat-core` (`repo_posture`), and the CLI is a
   thin caller. The rules from `check-diff` that the checks need move there too. Cloud can
   then link the engine at the pin (ADR-158), and needs no binary.
5. **Provenance needs no trailer.** Cloud tells which commits an agent wrote under OpenMoat
   from the session audit, not from a commit trailer anyone could type:
   - The push check already sees each `git push` a session makes. It now also records the
     pushed commit ids in the audit as `push.commits`, schema 11, at most 256 per push.
   - It records no file contents or messages.
   - Cloud matches those ids, from the machine's signed audit, to a pull request's commits.
   - Until audit events reach Cloud, a pull request shows only what GitHub shows. This
     includes the co-author lines and bot accounts of known agents, labelled *declared by
     the commit*, never *verified*.

## Consequences

- Anyone can run the posture check without Cloud, locally or in CI, and the GitHub Action
  gains `mode: repo`.
- New rule ids enter `rules.json`, so docs and Cloud can't drift.
- `openmoat-core` grows the diff and posture engines. The CLI keeps the git and file reading.
- Schema 11 adds `push.commits`. Older audits simply lack it.

## Tests

- One test per rule that trips, and one that stays quiet.
- A symbolic link escaping the tree.
- The file and size limits reporting `repo-unchecked`.
- No matched text in any output format.
- The JSON schema shared with `check-diff`.
- The popular-repositories corpus with zero new findings.
- `push.commits` recorded, capped, and absent from older audits.
