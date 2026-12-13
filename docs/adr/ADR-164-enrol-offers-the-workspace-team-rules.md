# ADR-164: `cloud enrol` offers the workspace's team rules, in the same step

Status: proposed · Date: 2026-12-13 · Builds on ADR-117 (the
possession gate), ADR-119 (team mode), ADR-152 decision 8 (team bundles), ADR-153
decision 7 (`TeamApplyReport`), ADR-155 (team bundles from Cloud, `--from`), ADR-156 (system key paths), ADR-163
(enrolment with a pairing code) · Depends on ADR-155's `team update --from <url>` being
built first

## Context

A Cloud workspace has one team bundle: rules signed by the customer's own team key,
stored and served by Cloud, which can only make a machine stricter (ADR-119 §2, "the
layer only narrows"). Cloud's Policies page calls them team rules.

Today a machine gets them in two separate steps that no Cloud screen connects:

1. `openmoat cloud enrol <org>` signs the machine in. It reports to Cloud from then on.
2. `openmoat team join <folder> --signer <key>` pins the team key and installs the
   bundle. With ADR-155 it gains `--from <url>`.

Nothing tells the person about step 2. A machine can enrol, show as Active in Cloud, and
never have the team rules. The person running the command does not know what "team"
means: in Cloud, the team is the workspace, and no screen creates one.

Terms used below:

- **Team rules:** the workspace's team bundle (ADR-119), as Cloud names it.
- **Signer:** the team's public key that verifies the bundle's signature. `team join`
  pins it, and every later `team update` checks against the pin.
- **Descriptor:** the `TeamBundleDescriptor` Cloud serves (ADR-152), naming the bundle's
  files, their digests, the serial and the signer. It is not trusted (ADR-152 decision 8):
  only the signature over the manifest is.

## Decision

1. **The team key comes from the person, never from Cloud** (ADR-155 decision 8: "the
   team key is never taken from Cloud"). `cloud enrol` uses a team key only from one of:
   - `--team-signer <key-file>` on the command line;
   - a key file an admin or MDM tool placed beside ADR-156's organisation key:
     `/Library/Application Support/OpenMoat/team.pub`, `/etc/openmoat/team.pub` or
     `C:\ProgramData\OpenMoat\team.pub`. A public key needs integrity, not secrecy, so
     the file is refused unless it is a regular file that neither the person's account
     nor any other non-admin account can write, in a folder they cannot write;
   - a key already pinned by an earlier `team join`.

   The signer the descriptor names is only a hint: a bundle not signed by the person's
   key is refused with `wrong_signer`.

2. **With a team key, `cloud enrol` offers the team rules after `enrolled`.** When the
   workspace has a published bundle, it fetches the descriptor and files as `team update
   --from` does (ADR-155 decision 2: same limits, HTTPS only, no redirect), verifies the
   signature against the person's key and every digest, and shows:

   ```
   acme has team rules: version 13 · 6 rules · only stricter
   Signed by your team key  SHA256:Qm4f…9xT2
   Use acme's team rules on this machine? [Y/n]
   ```

   Yes runs `team join`'s path unchanged on the fetched folder: it pins the key,
   installs the bundle, re-pins the lock after the possession code when the gate is on
   (ADR-117), and records the change in the policy-change ledger. No keeps the machine
   enrolled without team rules.

3. **Without a team key, `cloud enrol` names the one command.** It enrols the machine,
   installs no team rules, and prints:

   ```
   acme has team rules. Get the team key from your admin, then run:
     openmoat team join --from https://cloud.openmoat.dev/acme/team --signer <key-file>
   ```

   With `--pair` (ADR-163) the CLI still asks nothing: with a key it acts on the "Use
   acme's team rules" box the person ticked on the onboarding page, carried in the
   enrolment answer; without one it prints the command above. Either way it prints the
   version, the key's fingerprint and `openmoat team leave` to undo.

4. **No bundle published yet.** `cloud enrol` says nothing about team rules. Later,
   `openmoat team update` with no argument, on an enrolled machine with no team pin,
   reads the descriptor URL from the enrolment record and, with a team key from decision
   1, offers the same question as decision 2; without one it prints decision 3's
   command. So `openmoat team update` covers both the first join and every new version.

5. **A new outcome, additive within v1.1.** `TeamApplyReport.outcome` gains
   `not_joined`: the machine is enrolled and has no team pin, because the person said no
   or the workspace published nothing until now. Cloud's rollout view shows it as "Not
   using team rules", with the fix `openmoat team update`.

6. **What does not change.** Cloud never pushes and never runs anything on a machine
   (ADR-155 decision 1). `cloud enrol` and `team update` refuse to run without a
   terminal or with an agent among the parents (AGENTS.md §7), and the default policy
   denies both to agents (`kernel-self`). The CLI fixes what the sink sends, not Cloud.
   `team join <folder>` stays for teams without Cloud.

## Consequences

- A machine with the team key (from the admin, or placed by MDM) gets the workspace's
  rules in the enrol step, with one yes. Without it, the person gets the exact command.
- Cloud screens no longer need the word "team" beyond "team rules": the workspace is the
  team.
- A taken-over Cloud cannot make a machine trust another key: the key always comes from
  the person or the admin's MDM, as ADR-155 requires.
- The admin has one more thing to hand out: the team's public key file. Cloud's
  onboarding page says so; it does not serve the key.
- A machine that said no is visible in Cloud as "Not using team rules", not hidden
  among "Not fetched".

## Threat model

| Threat | Mitigation | Residual |
|---|---|---|
| Cloud offers its own signer at the first join | The key comes only from `--team-signer`, the admin's system file or an earlier pin; any other signer is refused with `wrong_signer` | — |
| A user-writable file poses as the admin's team key | The system file is refused unless no non-admin account, the person's included, can write it or its folder | An admin account on the machine can still replace it |
| An agent runs `cloud enrol` or `team update` to install rules it wrote | Both need a terminal and no agent parent; `kernel-self` denies them | — |
| A changed descriptor names other files | Every file's digest must be in the signed manifest | — |
| The person says no and is forgotten | `not_joined` is reported and shown with its fix | The person can keep saying no |

## Rejected

- **Join silently at enrol.** The person would not see which key they now trust.
- **Take the first team key from Cloud (trust on first use).** Simpler, but a taken-over
  Cloud could make every new machine trust its key, against ADR-155 decision 8.
- **Cloud makes and holds the team key.** Cloud would then be able to sign rules,
  against ADR-152 decision 8.
- **A separate `openmoat cloud join-rules` command.** One more command to learn, and
  `team update` already does the work.

## Tests (when built)

Enrol with a published bundle and `--team-signer`: yes installs and pins, no reports
`not_joined`. A bundle signed by another key refuses with `wrong_signer`. No key: nothing
installs and the command is printed. A user-writable system key file is refused. `--pair` with the box
ticked installs without a question; unticked installs nothing. `team update` on an
unjoined machine offers the join. A descriptor with an extra file is refused. No terminal
or an agent parent refuses both commands. A fuzz target for the descriptor parser on
this path.
