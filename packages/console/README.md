# @openmoat/console

OpenMoat's console: the shell (the sidebar with its workspace menu, and the top bar with
the workspace switcher, Search, the bell and the profile menu), and the
daily-use screens that show what your
machines decided and what needs a person: the Overview (the first page: what is left to
set up, the person's own machine, the recent activity and the team in numbers), the
Inbox (at `inbox`), Findings (with a
finding's detail, the decoy hit among them), Cases, Analytics (with Usage and CI runs),
Machines (each with its Protection tab), Machine approvals, Fleet health, Agents,
Sessions (each with its replay), Live activity, Approvals (with Approval settings),
Policies (with New rule), Policy library, Policy rollout, Prompt checks, MCP servers,
Secrets, Evidence, Audit export, the Activity log, and the "connect your first machine"
panel; and the local console's own pages. One code base, two modes
(ADR-151):

- **local**: the console of `openmoat serve`, for one machine. Read-only, no team pages.
- **cloud**: OpenMoat Cloud, for an organisation's machines. The Cloud app adds its own
  pages (Members, Billing, …) inside the same shell.

Every screen reads through one interface, `ConsoleData` (`src/data/ConsoleData.ts`).
This package ships two: `createLocalData({ token })`, the local one over `openmoat-api`
(`src/data/local/`), and `createSampleData()`, an in-memory one with a sample
organisation (Acme Labs). The Cloud one lives outside this package.

`local/` is the page `openmoat serve` embeds (ADR-157): `pnpm build` writes it to
`dist-local/` after the library. It reads the run's token from the link's fragment
(`readToken`), keeps it in the tab's `sessionStorage`, and mounts `ConsoleApp` in local
mode on `createLocalData`, which sends every request to the same origin with the token as
a bearer token, refuses every change (`forbidden`), and polls `decisions?after=` every
2 seconds for live activity. When the server stops (Ctrl-C) or the token is refused, the
page becomes "This console stopped" (`LocalStopped`), with `openmoat serve` to
run again; a link without a token shows the same page. The top bar says whether this run
shows metadata only or each call's masked text (`--full-text`).

What the local console shows and what it says it cannot:

- Every action is a command to copy (`openmoat allow <call-id>`, `openmoat mcp accept`,
  `openmoat doctor --accept`, `openmoat init`); the browser changes nothing.
- A value the machine did not record (taint steps, usage) reads "not recorded on this
  machine", never "none" or 0.
- A machine's Protection tab shows the agents' own OS sandboxes, from the inventory the
  API serves; the other rows (sandboxed start, strict mode, managed hooks, the proxy,
  decoys, the gate) read "not recorded on this machine", with `openmoat status`, which
  shows them at the terminal (`protectionOf`). The local API has no endpoint for them.
- Cloud pages (Cases, Policy rollout and library, Machine approvals, Approval settings,
  Usage, CI runs, Evidence, Audit export, the Activity log) are not offered: their rows
  are hidden, and a deep link says "This page is in Cloud only".

The package is private and at 0.0.0. Licence: MIT OR Apache-2.0.

## Try it

```bash
pnpm install
pnpm --filter @openmoat/console dev      # the playground on http://127.0.0.1:5173
```

The playground runs the whole console on sample data. Its bar at the bottom right
switches between Cloud and local mode, between a team, a personal workspace and an
organisation with no machines yet, turns the approval relay on (PLANNED: Approve and
Decline on held calls whose machine would take them), and makes every request fail, so
you can see each screen in each of its states.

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

In local mode the sidebar's footer names this machine (`machineName`, or the one machine
the data reports) and its menu holds Appearance (a row, "Appearance Light ›", whose
sub-menu has Light, Dark and System), Help and "Stop · Ctrl-C in the terminal"; there is
no bell, no switcher, no profile menu and no workspace list.

The shell, in either mode: a 240px grey sidebar with the product's mark and name in a
fixed top row (with the collapse button), the pages in flat groups (the daily pages
without a label, then You, Policy and, in Cloud, Team, whose Governance and Audit open to
show their pages) that scroll between the top row and a fixed footer, and the footer's
workspace button, whose menu holds Invite team members, Team settings and Sign out; a
56px top bar with the workspace's name, which opens the switcher (each workspace with
its plan and members, then New workspace), a page's own trail and actions, Search (⌘K)
and the bell, and the person's avatar, which opens the profile menu (the person, then
Profile and Settings; signing out is the workspace menu's). Collapsed, the sidebar is a rail of icons, each with a tooltip and an
accessible name that keeps its count. The first link on the page is "Skip to content",
which moves focus to the page; a host does not need its own.

