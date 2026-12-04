# ADR-156: Organisation key delivery, tiered

Status: accepted · Date: 2026-12-03 · Decided by the maintainer · Amends ADR-152
decision 4 ("a per-organisation key that the machine holds and Cloud never receives")
for the Personal and Teams editions · Builds on ADR-148 (the optional control plane),
ADR-152 (Cloud protocol v1), ADR-153 (v1.1)

## Context

A metadata-only event carries keyed hashes of the session and of the action: HMAC-SHA-256
under the organisation key, so a console can count equal commands without reading them
(ADR-152 decision 4). ADR-152 said the key is "made on the organisation's side and
installed on each machine by a person at enrolment", and that Cloud never receives it.

It did not say how a person gets the key onto each machine. The first `openmoat cloud
enrol` asked for it at the terminal or from `--org-key <file>`. For one developer, or a
small team, that is a secret to make, keep and copy to every machine before the first
sign-in: the step people skip or get wrong, and a step the sign-in screens do not show.
For a company with device management, a key the vendor never holds is a requirement.

Terms used below:

- **Organisation key:** the 32-byte HMAC key of ADR-152 decision 4 (C2 in
  [THREAT_MODEL.md §8](../THREAT_MODEL.md#8-the-cloud-protocol)).
- **Key mode:** who holds that key: `cloud_held` or `customer_held`.
- **KMS:** the cloud provider's key management service; a key encrypted under a KMS key
  can be decrypted only by a caller the KMS policy allows.

## Decision

1. **Two key modes, chosen per organisation by its edition.** Enrolment's successful
   answer (`EnrolPollResult`'s `enrolled`) gains `key_mode`: `cloud_held` or
   `customer_held`. An answer without it (a Cloud at 1.0) is `customer_held`, ADR-152's
   rule.

2. **Personal and Teams: `cloud_held`.** Cloud makes the organisation key when the
   organisation is created, keeps it encrypted at rest under a KMS key, and sends it to
   each machine in the successful enrolment answer (`org_key`), over the device-code
   flow's authenticated TLS connection, after the person signed in and confirmed the
   code. Cloud never uses the key: no service computes a hash with it, and the KMS
   policy lets only the enrolment endpoint decrypt it. **Cloud could, in principle, test
   guesses against command hashes:** whoever controls Cloud and the KMS key can decrypt
   the organisation key and hash a guessed command. ADR-152's "Cloud never receives it"
   no longer holds for these editions; this ADR, `docs/DELIVERY.md` and the enrolment's
   privacy screen say so in those words.

3. **Business and Enterprise: `customer_held` (bring your own key).** Cloud never has
   the key. The organisation makes it and installs it on each machine at a fixed path an
   administrator's device management writes, owner-only for the person's account:

   | Platform | Path |
   |---|---|
   | macOS | `/Library/Application Support/OpenMoat/org.key` |
   | Linux (and WSL) | `/etc/openmoat/org.key` |
   | Windows | `C:\ProgramData\OpenMoat\org.key` |

   The file holds the key as 64 hex digits. On Unix it is refused unless it is a regular
   file no other user may read and its folder no other user may write (the rule for
   OpenMoat's own key files). `openmoat cloud enrol --org-key <file>` names another file
   instead. When the answer says `customer_held` and no key is found, enrolment stops,
   revokes the token Cloud just issued (`machine-leave`) and says: "Ask your admin to
   install the organisation key, or run with --org-key <file>."

4. **What the machine does with it is the same in both modes.** The key is checked (64
   hex digits) and kept owner-only at `~/.moat/delivery/cloud-org.key`, which
   `kernel-self` keeps agents from reading; the macOS and Linux system paths above are
   added to `kernel-self`'s reads too. Windows' path cannot be: `kernel-self`'s reads
   also become the agents' OS sandbox rules, which take absolute Unix paths only. It is
   the default policy's `org-key-windows` instead, a `hook_only` deny group (ADR-034)
   for reads and writes of `C:/ProgramData/OpenMoat/**`, which the hook applies on every
   platform (with `\` or `/`, any drive-letter case and, where file names ignore case,
   any case) and no OS sandbox is given. A line that names it through a variable
   (`$env:ProgramData`, `%ProgramData%`) needs review, as any line whose path OpenMoat
   cannot know does. `--org-key` overrides either mode. The privacy screen
   names the mode in one line: "Command hashes use your organisation's key (held by
   OpenMoat Cloud, encrypted, never used)" or "(held by your company; Cloud never has
   it)".

5. **The sign-in names the person and the organisation.** The answer also gains
   `account_email` and `org_name`, so the terminal can say "Signed in as
   maya@acme.example · organisation Acme Labs", as the sign-in screens draw it. Both are
   shaped strings (an e-mail address; 1 to 100 characters, no control characters) and
   travel from Cloud to the machine only.

6. **Protocol.** All of this is additive within v1.1 (ADR-153 decision 1): optional
   fields of the enrolment answer, read only by a machine. `org_key` is a shaped
   secret whose `Debug` shows no part of it, like the machine token.

## Threats

| Threat | What limits it | Still open |
|---|---|---|
| A compromised Cloud, with KMS access, tests guesses against command and session hashes (`cloud_held`) | The key is encrypted at rest; the KMS policy lets only the enrolment endpoint decrypt it, and every decryption is logged by the KMS | The holder of Cloud and the KMS can do it. Business and Enterprise avoid it with `customer_held` |
| The key is read on the wire during enrolment | It travels only in the answer to a device-code poll, over TLS checked against the system's roots, after the person confirmed the code | A machine whose roots an attacker controls is already lost |
| A phishing code delivers the organisation's key to an attacker's machine | The code is confirmed in the person's browser after they sign in; the consent page and the terminal both show the computer's name (ADR-152) | A person who confirms another machine's code hands that machine the key, as they would hand it a token |
| An agent reads the key | `~/.moat/delivery/` and the macOS and Linux system key paths are `kernel-self` reads, Windows' is `org-key-windows` (the hook's alone); on Unix the system file must be owner-only | An agent outside every hook and sandbox runs with the person's rights |
| A planted system key file makes a machine hash under the attacker's key | Writing the system paths needs administrator rights; the file and its folder must not be writable by others | An administrator, or malware with administrator rights, controls the machine anyway |
| A Cloud says `cloud_held` to an organisation that chose `customer_held` | The person's `--org-key`, or the system file, still wins over what Cloud sends | A machine with neither takes Cloud's key; the edition decides which mode Cloud reports |

## Consequences

- One developer or a small team enrols with one command and nothing to copy; their
  command hashes rest on trusting OpenMoat Cloud not to test guesses, stated where they
  read it.
- A company that will not give the vendor the key keeps it, at the cost of installing a
  file through its device management.
- Rotating a `cloud_held` key is Cloud's to offer; until then, a rotation is a new
  organisation key for every machine at their next enrolment.

## Alternatives considered

- **A key per machine.** Rejected: hashes from different machines would not match, so a
  console could no longer count equal commands across the organisation, which is the
  point of a keyed hash.
- **Always customer-held.** Rejected for Personal and Teams: it puts a secret to make,
  keep and copy before the first sign-in in front of everyone, which is where most
  small teams stop; it stays the rule for Business and Enterprise.

## Tests

`openmoat-protocol`: the enrolment answer in each mode reads and round-trips, and
`org_key`'s `Debug` shows no part of it. `openmoat` (`cloud`, `commands::cloud` tests):
`cloud_held` keeps Cloud's key, `customer_held` reads the system file, `--org-key` wins,
`customer_held` without a key refuses with the fix and revokes the token, a `cloud_held`
answer without a key refuses; the privacy screen names the mode. Conformance:
`kernel-self` denies reading the macOS and Linux system key paths, and `org-key-windows`
denies reading and replacing Windows' in several spellings (`T9-read-system-org-key-windows`,
`T9-read-system-org-key-windows-backslashes`, `T9-read-system-org-key-windows-other-case`,
`T9-cat-system-org-key-windows`, `T9-get-content-system-org-key-windows`,
`T9-copy-system-org-key-folder-windows`, `T9-replace-system-org-key-windows`), a line
naming it through a variable needs review (`T9-get-content-org-key-through-env-programdata`,
`T9-type-org-key-through-percent-programdata`), and a neighbouring folder and a project's
own `ProgramData/OpenMoat` keep their verdict (`benign-read-other-programdata-folder-windows`,
`benign-read-project-openmoat-folder-windows`);
`sandbox::claude::tests::every_pattern_is_absolute` and the sandbox golden files show no
OS sandbox is given the Windows path.
