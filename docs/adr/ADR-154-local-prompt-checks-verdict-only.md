# ADR-154: Local prompt checks, verdict only

Status: accepted, planned (nothing below is built yet) · Date: 2026-12-03 · Decided by
the maintainer · Builds on ADR-002 (deny is absolute), ADR-025 (quiet by default),
ADR-052 (personal data on its way out), ADR-111 (never-widen check), ADR-119 (team
bundles), ADR-152 and ADR-153 (Cloud protocol)

## Context

OpenMoat decides an agent's tool calls. It does not see what a person types to the
agent. A person who pastes an API key, a private key or a customer's card number into a
prompt sends it to the model's provider before any tool runs, and OpenMoat's taint,
egress and masking rules never see it.

Several agents run a hook when the person submits a prompt, and some of them let that
hook block the prompt. OpenMoat installs none of them today: `HookEvent` in
`openmoat-hosts` has no prompt event, no host spec lists a prompt hook among its
`HookSpec`s (Claude Code: `PreToolUse`, `PostToolUse`, `ConfigChange`, `SessionStart`,
`SessionEnd`; Cursor: `beforeShellExecution`, `beforeReadFile`, `beforeMCPExecution`,
`preToolUse`; Codex: `PreToolUse`, `PostToolUse`), and the end-to-end suite uses
Codex's `UserPromptSubmit` as its example of an event OpenMoat does not handle
(`crates/openmoat-cli/tests/e2e/hosts/rows/codex.rs`). So: none wired today.

