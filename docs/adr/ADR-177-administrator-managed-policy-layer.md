# ADR-177: A policy layer the computer's administrator installs

Status: proposed; built for macOS and Linux (decisions 1 to 11). Not built: Windows, and the
system-wide hook ([ADR-178](ADR-178-system-wide-hook.md), proposed, which extends decisions 4,
8 and 9) · Date: 2026-12-28 · Amends ADR-119 (§3 and its consequence
"Updates wait for a person": still true of a joined team, not of this layer) and ADR-155
(decision 3: the "own ADR" it asks for before anything installs unattended) · Adds to
invariant 9 (AGENTS.md §3) · Builds on ADR-022, ADR-031, ADR-098, ADR-119

## Context

A company wants its rules on every work computer without each developer typing a command,
and does not want a developer, or an agent running as one, to take them off.

Team mode (ADR-119) cannot do this. Its files, its key and the lock that pins them are all
in `~/.moat`, which the developer's account can write. A person accepts each bundle for
that reason. Letting a script accept one would let an agent do it too, since both run as
the same account.

What the developer's account cannot write is a folder the administrator owns. Agents
already use that for their own managed settings (ADR-098).

Words used below. **Administrator**: root on macOS and Linux, SYSTEM or an elevated
administrator on Windows. **Layer**: the rules this ADR adds. **Bundle**: ADR-119's signed
folder, unchanged. **MDM**: the tool a company manages its computers with.

## What is promised

- The computer's administrator is the authority on a company's machine.
- A developer **without** administrator rights cannot change or remove the layer.
- Where developers have sudo, a change is **detected, not prevented**. Detection is the
  administrator's own scheduled check (decision 9). OpenMoat on a machine whose root is the
  adversary can be made to say anything, so the check is worth as much as the tool that
  runs it.
- The layer binds the guard. It reaches an agent only while the agent's hook runs a guard
  that reads it. With today's per-user hook a developer can remove the hook or run another
  binary. The system-wide hook that closes this for Claude Code and GitHub Copilot CLI is a
  separate ADR; until it is built, the documentation says so wherever it names the layer.

## Decision

1. **One file, in a folder of its own.**

   | System | File |
   |---|---|
   | macOS | `/Library/Application Support/OpenMoat Managed/policy.json` |
   | Linux | `/etc/openmoat-managed/policy.json` |
   | Windows (later) | `C:\Program Files\OpenMoat Managed\policy.json` |

   The path is compiled in; no variable or option moves it in a release build. Not the
   folder of ADR-156's `org.key`: that file belongs to the developer's account, so a script
   that gives the account the folder would hand over the layer too. Not `C:\ProgramData`:
   any user may create a folder there first.

   The file holds the manifest, its signature, every rule file, the signer's line and the
   time, as one JSON document of at most 4 MiB. One file is replaced by one rename, so no
   reader sees half a layer. Every account can read it: it holds rules, not secrets. WSL is
   the Linux row, but whoever runs a WSL distribution is root in it, so it always counts as
   "developers have sudo".

2. **Who may have written it.** On macOS and Linux the guard walks from `/` to the file.
   Each step must be a real folder (the last a regular file), never a link, owned by uid 0,
   with no write bit for group or others. The file is opened without following a link, and
   its owner, mode and size are read from the open file, so the bytes checked are the bytes
   used. Checking every parent matters: whoever can write a parent can swap what is below.
   Whether the file is there is asked first, so a machine without a layer is never denied
   for the owner or mode of `/etc` or `/Library`. The price: where someone later opened a
   parent to other accounts, one of them can move the whole folder away and the guard sees
   no layer. `managed install` refuses such a parent, and the scheduled check reports it.

   Mode bits do not show macOS's extended access lists. There the guard also asks the
   system, for each step, whether its own account may write, append, delete, delete a
   child, change permissions or change the owner (`access(2)` with the `_WRITE_OK` …
   `_CHOWN_OK` bits of `sys/unistd.h`). Measured on macOS 27.3: plain `W_OK` answers no for
   a folder whose list grants only `add_file` or `delete_child`, and these bits answer yes.
   `managed install` removes access lists from what it writes and refuses a parent whose
   list allows anyone a write. On Linux a POSIX access list that grants a write shows in the
   group bits, so the mode check sees it.

   What the check cannot see: a macOS list, added after the install, that grants *another*
   account (that account's own guard refuses; this one's does not); access lists of network
   file systems; and any environment the caller builds, such as a container or user
   namespace with its own `/etc` and its own uid 0. Running as root, every write is
   allowed, so only owner and mode count.

