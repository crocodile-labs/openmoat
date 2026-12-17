# ADR-167: The readers of the v1.1 groups, and usage as running totals

Status: accepted · Date: 2026-12-17 · Amends ADR-153 decision 5 (usage counts are
running totals, not counts since the last report) · Builds on ADR-020 (session taint),
ADR-081 (live delivery), ADR-109 (transcript reads), ADR-150 (session end), ADR-152
(Cloud protocol v1), ADR-153 (v1.1 groups)

## Context

ADR-153 defined protocol v1.1's groups and the Cloud sink limits every batch to the
groups `share:` lists, but nothing filled them: taint and shadow were always empty and
`sessions` and `usage` never set (DELIVERY.md said the readers were "still to be built").

Delivery's retries make one more problem visible. The sink rebuilds a batch from its
cursor until Cloud answers `2xx`; a batch whose answer was lost is sent again. Events
carry an id, and Cloud keeps each machine's high-water mark, so an event is stored once.
Nothing else in a batch has an id. A gap names its own range, and Cloud stores it once
by that range. A session start or end is a fact Cloud can apply twice with the same
result. But ADR-153 defined `SessionUsage` counts as "the totals since the session's
last report": a resent batch would add its tokens twice, and a lost one would lose them.

The candidates were:

- **A batch id** in `DecisionBatch` (protocol 1.2): the sink would have to keep the id
  of an unanswered batch and rebuild the same body under it, and Cloud a table of seen
  ids per machine. A batch is rebuilt from the log, and a usage reading taken later
  differs, so the same id would cover different bodies.
- **A natural key per group:** for usage that means an id per report, which the machine
  would have to keep.
- **Running totals:** each report carries the session's totals for one model so far.
  Cloud keeps the latest totals per session and model and counts only an increase.

## Decision

1. **`SessionUsage` is a running total per session and model.** A machine sends one
   report per model a session used, each with that model's totals to date. A count the
   host does not report is absent, never zero, as before. No field changes, so the
   schema and the frozen corpus (ADR-158) are unchanged and no version moves: no sender
   or receiver used the old meaning. A resent or late report adds nothing, because Cloud
   counts only what exceeds the totals it holds; a lost one loses nothing.

2. **Sessions (`sessions`).** Claude Code's `SessionStart` and `SessionEnd` hooks
   already record a row. The guard now records the edge with it, as version 16 of the
   audit log's `session_marks` table (`openmoat-audit`, `store/session_marks.rs`):
   - start or end;
   - the cause, mapped from the host's string to the closed list: `startup`, `resume`,
     `clear` and `compact` for a start; `clear`, `logout`, `prompt_input_exit` → `exit`
     for an end; anything else `other`, never passed through;
   - `under_run`, and `strict` (`sandbox.strict` of the person's policy).

   The sink sends a `SessionEvent` for each marked row in the batch, with the row's
   time. `first_call` is not sent: a host without session hooks has no row to mark, and
   Cloud dates such a session from its first call.

3. **Taint (`taint`).** For each call of the batch that ran, the sink classifies the
   recorded action as the guard's session fold does (`CompiledPolicy::exposure`, under
   the policy in force in the call's directory now):
   - a read the `secrets-paths` group names is `secret_read`, rule `secrets-paths`;
   - a fetch, search, MCP result or unknown tool is `untrusted_content`, named by the
     first rule that decided the call.

   `injected_input` is not sent: which call brought in text that a later call repeats is
   known only when the later one is decided. A call recorded without a directory, or in
   one whose policy no longer compiles, gets no step. This is a report, so it never
   stops a delivery.

4. **Identities (`identities`).** With the sink's `repository_salt` set, each call's
   working directory is hashed by its repository's `origin` remote (ADR-153 decision 6).
   The remote is read as text from the repository's git configuration
   (`project_settings/git_config.rs`), never by running git, which would run the
   programs that configuration names. Not built: `mcp_server`, display names
   (`share_names`) and `repository_previous`.

5. **Usage (`usage`).** Only Claude Code's transcript carries tokens (ADR-153 decision
   5).
   - **When it is read.** The sink opens a transcript only with `usage` on, and only for
     the Claude Code sessions in the batch. It finds the file as
     `projects/*/<session id>.jsonl` under the directory `hosts.json` records, and only
     for a session id of plain characters. The folder is a host spec fact
     (`HostSpec::transcripts`, set for Claude Code alone), so delivery names no host.
   - **What is kept.** Each line is parsed into three fields of an assistant message
     (`id`, `model`, the numbers of `usage`). Serde skips everything else, prompt and
     answer text included.
   - **How it counts.** Input is input plus cache-creation tokens; cached is cache-read
     tokens; reasoning is not reported. An answer's id counts once, since Claude Code
     writes one line per content block, each with the same usage.
   - **The cache.** `delivery/usage.json` keeps how far each of the last 64 sessions was
     read. It holds only offsets, recent message ids, model names and numbers. Losing it
     costs a full read, never a double count.

   Codex and Cursor name a model in their payloads; recording it is left to a later
   change, so they send no usage yet.

6. **Shadow (`team`).** Team bundles have no shadow rules yet (ADR-155 decision 6), so
   `shadow` stays empty. Cloud stores it when it comes.

## Consequences

- With the groups on, Cloud learns each session's start, end and cause, which calls
  made it stricter (rule id and kind), its repository hash, and Claude Code's model
  names and token totals. Each group is still off until a person accepts it
  (ADR-153 decision 2).
- The audit log moves to version 16. An older build refuses a log a newer one wrote, as
  for every version (`SchemaTooNew`).
- A delivery run reads a long transcript once, then only what was added since.
- Cloud stores usage per session and model and adds increases to its daily totals: its
  decision 0022.

## Tests

- **Audit log:** `store::session_marks::tests` (a mark reads back with its row; a log
  from version 15 gains the table).
- **Guard:** `commands::guard::session_end::tests::an_end_records_its_reason_as_the_closed_list_says_it`.
- **Git remote:** `project_settings::git_config::tests::the_origin_remote_is_read_without_running_git`.
- **Taint steps:** `delivery::to_cloud::taint::tests`.
- **Usage:**
  - `delivery::to_cloud::usage::tests::each_answer_counts_once_per_model_and_the_totals_only_grow`;
  - `…::a_prompt_never_leaves_the_transcript`, ADR-153's test: a planted token, path and
    host reach neither the totals nor the cache file;
  - `…::a_half_written_line_waits_for_its_end`;
  - `…::a_session_id_that_is_not_plain_reads_no_file`.
- **The batch:**
  - `delivery::to_cloud::tests::each_group_on_adds_its_part_and_nothing_else`: no
    session id, prompt, host, repository name or path in the batch;
  - `…::with_every_group_off_the_batch_is_metadata_only_and_no_transcript_is_read`.
