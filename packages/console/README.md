# @openmoat/console

OpenMoat's console: the shell (the sidebar, its workspace menu and the top bar, after the
Final design's chapter 0), and the screens that show what your machines
decided and what needs a person: the Inbox (the first page), Findings, Analytics
(Activity and Usage), Machines, Fleet health, Agents, Sessions (each with its replay),
Live activity, Approvals, Policies (with New rule), Prompt checks, MCP servers, Secrets,
and the "connect your first machine" panel. One code base, two modes (ADR-151):

- **local**: the console of `openmoat serve`, for one machine. Read-only, no team pages.
- **cloud**: OpenMoat Cloud, for an organisation's machines. The Cloud app adds its own
  pages (Members, Billing, …) inside the same shell.

Every screen reads through one interface, `ConsoleData` (`src/data/ConsoleData.ts`).
This package ships two: `createLocalData({ token })`, the local one over `openmoat-api`
(`src/data/local/`), and `createSampleData()`, an in-memory one with the organisation the
design boards show. The Cloud one lives outside this package.

`local/` is the page `openmoat serve` embeds (ADR-157): `pnpm build` writes it to
`dist-local/` after the library. It reads the run's token from the link's fragment
(`readToken`), keeps it in the tab's `sessionStorage`, and mounts `ConsoleApp` in local
mode on `createLocalData`, which sends every request to the same origin with the token as
a bearer token, refuses every change (`forbidden`), and polls `decisions?after=` every
2 seconds for live activity.

The package is private and at 0.0.0. Licence: MIT OR Apache-2.0.

## Try it

```bash
pnpm install
pnpm --filter @openmoat/console dev      # the playground on http://127.0.0.1:5173
```

The playground runs the whole console on sample data. Its bar at the bottom right
switches between Cloud and local mode, between a team, a personal workspace and an
organisation with no machines yet, turns Slack on (for the approvals' Slack preview), and
makes every request fail, so you can compare each screen and each state with its board.

## Use it

Load `@openmoat/ui`'s CSS and the console's once, then render `ConsoleApp` inside your
React Router. React, React Router and TanStack Query are peer dependencies.

```tsx
import '@openmoat/ui/tokens.css';
import '@openmoat/ui/base.css';
import '@openmoat/ui/components.css';
import '@openmoat/console/console.css';
import { BrowserRouter } from 'react-router';
import { ConsoleApp, createSampleData } from '@openmoat/console';

<BrowserRouter>
  <ConsoleApp data={createSampleData()} mode="local" machineName="maya-mbp" />
</BrowserRouter>;
```

In local mode the bottom control names this machine (`machineName`, or the one machine
the data reports) and its menu holds Appearance, Help and "Stop · Ctrl-C in the
terminal"; there is no bell, no New and no workspace list.

In Cloud mode, pass the workspace, the cache scope and the host's own pages (the next
section shows the whole embedding):

```tsx
<ConsoleApp
  data={cloudData}
  mode="cloud"
  cacheScope={['org', orgId]}
  workspace={{ id: orgId, name: 'Acme Labs', kind: 'team', role: 'Owner', plan: 'Teams', members: 6, href: '/acme-labs', live: { text: '2 waiting for you', tone: 'waiting' } }}
  workspaces={workspaces}
  user={{ name: 'Maya R.', initials: 'MR', email: 'maya@acme.example' }}
  links={{ upgrade: '/acme-labs/plans', settings: '/account/profile', invite: '/acme-labs/members/invite', newWorkspace: '/new', notifications: '/acme-labs/notifications', newCase: '/acme-labs/cases/new' }}
  permissions={['billing.manage', 'members.manage', 'policies.edit', 'cases.manage']}
  bellCount={5}
  onSignOut={signOut}
  onSsoStepUp={(id) => openStepUp(id)}
  extraRoutes={[{ path: 'members', element: <MembersPage /> }]}
  extraNav={[{ section: 'settings', id: 'plan-usage', label: 'Plan usage', path: 'plan-usage', icon: 'M4 4h16v16H4z' }]}
  onAction={(action) => runHostAction(action)}
/>
```

- `workspaces` are the person's workspaces (the "Shell props" table below). The
  workspace menu shows each as a link to its `href` (so ⌘-click opens it in a new tab),
  with its mark, its live line and a tick on the current one. Switching is navigation.
  `onSwitchWorkspace` is optional: it is told the workspace's id when the person follows
  its link in the same tab, before the navigation (to remember the last workspace on this
  device, say).
