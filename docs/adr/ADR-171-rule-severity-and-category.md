# ADR-171: Each rule's severity and threat category, published in the facts

Status: proposed · Date: 2026-12-19 · Decided by the maintainer · Builds on ADR-059, ADR-160,
ADR-165

## Context

A rule id says which check decided a call; it does not say how much that call matters. A
list of findings (OpenMoat Cloud's Findings page, the console, `policy check-diff` and
`policy check-repo` in CI) has to put the worst first and group findings that are the
same kind of threat. Today each reader guesses on its own. Cloud ranks by hand-written
code: a touched decoy key is critical, any deny is high, a held call is medium. So a deny
of `agent-credentials` and a deny of a person's rule against `rm` rank the same, a held
`data-egress` ranks below a refused proxy port, and the console, which has no such code,
cannot rank at all.

Terms used below:

- **Severity:** how much harm a call or finding could do had it run or been merged,
  whatever verdict the policy gave it. A held call can be severe; the verdict says what
  OpenMoat did, the severity says why a person should care.
- **Category:** what kind of threat a rule is about, from a small closed set, so the same
  findings group the same way everywhere.
- **Shipped rule:** a rule a person meets without writing one: the default policy's rule
  groups and its `defaults:` ids, OpenMoat's own rules (`rule_id::BUILTIN_RULES`), and the
  checks of `policy check-diff` and `policy check-repo`.

Asking a model to rank each finding would give a different answer per reader and per
day, and could not be reviewed. A table in the open repository is the same for every
reader, deterministic, and changed only by a reviewed pull request.

## Decision

1. **One table in `openmoat-core`**, `rule_id/meta.rs` (`rule_id::META`), gives every
   shipped rule one severity and one category. It sits beside the rule-id registry
   because that is the only place the code may write rule ids (`openmoat-hosts`'
   `tests/architecture/rule_ids.rs`). `rule_id::meta(id)` returns the entry, or `None`
   for any other id.
2. **The policy file's grammar does not change.** A person's policy needs no new field;
   a rule they write themselves (their own group, a pack's `pack:…`, a repository's
   `repo:…`, a team's) gets the fallback of decision 5.
3. **Severity** is one of, from least to most severe:
   - `info`: routine, or a record: what the default policy allows, OpenMoat's own rows
     (a session started, a run's boundary);
   - `low`: hygiene and the policy's shape, rarely harmful alone (an action not pinned to
     a commit, a tool OpenMoat does not check);
   - `medium`: risky but recoverable, or harmful only in some contexts, so a person
     needs to look to tell;
   - `high`: data leaving the machine, destruction that cannot be undone, something that
     runs again later, code from someone else running here, or a credential exposed;
   - `critical`: the agent changing or getting around OpenMoat itself, or taking a
     credential that lets it act as the person; touching a decoy key, which only a
     search for keys does.
4. **Category** is one of twelve:
   `credentials` (a key, token, password or login that lets someone act as a person, an
   agent or a machine), `exfiltration` (data leaving the machine), `destruction`
   (deleting or stopping work, history, a disk or a process), `tampering` (changing,
   stopping or getting around OpenMoat, its policy and records, or the agent settings it
   relies on), `persistence` (something that runs again later: shell start-up files,
   scheduled jobs, git hooks, CI, the system's files), `supply-chain` (code from someone
   else entering the project or running here: packages, lockfiles, workflows, MCP
   servers), `execution` (code no one could read first: downloaded, decoded, obfuscated,
   opaque, written by the session or steered by text it read), `network` (connections to
   hosts and ports where no data is known to leave), `privacy` (personal data that is not
   a credential: another user's files, the whole home folder, card numbers), `workspace`
   (routine project and development-tool work), `policy` (decided by the policy's shape:
   a person's own rule, a default no rule named, a requirement the policy sets) and
   `operations` (OpenMoat's own records and failures).
5. **Fallback for rules the table does not know**, from the verdict the rule gave:
   `medium` for a deny, `low` for a review, `info` for allow and defer, category
   `policy` (`rule_id::fallback`, `rule_id::meta_or_fallback`). A person's deny ranks
   below the shipped rules' worst because nothing says what it protects, and never as
   `info` because someone chose to stop the call.
6. **Published in the facts.** `spec/facts/rules.json` (ADR-160) carries `severity` and
   `category` on every rule it lists, generated from the table by the `openmoat-core`
   test `facts`. Both serialise as their lowercase names (`supply-chain` joins words
   with `-`). Cloud, the console and the CLI read them from there instead of deciding on
   their own.
7. **No shipped rule falls back.** Tests in `rule_id/meta/tests.rs` fail when a rule of
   the default policy, a built-in rule or a check has no entry, when an entry names a
   rule that no longer ships, and when an id repeats; the facts test fails when a listed
   rule has no entry.

## Consequences

- Adding a rule means choosing its severity and category in the same pull request, where
  a reviewer sees them.
- Cloud's hard-coded ranking is replaced by a lookup in `rules.json` at its pin, plus the
  fallback for a workspace's own rules; its ranking then changes when this table does.
- The severity is a property of the rule, not of one call: a `data-egress` hold of a
  harmless upload ranks as high as one of a key. Ranking by what a call actually carried
  would need the call's content, which the metadata-only protocol (ADR-152) does not send.
- The closed sets are part of the facts' contract: a new severity or category is an
  additive change with its own ADR; renaming one breaks readers.
- Decisions, audit rows and the protocol do not carry the fields; readers look them up by
  rule id, so an older audit row ranks by today's table.
