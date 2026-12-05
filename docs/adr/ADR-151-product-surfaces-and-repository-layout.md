# ADR-151: Product surfaces and repository layout

Status: accepted, in progress (built: step 1, the pnpm workspace and `packages/ui`; step
3, `crates/openmoat-protocol`; and step 5's package, `packages/console`, on sample data,
not yet served by `openmoat serve`; the rest is planned) · Date: 2026-12-02 · Decided by
the maintainer · Builds on ADR-066 (`openmoat serve`), ADR-148 (the optional control
plane) · Followed by ADR-152 (Cloud protocol v1) · §3 amended by ADR-158: until the
console packages are on npm, Cloud depends on this repository by a checked pin (a commit
reachable from `main` or a signed release tag), not by published versions

## Context

ADR-148 decided that Crocodile Labs will run an optional control plane, with proprietary
code, beside the open client. It did not say what a person sees, where each part's code
lives, or how the open and the closed code depend on each other. Today:

- The `openmoat` CLI and its crates live in this repository, `crocodile-labs/openmoat`,
  under MIT OR Apache-2.0.
- The website and documentation site, openmoat.dev, lives in its own repository. A
  change to a command and the page that documents it land in two pull requests, and
  the site's pages can fall behind `main`.
- `openmoat serve` (ADR-066) shows `status`, `show`, `report` and `why` for this machine
  in a browser, read-only, on loopback (127.0.0.1 or ::1) with a token for the run. Its
  pages are built in Rust, with no shared design or components.
- A private menu-bar app shows this machine's state from outside the repository.
- `homebrew-tap` (the Homebrew formula) and `moatbench` (the benchmark) are their own
  repositories.

The service needs a web console for a whole organisation. Building it apart from
`serve`'s pages would mean two consoles that look and work differently, and a third if
the menu-bar app grew. This ADR fixes the surfaces and the repositories before any of
that code is written.

Terms used below:

- **Surface:** something a person uses directly: a command, a site or a screen.
- **Console:** the web screens that show machines, decisions and held calls.
- **Cloud:** the control plane of ADR-148, run by Crocodile Labs.
- **Monorepo:** one repository holding several packages that are built and tested
  together.
- **Cargo workspace / pnpm workspace:** the Rust and the JavaScript tools' ways to hold
  several packages in one repository; Turborepo runs the JavaScript packages' builds and
  tests in dependency order and skips the unchanged ones.
- **DCO (Developer Certificate of Origin):** a statement each contributor makes by
  adding a `Signed-off-by:` line to each commit (`git commit -s`), saying they have the
  right to submit the change under the project's licence. It is not a separate
  agreement to sign.

## Decision

1. **Four surfaces.**
   1. The **`openmoat` CLI**, as today.
   2. The **website and documentation** at openmoat.dev.
   3. **One console, with two modes**, built from the same screens:
      - **Local mode** (free, open source): `openmoat serve` on loopback, showing this
        machine. It keeps ADR-066's protections: loopback only, a token for the run,
        `Host` checked, other sites' requests refused, a person's command.
      - **Cloud mode** (the paid Teams, Business and Enterprise editions of ADR-148), at
        app.openmoat.dev: every enrolled machine in an organisation.
   4. **Cloud account pages:** sign up, log in and billing.

   **No desktop app for now.** It is reconsidered after Cloud ships. If one comes, it is
   a thin Tauri shell around the same console screens, not a third interface. The
   private menu-bar app is discontinued.

   **Onboarding: one command, one question.**
   - `openmoat init` asks one question for all the agents it found: "Protect them?
     [Y/n]", with `d` to show the diff of what it would change first, and `--hosts` to
     pick agents instead. It installs the Standard policy. It asks nothing about Cloud
     sign-in, strictness, decoy keys or sandboxed start: those become flags (`--strict`,
     `--hosts`), `openmoat policy edit`, or tips shown later on the `openmoat` home
     screen. Today's `init` asks per agent, then about decoys and sandboxed start.
   - Cloud sign-in is never part of `init`. A team member runs `openmoat cloud enrol
     <org>` on its own (ADR-152 §6).
   - Cloud setup is three screens: sign up (the organisation is taken from the email
     domain, and there is no plan to choose), connect (one command to copy), connected.

