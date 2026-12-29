# ADR-153: Cloud protocol v1.1, opt-in additions

Status: accepted, planned (nothing below is built yet) · Date: 2026-12-03 · Decided by
the maintainer · Amends ADR-152 (adds messages and fields under its decision 3) ·
Builds on ADR-044 (session start), ADR-055 (the merge check), ADR-057 (injected input),
ADR-106 (decoy keys), ADR-109 (transcript reads), ADR-117 (the possession gate),
ADR-119 (team bundles), ADR-148 (the optional control plane), ADR-149 (strict mode),
ADR-150 (session end), ADR-152 (Cloud protocol v1)

## Context

ADR-152 fixed Cloud protocol v1.0: decision events (metadata only by default), inventory,
checkpoints, enrolment, approvals and the team bundle descriptor. Its decision 1 says a
message it does not define is not sent, and its decision 3 lets the protocol grow only
by additions within a major version.

A console built on v1.0 can say which calls were decided and how. It cannot say:

- how a session got to a held call: which earlier call read a secret or brought in
  untrusted content (session taint, [POLICY.md §4.1](../POLICY.md#41-session-taint));
- when a session started and ended, and whether it ran under `openmoat run` or in
  strict mode;
- which model an agent used and how many tokens it spent;
- which repository or MCP server a call belonged to;
- whether a machine took the team's newest bundle;
- how much a person loosened their own machine (trusted repositories, allow rules,
  session grants) and how many brokered secrets it holds;
- what the merge check found in CI;
- that a machine left the organisation.

Each of these tells a team something real, and each tells Cloud more about a person's
work. This ADR adds them as protocol v1.1, each one off until the machine's own accepted
configuration turns it on.

Terms used below:

- **Group:** a named set of additions that one setting of the Cloud sink in
  `~/.moat/delivery.yaml` turns on or off.
- **Taint step:** a call that made its session stricter for later calls: it read secret
  material, read untrusted content, or brought in text that a later call repeats
  (injected input, ADR-057).
- **Keyed hash, organisation key:** as in ADR-152: HMAC-SHA-256 under the organisation's
  32-byte key, which machines hold and Cloud never receives.
- **Display name:** the readable name of a repository or MCP server, sent beside its
  keyed hash only when the machine says so.

## Decision

1. **All additive; v1.1.** Every change below is a new optional field or a new message.
   `openmoat-protocol`'s `CURRENT` becomes `1.1`. A receiver at 1.1 reads 1.0 and 1.1
   (`Version::accepts`). A machine at 1.1 sending to a receiver at 1.0 writes 1.0
   (`Version::negotiate`): it leaves out the new fields and holds the new messages in
   the local log until the receiver reads 1.1. Because every protocol object refuses
   fields it does not define (`deny_unknown_fields`), a 1.0 receiver never half-reads a
   1.1 field; it refuses the message, so leaving the fields out is the sender's job and
   is tested.

2. **Metadata only stays the default, and every addition is off by default.** The Cloud
   sink's entry in `delivery.yaml` gains two settings, to be built:

   ```yaml
   sinks:
     - id: cloud
       cloud: https://api.openmoat.dev
       full_text: false                 # ADR-152 decision 5
       share: [sessions, taint, usage, identities, team, local_state]
       share_names: false               # display names of repositories and MCP servers
   ```

   `share:` lists the groups this machine sends; an empty or absent list sends v1.0's
   metadata only. `delivery.yaml` is pinned by the policy lock, so turning a group on
   or off stops every agent call until a person runs `openmoat doctor --accept`, which
   re-pins over drift and so asks for the possession code when the gate is enrolled
   (ADR-117). `doctor --accept` is to name each group turned on or off, and
   `share_names`, before it re-pins (to be built; today it shows and asks about a changed
   policy, `doctor/accept.rs`, not what changed inside `delivery.yaml`). Cloud cannot turn a group on: nothing it sends is read
   as configuration.

3. **Taint steps (group `taint`).** `MetadataEvent` gains `taint: [TaintStep]`, empty
   for a call that tainted nothing. A `TaintStep` is:

   | Field | What it is |
   |---|---|
   | `kind` | `secret_read`, `untrusted_content` or `injected_input` |
   | `rule` | the rule id that named the source: `secrets-paths` for a secret read, the rule that decided the fetch, MCP call or search for untrusted content |

   The later calls that taint made stricter already carry `session-taint` or
   `injected-input` in `rules`, so a console can draw the chain within one session
   hash. Never sent: the path read, the URL fetched, the MCP server's or tool's name, the
   repeated text. Privacy: a kind is one of three values and a rule id comes from the
   policy, which a person or a team wrote; this adds no text that v1.0 did not have.

4. **Session start and end (group `sessions`).** `DecisionBatch` gains `sessions:
   [SessionEvent]`:

   | Field | What it is |
   |---|---|
   | `session` | the session's keyed hash, as on its calls |
   | `agent` | the `AgentId` |
   | `ts_ms` | when |
   | `edge` | `start` or `end` |
   | `cause` | for a start: `startup`, `resume`, `clear`, `compact` or `first_call`; for an end: `clear`, `logout`, `exit` or `other` |
   | `under_run` | whether the session's calls come through `openmoat run` (ADR-028) |
   | `strict` | whether `sandbox.strict` is in force (ADR-149) |

   Where it comes from: Claude Code's `SessionStart` and `SessionEnd` hooks, and Cursor's
   `sessionStart` and `sessionEnd` when Cursor runs Claude Code's hooks
   (`claude_code/from_cursor.rs`), both read as `HookEvent::SessionStart` and
   `HookEvent::SessionEnd` in `openmoat-hosts`. No other
   host sends OpenMoat a session event, so for them a start is the first call seen with a
   new session hash (`first_call`) and no end is sent. The host's own reason strings are
   mapped to the closed lists above; an unknown one is `other`, never passed through.
   `under_run` and `strict` are booleans. Privacy: nothing new beyond the time a session
   was open.

5. **Model and token usage (group `usage`).** `DecisionBatch` gains `usage:
   [SessionUsage]`: the session hash, the agent, the time, `model` (a `ModelName`:
   1 to 64 of lowercase letters, digits, `.`, `_`, `:`, `/` and `-`, lower-cased by the
   machine; anything else is left out), and `input`, `output`, `cached` and
   `reasoning` token counts, each optional, as the totals since the session's last
   `SessionUsage`. A field the host does not report is absent, never zero.

   OpenMoat reads them only from what a host already hands its hook, or from the
   metadata fields of the session's transcript, and never reads a prompt to get them:

   | Host | Model | Tokens |
   |---|---|---|
   | Cursor | `model` in every hook payload (fixtures `cursor/fixtures/beforeShellExecution.json`, `preToolUse-shell-3.13.json`) | not in the hook payloads OpenMoat receives: none sent |
   | Codex | `model` in its hook payloads (`codex/fixtures/posttooluse-shell.json`) | its payloads carry none; its session file at `transcript_path` may; to be checked against a real file before any reader is written |
   | Claude Code | not in hook payloads; each assistant line of the transcript at `transcript_path` carries `message.model` | the same lines carry `message.usage` (input, output, cache read and cache creation counts); no reasoning count |
   | Every other host | not in the payloads OpenMoat parses today: none sent | none sent |

   **Claude Code: numbers only, and only when `usage` is on.** Its hook payloads carry
   neither model nor tokens, so the only source is the session transcript, which holds
   the person's prompts too. OpenMoat opens it for this only when the Cloud sink's
   `share:` lists `usage`; with the group off, the transcript is not read for usage at
   all. When it is read, each line is parsed and only two fields of assistant lines are
   taken: `message.model` and the numbers of `message.usage`. Everything else in each
   line, prompt text included, is dropped at once: never kept, matched, logged, written
   to a file or sent. The precedent is ADR-109: its liveness check already reads this
   file and takes only the `tool_use` names to count tool uses
   (`claude_code/session_start.rs`, `tool_uses`).

   **Other agents: what the payload gives.** Codex and Cursor send the model in their
   hook payloads, and OpenMoat takes it from there. Where no source of token counts
   exists, the counts are "not reported": the fields are absent, never zero. A host whose
   documentation states no such field gets no reader: no adapter guesses a field. Privacy: the model name is the one text a host chooses
   that this group sends, so it is a shaped string; counts are numbers.

   [ROADMAP.md](../ROADMAP.md) said "OpenMoat does not know which model is running"; it
   now says where OpenMoat learns it and that it runs no model.

6. **Repository and MCP server identities (group `identities`).** `CallMetadata` gains
   `repository: RepositoryHash` and `mcp_server: McpServerHash`, both optional:

   - a `RepositoryHash` is HMAC-SHA-256, under the **repository key** (below), of the
     working directory's repository identity: the `origin` remote's host and path,
     lower-cased, without scheme, user, password, port or `.git`. A folder with no
     `origin` gets none. The working directory's path is never hashed or sent, since a
     path names the person (`/Users/alice/…`);
   - an `McpServerHash` is the keyed hash (`openmoat-cloud-mcp-server-v1`) of the server's
     name as the agent's configuration names it, for an `mcp` call;
   - `InventorySnapshot.mcp` gains `servers_hashed: [McpServerHash]`.

   **The repository key.** Repository hashes are made under a sub-key, never under the
   organisation key itself, so that CI (decision 9) can make them without holding the
   organisation key:

   ```text
   repository key = HKDF-SHA-256(input key = organisation key,
                                 salt = the organisation's repository salt,
                                 info = "openmoat/ci/repository/v1")
   ```

   - **One derivation for both.** Machines derive the same repository key and use it for
     every `RepositoryHash`, so a hash from CI equals the hash a machine computes for the
     same repository. Command, session and MCP server hashes stay under the organisation
     key with their own domain prefixes, as in ADR-152.
   - **What it can do.** Make repository hashes, and nothing else: the label binds it to
     that one use, it cannot make a command, session or server hash that matches a
     machine's, it reverses no hash, and HKDF gives no way back from it to the
     organisation key.
   - **The salt.** 32 random bytes the organisation makes with its key; not secret. On a
     machine it is a setting of the Cloud sink in `delivery.yaml`, so a change to it is
     accepted with `doctor --accept`; in CI it sits next to the repository key.
   - **Rotation.** The organisation revokes a leaked repository key by making a new salt
     (or, for a change of the scheme, moving the label to `v2`) and handing the new key
     to CI and the new salt to machines. The cost: old and new repository hashes do not
     match, so a console's history splits at the rotation. Cloud can join the two only
     if machines and CI send both hashes (`repository` and an optional
     `repository_previous`) during an overlap the organisation sets, which they do
     only while their `delivery.yaml` names both salts; otherwise the old history stays
     under the old hashes.

   Under `share_names: true` only, a `names` object beside them carries the display
   names: the repository's path on its host (`acme/api`) and the MCP server's configured name, each a
   shaped `DisplayName` (1 to 100 printable characters, no `/` at either end, no `..`),
   passed through the machine's masking first. A display name is text, so it gets its
   own type that can be made only when the sink says `share_names: true`, and a test
   checks that no other path builds one. Privacy: without the organisation key a hash
   names nothing; with names on, Cloud learns which repositories and servers a person
   works with, which is the point of the setting and why it is separate.

7. **The bundle apply result (group `team`).** A new message, `TeamApplyReport`:
   the machine, the time, the team name, the serial and manifest digest the machine is
   reporting about, and `outcome`:

   | Outcome | When |
   |---|---|
   | `fetched` | `team update --from <url>` downloaded and verified a newer serial (ADR-155) |
   | `pending_acceptance` | a verified newer serial waits for a person's `team update` |
   | `accepted` | a person installed it |
   | `failed` | with `reason`: `fetch_failed`, `unsigned`, `wrong_signer`, `digest_mismatch`, `serial_not_newer`, `other_team`, `does_not_parse`, `too_large`, `refused_by_person` or `lock_drift` |
   | `drifted` | the installed bundle's files no longer match the lock or the record |

   `InventorySnapshot.policy.team` gains `pending_serial`, and `MetadataEvent` gains
   `shadow: [{rule, would}]`: the bundle's shadow rules that matched the call and the
   verdict each would have given (ADR-155 decision 6). Privacy: the team's own name,
   serial and rule ids, which Cloud already serves. A reason is a code, never the error's text,
   which could name a path.

8. **Local grants and the secret broker, counts only (group `local_state`).**
   `InventorySnapshot` gains:

   - `grants`: `trusted_repositories` (repository policies pinned by `openmoat trust`),
     `allow_rules` (rules in the `policy.d/approved.yaml` overlay), `session_grants`
     (live entries of `approvals.json`), `gate` (whether the possession gate is
     enrolled, ADR-117), `decoys` (decoy keys planted, ADR-106) and `strict`
     (`sandbox.strict`);
   - `broker`: `brokered_secrets` (entries of `secrets:`) and `minted_active` (minted
     credentials not yet expired, POLICY.md §2.2.1).

   Numbers and booleans only: no repository, rule text, secret name, host or value.
   Privacy: a count says how much a person loosened, not what.

9. **The merge check's result (group `check_diff`).** A new message, `CheckDiffReport`,
   sent by `openmoat policy check-diff` in CI: the repository hash, the time, the
   policy's SHA-256, and the count of findings per verdict (`deny`, `review`) and of
   widenings (`diff-widens`), with the rule ids that fired and how often. No file name,
   line or reason. A CI job is not an enrolled machine and has no `~/.moat`, so this
   message has its own path, built in `commands/policy/diff/deliver.rs`:
   `check-diff --deliver <file>` reads a delivery file of the same shape from the
   repository, its token from `OPENMOAT_CLOUD_TOKEN` and the repository key (decision 6,
   64 hex digits) from `OPENMOAT_CLOUD_REPOSITORY_KEY`, both set from the CI's secret
   store, and sends only when that file's Cloud sink lists `check_diff` in `share:`.
   With `--base`, a relative path is read as the base revision has it, as the policy
   files are, so the change under review cannot turn sending on or move the sink's URL.
   The repository hash is made from the `origin` remote by the code a machine uses
   (`RepositoryHash::of_remote`). The policy's SHA-256 is that of the policy file's
   text (the shipped default's without `--policy`). The request is `POST <sink
   url>/v1/ci/check-diff` with `Authorization: Bearer <token>` and the message as its
   JSON body, through the client every Cloud request uses (https only, plain http to
   the machine itself only in a debug build); Cloud answers `202` with
   `{ "accepted": true }`, for a duplicate too. Delivery never changes check-diff's exit
   code: a result sent or not sent is one line on stderr. CI never holds the
   organisation key: the repository key makes the same repository hash a machine
   makes, and nothing else. The file is reviewed as any change to the workflow is;
   there is no `doctor --accept` in CI.

10. **`cloud leave`.** A new message, `MachineLeave`: the machine and the time, sent
    with the machine's token. Cloud revokes that token on receipt. `openmoat cloud leave`
    is a person's command at a terminal, denied to agents (`kernel-self`, as
    `cloud enrol`). It sends `MachineLeave`, then removes the Cloud sink from
    `delivery.yaml`, deletes the token and re-pins the lock for that file only, since
    removing a sink sends less. When Cloud cannot be reached it still removes the sink
    and the token locally and says that the token stays valid until someone revokes it
    in the console. Leaving is not a group: it is always available.

11. **What does not change.** ADR-152's decisions 4 to 8 stand: the default metadata-only
    event, full text only by a person's accept, enrolment, approvals and bundles. Each
    schema change is named here and written in `openmoat-protocol` with its generated
    schema, examples and tests, in the same pull request as the command that sends it:
    `MetadataEvent.taint` and `.shadow`, `DecisionBatch.sessions` and `.usage`,
    `CallMetadata.repository`, `.repository_previous`, `.mcp_server` and `.names`,
    `InventorySnapshot.mcp.servers_hashed`, `.policy.team.pending_serial`, `.grants` and
    `.broker`, and the new messages `team-apply-report`, `check-diff-report` and
    `machine-leave`.

## Threat model changes

[THREAT_MODEL.md §8](../THREAT_MODEL.md#8-the-cloud-protocol) gains, when each
addition is built:

| Attack | What limits it | Still open |
|---|---|---|
| A compromised Cloud learns how a session went (taint, sessions) | Kinds and causes are closed lists; rule ids come from the policy | Timing: when a person worked, and how long |
| A host smuggles text out through the model name | `ModelName` is shaped and length-limited; anything else is left out | 64 characters of the allowed set still leave the machine when a hostile project sets the model name (Codex reads `model` from project settings) |
| A transcript reader keeps a prompt | It reads the transcript only with `usage` on, takes two fields of assistant lines and drops the rest at once; a test feeds a transcript whose prompts hold a token, a path and a host and checks none reaches the message | The prompt bytes are parsed on the machine; a bug in the reader is a bug on the machine, not a leak to Cloud, unless it puts text in a field, which the types refuse |
| A compromised Cloud tests guesses against repository or server hashes | HMAC under the organisation key (servers) or the repository key derived from it (repositories) | As ADR-152: whoever holds the organisation key, every enrolled machine, can test guesses. Public repository names are easy guesses for that holder |
| Display names reveal what a person works on | Off unless `share_names: true`, accepted by a person; masked; a type only that setting can build | Once on, Cloud stores them |
| A forged apply result hides a machine that did not update | A stolen token can send false reports, as false events (ADR-152) | The console's view is a claim; `inventory --check` on the machine is the check |
| A stolen token sends `MachineLeave` | It revokes that token, which is what a person would do with a stolen token | The machine's delivery stops until a person enrols again; the console shows the leave |
| An agent runs `cloud leave` to stop delivery | `kernel-self` denies it, as `cloud enrol`; it refuses without a terminal | — |
| The repository key leaks from a CI secret store | CI holds only the HKDF-derived repository key, never the organisation key; it makes repository hashes only, reverses nothing and gives no way back to the organisation key; rotation by a new salt or label version revokes it | A holder can test whether a guessed repository name is in use in the organisation, and nothing more: no command, session or server hash, no event content |
## Consequences

- A team can turn on what it needs, machine by machine, and a person sees each group in
  `delivery.yaml` and in what `doctor --accept` names.
- Every group a machine turns on sends more than metadata only. The default does not
  change, and nothing Cloud does can change it.
- Model and token numbers exist only for the hosts in decision 5's table; a console must
  show "not reported", not zero, for the rest.
- A machine at 1.1 and a Cloud at 1.0 keep working; the new messages wait in the local
  log as any delivery does when its sink is behind (ADR-081).
- The protocol crate's rule "metadata-only types hold no text" gains two shaped
  exceptions, `ModelName` and `DisplayName`; each is listed in the crate's docs and
  tested as `MachineName` is.
- `check_diff` puts a derived repository key in CI, never the organisation key.
  Rotating it splits repository history unless both hashes are sent for an overlap.

## Alternatives considered

- **Send everything by default and offer an opt-out.** Rejected: ADR-148 invariant 5 and
  ADR-152 decision 4 make metadata only the default, and a person cannot opt out of what
  already left.
- **One switch for every addition.** Rejected: a team that wants token counts should not
  have to send repository names to get them.
- **Plain SHA-256 of repository names.** Rejected: anyone can hash
  `github.com/acme/api` and compare.
- **Reading token counts from the model API's traffic in `openmoat proxy`.** Rejected:
  it would mean reading request and answer bodies that hold prompts, and only covers
  agents whose traffic goes through the proxy.
- **A major version, 2.0.** Rejected: every change is additive, which is what a minor
  version is for (ADR-152 decision 3).

## Tests

None in this ADR: it changes no code. Every ADR-152 test stays and must still pass: a
metadata-only event carries none of the fields ADR-152 decision 4 excludes, with every
group on; the HMAC key file is denied to agents; a message of an unknown major version is
refused. Each addition brings: its schema, example and round trip; a 1.1 sender writing
1.0 leaves the field or message out; with its group off, nothing of it is sent; the
masking test over the new texts (`ModelName`, `DisplayName`); `cloud leave` is
`kernel-self` for agents, by name and by path. And:

- **Usage reads numbers only.** A Claude Code transcript with a planted secret in a
  prompt, read with `usage` on, yields only the model and the token counts; the secret
  appears in no message, no audit row, no log line and no file OpenMoat writes. With
  `usage` off, the transcript is not opened for usage.
- **One repository derivation.** The repository key derived on a machine and the one
  derived for CI from the same organisation key and salt are equal, and give the same
  `RepositoryHash` for the same remote; a command, session or server hash made under the
  repository key never equals the machine's; a new salt or label version gives a
  different hash.