- `capabilities` turns on what the host's API supports: `answerApprovals`,
  `markFindings`, `exportData`, `policyDrafts`, `revokeMachines`, and the Cloud-only
  `slack` (the Slack preview on Approvals), `teamAllowlist` (the team's MCP allowlist),
  `markMcpApproved` ("Mark as approved for the team"), `rolloutLinks` (links to the
  policy rollout page) and `cases`. Local mode starts with all of them off
  (`openmoat serve` is read-only) and keeps the Cloud-only ones off whatever the host
  passes (`CLOUD_ONLY`, `capabilitiesFor`); Cloud mode starts with all but Slack on.
- `onAction` carries out what the console offers but the host does (a CSV download, the
  policy editor, e-mailing a machine's person): `ConsoleAction` lists them.
- `@openmoat/console/screens` exports each screen and `ConnectPanel`, for a host that
  composes its own routes.

## Embedding in a host app (Cloud)

OpenMoat Cloud puts the workspace in the address (`/acme-labs/…` for a team,
`/~maya/…` for a Personal workspace), so two tabs can show two organisations and every
link names its organisation. The console fits that in three ways:

1. **One `ConsoleData` per workspace, bound to its organisation.** Cloud builds the data
   for the workspace the address names, with the organisation's id fixed inside it, and
   every call it makes names that id (`/v1/orgs/{orgId}/…`). A screen cannot ask for
   another organisation's data, because its `ConsoleData` has no way to name one.
2. **Its cache entries are filed under the organisation.** `cacheScope={['org', orgId]}`
   puts the organisation first in every query key, every mutation key
   (`mutationKey`) and every invalidation the console makes, so two workspaces on one
   `QueryClient` never share an entry, and revoking a machine in one reloads only that
   one. `consoleKeys(['org', orgId]).all()` is the prefix of all of a workspace's
   entries: `queryClient.removeQueries({ queryKey: consoleKeys(['org', orgId]).all() })`
   forgets it, after a sign-out or when access is lost. The local console passes nothing
   (`[]`).
3. **A new workspace starts fresh.** Either remount the console per workspace
   (`key={orgId}`, as below), or rely on `cacheScope`: a new scope remounts the screens
   by itself, so no selection, draft or live list carries over. A screen also remounts on
   every change of address.

Mount it under the workspace's route, with a splat (`/*`) so the console's own pages
(`machines`, `findings/…`) match below it. Its links are built from where it is mounted
(`/acme-labs/machines`), and the host's own pages go in `extraRoutes`, relative to the
same point:

```tsx
import { useQueryClient } from '@tanstack/react-query';
import { useMemo } from 'react';
import { Route, Routes } from 'react-router';
import { ConsoleApp } from '@openmoat/console';

<Routes>
  <Route path="/:workspace/*" element={<WorkspaceConsole />} />
</Routes>;

function WorkspaceConsole() {
  const workspace = useWorkspace(); // resolved from the address; the API checked membership
  const data = useMemo(() => createCloudConsoleData(api, workspace.id), [workspace.id]);
  return (
    <ConsoleApp
      key={workspace.id}
      data={data}
      mode="cloud"
      queryClient={useQueryClient()}
      cacheScope={['org', workspace.id]}
      workspace={{ ...workspace, href: workspacePath(workspace) }}
      workspaces={myWorkspaces}
      extraRoutes={[{ path: 'members', element: <MembersPage /> }]}
    />
  );
}
```

`useWorkspace`, `createCloudConsoleData`, `workspacePath` (`/acme-labs`, `/~maya`),
`myWorkspaces` and `MembersPage` are the host's own.

### Shell props

The shell decides nothing about access: it shows what the host passes. Every address the
host gives (a workspace's `href`, each of `links`) must stay in the page's origin: a path
starting with one `/`, or a full URL of the same origin. Any other (`javascript:`,
`data:`, another host, `//host`) is dropped, and its row with it.

| Prop | What it does |
|---|---|
| `workspace`, `workspaces` | `{ id, name, kind: 'personal' \| 'team', role, plan, href, markTone?, members?, live?, needsSso? }`. `members` gives "Teams · 6 members"; `live` is the row's live line `{ text, tone?: 'plain' \| 'waiting' \| 'sign-in' }` (`waiting` amber, `sign-in` a lock), `null` when it failed to load (shown "—"). A Personal workspace hides the team-only rows; `plan` (one of `PLANS`) puts a plan tag on rows above it. At 7 workspaces the menu gets a filter field |
| `onSwitchWorkspace(id)` | Told before a same-tab switch |
| `onSsoStepUp(id)` | A row with `needsSso` was chosen: the host shows the company sign-in step-up (F-2-5) instead of the shell navigating |
| `user` | `{ name, initials, email? }`: the e-mail in the menu, the initials on a Personal workspace's mark |
| `links` | `{ upgrade?, settings?, invite?, switchAccount?, newWorkspace?, signOut?, notifications?, newCase? }`: the host's pages. A menu row shows only with its link |
| `permissions` | `'billing.manage'`, `'members.manage'`, `'policies.edit'`, `'cases.manage'`. Upgrade needs `billing.manage` and a plan below Enterprise; Invite and "Invite people" `members.manage`; "New rule" `policies.edit` (and `policyDrafts`); "New case" `cases.manage` (and `cases`). Left out, every linked row shows |
| `onSignOut`, `onSwitchAccount` | Sign out and Switch account as buttons (the `links` forms otherwise) |
| `bellCount`, `onOpenNotifications` | The bell's unread count; a plain click calls `onOpenNotifications` (the `links.notifications` link opens otherwise) |
| `elevation` | `{ role, endsAt, onEnd }`: a just-in-time role (Enterprise, `rbac.jit`). An amber line counts down to `endsAt` on the console's clock; "End now" calls `onEnd` and asks nothing; at zero it is gone |
| `navLoading` | Skeleton rows until the workspace answers |
| `hiddenNav` | Nav row ids the role cannot use: hidden, not greyed out |
| `navBadges` | `{ [rowId]: { count, waiting? } }` for rows the host owns (Machine approvals) |
| `extraNav`, `extraRoutes` | The host's own rows and pages |
| `machineName` | Local mode: this machine's name |
| `topBarActions`, `topBarStart` | Quiet actions at the right of the top bar |
| `theme`, `onThemeChange` | `'light' \| 'dark' \| 'system'`; the local menu's Appearance sets it (on `<html data-theme>` when the host does not) |
| `brand` | White-label branding (below) |

Which nav rows show follows from `navFor(mode, extraNav, { kind, plan, capabilities,
hidden })`: `everywhere` rows in both modes, `cloud` rows in Cloud, `team` rows in a team
workspace; Cases needs the `cases` capability and Policy rollout `rolloutLinks`. Sections
fold to fit the window: Home, Observe and Control start open, and the page's own section;
when they do not fit, the default ones fold from the bottom up. The person's own opening
and closing then wins.

Keyboard: ⌘K (Ctrl+K) opens the palette, ⌘\ collapses the sidebar to its rail, ⌘O opens
the workspace menu (then ⌘1–9 jumps to a workspace), Escape closes a menu or the palette
and gives focus back to what opened it. Focus stays inside an open menu or the palette.

### White-label branding

`brand` puts a host's name, mark, links and colours on the shell; OpenMoat's own are
`defaultBrand`, and no shell part names the product itself.

```tsx
<ConsoleApp
  brand={{
    productName: 'Bastion',
    logo: { src: '/brand/logo.svg' },
    docsUrl: 'https://docs.bastion.example/',
    colors: { accent: '#7c3aed', onAccent: '#ffffff', sidebar: '#fafaff', navSelected: '#ede9fe', navHover: '#f5f3ff', focus: '#6d28d9' },
  }}
  …
/>
```

- `productName` is text (the shell's help link names it), never HTML.
- `logo` is a React node the host drew, or `{ src, allowDataUrl? }`: a same-origin
  address, or a base64 `data:image/…` URL only with `allowDataUrl`. `BrandLogo` draws it
  on a host's own pages; the Final shell itself shows no logo.
- `docsUrl`, `supportUrl`, `statusUrl` and `legal` must be https.
- `colors` are `#rgb` or `#rrggbb` values for `accent`, `accentStrong`, `onAccent`,
  `sidebar`, `navSelected`, `navHover` and `focus`, written onto the shell's wrapper as
  the `@openmoat/ui` tokens in `BRAND_TOKENS`. A host can also set any token on a wrapper
  of its own in CSS.

A field that fails its check is dropped (`resolveBrand`), never passed through. The
screens' own text still names OpenMoat in places; moving it to the brand is the next
white-label step.

## Edits and creates

- **Versions.** A resource that people can edit carries a `version`: a finding
  (`Finding.version`, sent back as `ifVersion` by `markReviewed([{ id, ifVersion }])`),
  the team bundle's draft (`Policies.draft.version`, sent with each new rule:
  `addDraftRule(rule, { ifVersion, idempotencyKey })`) and the team's decision on an MCP
  server (`McpServer.team.version`, sent by `decideMcpServer(decision, { ifVersion,
  idempotencyKey })`). If someone changed it first,
  the `ConsoleData` rejects with `new ConsoleDataError('conflict', message, { changedBy,
  changedAt, version, id })`, and nothing is saved. The screen then shows
  `ConflictNotice`: "Lena W. changed this 2 min ago. Your change was not saved.", with
  **Review** (reload and drop the change) and **Keep mine** (send it again against
  `version`, the version now). A host's own edit pages (the policy editor, member roles)
  can use the same `ConflictNotice` and `conflictOf(error)`.
- **Idempotency keys.** A create carries an `idempotencyKey`: an answer to a held call
  (`answerApproval(answer, { idempotencyKey })`, one key per call and answer), a new
  rule and an MCP decision (one key per thing the person means to do and version it was
  sent against), each reused by a retry or a second click. The service answers a repeat
  of a key with its first answer, and refuses the key with a different request.

The console's other changes need neither: revoking a machine's token
(`revokeMachine`, Cloud only) gives the same result however often it is sent, and
viewing or downloading the draft (`policy-view-diff`, `policy-download`), exports,
e-mails and cases are carried out by the host through `onAction`.

**A team decision is not a machine's.** A new rule goes into the draft; nothing reaches
a machine until the draft is signed and rolled out (ADR-155). "Mark as approved for the
team" on a changed MCP tool records the team's view; each machine keeps holding the
tool until someone runs `openmoat mcp accept` there, and the screen says so.

## Protocol v1.1 on screen

Each v1.1 addition (ADR-153) is sent only when the machine turned its group on, so the
console shows what is there and says what is not:

- **Taint** (`SessionDetail.taint`): `null` when the group is off ("this machine does
  not send taint steps"). Each step is a kind and a rule id; the chain never shows a
  path, URL, host or call text, and a rule id outside the protocol's shape is not shown.
- **Usage** (`SessionDetail.usage`, `UsageReport`): token counts are `null` when not
  reported and read "not reported", never 0. Only Claude Code reports tokens; Codex and
  Cursor name the model. A model name outside the `ModelName` shape is not shown.
- **Identities**: repositories and MCP servers are keyed hashes (`repo#a41c9e`,
  `mcp#3fa2…`), with a name only where the machine shares names.
- **Shadow rules** (`Decision.shadow`): what a bundle's shadow rule would have decided,
  under the call it matched.
- **Files written**: a count and the writes' keyed hashes; names only as the call text of
  a full-text machine.

## Rules for a `ConsoleData`

- Return the shapes of `src/data/types.ts`. The console shows every string as text.
- Put a call's text in `CallText` only when the machine sent full text (ADR-152 §5);
  otherwise give the keyed hash, which the console shows as `cmd#5be1c0…`.
- Put a v1.1 field in only when the machine sent it; leave it `null` otherwise, and
  never send a 0 for a count the agent did not report.
- `Decision.why` is the deciding rule's title from the policy you hold, never text from
  the call.
- `answerApproval` relays one answer for one held call, with exactly the request id and
  call digest it was given; return what the machine said. The machine decides.
- Reject with a `ConsoleDataError` (`offline`, `unauthorised`, `forbidden`, `not-found`,
  `conflict`, `server`), so each screen can say what happened and that machines keep
  enforcing. A `conflict` names who changed the resource and when (above).
- Serve one workspace: bind the organisation's id when you build it.
- Honour `ifVersion` and `idempotencyKey` as "Edits and creates" says.

## Checks

`pnpm --filter @openmoat/console check` runs the type check, the lint rules (screens do
not import each other; no `dangerouslySetInnerHTML`, `eval` or inline style outside the
charts), the tests (`test/`, Vitest with Testing Library and fast-check) and the build.
`pnpm -w check` runs it with every other package's.
