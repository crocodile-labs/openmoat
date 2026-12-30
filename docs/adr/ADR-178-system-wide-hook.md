# ADR-178: A hook the computer's administrator installs for every account

Status: proposed; built for macOS and Linux, with what [Built](#built) lists open · Date: 2026-12-29, updated
2026-12-30 · Amends ADR-071 (§1: a second way to name the
state directory), ADR-098 (its consequence that a managed hook serves one person) and ADR-177
(what the guard does without a layer; `managed install`, `remove` and `status`) · Adds to
invariant 9 (AGENTS.md §3) · Builds on ADR-109, ADR-119, ADR-149

## Context

ADR-177 gave the administrator a policy no other account can change. The guard reads it only
while an agent's hook runs, and that hook is in the developer's own files. Delete it and the
policy decides nothing.

Claude Code and GitHub Copilot CLI each load hooks from a place only an administrator can
write. `openmoat init --managed` (ADR-098) can already fill it, but with one person's program
and state directory, so every other account is denied.

Words: **administrator**, **layer** and **MDM** as in ADR-177. **System hook**: what this ADR
adds. **Personal hook**: the one `openmoat init` writes. **Account**: the user a process runs
as, by its uid.

What this rests on is marked **[doc]** (the agent's documentation, read 2026-12-29), **[code]**
(this repository at 2cd1ffba), **[measured]** (macOS 27.3) or **[unverified]**. **[CI]** is
asserted by the root job with a real, pinned Claude Code (`scripts/ci/system-hook-root.sh`),
which fails when it is not so.

| | Claude Code | Copilot CLI |
|---|---|---|
| File | `managed-settings.d/50-openmoat.json` in `/Library/Application Support/ClaudeCode/` or `/etc/claude-code/` [doc] | `/etc/github-copilot/policy.d/openmoat.json` [doc] |
| Must be root's | not documented as checked | yes, and not group- or world-writable [doc] |
| `disableAllHooks` in user, project or `--settings` | does not stop it [CI] | does not stop it [doc] |
| `--safe-mode` | does not stop it [doc] | none found |
| `--bare`, `CLAUDE_CODE_SIMPLE` | hooks in `~/.claude`, of plugins and given with `--settings` do not run; managed ones are not mentioned; 2.1.318 ran them on macOS and Linux [CI], which is no promise. `--bare` "will become the default for `-p`" [doc] | none found |
| Under `-p` | runs [CI] | "machine-wide"; `-p` is not mentioned for policy hooks **[unverified]** |
| An id for each call | `tool_use_id` [doc] | none [doc] |
| What takes the file's place | server-managed settings, then a device profile: the first source with any policy key wins, the rest are ignored without a warning [doc] | nothing documented |
| Hook missing or crashed | blocks with `onFailure: "block"`, from 2.1.295 [CI]; before, the call runs [doc] | blocks [doc] |
| Hook timed out | blocks with `onFailure` [doc] | **the call runs**, policy hooks included [doc] |
| Several hooks | all run, in parallel; deny wins [doc] | all run in order, policy first; deny wins [doc] |
| File is unreadable | "access denied": starts **without** it [doc] | not documented |
| File is not JSON | does not start [doc] | rejected; what then is not documented |

## What is promised

- An account **without** administrator rights cannot remove, change or redirect the system
  hook, and a project's files cannot turn it off.
- Where developers have sudo, a change is **detected, not prevented** (ADR-177).
- It binds an agent that reads its administrator's settings. It does not stop a developer from
  running another program, or a changed copy of the agent. The threat table says which cases
  still work. The guide repeats them wherever it says "cannot remove".

## Decision

1. **One command, extended.** `openmoat managed install <bundle> --signer <entry> --hooks`
   installs the layer and then the system hook of both agents. The hook is never installed
   without a layer. No new command, so ADR-177's checks (administrator only, no agent among
   the parents, nothing taken from another account) and the default policy's deny of `managed
   install` and `remove` already cover it.

2. **What the hook runs.** `<program> guard --host <id> --system`. It names no person's path.
   `--system` excludes `--home`, `--plugin` and `--relayed`.
   - It is in the file ADR-098 uses, so a machine has one OpenMoat file per agent. A file that
     holds only OpenMoat's hook, a person's `init --managed` one included, is replaced. One that
     holds anything else is refused before anything is written, the layer included.
   - Claude Code's entries always carry `onFailure: "block"`. `init` asks the `claude` on
     `PATH` for its version first; root must never run a program from there.
   - Copilot CLI's entries set three variables in their `env`, since a `bash -c` can end with 0
     before it runs the hook [measured with `/bin/bash`]: `BASH_ENV` (a file read first) and
     `SHELLOPTS` (`noexec`) to empty, and `SHLVL` to 1 (at level 0, with a socket as its input,
     `bash` reads `~/.bashrc`). An account's own entries, and those `init --managed` writes,
     set the same three. One from before that still decides; `doctor` names the step, and
     `init`, `policy upgrade` and `sandbox sync` renew it.
   - `init --managed` leaves a system hook alone, and `uninstall` says it stays.

3. **Which state directory.** `~/.moat` of the account's home **in the account database**, by
   real uid. Neither `HOME` nor `MOAT_HOME` chooses it.

   | System | Lookup |
   |---|---|
   | macOS | `/usr/bin/id -P`, empty environment (4 ms a call [measured]) |
   | Linux | `/etc/passwd`; an account not there (LDAP, SSSD) through `/usr/bin/getent passwd <uid>`, empty environment |

   No `unsafe` and no dependency. The Linux release is a static musl build [code], whose own
   `getpwuid` would not see a directory service's accounts; `getent` does.

   - No answer, or a home that is not an absolute path: every call is denied.
   - `HOME` is set and names another directory: denied. The layer's `~/.ssh/**` is read
     against the home [code], and the agent's shell expands `~` with `HOME`. If the two differ,
     either choice checks the wrong files. `HOME` unset is fine: the account's is used.
   - `MOAT_HOME` is set and names another directory: denied, as ADR-071 does for `--home`.

   The state directory still belongs to the developer, who may edit it. That was never what
   protects the layer, which has a fixed path. The lookup stops a **repository or an agent**
   from choosing another person's policy, and keeps `~` in the layer's rules honest.

4. **An account without `~/.moat`** is denied every call, with "a person runs `openmoat init`
   in their own terminal". The guard does not set the account up: an agent's call would then
   decide what a lock trusts. The administrator's script runs `init` as each account, which
   works unattended while there is no lock (`init/unattended.rs`) [code].

5. **No layer, but a system hook.** Every call is denied (`kernel-integrity`). "A system hook"
   means this guard was started with `--system`, or an OpenMoat system hook file is in place;
   the second makes the personal hook and `openmoat run` agree. The files are looked for only
   when the layer is missing. So an install writes the layer first, then the hooks, and a
   removal goes the other way: cut short at any point, no account is locked out.

6. **Both hooks.** The system hook always decides. It never gives way, since everything that
   could tell it to is the developer's to write. **The personal hook gives way, one call at a
   time, once the system hook has recorded and answered that call.** The system guard makes a
   file in `~/.moat/system-hook/` named by a hash of agent, session, call id and event, holds
   its lock while it decides, and writes its verdict there once the call has its row. The
   personal guard, where a system hook file is in place, works out its own decision, waits up
   to 250 ms for the file, then for its lock, which the system lets go however the other guard
   ends. Without a verdict it decides. With one it records nothing, repeats a deny or a review
   (the other guard may be stopped before the agent has its answer), and else gives no
   decision. A deny of its own always stands.

   | | Result |
   |---|---|
   | The system hook runs | one decision, one row; Claude Code may show a deny's reason twice |
   | A server policy took the file's place | no marker: the personal hook decides, and notes it for `doctor` |
   | The system hook is slower than the wait, or the call has no id | both decide; the stricter wins; two rows |
   | The system guard dies before its verdict | the personal hook decides |
   | The system guard dies after its verdict | the personal hook repeats a deny or a review |
   | The system guard is stopped while it decides | the personal guard waits, and denies at its own deadline |
   | Forged files | lift no deny; can lift a review of the personal hook, which its owner can delete anyway |
   | Inside `openmoat run` | both relay and both decide: the sandbox holds no `~/.moat` |

   Without this every set-up account has two rows for each call, and an approval from
   another device, which one hook uses up, leaves the other still asking [code]. Claude Code
   sends an id for each call [doc]. Copilot CLI's documentation shows none, though the guard
   reads one if it comes [code]: without it both hooks decide there, with those two effects.
   No id is made up from a call's arguments: two equal calls would share it. Markers nobody
   took are removed after a day.

7. **Which program.** The path of the program that ran `managed install`, which must pass
   ADR-177 decision 2 (each folder and the file root's alone, macOS access lists included).
   `/opt/openmoat/bin/openmoat` is the documented place. It must be the same path across
   updates. The guard does not check its own ownership: a swapped program would not do it. The
   scheduled check looks at the program the **hook file** names.
   - **Update**: a new file renamed over the old one. A release from before this ADR does not
     know `--system` and denies (ADR-015), so going back too far blocks, never opens.
   - **A person's own copy** may stay. The lock judges only the program it names [code]. But a
     newer copy that upgrades the audit log leaves the system program unable to open it, and
     every call is denied [code]. One program per machine is the supported setup.
   - **Loader variables.** `DYLD_INSERT_LIBRARIES` makes today's macOS build run someone's
     code and exit 0 before `main` [measured]: the call goes on. A shell's value does not get
     through a hardened agent such as Claude Code, but one the agent sets itself does
     [measured], which is what a settings `env` block is. macOS releases are therefore signed
     with the hardened runtime (`codesign --options runtime`, `scripts/ci/sign-macos-vm.sh`),
     which ignores it; Virtualization still starts a machine under it [both measured with an
     ad hoc signature and our entitlement]. macOS holds a program to it only with System Integrity
     Protection on; the root job says "not shown" where that is off. A build made on the machine is not signed so: use
     the release. The static Linux build has no loader to use.

8. **Files and folders.** Written as the layer is: beside, `0644` whatever the umask, checked,
   renamed, folder flushed. Folders it makes are `0755` whatever the umask: Claude Code starts
   without a source it is denied. A folder already there is not changed; one that another
   account can write, or that not every account can enter, is refused. macOS's `/etc` is a link,
   which ADR-177's check refuses, so there the check and the write use `/private/etc`.

9. **When the hook fails.**

   | | Claude Code | Copilot CLI |
   |---|---|---|
   | Program missing, not executable, killed | blocked from 2.1.295; **runs before** | blocked |
   | Guard slow | the guard denies at its own deadline (ADR-120) | the same |
   | Guard stopped (`SIGSTOP`) past the time limit | blocked from 2.1.295 | **runs** |
   | Usage error, panic | denied | denied |

   The guide tells administrators to set Claude Code's `requiredMinimumVersion` to 2.1.295 or
   later in their own managed file. OpenMoat does not write it: a later drop-in's value
   replaces an earlier one, so ours could lower theirs.

10. **A policy from elsewhere.** Claude Code uses one managed source. OpenMoat cannot outrank a
    server policy or a profile, so it is the administrator's to combine them:
    - put `"managedSourcesBehavior": "merge"` in the highest source used (2.1.242 or later), and
      in the device profile too; or copy the file's `hooks` into that source;
    - set `forceLoginOrgUUID` on the machine. Server policy comes from the organisation of the
      login, so a developer who signs in to a Team organisation of their own can deliver a
      policy that replaces the file.

    The check reads the macOS profile and reports one that neither merges nor holds the hook.
    A server policy cannot be seen from the machine as root.

11. **Checking, repairing, removing.**
    - `managed install … --hooks` again: does nothing when all is right, else puts it back.
      Without `--hooks` it leaves the hooks as they are and says so.
    - `managed status` shows both files to every account. `--check --hooks` adds the findings
      `hook-missing`, `hook-changed`, `hook-writable`, `hook-program`, `hook-off` (another managed
      file sets `disableAllHooks`) and `hook-replaced` (decision 10), and exits 1.
    - `managed remove --hooks` takes the hooks away and keeps the layer: the way back when a
      hook misbehaves. `managed remove` takes the hooks, then the layer. Neither touches a file
      that holds anything but OpenMoat's hook.
    - It works whatever the state of an account, and none of it asks an agent anything.

12. **Headless accounts and CI.** The hook applies to every account, services included. One
    without a usable home is denied. So is a job whose `HOME` is not its account's, which
    container jobs often have; it has no system hook unless its image does. Prepare the
    account with `init`, or do not install the hook on that machine. There is no exemption
    list in this version: it would be a rule that loosens.

13. **`openmoat run`.** A `--system` guard inside a run relays as any other (ADR-028). The
    lookup works inside the run's sandbox (e2e `the_hook_of_every_account_relays_too`). A run
    that uses another `MOAT_HOME` is denied by decision 3.

14. **Cost.** One lookup a call, and a second decision, by the personal hook, which records
    nothing where calls have an id. Claude Code runs the two at once; Copilot CLI one after
    the other.

15. **Scope.** Free, in this repository. macOS and Linux. Windows needs: ADR-177's Windows
    layer; an owner and access-list check for `C:\Program Files\ClaudeCode`; Copilot CLI's
    policy from `HKLM\Software\Policies\GitHub\Copilot`, since any user may create a folder in
    `C:\ProgramData` first; the home from the account's profile record, not `USERPROFILE`; an
    elevation check, as there is no agent-ancestor check there; Claude Code 2.1.310. On WSL
    whoever runs the distribution is root in it.

## Threats

"User" is an account without administrator rights, or an agent running as one. **root** marks
tests run with real root, **real** those that need the real agent.

| Who | Attempt | Result | Proved by |
|---|---|---|---|
| User | Delete the personal hook | The system hook decides; the lock's drift denies until `init` | e2e `without_the_personal_hook_the_layer_still_denies` |
| User | Edit, replace, rename or delete a hook file or its folder | The system refuses; the agent's attempt is denied first | root `user_cannot_change_the_hook`; conformance `T9-remove-openmoat-managed-dropin`, `T9-remove-copilot-policy-hook` |
| User, project | `disableAllHooks` anywhere but managed settings | No effect: Claude Code [CI], Copilot CLI [doc] | real `disable_all_hooks_does_not_stop_it` |
| Project, agent | `HOME` or `MOAT_HOME` pointed elsewhere | Denied | e2e `another_home_is_denied`, `another_moat_home_is_denied`; root `variables_do_not_move_the_account` |
| User | Delete `~/.moat` | Denied until `init`; the layer applies after it | e2e `an_account_without_state_is_denied` |
| User | Own policy that allows all | The layer still denies | ADR-177's `nothing_personal_lifts_a_deny`, with `--system` |
| User | Forge a marker | The system hook decides; the personal hook's deny stands | e2e `a_forged_marker_does_not_silence_the_system_hook`, `a_forged_verdict_lifts_no_deny` |
| User | A library, shell start-up file or shell option for the hook | Ignored: hardened macOS build (with System Integrity Protection on), static Linux build, the three variables set in the entry. Which `bash` Copilot CLI starts, and whether a library of the user's loads into it, is not documented | root `loader_variables_are_ignored`, with the entry's own words and the system's `bash` |
| User | Kill the guard | Blocked, except by Claude Code before 2.1.295, where the personal hook then decides or repeats the deny | real `a_missing_or_killed_guard_blocks`; e2e `a_killed_guard_leaves_the_call_to_the_waiting_one`, `a_deny_or_a_review_is_repeated` |
| User | Stop the guard until the time limit, Copilot CLI | **Works**: its timeouts always let the call run | documented limit |
| User | An older Claude Code, with the guard failing | **Works** without `requiredMinimumVersion`, and a version older than that key (2.1.163) ignores it | documented limit |
| User | `claude --bare` | **Not promised**, and stated as a limit. 2.1.318 ran the hook on macOS and Linux; the root job prints what the pinned version does | real `bare_mode_runs_the_managed_hook`, not asserted |
| User | Sign in to an organisation of their own whose server policy replaces the file | **Works** without `forceLoginOrgUUID`; that key does not cover every credential | documented limit |
| User | Edit Claude Code's cached server policy (`~/.claude/remote-settings.json`) | **May work** until the next fetch: a changed cache "can apply at startup" [doc]. Denied to agents | conformance `T9-agent-writes-server-policy-cache`; real, not asserted |
| User | A hook, plugin or mod of their own that rewrites a call after it was checked | **May work**: whether a rewritten call is checked again is not documented. `allowManagedHooksOnly` in the administrator's file stops such hooks | real `a_rewriting_hook`, not asserted; documented limit |
| User | A changed agent, another agent, or none | **Works** | documented limit; application control |
| User | A container or namespace with its own `/etc`; a cloud session | **Works** | documented limit |
| Developer with sudo | Remove or edit the hook | **Works; detected** | root `check_reports_the_hook` |
| Administrator's other settings | A server policy, a profile or a managed `disableAllHooks` | **The hook stops.** The last two are reported; the first only by the personal hook | e2e `check_reports_a_replaced_or_disabled_hook` |
| A script's mistake | A program or folder others can write | Refused | root `writable_program_refused`, `hook_folder_others_may_write_is_refused` |
| Root's strict umask | A file or folder agents cannot read, so they start without it | Modes are set whatever the umask | root `umask_077_hook_is_readable` |
| Power loss | Half an install or removal | A state that denies no one by itself; the next run completes it | e2e `cut_short_no_account_is_locked_out` |

## Consequences

- For these two agents a developer without administrator rights can no longer switch the
  company's rules off by editing their own files. The documentation says that, and names the
  cases that still work, or are not known, beside it.
- Rolling out takes an order: program, `init` for each account, then `--hooks`. In the other
  order, accounts are denied until `init`.
- An account OpenMoat was never set up for is stopped, not left alone. That is the point of
  the feature and will be its commonest support question.
- `HOME` now has to be the account's own for these agents. Some build environments change it.
- The hardened runtime reaches every macOS release user, not only managed machines.

## Alternatives considered

- **`getpwuid_r`.** A new `unsafe` file for 4 ms, and wrong for directory accounts in the
  static Linux build.
- **Trust `HOME` when `~/.moat` belongs to the account.** A repository can be cloned by the
  account, so its folders belong to it too.
- **Ignore a different `HOME` and use the account's.** `~` in a command would then be checked
  as another path than the shell opens.
- **A state directory of root's for each account.** The guard runs as the account and must
  write its audit log there.
- **Set an account up on its first call, or decide by the layer alone.** The first lets an
  agent's call write the lock; the second is a second kind of guard, without audit or grants.
- **Two decisions for each call.** Safe, but double rows for everyone, and remote approvals
  stop helping.
- **The system hook gives way.** Its proof would be in files the developer can write.
- **No personal hook where a system one is.** A server policy that replaces the file would
  then leave no hook at all, silently.
- **The same command in both files.** Claude Code runs an identical handler once [doc], but
  Copilot CLI documents no such thing, and removing the system hook would lock accounts out.
- **`allowManagedHooksOnly` in our file.** Turns off every developer's own hooks: the
  administrator's choice, not OpenMoat's.
- **Copilot CLI's `exec` form, without a shell.** Better, but from which version is not
  documented, and an entry a version does not know may be dropped: no hook.
- **The layer's path denies in Claude Code's managed sandbox settings** (ADR-177 decision 11's
  gap). Possible, but any `sandbox` key there can change sandboxing for every session. Its own
  decision, later.

## Built

What stands above is built, for macOS and Linux. The differences, and what no test shows:

- **Not known or not promised, and stated as limits** ([LIMITS.md](../LIMITS.md#the-administrators-hook)): a
  managed hook under `claude --bare`; policy hooks under `copilot -p`; a call rewritten after
  it was checked; a changed copy of the server's settings. The root job runs the three for
  Claude Code and prints the outcome of the pinned version without failing: one version's
  behaviour that its documentation does not state is no promise. The default policy does not
  deny `claude --bare` to agents, since nothing shows that it needs to.
- **Copilot CLI was not run.** No test here starts one with a policy hook. The root job runs
  the entry's own words in the system's `bash`. A person checks a real one, on a throwaway
  machine, before the guide says more than GitHub's documentation does.
- **Directory accounts.** The root job reads one through `getent` from systemd's name service
  where the runner has it. LDAP or SSSD themselves were not tried.
- **`hook-replaced`** reads macOS's profile for the whole machine, not one for a single account.
- A file whose entries were changed until they are not OpenMoat's any more counts as someone
  else's: an install refuses it, and says so, instead of repairing it.

## Tests

- Unit: parsing of `id -P` and `/etc/passwd` lines; `HOME` and `MOAT_HOME` against the account;
  recognising and rendering `--system` entries.
- End-to-end, `tests/e2e/system_hook.rs`: a debug build, where the test's account stands for
  the administrator and a debug-only variable for the account database.
- With real root: `scripts/ci/managed-layer-root.sh`, a build without stand-ins and two real
  accounts.
- With the real agents: a pinned Claude Code of 2.1.295 or later against the fake API, in the
  same CI job. Copilot CLI by a person, on a throwaway machine.