Products in this space often answer with a model that reads every prompt and "steers"
the agent. OpenMoat's decisions are deterministic rules over actions
([ROADMAP.md](../ROADMAP.md#not-planned): no model-based decisions), and the text of a
prompt is exactly what Cloud must not receive (ADR-152 decision 4).

Terms used below:

- **Prompt hook:** an agent's hook that runs when the person submits a prompt, with the
  prompt's text in its input, before the agent sends it to the model.
- **Prompt check:** OpenMoat's decision on one prompt, made by such a hook.
- **Monitor-only:** a stage where a check records what it would have done and does
  nothing else.

## Decision

1. **Where.** On each agent whose prompt hook its vendor documents, an adapter is
   added as for every other hook (the host's spec, `docs/ADDING_AN_AGENT.md`):
   checked against the vendor's documentation and a real payload, with fixtures, and
   no field guessed. Candidates named by their vendors, each to be confirmed when its
   adapter is written: Claude Code's `UserPromptSubmit`, Codex's `UserPromptSubmit`,
   Cursor's `beforeSubmitPrompt`. A host whose hook cannot block a prompt gets
   monitor-only and warnings at most, and its row in
   [FEATURES.md](../FEATURES.md) says so.

2. **How: on the machine, deterministic rules, never a model.** The prompt is checked
   in `openmoat guard` with the same kinds of detectors OpenMoat already runs:

   | Rule id | What it finds |
   |---|---|
   | `prompt-secret` | tokens and keys of the audit log's secret patterns, and the values of the policy's brokered secrets |
   | `prompt-private-key` | a PEM or OpenSSH private key block |
   | `prompt-card` | a payment card number, by ADR-052's `card` check (prefix, length, Luhn, published test numbers left out) |
   | `prompt-personal-data` | ADR-052's `emails` class (10 or more distinct addresses), and further classes only as each gets its own fixtures |

   No model, no network call, no score. The same prompt always gets the same verdict.

3. **Verdicts.** A rule's verdict is `deny` or `review`:
   - `deny` blocks the prompt. The host shows the person the rule and what kind of value
     it found, never the value: "the prompt holds a private key (prompt-private-key); it
     was not sent". The person edits and sends again.
   - `review` lets the prompt go and warns: the host shows the same kind of message
     where it can show a hook's output, and the audit log records it. A prompt cannot
     wait for an approval as a tool call can: the person who would approve it is the
     one who typed it.

   Per ADR-002, a `deny` is absolute; no allow rule exempts a prompt from it. Removing
   or narrowing a rule is how a person turns one off, and the never-widen check (ADR-111)
   ranks that as a widening.

4. **Stages.** A policy setting, `prompts: off | monitor | enforce`, to be built:
   - `off`: no check;
   - `monitor`: each prompt is checked and the would-be verdict recorded, and nothing is
     blocked or shown;
   - `enforce`: as decision 3.

   The default policy starts at `off` (quiet by default, ADR-025); a later release may
   move the default after monitor-only data from real use. A team bundle may raise it
   (`off` < `monitor` < `enforce`), as its other settings only raise (ADR-119): a
   seventh bundle setting. On an internal error, `enforce` denies the prompt (fail
   closed, AGENTS.md invariant 4) and `monitor` lets it go and records the error.

5. **What is kept and what is sent.** The prompt's text is never stored, on the machine
   or anywhere else, and never sent. The local audit log records a prompt check as an
   event with tool kind `prompt`, no action, the verdict (or the would-be verdict under
   `monitor`, marked so) and the rule ids. There is no hash of the prompt either: a
   keyed hash of a short prompt can be tested against guesses by anyone who holds the
   organisation key. Cloud gets the ordinary metadata-only event (ADR-152 decision 4):
   agent, session hash, tool kind `prompt`, `command: null`, verdict, rule ids. Full
   text, when a machine turned it on, still carries no prompt text. Adding `prompt` to
   the tool kinds is a core change (`openmoat_core::Kind`) and, in the protocol, an
   additive v1.1 value that a 1.1 sender leaves out for a 1.0 receiver (ADR-153
   decision 1).

## Limits

- **Pattern rules miss things.** A key split across lines, encoded, described in words,
  or of a shape no pattern knows passes. A customer's name or address has no pattern.
  The check catches the common accident, not a person set on sending something.
- **Not every agent has a prompt hook,** and not every prompt hook can block. Where none
  exists, nothing is checked, and `openmoat status` is to say so per agent.
- **Only the typed prompt.** Files the person attaches, text an IDE adds, and what tools
  return are not in the prompt hook's input on every host. What tools read and send is
  the tool-call guard's job, as today.
- **False positives.** A test card number outside the published list, or a key-shaped
  fixture, is held. That is what `monitor` is for before `enforce`.

## Consequences

- A person who pastes a secret into a prompt is stopped before it reaches the model's
  provider, on the agents that let a hook block a prompt.
- A console learns how often prompts were held and by which rule, never what they said.
- Each prompt adds one hook run before the agent answers; the check is a text scan with
  no I/O beyond reading the policy the guard already reads.
- The rules are new rule ids in the default policy and new fixtures in
  `tests/conformance/`.

## Alternatives considered

- **A model that reads each prompt and steers the agent.** Rejected. It is not
  deterministic: the same prompt can pass once and be held the next time, which no test
  can pin and no person can predict. It needs the prompt's text in a model, on the
  machine or at a provider, which is the data this check exists to keep in. OpenMoat runs
  no model (ROADMAP "Not planned").
- **Sending prompts, or their hashes, to Cloud for central checks.** Rejected: it moves
  the most private text a person writes off the machine, against ADR-152 decision 4.
- **Masking the value and letting the prompt go.** Rejected for now: rewriting a prompt
  is not something every host's hook allows, and a silently changed prompt confuses the
  person. Blocking with the reason lets them choose.

## Tests

None in this ADR: it changes no code. Each adapter brings its fixtures and the
end-to-end row in the hosts suite. The check brings: conformance cases per rule (held
and not held, test card numbers left alone); a test that the audit event and the Cloud
event of a held prompt carry none of the prompt's text, hash or length; `monitor`
blocks nothing; `enforce` denies on an internal error; the never-widen check ranks
`enforce` → `monitor` → `off` as widening; a team bundle that sets `prompts: off` does
not parse.