In Cloud mode, pass the workspace, the cache scope and the host's own pages (the next
section shows the whole embedding):

```tsx
<ConsoleApp
  data={cloudData}
  mode="cloud"
  cacheScope={['org', orgId]}
  workspace={{ id: orgId, name: 'Acme Labs', kind: 'team', role: 'Owner', plan: 'Teams', members: 6, href: '/acme-labs' }}
  workspaces={workspaces}
  user={{ name: 'Maya R.', initials: 'MR', email: 'maya@acme.example' }}
  links={{ upgrade: '/acme-labs/plans', settings: '/acme-labs/settings', account: '/account/profile', invite: '/acme-labs/members/invite', newWorkspace: '/new', notifications: '/acme-labs/notifications' }}
  permissions={['members.manage']}
  bellCount={5}
  onSignOut={signOut}
  onSsoStepUp={(id) => openStepUp(id)}
  extraRoutes={[{ path: 'members', element: <MembersPage /> }]}
  onAction={(action) => runHostAction(action)}
/>
```

- `workspaces` are the person's workspaces (the "Shell props" table below). The
  switcher shows each as a link to its `href` (so ⌘-click opens it in a new tab), with
  its mark, its plan and members and a tick on the current one. Switching is navigation.
  `onSwitchWorkspace` is optional: it is told the workspace's id when the person follows
  its link in the same tab, before the navigation (to remember the last workspace on this
  device, say).
- `capabilities` turns on what the host's API supports: `markFindings`, `exportData`,
  `policyDrafts`, and the Cloud-only `answerApprovals` (the approval relay, below),
  `revokeMachines`, `slack`, `teamAllowlist` (the team's MCP allowlist),
  `markMcpApproved` ("Mark as approved for the team"), `rolloutLinks` (Policy rollout),
  `cases`, `approvalSettings`, `machineApprovals`, `policyLibrary`, `evidence`,
  `auditExport`, `activityLog` and `ciRuns` (each the page of that name), and
  `openCases` (the host carries out `open-case`: "Open case", "Decline and open case"). Local mode
  starts with all of them off (`openmoat serve` is read-only) and keeps the Cloud-only
  ones off whatever the host passes (`CLOUD_ONLY`, `capabilitiesFor`); Cloud mode starts
  with all on but Slack, the relay and `openCases`. A host turns a page off until its API serves it.
  In Cloud, a control whose capability is off (Export CSV, Mark reviewed,
  New rule, Revoke token…) stays in place, disabled, with a dashed "Planned" tag
  (`PlannedButton`, `PlannedTag`); it does nothing. The local console does not draw them.
- **The approval relay is PLANNED (ADR-152 §7).** Until it is built, every held call is
  answered at its machine: Approvals and the Inbox show `openmoat allow <call-id>` with
  that call's code (`allowCommand`; `--last` only where no request id is known) and no
  Approve button. With `answerApprovals` on, a call whose machine takes a relayed answer
  (`Approval.relay`, `InboxCall.relay`) shows Approve and Decline, each with a second,
  confirming click; never for the person's own call (`Approval.own`), and a deny never
  waits, so it is never there.
- `grants` are the person's permissions (`mcp.govern`, `policies.edit`,
  `policies.publish`, `machines.manage`, `cases.manage`…): a control that needs one the
  person lacks is hidden (MCP decisions, New rule, Publish, Revoke, notes and Resolve on a
  case). Left out, every control shows. A page whose whole use needs a permission is
  hidden with `hiddenNav` instead; `accessContact` names who to ask on its "no access"
  state.
- `onAction` carries out what the console offers but the host does (a CSV download, the
  policy editor, an export, an evidence report, a library rule into the draft, a rollout
  stage, prompt checks into the draft): `ConsoleAction` lists them.
- `onSessionExpired` shows the host's sign-in over the page when a change the
  person sent is refused as `unauthorised`; New rule keeps its form meanwhile and says
  "You were signed out. Sign in again; this form is kept."
