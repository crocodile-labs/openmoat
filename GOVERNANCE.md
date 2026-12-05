# Governance

How decisions about OpenMoat are made today, and how that is meant to change as more
people take part. The working rules for changing the code are in
[AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## Decisions today

OpenMoat has one maintainer. The maintainer reviews and merges every pull request,
decides what goes into a release and sets the order of work on the roadmap
([docs/ROADMAP.md](docs/ROADMAP.md); the live order is in issue #562).

How a decision is made and kept:

- Day-to-day changes are decided in the pull request: the change, its **Testing** and
  **Security impact** sections, and the review.
- A decision that changes an invariant, the policy semantics, an exit code, a crate
  boundary or a file format is written down as an ADR in [docs/adr/](docs/adr/README.md),
  in the same pull request. An accepted ADR is not edited; a later ADR supersedes it.
- A disagreement is raised in the issue or pull request. The maintainer decides, and
  says why in the thread. Where security and convenience pull apart, the safer choice
  wins (`review` over `allow`, `deny` over a crash, [AGENTS.md](AGENTS.md) §1).

## Roles

Each role becomes a team in the `crocodile-labs` GitHub organisation, and `.github/CODEOWNERS`
then names the team, not a person, so adding or removing someone never rewrites it
(ADR-159). Until the teams are created, `.github/CODEOWNERS` keeps the same layout and
names the one maintainer on every path.

| Role (team) | Owns | What its review is for |
|---|---|---|
| Maintainers (`@crocodile-labs/maintainers`) | everything not listed below, the console's shell (what Cloud renders), the governance files | the change is right, tested, documented and in scope |
| Security owners (`@crocodile-labs/security-owners`) | `openmoat-core`, `openmoat-hosts`, `openmoat-proxy`, `openmoat-audit`, `openmoat-api`, the hook entry, sandboxes, integrity, key files, Cloud enrolment and delivery in the CLI, `tests/conformance/`, `fuzz/` | nothing is widened without an attack fixture; fail-closed holds |
| Protocol owners (`@crocodile-labs/protocol-owners`) | `openmoat-protocol`, `spec/` (schemas, the frozen compatibility corpus, the facts files) | messages change only additively within a major version, with an ADR |
| Release owners (`@crocodile-labs/release-owners`) | `.github/`, `scripts/ci/`, the installers, `deny.toml`, `dist-workspace.toml`, the lockfiles, `rust-toolchain.toml`, `pnpm-workspace.yaml` | what CI runs, what a release builds and signs, which dependencies enter |

Release owners alone create `v*` tags and approve the `release` environment. A change to
a path owned by more than one team needs each team's review. Once a second maintainer
exists, a change to a security owner's path needs two approvals.

## Becoming a maintainer

There is no fixed number of contributions. A contributor is invited to become a
maintainer after a record of merged pull requests and reviews that shows:

- changes that meet the definition of done in [AGENTS.md](AGENTS.md) §6 without being
  asked, tests and docs included;
- care for the security claims: no widening without an attack fixture, and honest
  descriptions of what a change does not cover;
- reviews of other people's pull requests that find real problems.

The invitation comes from the existing maintainers and is recorded in an issue that
names the roles (teams) the person joins; an organisation administrator then adds them.
A maintainer who wants to step back says so, and is removed from the teams the same way.

## Contributions

Every commit carries a DCO sign-off (CONTRIBUTING.md, "Developer Certificate of
Origin"); a commit written with an AI tool is signed off by the person who submits it.
There is no contributor licence agreement. A change to the trust boundary (an invariant,
the protocol, what Cloud may set in the CLI) lands with an ADR in the same pull request.

## Security reports

Vulnerabilities are reported privately, never in public issues. How to report, what
counts as a vulnerability, the response times and how fixes ship are in
[SECURITY.md](SECURITY.md). Every confirmed bypass becomes a conformance fixture
before its fix is published.

## Releases

Releases are cut by a maintainer, following
[CONTRIBUTING.md "Releasing"](CONTRIBUTING.md#releasing):

1. a pull request that bumps the versions and folds the changelog fragments into
   `CHANGELOG.md`;
2. after it is merged, a signed `v*` tag, which only release owners can create (the tag
   ruleset; no one moves or deletes one);
3. the release workflow builds and attests every artefact, and publishing to crates.io,
   npm and the Homebrew tap waits for a release owner's approval of the `release`
   environment.

Security fixes go to the latest minor release line only, as [SECURITY.md](SECURITY.md)
says.

## Changing this document

This document changes through a pull request like any other, reviewed by the
maintainers.
