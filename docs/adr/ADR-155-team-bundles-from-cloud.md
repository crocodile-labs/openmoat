# ADR-155: Team bundles from Cloud: pull, accept, stages, rollback

Status: accepted; decisions 2, 3, 7 and 8 are built on the machine (2026-12-31), the shadow
rules of decision 6 are not, and the stages of decision 4 are Cloud's; decision 3's "automatic install"
is answered by [ADR-177](ADR-177-administrator-managed-policy-layer.md) (proposed) for a
layer the computer's administrator owns, and stays future work for a joined team · Date:
2026-12-03 · Decided by the maintainer · Amends ADR-119 §1 ("OpenMoat fetches nothing and refuses a URL") · Is
the ADR that ADR-148 §4.4 and ADR-152 decision 8 asked for · Builds on ADR-111
(never-widen check), ADR-117 (the possession gate), ADR-119 (team mode), ADR-148 (the
optional control plane), ADR-152 and ADR-153 (Cloud protocol)

## Context

A team bundle (ADR-119) is a folder with one signed manifest: rule files without allow
rules, settings that only raise, and a serial. `openmoat team join <folder>` and
`openmoat team update [<folder>]` verify it against the team key pinned at join, refuse
a serial not above the installed one (`commands/team_mode.rs`), show what the change
widens with ADR-111's check, wait for the person's `y` on a widening, and re-pin. They
refuse a URL: `source_dir` in `commands/team_mode.rs` takes a folder only.

ADR-148 lets Cloud store and serve bundles that the team signs on its own side, and
ADR-152 defined the `TeamBundleDescriptor` a machine reads to fetch one. What is left:
how a machine gets a bundle from Cloud, how a team rolls a new rule out to some machines
first, how it takes a bad bundle back, and how it tries a rule before enforcing it. This
ADR decides those, and keeps the rule that a person on each machine accepts each change.

Terms used below:

- **Serial:** the bundle's number in its manifest; each published bundle has a higher
  one.
- **Stage:** a share of the team's machines that Cloud offers a serial to, before
  the rest.
- **Rollback:** going back to an earlier bundle's rules.
- **Shadow rule:** a rule shipped in a bundle that records what it would have decided
  and decides nothing.

## Decision

1. **Cloud never pushes and never runs anything on a machine.** No Cloud message tells a
   machine to fetch, install, run a command or change a setting. A machine reads from
   Cloud only what ADR-152 lists: enrolment answers, approval answers, and the bundle
   descriptor and files. Every fetch starts on the machine.

2. **Fetch.** Two ways, both to be built:
   - `openmoat team update --from <url>`, by a person at a terminal: fetch the
     descriptor and the files it names over HTTPS into a private folder, then run
     `team update`'s path unchanged on that folder: verify the signature against the
     pinned team key and every digest against the signed manifest, refuse a lower or
     equal serial, show the never-widen check, wait for `y` on a widening, re-pin.
   - `openmoat team update --from <url> --fetch-only`, which a person or an MDM tool
     schedules (cron, launchd, a scheduled task), as `inventory --deliver` is scheduled
     today (ADR-119 §7). It fetches and verifies, keeps the verified bytes under
     `~/.moat/team/pending/`, reports `fetched` or `pending_acceptance` (ADR-153 decision
     7), and changes nothing: no re-pin, no rule in force. The guard never fetches.

   The fetch uses the same limits as a folder: regular files, 1 MiB each, 32 rule files
   at most; no redirect is followed; `https://` only, or `http://` to this machine for
   tests. The descriptor is not trusted (ADR-152 decision 8): a file whose digest the
   signed manifest does not state is refused.

3. **A person accepts each new serial, on the machine.** `openmoat team update` with no
   argument installs the pending bundle after the same checks, at a terminal, with no
   agent among its parents and over an intact lock, as today. A serial that only narrows
   installs after the person runs the command; one that widens, or that the check cannot
   rank, waits for `y`. Automatic install of narrowing updates stays future work that
   needs its own ADR (ADR-148 §4).

4. **Stages.** A team may publish a serial to a stage first: Cloud offers it, in the
   descriptor's answer, only to a share of the team's machines, picked by a stable hash
   of the machine id so the same machines are first each time, and to more machines as
   the team widens the stage. A stage decides only which machines may *see* a serial.
   It changes nothing in what a machine checks: a machine outside the stage still gets
   the previous serial, signed and verified the same way. The stage is Cloud's choice,
   not part of the signed manifest, so the machine cannot check it; decision 8 says what
   that allows.

5. **Rollback is a new, higher serial.** To go back, the team signs the earlier rules
   again under a serial above every one it published. A lower serial is refused by design
   (ADR-119 §3, `commands/team_mode.rs`): there is no "install serial 7 again", so a
   replayed old bundle can never undo a newer narrowing. A rollback that removes a rule
   the bad serial added widens, and so waits for the person's `y` like any widening.