2. **Repositories.**
   - **`crocodile-labs/openmoat`** (this repository): public, MIT OR Apache-2.0, a
     monorepo. A Cargo workspace holds the Rust crates; a pnpm workspace, run with
     Turborepo, holds the JavaScript packages. Its layout:

     ```text
     crates/
       openmoat-*            existing crates
       openmoat-protocol     new: every message that may leave a machine for Cloud (ADR-152)
       openmoat-api          new: the local console's HTTP API over the commands' JSON
     packages/
       ui/                   new: @openmoat/ui, design tokens and components
       console/              new: @openmoat/console, every console screen, local mode
     apps/
       site/                 openmoat.dev, moved in
     sdk/js/                 as today
     plugins/                as today
     ```

     With the site here, a change and its documentation land in one pull request, and
     the docs tests can check the site's pages against the code. The `openmoat.dev`
     repository is archived after the move.
   - **`crocodile-labs/openmoat-cloud`**: private, proprietary, a monorepo:

     ```text
     apps/web/               the Cloud console and the account pages
     apps/api/               the Cloud API (Rust)
     services/               ingest, approvals, witness, billing, alerts
     packages/db/            the database schema and its migrations
     infra/                  deployment
     tests/                  tests across the services
     ```

   - **Kept as they are:** `homebrew-tap` and `moatbench`.

3. **Dependencies go one way.** `openmoat-cloud` depends on **published** versions of
   the public crates and packages (`openmoat-protocol`, `@openmoat/ui`,
   `@openmoat/console`), never on a path into this repository, and nothing in this
   repository depends on `openmoat-cloud`. A change to a message that crosses the
   machine's boundary lands here first, with an ADR, and is released before the service
   uses it. So everything the client sends or reads stays documented and open (ADR-148
   invariant 6), and anyone can build a compatible server from this repository alone.

4. **Domains.**
   - openmoat.dev: the website and documentation.
   - app.openmoat.dev: the Cloud console and the account pages.
   - api.openmoat.dev: the Cloud API, which enrolled machines send to.

5. **Contributions.** This repository takes outside contributions under DCO sign-off:
   each commit carries a `Signed-off-by:` line, and still no contributor licence
   agreement. A change to the protocol goes through an ADR written as a request for
   comments, merged only after the discussion. `CONTRIBUTING.md` and the pull request
   checks change in the pull request that turns sign-off on.

## Consequences

- The local console stays free and open source, and the Cloud console reuses its
  screens. A screen added for Cloud that also makes sense for one machine is built in
  `@openmoat/console` first.
- `openmoat serve` moves from pages built in Rust to the `@openmoat/console` build,
  embedded in the binary, so it still needs no network and no separate install. The
  release must build the JavaScript packages before the Rust binary; CI gains a pnpm
  step, kept within the current time budget.
- The site's pages are checked in the same CI run as the code, so a page that names a
  removed flag fails the pull request that removed it.
- The proprietary service can only use what this repository has released, so the open
  repository is never blocked on, and never has to read, closed code.
- A competitor can build a compatible server and console from the public packages. That
  is accepted (ADR-148).
- Onboarding is one command and one question, so a first run cannot stall on choices a
  new user has no basis for. What `init` stops asking stays reachable: by flag, by
  `openmoat policy edit`, or from a tip on the home screen; nothing is turned on or off
  silently, and the diff is still one key away.
- The menu-bar app's users move to `openmoat serve`; nothing in this repository depended
  on it.

## Migration order

Each step is its own pull request, or a few, each leaving `main` releasable:

1. A pnpm workspace with Turborepo, and `packages/ui` with the design tokens and the
   first components.
2. The site moved into `apps/site`, its build and link check in CI; the `openmoat.dev`
   repository archived.
3. `crates/openmoat-protocol` (ADR-152), with its JSON Schemas and tests.
4. `crates/openmoat-api`: the local console's API over the commands' existing JSON
   builders, with ADR-066's protections.
5. `packages/console`, served by `openmoat serve` in local mode.
6. The private `openmoat-cloud` repository created, depending on released versions of
   the above.

## Alternatives considered

- **An `ee/` folder in this repository**, with the paid code under another licence
  beside the open code (the layout PostHog uses). Rejected: the paid code would sit one
  import away from the free code, so a change could make an open feature depend on it
  without anyone noticing, and ADR-148 keeps the service's code out of this repository.
- **One private monorepo for everything.** Rejected: the client must stay open, and its
  development, issues and contributions happen in public.
- **A separate desktop app now.** Rejected for now: it would be a third interface to
  build and keep consistent next to the local and Cloud consoles, with signed native
  installers on every platform to maintain. The local console in a browser gives the
  same screens without an install.
- **Electron or Tauri for a later shell.** Electron bundles a whole Chromium and Node.js
  in each app, which makes a large download and another runtime to patch. Tauri uses the
  system's web view and a Rust core, which matches this repository's language and keeps
  the shell small. Tauri is the choice if a shell is built; the decision is revisited
  then.

## Tests

None in this ADR: it changes no code. Each migration step brings its own tests and CI
step; step 3's tests are described in ADR-152.