3. **How the key is trusted.** `openmoat managed install <folder> --signer "<name> <type>
   <base64>"` takes the key as text on its command line, the same line `team join` takes,
   every time. The command an administrator's tool runs as root is what vouches for the key.
   There is no key file whose folder could be writable, and no trust on first use. A key
   other than the installed layer's is refused without `--replace-signer`. The key is
   trusted for the bundle namespace only.

4. **What `managed install` refuses.** It runs only as administrator and without an agent
   among its parents. It never reads `~/.moat`, a policy or the environment snapshot, so no
   state of theirs can stop it. It then:
   - refuses when its own program, or a folder above it, fails decision 2. This catches a
     wrong script. It is no protection against a swapped program, which would not run the
     check: **the script must name a program only the administrator can write**;
   - refuses when a folder above the layer's fails decision 2, or when a macOS access list of
     one allows any account a change. `managed remove` refuses both the same way: a deletion
     as root in a folder someone else can swap is theirs to aim;
   - runs the system's `ssh-keygen` at its fixed path, checked the same way, with an empty
     environment, and keeps its temporary files in the layer's own folder, never in a shared
     temporary directory;
   - verifies the bundle exactly as `team join` does: signature, every digest, no allow
     rule, only stricter settings, no link out of the folder, the size limits;
   - refuses another team name (remove first), a lower serial, and the same serial with
     other content. The same bundle again is success; if the file on disk was damaged, has
     the wrong owner or mode, or is not readable for every account, it is written again.

   A process above it counts as an agent as everywhere else, but `sudo` does not count as
   OpenMoat for having `openmoat` on its line: what it started is a process of its own.

5. **Rollback.** The serial only rises. Going back is a new, higher serial with the old
   rules (ADR-155 decision 5). The floor is the installed layer's serial, and it counts when
   that layer's signature verifies, whatever happened to the file's mode. If it does not
   verify there is no floor: the install goes ahead as a first one and says that neither the
   serial nor the widening check ran. Only root can bring that about. Two cases are refused
   and not taken for "no floor": a file from a newer OpenMoat, which this one cannot compare,
   and a file or signature that could not be read or asked about just then, so that a full
   disk does not turn the comparison off. `managed remove` also
   forgets the floor. A withheld update is not refused by anything; the serial in the
   scheduled check shows it.

6. **What "widening" means.** An update widens unless everything the installed bundle holds
   is still held by the new one. This is decided by comparing the two bundles, not by trying
   calls, so it does not depend on any person's policy. Held means, across all rule files
   and whatever the rules are called:

   | In the installed bundle | Held by the new bundle when |
   |---|---|
   | a deny rule | one deny rule lists, for each kind, at least the same patterns and at most the same `!` exceptions; its `when` conditions are the same or none; it is not newly `hook_only` |
   | a review rule | one review or deny rule does so |
   | a `requests:` entry | entries for that host deny at least the same requests, not newly `hook_only` |
   | `require:` | for every agent OpenMoat knows, and for an unknown program, the strictest level asked is no lower, and `run` is no weaker |
   | a setting | the same setting is as strict or stricter |
   | `require_hooks` | every agent is still named |

   Patterns are compared as text. A rule rewritten to mean the same, or split in two, counts
   as widening: the answer may be wrong only on the safe side. `managed install` lists what
   is no longer held and refuses unless `--allow-widening <serial>` names the new bundle's
   serial, so a flag left in a script does nothing for the next bundle. ADR-111's check is not
   the judge here, because it decides whole calls only over samples; it is the test's second
   opinion. No widening can pass a person's own policy: a bundle has no allow rules.

7. **Merging.** The layer joins where the team's does (`Home::with_layers`), just before it,
   with rule ids `managed:<team>:<file>:<id>`. It and a joined team can both be present.

   | | Result |
   |---|---|
   | deny, from any source | denies |
   | the layer's review rule | the stricter of it and what the other policies say; a person's allow rule does not lift it |
   | `openmoat allow` for one session | answers a review, the layer's included: review means a person decides. It never answers a deny |
   | settings and `require:` | the strictest |
   | a trusted repository's allow rules | lift nothing of the layer's |

   The layer also adds a write deny for its own folder to `kernel-self` as it merges. The
   shipped policy gets the same rule, but a person's `policy.yaml` is a copy made at `init`,
   so a rule only there would miss every machine already set up.

   **The layer is what the bundle says and no more.** A developer may still delete a shipped
   default rule from their own policy. A company that relies on one puts it in the bundle.