- Optional parts of `ConsoleData` a host may add later: `sessionCalls(id, { filter,
  cursor, limit })` pages one session's calls, newest first, with the Calls tab's
  verdict, tool kind and rule filters (without it, the tabs list `SessionDetail.events`
  and filter them on the page); `subscribeDecisions`' third argument, `onStatus('reconnecting' | 'live')`, lets Live
  activity say "Reconnecting to the stream…"; `Machine.revoked` (`{ by, at }`) puts
  "Token revoked · by Lena W. · 14:32" on a revoked machine's row; an inbox four-eyes
  row's `changeId` opens that change through `links.pendingChange`.
- `@openmoat/console/screens` exports each screen, `ConnectPanel`, `ConnectedPanel` and
  `LocalStopped`, for a host that composes its own routes. `ConnectedPanel` is the set-up
  flow's "… is connected" from props alone (`machine`, `agents`, `first` decisions, `home`), for
  a setup flow that has its own enrolment: a tick and the 24/32 title, the agents line,
  the "First decisions, live" card with its six-column table (Time, Verdict, Agent, Tool,
  Call, Rule) and "Go to the console ›", in a 720px column. It draws no setup steps,
  since the host's setup header shows them; pass `steps` to draw them above the panel, as
  the console's own /connect does.
- `PlannedTag` is the dashed "Planned" tag (`.tb`): a 20px pill, 12px 600 in the quiet
  ink, a dashed `--line-2` border on `--bg-2`.
- A page head (`PageHeader`, `.page-top`) keeps its title and line 2px apart inside the
  console's rows and columns: the console's 8px default gap (`.main :where(.row, .col)`)
  weighs one class, so a part's own spacing rule applies over it.
- A host's own pages can use the same parts (`Seg`, `KpiStrip`, `Callout`, `RowsCard`,
  `Panel`, `Kv`, `CmdBox`, `CmdInline`, `StateBlock`, `NoAccess`, `PlanGate`, `Drawer`,
  `Dialog`, `Avatar`, `avatarFill`, `markFill`, `Icon` with `ICON`'s names such as `plus`,
  `PlannedButton`), put quiet actions in the top bar (`TopBarActions`, `QuietAction`),
  set their breadcrumb (`useTrail(trail)` after the workspace, `useTrail(trail, 'full')`
  on its own) and open the workspace menu (`useWorkspaceMenu().open()`, for a "Go to
  your workspaces" link). An info callout's bold title is set in `--info-ink`.
- The shared components, one of each, for the console and a host's own pages alike
  (`@openmoat/ui`'s README has each one's sizes):
  - `Button` (`variant` `primary`, `secondary`, `danger`, `ghost`; `size` `md` 32px or
    `lg` 44px; `block`).
  - `Dialog` (`title`, `sub`, `wide` 720px instead of 540px, `alert`, `actions`) with
    `DialogActions` (Cancel, then one primary or `danger` button, `pending`). Tab stays
    inside it; Escape and Cancel close it and give focus back.
  - `Menu` (items, `{ separator: true }`, `{ label, value, items }` a sub-menu) and
    `SubMenu` (the row "Label Value ›" with its own list).
  - `Picker`: a fixed list of choices under a select-like button, each with an optional
    line under it; it opens upward near the bottom of the window (`placeList`).
  - `TabsLine` and `TabsFilter` (the underlined tabs), `Badge` (`Pill`) and `StatusDot`,
    `Card` (`title`, `sub`, `aside`, `foot`, `flush`), `DetailRows` (a 200px label column,
    "Not set" for an empty value; `Kv` and `DefinitionList` draw through it),
    `EmptyState` (icon, title, one line, one action), `Toast` and `ToastStack`, `Drawer`,
    `DataTable`, `SearchField` (`SearchBox`) and `FilterChip` (the dashed "+ Filter").
  - `usePresence(open)` keeps a closing menu on the page for its 100ms fade.
  - Former names stay as aliases of the one part: `Panel` is `Card`, `StateBlock` is
    `EmptyState`.
- `avatarFill(name)` picks a person's fill (1 … 7, `.avatar.a1` … `.a7`) and
  `markFill(name)` an organisation's (`.ws-mark.a1` … `.a7`), the same name always the
  same colour: the sample's people and organisations get fixed colours (Maya R.
  green, Lena W. violet, Arjun K. blue, Ravi S. grey, Sam O. orange, Priya N. red; Acme
  Labs blue, Northwind ink).
