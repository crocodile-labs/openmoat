# ADR-160: One source per fact

Status: accepted · Date: 2026-12-04 · Decided by the maintainer · Builds on ADR-151 (one
monorepo, the site moved in), ADR-157 (the generated `openapi.json`), ADR-158 (Cloud reads
this repository by pin)

## Context

The same facts are written in many places by hand: the number of supported agents in
the README, the roadmap and the benchmark pages; the policy's rule ids in the website's
copy of the rules; the version in samples; the product's domains in the CLI, the
console and the Cloud app; the commands and flags in docs, console messages and Cloud's
copy buttons; the local API's error codes in Rust and the console's error kinds in
TypeScript. Each copy drifts on its own, and a documentation-only pull request runs no
check that could catch it (ADR-159).

Terms used below:

- **Fact:** a value more than one file needs: a count, a list, an id, a name, a URL.
- **Source:** the one place a fact is written by hand.
- **Facts file:** a JSON file under `spec/facts/` that publishes a fact for every other
  reader: the console, the site, the Cloud repository at its pin, the docs checks.

## Decision

1. **Each fact has one source and one facts file.** Readers import the facts file at
   build time or are checked against it by a test; nobody copies the value.

   | Facts file | Source | Written by |
   |---|---|---|
   | `hosts.json` | `Host::EVERY` and each `HostSpec` | `openmoat-hosts` test `facts` |
   | `release.json` | `[workspace.package] version`, the release's `CHANGELOG.md` date | `openmoat` (CLI) test `facts::facts_release_json_is_the_version` |
   | `cli.json` | the clap grammar, every subcommand path and its flags | `openmoat` (CLI) test `facts::facts_cli_json_is_the_grammar` |
   | `rules.json` | the default policy loaded through `openmoat-core` (its rule groups and its `defaults:` ids), the built-in rule ids and `policy check-diff`'s checks | `openmoat-core` test `facts` |
   | `brand.json` | itself: the product's name, domains, e-mails and URLs | by hand |
   | `errors.json` | itself: the local API's error codes, their HTTP status, and the console error kind each maps to | by hand |

   A generated file is rewritten with `OPENMOAT_WRITE_FACTS=1` and the test named
   above; without the variable the test fails when the committed file differs, as
   `openapi.json`'s does. `brand.json` and `errors.json` have no earlier source in code,
   so they are the source; their readers are tested against them: the CLI's
   `DEFAULT_API` equals `domains.api`; `openmoat-api`'s `ApiError` has exactly the codes,
   statuses and console kinds of `errors.json`; the console's `CONSOLE_ERROR_KINDS` and
   `kindOfStatus` agree with it; the console's `defaultBrand` reads `brand.json`. The
   Rust error type is checked rather than generated because `openmoat-api` is published
   to crates.io, whose package cannot read a file outside the crate.
2. **`scripts/ci/check-facts.py` refuses hand copies** in Markdown, TypeScript, TSX and
   Astro files:
   - a count of the whole list of agents ("14 agents", "fourteen agents": ten or more,
     since a smaller number names a part of the list) that is not `hosts.json`'s
     `count`, outside code blocks;
   - an `` `openmoat …` `` code span naming a subcommand or flag `cli.json` does not
     have;
   - an `openmoat.dev` hostname in TypeScript, TSX or Astro outside the facts import and
     a short allowlist of prose;
   - a rule id in a `rule:` or `rules:` literal of the console's sources that
     `rules.json` does not have (a team or repository rule, `team:…` or `repo:…`, is the
     person's own and is not checked);
   - commands documented as wrong elsewhere: `cloud enrol … && … doctor --accept` on one
     line (enrolment and accepting are two steps), `team keygen` (no such command), and a
     `/device` path for enrolment (the protocol's `verification_uri` is Cloud's to give).

   Accepted ADRs and `CHANGELOG.md` are history and are not checked.
3. **The checks run in the always-run `facts` job** (ADR-159), with `check-versions.py`,
   which also requires `release.json`'s version to equal the workspace's.
4. **Private hosting.** `brand.json`'s domains are defaults for Crocodile Labs' own
   Cloud. No code may compare a host against them to allow or refuse something; a
   privately hosted Cloud is reached by `--api`, and the console takes its brand from its
   host.

## Consequences

- Adding an agent changes `hosts.json`, and every page that names the count must change
  in the same pull request, or the `facts` job fails.
- A rename of a command, flag or rule fails the docs that still name the old one.
- The website, once in `apps/site`, and the Cloud repository import the same files;
  pricing (`pricing.json`, from Cloud's private catalogue) joins them later.

## Alternatives considered

- **Generating `brand.json` from Rust constants.** Rejected: the console and the site
  need it as data, and a Rust constant would be one more copy with nothing reading it.
- **Generating `ApiError` from `errors.json` in `build.rs`.** Rejected: the published
  crate cannot read the file (see above); a test gives the same guarantee.

## Tests

The four writer tests; `ApiError`'s registry test in `openmoat-api`; the CLI's
`DEFAULT_API` test; the console's `facts.test.ts`; `scripts/ci/test_check_facts.py`.