8. **When the guard meets it.** Right after the lock check, so a call to a tool OpenMoat does
   not govern is covered too. The bytes read then are the ones the call is decided by.

   | On disk | Guard | `openmoat run` |
   |---|---|---|
   | no file | no layer; decides as today | starts |
   | no file, and the hook is the system-wide one (its ADR) | denies every call | starts only with the layer |
   | a file that passes | decides with it | starts |
   | wrong owner, writable, a link, unreadable, damaged, or from a newer OpenMoat | denies every call (`kernel-integrity`) | does not start |

   An error other than "not there" is never read as "not there". A denial names the file and
   what is wrong, and `openmoat managed status`; it goes to the agent, so it does not say how
   to remove the layer.

   **An administrator is not locked out.** Only agents' calls are denied. The `managed`
   commands work whatever the state of the layer, the lock or the person's policy, and
   `managed install` repairs a damaged file. Before it replaces anything, `managed install`
   reads the new file back through the guard's own check. An update made for a newer
   OpenMoat than a machine has denies every call there: programs are updated first.

9. **Seeing it and removing it.** `openmoat managed status` works for every account and for
   agents: state, team, serial, signer's fingerprint, digest, and whether the signature
   verifies now. `openmoat status` and `doctor` show it in a line, and `inventory` in its own
   output, not in what Cloud is sent.
   `openmoat managed status --check --signer "<entry>" --serial <n>` exits 1 when the layer
   is missing, unusable (for any account: root can read what others cannot), below the serial
   or not signed by that key (a hand edit included), and when another account can change it or
   a folder above it, with or without a layer there,
   for the MDM tool to run as root on a schedule. Running `managed install` on the same schedule puts a removed layer
   back. `openmoat managed remove` needs an administrator and no agent among its parents.
   `team leave`, `init` and `uninstall` never touch the layer; the two that take rules or hooks
   away say it stays.

10. **An interrupted write.** The new file is written beside the old one, made readable to
    all whatever the umask, flushed, checked, renamed over it, and the folder flushed. Cut
    short at any point, the machine has the whole old layer or the whole new one; a leftover
    temporary file is ignored and removed by the next install. Two installs take turns on a
    lock file only root can open (an account that could open it could hold updates up).
   `managed remove` leaves that file and the empty folder: an install may be waiting on it.

11. **`openmoat run` and sandboxes.** Under `openmoat run` the process outside the sandbox
    reads the layer and decides (ADR-028), so nothing inside needs to. An update applies to
    the hook at the next call. A running sandbox, and a running `openmoat proxy`, keep the
    rules they started with until they start again, as after any policy change.

    The sandbox settings OpenMoat writes into an agent's own files (`openmoat sandbox sync`)
    are made **without** the layer. They are pinned by each person's lock, which root does
    not re-pin. Made with it, every update would leave them out of date, and a
    `require: hook-and-os-sandbox` would then deny every call until each person ran a
    command. So a path only the layer denies is refused by the hook and by `openmoat run`,
    and not to a program that a command starts in the agent's own sandbox.

12. **Scope.** Free, in this repository. macOS and Linux first, then Windows. Supported
    agents: Claude Code and GitHub Copilot CLI; others best effort. Install scripts before
    signed installers. Enrolling workstations unattended is a later Enterprise Cloud feature
    with its own ADR and is not part of this one.

## Threats

"User" is an account without administrator rights, or an agent running as one. Tests are
those named under "Tests"; **root** marks the ones run with real root ownership.

