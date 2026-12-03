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

In Cloud mode, pass the workspace and the host's own pages:

```tsx
<ConsoleApp
  data={cloudData}
  mode="cloud"
  workspace={{ id: 'acme', name: 'Acme Labs', plan: 'Teams', kind: 'team' }}
  workspaces={workspaces}
  onSwitchWorkspace={switchTo}
  user={{ name: 'Maya R.', initials: 'MR' }}
  extraRoutes={[{ path: 'members', element: <MembersPage /> }]}
  extraNav={[{ section: 'settings', id: 'usage', label: 'Usage', path: 'usage', icon: 'M4 4h16v16H4z' }]}
  onAction={(action) => runHostAction(action)}
/>
```

- `capabilities` turns on what the host's API supports: `answerApprovals`,
  `markFindings`, `exportData`, `policyDrafts`, `revokeMachines`, `slack`. Local mode
  starts with all of them off (`openmoat serve` is read-only); Cloud mode with all but
  Slack on.
- `onAction` carries out what the console offers but the host does (a CSV download, the
  policy editor, e-mailing a machine's person): `ConsoleAction` lists them.
- `@openmoat/console/screens` exports each screen and `ConnectPanel`, for a host that
  composes its own routes.

## Rules for a `ConsoleData`

- Return the shapes of `src/data/types.ts`. The console shows every string as text.
- Put a call's text in `CallText` only when the machine sent full text (ADR-152 §5);
  otherwise give the keyed hash, which the console shows as `cmd#5be1c0…`.
- `answerApproval` relays one answer for one held call, with exactly the request id and
  call digest it was given; return what the machine said. The machine decides.
- Reject with a `ConsoleDataError` (`offline`, `unauthorised`, `forbidden`, `not-found`,
  `server`), so each screen can say what happened and that machines keep enforcing.

## Checks

`pnpm --filter @openmoat/console check` runs the type check, the lint rules (screens do
not import each other; no `dangerouslySetInnerHTML`, `eval` or inline style outside the
charts), the tests (`test/`, Vitest with Testing Library and fast-check) and the build.
`pnpm -w check` runs it with every other package's.