- The list pages keep their filters in the address (`/machines?kind=ci&os=macOS%2015`,
  `/cases?owner=Ravi%20S.`, `/activity?person=Maya%20R.&day=7d`,
  `/sessions?view=deny&agent=Codex&risk=high`), so a filtered list can be shared and Back
  leaves the page. `ConsoleData.machines`, `cases` and `activity` take the filters as
  optional fields and may return `facets` (every OS, owner, rule, person, action) for the
  choices; an implementation that ignores a filter still shows the right rows, because the
  page applies each filter again. On Sessions, `SessionRow.kinds` (calls by tool kind)
  draws the Activity bar and the Wrote files and Used MCP chips, `SessionRow.ci` the CI
  runs view and `SessionRow.risk` the host's risk (else a deny is High, a review Medium);
  a session's `files.names`, `mcpTools` and `findings` fill its tabs where the host sends
  them, and each is left out otherwise.
- The page title (`PageHeader`) takes focus when a navigation brings a screen in, never
  while a modal dialog is open or the person is using a control on the page.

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
| `workspace`, `workspaces` | `{ id, name, kind: 'personal' \| 'team', role, plan, href, markTone?, members?, needsSso? }`. The shell draws each workspace's mark as its letter on a quiet square; `markTone` colours `WorkspaceMark` on a host's own pages: `info` (the default, blue), `ok`, `warn`, `bad`, `grey`, or `name` for a fill picked from its name (`markFill`). `members` gives "12 members" in the workspace menu and, with `plan`, "Teams · 12 members" in the switcher; `needsSso` adds a lock. A Personal workspace hides the team-only rows. At 7 workspaces the switcher gets a filter field |
| `onSwitchWorkspace(id)` | Told before a same-tab switch |
| `onSsoStepUp(id)` | A row with `needsSso` was chosen: the host shows the company sign-in step-up instead of the shell navigating |
| `user` | `{ name, initials, email? }`: the avatar and the head of the profile menu (with the e-mail), the initials on a Personal workspace's mark |
| `links` | `{ upgrade?, settings?, account?, invite?, newWorkspace?, signOut?, notifications?, newCase?, joinRequests?, pendingChanges?, pendingChange?, signingKey?, machineTokens?, slack? }`: the host's pages. A menu row shows only with its link: `settings` is the workspace menu's "Team settings" and the profile menu's "Settings", `invite` its "Invite team members", `signOut` its "Sign out" without `onSignOut`, `newWorkspace` the switcher's "New workspace" (Cloud passes it to Owners and Admins only); `account` is the profile menu's "Profile"; `upgrade` is "Compare plans" on a plan's state, `joinRequests` and `pendingChanges` the inbox's "Answer" and "Review change", `pendingChange` a template with `{id}` (`/acme-labs/changes/{id}`) that "Review change" opens for a row with a `changeId` (the list otherwise), `invite` also the Personal inbox's "Invite", `signingKey` Policies' "Signing key ›", `machineTokens` the quiet action on Machines, `slack` the Slack line on Approvals |
| `permissions` | `'members.manage'`: "Invite team members" and "Invite people". Left out, every linked row shows |
| `onSignOut` | The workspace menu's Sign out as a button (`links.signOut` otherwise) |
| `bellCount`, `onOpenNotifications` | The bell's unread count; a plain click calls `onOpenNotifications` (the `links.notifications` link opens otherwise) |
| `elevation` | `{ role, endsAt, onEnd }`: a just-in-time role (Enterprise, `rbac.jit`). An amber line counts down to `endsAt` on the console's clock; "End now" calls `onEnd` and asks nothing; at zero it is gone |
| `navLoading` | Skeleton rows until the workspace answers |
| `hiddenNav` | Nav row ids the role cannot use: hidden, not greyed out. Pages without a row take theirs too (`approval-settings`, `ci-runs`, `PAGES`). A deep link to one shows "You don’t have access to …", the permission it needs and who to ask (`accessContact`) |
| `grants`, `accessContact` | The person's permissions, for the controls on a page; who a person without access asks |
| `readOnly` | Why the workspace takes no changes now (Cloud's read-only line). Change controls stay visible but off, with this as their reason |
| `navBadges` | `{ [rowId]: { count, waiting? } }` for rows the host owns (Machine approvals) |
| `extraRoutes` | The host's own pages. A route's `breadcrumb` sets the top bar's trail after the workspace for a page under another: `[{ text: 'Members', to: 'members' }, { text: 'Join requests' }]` (each `to` relative to the console's mount). With `breadcrumbMode: 'full'` the trail stands alone, for a page outside the workspace: `[{ text: 'Settings', to: 'settings' }, { text: 'Profile' }]` reads "Settings / Profile" |
| `findingsTabs` | The host's own kinds of finding, each a tab of Findings after the machines' (`[{ path: 'repositories', label: 'Repositories' }]`); its page is the `extraRoutes` entry at `findings/<path>`, which shows the same tabs with `<FindingsTabs current="repositories" />`. Left out, Findings has no tabs |
| `machineName` | Local mode: this machine's name |
| `topBarActions` | Quiet actions at the right of the top bar, after the page's own |
| `topBarStart` | A quiet note after the breadcrumb ("Sample data"); the right side stays for actions |
| `banner` | A strip full width under the top bar, above the page (a billing banner, a preview note). The host draws it and gives it its role (`status`, or `alert`); it stays while the person moves between pages. Left out, nothing is drawn |
| `theme`, `onThemeChange` | `'light' \| 'dark' \| 'system'`; the local menu's Appearance sets it (on `<html data-theme>` when the host does not) |
| `brand` | White-label branding (below) |

