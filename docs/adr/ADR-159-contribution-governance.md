# ADR-159: Contribution governance

Status: accepted, in progress (built: the DCO rule in CONTRIBUTING.md, the team
CODEOWNERS text, `deny.toml`'s source rules, the pnpm settings; planned: the workflow
jobs and the repository settings below) · Date: 2026-12-04 · Decided by the maintainer ·
Builds on ADR-151 §5 (DCO), ADR-158 (the pin)

## Context

ADR-151 §5 decided that outside contributions come under a DCO sign-off, but nothing
enforces it. CODEOWNERS names one person. `cargo deny` has a configuration and runs in
no workflow, and no workflow lints the workflows themselves. Dependabot updates Cargo
and GitHub Actions, not the pnpm workspace. The Homebrew publish job reads a long-lived
token outside the `release` environment, so anyone who can push a tag reaches it. A pull
request that changes only documentation runs no check at all.

Terms used below:

- **DCO:** the Developer Certificate of Origin: a `Signed-off-by: Name <e-mail>` line in
  each commit (`git commit -s`) certifying the author may submit it under the project's
  licence.
- **Ruleset:** GitHub's branch and tag protection rules for a repository.
- **Code owner:** the team CODEOWNERS names for a path; with the ruleset's "require
  code-owner review", their approval is needed to merge a change to it.

## Decision

1. **DCO, not a CLA.** Every commit in a pull request carries a `Signed-off-by:` line
   matching its author. A commit written with an AI tool is signed off by the human who
   submits it; the sign-off is that person's certification, and a tool can never sign
   off. A check with no secrets, on `pull_request`, enforces it. No CLA: Crocodile Labs
   never needs to relicense contributors' code, because Cloud is its own code (ADR-158).
2. **Team code owners.** `CODEOWNERS` names teams, not people, so a second maintainer is
   added without rewriting it: `@crocodile-labs/maintainers` by default;
   `security-owners` for the core, hosts, proxy, audit, the local API, the hook entry,
   sandboxes, integrity, key files, Cloud enrolment, the conformance fixtures and the
   fuzz targets; `protocol-owners` for `openmoat-protocol` and `spec/`; `release-owners`
   for `.github/`, the CI scripts, the installers and the release and dependency
   configuration. With a second maintainer, security paths need two approvals.
3. **Rulesets** (repository level; organisation rulesets cannot require code-owner
   review): on `main`, a pull request, code-owner review, stale approvals dismissed, the
   `required` check, squash only, linear history, signed commits (GitHub signs squash
   merges), no force-push or deletion, and one break-glass bypass team. On tags `v*`:
   created only by `release-owners`, never moved or deleted. Workflow approval for **all**
   outside collaborators, not only first-time ones.
4. **CI hardening.**
   - A `facts` job runs on every pull request, documentation-only ones included: Python
     only, under 30 seconds: `check-versions.py`, `changelog-check.py` and
     `check-facts.py` (ADR-160). The `required` aggregator needs it.
   - `cargo deny check` and `zizmor --min-severity medium .github/workflows` join the
     `lint` job at pinned versions once each has run clean on this repository (planned). `deny.toml` refuses crates from any registry but
     crates.io and from any git source.
   - Dependabot covers npm with the same 7-day cooldown as Cargo; `pnpm-workspace.yaml`
     installs nothing published in the last 7 days (`minimumReleaseAge`) and runs no
     dependency's install scripts unless listed (`onlyBuiltDependencies`, empty).
5. **Release signing.** The Homebrew publish job runs in the `release` environment, like
   crates.io and npm. Later, in this order: a GitHub App token scoped to the tap instead
   of the personal token; an SBOM (CycloneDX) per release; a keyless `cosign` signature
   of `sha256.sum` in the public transparency log.

## Consequences

- A contributor adds `-s` to each commit; a missing sign-off fails the pull request with
  the command that fixes it (`git rebase --signoff main`).
- Most of this is configuration only the organisation's administrators can set; until
  they do, CODEOWNERS routes reviews but does not block a merge.
- The `facts` job makes a documentation-only pull request run something, for a few
  seconds.

## Alternatives considered

- **A CLA.** Rejected: it signals an intent to relicense, which this project does not
  have, and adds a step for every contributor.
- **Running `cargo deny` in its own job.** Rejected: the `lint` job already has the
  toolchain and cache; one more step is cheaper than one more runner.

## Tests

`scripts/ci/test_check_facts.py` and `scripts/ci/test_dco_check.py` (the sign-off match
of `scripts/ci/dco-check.py`, which the DCO job runs); the `cargo deny` and zizmor checks,
once added, are the jobs themselves.