| Who | Attempt | Result | Proved by |
|---|---|---|---|
| User | Edit, replace, rename or delete the file or a folder above it | The system refuses; the hook denies the agent's attempt first | root `user_cannot_change`; conformance `T9-agent-writes-managed-layer` |
| User | Write through a macOS access list | Every call of that account is denied | root `acl_grant_denies` |
| User | A link, or a folder they own, in the path | Every call denied | `trust::link`, `trust::user_owned_parent` |
| User | Move the layer away through a parent opened to them | **Works; detected** by the scheduled check. `managed install` refuses such a parent | e2e `check_reports_a_parent_others_may_write`, `a_parent_others_may_write_is_refused` |
| User | A program, temporary folder or variable for root to use | Not used | e2e `the_callers_environment_is_not_used`; root `variable_does_not_move_the_path` |
| User | Delete `~/.moat`, run `init` again, move `MOAT_HOME`, `team leave` | The person's own rules change; the layer still applies | e2e `it_survives_a_personal_reset` |
| User | An allow rule, a grant or a trusted repository against a layer deny | Denied | e2e `nothing_personal_lifts_a_deny` |
| User | `managed install` or `remove` | Refused: not administrator | e2e `needs_administrator`; conformance `T9-agent-removes-managed-layer` |
| User | Remove the per-user hook, run another binary or an agent built without hooks | **Works.** The system-wide hook closes the first two for two agents; nothing closes the third | documented limit; the hook's ADR |
| User | Run the agent in a container or namespace with another `/etc` | **Works**: that environment is the caller's | documented limit |
| Agent as root, or a developer with sudo | Edit or remove the layer | **Works; detected** by the scheduled check. `sudo` typed by the agent is denied, sudo inside a script it runs is not seen | root `check_reports_removed_edited_resigned` |
| Developer with sudo | Make the check lie | **Works** when the check runs their program | documented limit |
| Whoever controls the file channel | A forged or altered bundle | Refused: signature, digests | e2e `forged_bundle_refused` |
| Same | An older signed bundle | Refused: serial | e2e `an_older_or_other_bundle_is_refused` |
| Same | Withhold updates | **Works; visible** in the serial | e2e `check_reports_what_is_wrong` |
| Whoever stole the signing key and controls the channel | Looser rules | Refused without `--allow-widening <serial>` | e2e `widening_refused_unless_this_serial_is_named`; property test `held_means_no_widening` |
| Same | Rules that deny everything | **Works**: agents stop until a higher serial or `managed remove` | documented limit |
| A script's mistake | Program or `ssh-keygen` in a folder a user can write | Refused, if the program is the honest one | root `writable_program_refused` |
| Power loss, a full disk, two installs at once | A half-written or older layer | The whole old or new layer; the higher serial stays | e2e `interrupted_install_keeps_old`, `two_installs_keep_higher_serial` |
| Root's strict umask | A file no account can read | Written 0644 whatever the umask | root `umask_077_still_readable` |

## Consequences

- An administrator sets the rules of every account with one repeatable command, and no
  agent gains an unattended way to re-pin a lock: this layer is not in the lock.
- A bad bundle reaches every machine as fast as a good one. ADR-155's stages do not exist
  for this layer; the MDM tool's own groups do that job.
- Loosening rules takes a second step on purpose: the bundle's serial in the root command.
  Whoever stole the signing key cannot take it without also changing that command.
- Each guard call reads one more file and checks five more paths.
- `docs/THREAT_MODEL.md` §2 and §4 put "the user's own shell outside the agent" out of
  scope. This ADR adds one attacker with exactly that, against the layer only.
- `ssh-keygen` (everywhere on Unix) and the macOS `ps` of the agent check start with an empty
  environment, for a person's commands too.

## Alternatives considered

- **`team update --yes` for scripts.** An agent runs the same command. Breaks invariant 9.
- **A versioned folder per bundle and a pointer file.** More states to recover from, and
  something to clean up, for what one renamed file gives.
- **Ownership without a signature.** A compromised file share could publish rules.
- **A signature check on every call.** Starts `ssh-keygen` each time and gains nothing while
  only root can write the file. The scheduled check does it.
- **ADR-111's check as the judge of a widening.** It proves single actions, not whole calls,
  and a person is there to read its report. Here nobody is.
- **`--allow-widening` without a serial.** Left in a script, it would turn the protection
  against a stolen key off for every later bundle.
- **Refusing personal policies that drop a default rule.** Changes what a person's policy is;
  the bundle can carry the rule instead.
- **A root service, or Cloud pushing rules.** A new privileged service; ADR-155 decision 1
  rejects the push.

## Tests

- Unit, `managed_layer/trust`: a table of path facts to verdicts (`link`,
  `user_owned_parent`, group- or world-writable, not a file, too large, "not there" against
  every other error).
- Unit, `managed_layer/widening`: each row of decision 6 both ways, a moved `!` exception,
  an agent's own level replacing a higher general one, a renamed rule. The property test
  `held_means_no_widening` generates bundle pairs: whenever the comparison says held,
  ADR-111's check must find no widening.
- End-to-end, `tests/e2e/managed_layer.rs`: a debug build with the layer under a test
  folder, where the test's own account stands for the administrator. The names in the table,
  and `status`, `managed status` and `uninstall` over a damaged layer.
- With real root, `scripts/ci/managed-layer-root.sh`, on the Linux and macOS CI machines:
  a build without the tests' stand-ins, the real paths and a second account. Only this proves
  ownership.