Which nav rows show follows from `navFor(mode, { kind, capabilities, hidden })`:
`everywhere` rows in both modes, `cloud` rows in Cloud, `team` rows in a team workspace; a
row with a capability (Evidence, Audit export, the Activity log) shows only while it is
on, and the host's `hiddenNav` hides what the role or plan cannot use. Governance and
Audit open to show their pages (open from the start while one of them is the page); a
folder with no row left is not drawn. Every group stays open; the list scrolls when the
window is short. Cases, Usage, Machine approvals, Fleet health, Policy rollout and
Policy library have no row: they open by address and from other pages.

Keyboard: ⌘K (Ctrl+K) opens the palette, ⌘\ collapses the sidebar to its rail, ⌘O opens
the switcher (then ⌘1–9 jumps to a workspace; locally, this machine's menu), Escape closes a menu or the palette
and gives focus back to what opened it. Focus stays inside an open menu or the palette;
arrow keys, Home and End move between a menu's rows. The current page's row carries
`aria-current="page"`.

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
  on a host's own pages; the shell itself shows no logo.
- `docsUrl`, `supportUrl`, `statusUrl` and `legal` must be https.
- `colors` are `#rgb` or `#rrggbb` values for `accent`, `accentStrong`, `onAccent`,
  `sidebar`, `navSelected`, `navHover` and `focus`, written onto the shell's wrapper as
  the `@openmoat/ui` tokens in `BRAND_TOKENS`. A host can also set any token on a wrapper
  of its own in CSS.

A field that fails its check is dropped (`resolveBrand`), never passed through. The
screens' own text names the brand's `productName` ("This week Bastion…"), never
OpenMoat by hand; commands stay `openmoat …`, as the binary is named.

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

Cloud's pages add four of each: approval settings (`saveApprovalSettings(input, {
ifVersion, idempotencyKey })`) and machine approval (`setMachineApproval(required, {
ifVersion, idempotencyKey })`) are versioned; resolving a case (`resolveCase`) is
versioned too; approving or rejecting a waiting machine (`decideMachine`) and a case
note (`addCaseNote`) are creates with a key.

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
- Set `Approval.relay` (and `InboxCall.relay`) only for a call whose machine takes a
  relayed answer, and `Approval.own` for the signed-in person's own call; never list a
  deny as waiting.
- `machineProtection(id)`: a protection the machine did not report is `null`, never
  `'off'`.
- `overview()`: every part from what you hold. `setup` follows who the person is: the
  workspace's Owner gets `owner` (a machine connected, the built-in policy applied, the
  team invited), anyone else who enrols machines `member` (their own machine connected),
  and nobody else gets a setup (`null`). Count the policy as applied once that
  machine is enrolled and approved: `openmoat init` applies the built-in policy and
  enrolment runs after it (inferred until machines report it). The local data answers with this machine and no setup or team.
- Cloud's pages (`approvalSettings`, `machineApprovals`, `cases`, `case`, `evidence`,
  `audit`, `activity`, `activityEntry`, `ciRuns`, `library`, `rollout`) hold metadata
  only, as the rest: keyed hashes and rule ids, never a path or a call's text. The local
  data rejects them (`not-found`); the console never asks for them there.

## Checks

`pnpm --filter @openmoat/console check` runs the type check, the lint rules (screens do
not import each other; no `dangerouslySetInnerHTML`, `eval` or inline style outside the
charts), the tests (`test/`, Vitest with Testing Library and fast-check) and the build.
`pnpm -w check` runs it with every other package's.
