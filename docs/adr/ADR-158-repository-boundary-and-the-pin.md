# ADR-158: The repository boundary and the pin

Status: accepted · Date: 2026-12-04 · Decided by the maintainer · Amends ADR-151 §3
(dependencies go one way) · Builds on ADR-148 (the optional control plane), ADR-152
(Cloud protocol v1)

## Context

ADR-151 §3 says OpenMoat Cloud depends on **published** versions of this repository's
crates and packages, never on a path into it. That is not what happens today:

- `@openmoat/ui` and `@openmoat/console` are `"private": true`, so they are not on npm.
- The private `openmoat-cloud` repository holds a file, `openmoat.ref`, with a commit
  SHA. Its CI and its developer script fetch this repository at that SHA and link the
  two packages from the checkout (`link:../../.deps/openmoat/...`).
- Nothing checks the SHA. GitHub serves a commit of any fork by its SHA through the
  parent repository, so a commit from a contributor's fork, never reviewed or merged,
  can be pinned by mistake and then built inside the private repository's CI.

Terms used below:

- **Pin:** the one commit of this repository that Cloud builds against.
- **Bump:** a pull request in the Cloud repository that changes the pin.
- **Fork-network commit:** a commit that exists only in a fork but is served by SHA
  through this repository's URL.
- **Private hosting:** OpenMoat Cloud run for one customer, either on infrastructure
  Crocodile Labs runs for that customer alone (dedicated) or on the customer's own
  (self-hosted). Both are first-class: the public code must not assume one shared Cloud.

## Decision

1. **Two repositories, no `ee/` folder.** This confirms ADR-151 §2. The public
   repository is the free product on its own; Cloud's code lives only in the private one.
   No public contribution can change what Cloud runs, because Cloud runs only what a
   Cloud maintainer pins.
2. **ADR-151 §3 now reads:** Cloud depends on this repository **by pin** until
   `@openmoat/ui` and `@openmoat/console` are published to npm with trusted publishing
   and provenance, as `@openmoat/sdk` is; after that, by exact published versions. Never
   by a path into a working copy, a branch name or a short SHA. Nothing in this
   repository depends on `openmoat-cloud` (unchanged).
3. **The pin's rules.** Cloud's CI refuses a pin that breaks any of them:
   1. `openmoat.ref` holds `{ "ref": "<40 hex characters>", "tag": "vX.Y.Z" | null }`.
      The Rust crates (`git` + `rev`) and the JavaScript packages are taken from the same
      file; a check fails when they differ.
   2. The commit is reachable from this repository's protected `main` (checked with
      `git merge-base --is-ancestor` against a fresh fetch), or it is the commit of a
      signed `v*` release tag. A fork-network commit fails both.
   3. A production deploy, and every privately hosted build, accepts only a pin with a
      `tag`, and verifies that release's build attestations
      (`gh attestation verify`). A development deploy may pin a `main` commit.
   4. The bump is the only way the pin changes. It is a pull request in the Cloud
      repository, `openmoat.ref` is owned there by Cloud's security owners, and their
      review is required. The bump runs: protocol compatibility over
      `spec/protocol/v1/examples/` and `spec/protocol/compat/` at the new commit;
      `cargo deny` on the dependency delta; the console contract (Cloud's adapter
      type-checks against the new exports); and it prints the diff of
      `packages/console/src/shell/`, `spec/` and the lockfiles into the pull request.
4. **What this repository promises the pin.**
   - Protocol messages change only additively within a major version (ADR-152), and the
     frozen corpus `spec/protocol/compat/` only grows: a test refuses any edit to a
     frozen file.
   - Facts Cloud reads (`spec/facts/`, ADR-160) are generated and checked here.
   - The text a Cloud may put in the CLI's output is limited (ADR-161).
5. **Private hosting is designed in.** Nothing in this repository may assume that the
   Cloud a machine talks to is Crocodile Labs' shared one:
   - the CLI reaches any Cloud by `--api <https URL>`; `https://api.openmoat.dev` is a
     default from `spec/facts/brand.json`, never a check;
   - the console takes its API base and its brand from its host;
   - the protocol carries no vendor hostname;
   - unattended enrolment (ADR-162) works the same against a private Cloud.

   A privately hosted Cloud is built from a tagged pin, so the public parts it runs can
   be checked against this repository's signed release.
6. **Licences.** Code here stays MIT OR Apache-2.0. When the website moves into
   `apps/site` (ADR-151 step 2), its prose is CC-BY-4.0 and gets its own `LICENSE`.

## Consequences

- A change here reaches Cloud only after a reviewed bump that ran the checks above; a
  mistaken or hostile SHA fails in CI instead of being built.
- Cloud cannot use a protocol change before this repository merges it, and cannot ship
  to production before it is released.
- Publishing the two packages to npm (planned before Cloud's general availability)
  replaces the checkout with exact versions; the reachability rule then becomes npm's
  provenance check.
- The bump checks live in the private repository and are not visible here; this ADR is
  the public record of what they must do.

## Alternatives considered

- **An `ee/` folder here.** Rejected again (ADR-151): a licence check in public code is
  protected only by CODEOWNERS.
- **Publishing the packages now.** Not rejected, only later: the console's API is still
  moving, and the pin with the rules above gives the same guarantees in the meantime.
- **A git submodule in Cloud.** It records a SHA the same way and adds none of the checks.

## Tests

Here: `openmoat-protocol`'s compatibility test (`src/tests/compat.rs`) over
`spec/protocol/compat/` and its `MANIFEST`. The pin checks are tests in the Cloud
repository.