6. **Shadow rules (monitor-only).** A rule in a bundle's rule file may carry
   `shadow: true`, to be built. On the machine:
   - it decides nothing: the call's verdict is what it would be without the rule, and the
     never-widen check counts it as absent;
   - it is not lowered to the OS layers (a bundle's deny rules otherwise are, as a
     pack's);
   - when it matches, the audit event records it beside the real verdict, as the rule
     id and the verdict it would have given; the metadata-only event carries it as
     `shadow: [{rule, would}]`, an additive v1.1 field sent when the Cloud sink's
     `share:` lists `team` (ADR-153). It is not a fifth verdict: the call has one
     verdict, the real one.

   After the number of days the team chooses, a person promotes the rule by publishing a
   new serial without `shadow`: on each machine that is a narrowing, installed by the
   person's `team update`. The reverse, turning an enforced rule into a shadow one,
   widens and waits for `y`. A client that does not
   know `shadow` refuses the bundle as one that does not parse (`does_not_parse`), never
   enforcing or dropping the rule silently.

7. **What the machine reports.** The apply result of ADR-153 decision 7
   (`TeamApplyReport`: fetched, accepted, pending acceptance, failed with a reason code,
   drifted), when the Cloud sink's `share:` lists `team`, and the inventory's
   `policy.team` with `pending_serial`. Without that group, Cloud learns only the serial
   in the inventory, as today.

8. **Interactions.**
   - **ADR-119, team join.** `team join` gains `--from <url>` as `update` does, and
     still needs `--signer` from the person: the team key is never taken from Cloud, so
     a compromised Cloud cannot make a machine trust another key.
   - **ADR-117, the gate.** Today `team join`, `update` and `leave` do not ask for the
     possession code; their shared check (`person` in `commands/team_mode.rs`) is where
     it goes. With this ADR, `team update` asks for it when the never-widen check finds a
     widening, and `team leave` always, as `edit` and `policy install` do; a narrowing
     update asks nothing (ADR-117 §3: commands that only narrow ask nothing).
   - **ADR-148 invariant 2.** Unchanged: bundles carry no allow rules and only stricter
     settings; Cloud holds no key that signs one.

## Threats

| Threat | What limits it | Still open |
|---|---|---|
| A compromised Cloud serves a malicious bundle | Signature under the team key pinned at join, digests, no allow rules, never-widen check, a person's `y` on a widening | A team signing key stolen from the team side: ADR-119's limit |
| A compromised Cloud serves an old bundle | Lower or equal serials are refused | — |
| A compromised Cloud withholds a new serial, or keeps a machine out of every stage | Nothing on the machine: stages are Cloud's choice | A narrowing can be delayed, never turned into a widening. `inventory --check <folder>` against the team's own copy, and the console's serial per machine, show who is behind. A signed expiry or minimum serial in the manifest could bound it; a later ADR |
| Cloud tells a machine to run something | No such message exists (decision 1) | — |
| A shadow rule hides an enforced one | A rule enforced in the installed serial and shadow in the new one is a widening: shown, waits for `y` | — |
| A scheduled `--fetch-only` installs without a person | It writes only `~/.moat/team/pending/`; the rules in force and the lock are untouched | — |

## Consequences

- Teams roll rules out to some machines first, try them as shadow rules, and take a bad
  bundle back, without any machine losing the person's accept or the never-widen check.
- A rollback is an ordinary update; the audit log and the team's own history show each
  serial once.
- A machine at an older client refuses a bundle that uses `shadow`; teams with old
  clients publish without it.
- `docs/TEAM.md` and `docs/LIMITS.md` gain the URL fetch and the scheduled fetch, and
  ADR-119 §1's "refuses a URL" now reads "fetches only with `--from`".

## Alternatives considered

- **Cloud pushes bundles, or runs `team update` on machines.** Rejected: a service that
  can start a command on a machine can do anything the person can, and ADR-148 keeps the
  service from deciding anything.
- **Rollback by installing the earlier serial again.** Rejected: allowing a lower serial
  lets anyone who holds an old signed bundle undo every newer narrowing.
- **Stages signed into the manifest.** Rejected for now: a manifest per stage, or a list
  of machine ids in a signed file, is more for the team to sign and still lets Cloud
  withhold the file. It may come with the signed expiry above.
- **Shadow as a separate bundle.** Rejected: two bundles per team doubles the serials
  and the accept steps; a field on the rule keeps one bundle and one history.

## Tests

None in this ADR: it changes no code. Each change brings: `team update --from` refuses
every bundle `team update <folder>` refuses (unsigned, other key, changed file, lower
serial, allow rule), and a file the manifest does not name; `--fetch-only` changes no
pinned file and no verdict; a shadow rule changes no verdict, is not in a generated
sandbox profile, and records `would`; promoting a shadow rule is a narrowing and
demoting one is a widening in the never-widen check; `team update` over a widening asks
for the gate code when the gate is enrolled; an older client refuses a bundle with
`shadow`.
