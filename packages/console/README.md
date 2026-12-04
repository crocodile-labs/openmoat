# @openmoat/console

OpenMoat's console: the sidebar and top bar, and the screens that show what your machines
decided (Overview, Findings, Analytics, Machines, Agents, Sessions, Live activity,
Approvals, Policies, MCP servers, Secrets) and the "connect your first machine" panel.
One code base, two modes (ADR-151):

- **local**: the console of `openmoat serve`, for one machine. Read-only, no team pages.
- **cloud**: OpenMoat Cloud, for an organisation's machines. The Cloud app adds its own
  pages (Members, Billing, …) inside the same shell.

Every screen reads through one interface, `ConsoleData` (`src/data/ConsoleData.ts`). The
local one (over `openmoat-api`) and the Cloud one live outside this package; this package
ships `createSampleData()`, an in-memory one with the organisation the design boards show.

The package is private and at 0.0.0 until `openmoat serve` uses it. `openmoat serve` does
not use it yet. Licence: MIT OR Apache-2.0.

## Try it

```bash
pnpm install
pnpm --filter @openmoat/console dev      # the playground on http://127.0.0.1:5173
```

The playground runs the whole console on sample data. Its bar at the bottom right
switches between Cloud and local mode, between a team, a personal workspace and an
organisation with no machines yet, and makes every request fail, so you can compare each
screen and each state with its board.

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
  <ConsoleApp data={createSampleData()} mode="local" user={{ name: 'Maya R.', initials: 'MR' }} />
</BrowserRouter>;
```

In Cloud mode, pass the workspace, the cache scope and the host's own pages (the next
section shows the whole embedding):

```tsx
<ConsoleApp
  data={cloudData}
  mode="cloud"
  cacheScope={['org', orgId]}
  workspace={{ id: orgId, name: 'Acme Labs', kind: 'team', role: 'Admin', plan: 'Teams', href: '/acme-labs' }}
  workspaces={workspaces}
  user={{ name: 'Maya R.', initials: 'MR' }}
  extraRoutes={[{ path: 'members', element: <MembersPage /> }]}
  extraNav={[{ section: 'settings', id: 'usage', label: 'Usage', path: 'usage', icon: 'M4 4h16v16H4z' }]}
  onAction={(action) => runHostAction(action)}
/>
```

- `workspaces` are the person's workspaces, each `{ id, name, kind, role, plan, href,
  markTone? }`. The switcher in the top bar shows each as a link to its `href`, with the
  person's role and the plan, its mark (a team's in `markTone`, blue by default; a
  Personal workspace's round and grey), and a second link that opens it in a new tab.
  Switching is navigation. `onSwitchWorkspace` is optional: it is told the workspace's
  id when the person follows its link in the same tab, before the navigation (to
  remember the last workspace on this device, say).
- `capabilities` turns on what the host's API supports: `answerApprovals`,
  `markFindings`, `exportData`, `policyDrafts`, `revokeMachines`, `slack`. Local mode
  starts with all of them off (`openmoat serve` is read-only); Cloud mode with all but
  Slack on.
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

## Edits and creates

- **Versions.** A resource that people can edit carries a `version`. Today that is a
  finding: `Finding.version`, which the console sends back as `ifVersion` when it marks
  the finding reviewed (`markReviewed([{ id, ifVersion }])`). If someone changed it first,
  the `ConsoleData` rejects with `new ConsoleDataError('conflict', message, { changedBy,
  changedAt, version, id })`, and nothing is saved. The screen then shows
  `ConflictNotice`: "Lena W. changed this 2 min ago. Your change was not saved.", with
  **Review** (reload and drop the change) and **Keep mine** (send it again against
  `version`, the version now). A host's own edit pages (the policy editor, member roles)
  can use the same `ConflictNotice` and `conflictOf(error)`.
- **Idempotency keys.** A create carries an `idempotencyKey`. Today that is an answer to a
  held call: `answerApproval(answer, { idempotencyKey })`, with one key per call and
  answer, reused by a retry or a second click. The service answers a repeat of a key
  with its first answer, and refuses the key with a different request.

The console's other changes need neither: revoking a machine's token
(`revokeMachine`, Cloud only) gives the same result however often it is sent, and the
policy draft actions (`policy-new-rule`, `policy-view-diff`, `policy-download`) and
e-mailing a machine's person are carried out by the host through `onAction`, so the
host's own editor sends their versions. The MCP screen only shows servers and their
commands; it changes nothing.

## Rules for a `ConsoleData`

- Return the shapes of `src/data/types.ts`. The console shows every string as text.
- Put a call's text in `CallText` only when the machine sent full text (ADR-152 §5);
  otherwise give the keyed hash, which the console shows as `cmd#5be1c0…`.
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
