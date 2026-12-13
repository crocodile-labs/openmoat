# ADR-164: `cloud enrol` offers the workspace's team rules, in the same step

Status: proposed · Date: 2026-12-13 · Builds on ADR-117 (the
possession gate), ADR-119 (team mode), ADR-152 decision 8 (team bundles), ADR-153
decision 7 (`TeamApplyReport`), ADR-155 (team bundles from Cloud, `--from`), ADR-163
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

1. **`cloud enrol` offers the team rules after `enrolled`.** When the workspace has a
   published bundle, `cloud enrol` fetches the descriptor and files as `team update
   --from` does (ADR-155 decision 2: same limits, HTTPS only, no redirect), verifies the
   signature and every digest, and shows:

   ```
   acme has team rules: version 13 · 6 rules · only stricter
   Signed by security@acme.example  SHA256:Qm4f…9xT2
   Use acme's team rules on this machine? [Y/n]
   ```

   Yes runs `team join`'s path unchanged on the fetched folder: it pins that signer,
   installs the bundle, re-pins the lock after the possession code when the gate is on
   (ADR-117), and records the change in the policy-change ledger. No keeps the machine
   enrolled without team rules.

2. **With `--pair` (ADR-163), the question moves to the onboarding page.** The page
   shows the same three lines with a "Use acme's team rules" box, ticked by default. The
   CLI asks nothing, as ADR-163 decision 3 says, and acts on what the person chose on
   the page, carried in the enrolment answer. It prints the version, the signer
   fingerprint and `openmoat team leave` to undo.

3. **Why the first signer may come from Cloud.** The descriptor is not trusted, so the
   first pin is trust on first use: a Cloud that was taken over could offer its own key.
   This is bounded by the layer: a team bundle cannot allow (a bundle with an allow
   rule does not parse), and the never-widen check shows any widening and waits for the
   person's `y` on every later serial. The worst a wrong signer can do is block too
   much, which the person sees and undoes with `team leave`. Teams that want more pin
   the signer themselves:
   - `cloud enrol --team-signer <key-file>`: install only a bundle signed by that key,
     refusing any other with `wrong_signer`. MDM tools pass this.
   - A workspace setting, **Require the signer on the command line** (Business and
     Enterprise): `cloud enrol` without `--team-signer` then enrols the machine and
     offers no team rules. It names the flag.

4. **No bundle published yet.** `cloud enrol` says nothing about team rules. Later,
   `openmoat team update` with no argument, on an enrolled machine with no team pin,
   reads the descriptor URL from the enrolment record and offers the same question as
   decision 1. So one command, `openmoat team update`, covers both the first join and
   every new version.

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

- One command connects a machine and gives it the workspace's rules. The person reads
  the version and signer and says yes once.
- Cloud screens no longer need the word "team" beyond "team rules": the workspace is the
  team.
- A taken-over Cloud can offer a wrong signer at the first join. The layer keeps the
  damage to over-blocking, and Business and Enterprise can require an out-of-band pin.
- A machine that said no is visible in Cloud as "Not using team rules", not hidden
  among "Not fetched".

## Threat model

| Threat | Mitigation | Residual |
|---|---|---|
| Cloud offers its own signer at the first join | The bundle cannot allow; later widenings wait for `y`; the fingerprint is shown; `--team-signer` and the workspace setting pin it out of band | Trust on first use without `--team-signer` |
| An agent runs `cloud enrol` or `team update` to install rules it wrote | Both need a terminal and no agent parent; `kernel-self` denies them | — |
| A changed descriptor names other files | Every file's digest must be in the signed manifest | — |
| The person says no and is forgotten | `not_joined` is reported and shown with its fix | The person can keep saying no |

## Rejected

- **Join silently at enrol.** The person would not see which key they now trust.
- **Cloud makes and holds the team key.** Cloud would then be able to sign rules,
  against ADR-152 decision 8.
- **A separate `openmoat cloud join-rules` command.** One more command to learn, and
  `team update` already does the work.

## Tests (when built)

Enrol with a published bundle: yes installs and pins, no reports `not_joined`.
`--team-signer` with another key refuses with `wrong_signer`. `--pair` with the box
ticked installs without a question; unticked installs nothing. `team update` on an
unjoined machine offers the join. A descriptor with an extra file is refused. No terminal
or an agent parent refuses both commands. A fuzz target for the descriptor parser on
this path.
