// The console: the shell and every shared screen, on one ConsoleData. A host renders it
// inside its own React Router (`<BrowserRouter>`, or a route like `/app/*`); the console's
// paths are relative to where it is mounted.
//
//   <BrowserRouter>
//     <ConsoleApp data={createSampleData()} mode="local" user={{ name: 'Maya R.', initials: 'MR' }} />
//   </BrowserRouter>

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { Suspense, lazy, useMemo, useState } from 'react';
import type { ErrorInfo, ReactNode } from 'react';
import { Link, Outlet, Route, Routes, useResolvedPath } from 'react-router';
import { EmptyState, ErrorBoundary, SkeletonBlock } from './components/States';
import type { ConsoleData } from './data/ConsoleData';
import { ConsoleDataContext } from './data/hooks';
import { CLOUD_CAPABILITIES, ConsoleConfigContext, LOCAL_CAPABILITIES, usePath } from './lib/config';
import type { ConsoleAction, ConsoleCapabilities, ConsoleConfig, ConsoleMode } from './lib/config';
import { ConsoleShell } from './shell/ConsoleShell';
import type { ConsoleShellProps } from './shell/ConsoleShell';
import { shell } from './shell/messages';

const OverviewPage = lazy(() => import('./features/overview'));
const FindingsPage = lazy(() => import('./features/findings'));
const AnalyticsPage = lazy(() => import('./features/analytics'));
const MachinesPage = lazy(() => import('./features/machines'));
const MachineDetailPage = lazy(() => import('./features/machines').then((x) => ({ default: x.MachineDetailPage })));
const AgentsPage = lazy(() => import('./features/agents'));
const SessionsPage = lazy(() => import('./features/sessions'));
const SessionDetailPage = lazy(() => import('./features/sessions').then((x) => ({ default: x.SessionDetailPage })));
const LivePage = lazy(() => import('./features/live'));
const ApprovalsPage = lazy(() => import('./features/approvals'));
const PoliciesPage = lazy(() => import('./features/policies'));
const McpPage = lazy(() => import('./features/mcp'));
const SecretsPage = lazy(() => import('./features/secrets'));
const ConnectPage = lazy(() => import('./features/connect'));

/** A page a host app adds to the console (Cloud: Members, Billing, …), shown inside the shell. */
export interface ExtraRoute {
  /** Relative to the console's mount point, as React Router writes it ("members", "billing/*"). */
  readonly path: string;
  readonly element: ReactNode;
}

export interface ConsoleAppProps extends Omit<ConsoleShellProps, 'children'> {
  readonly data: ConsoleData;
  readonly mode: ConsoleMode;
  /** What this console may do; the mode's defaults otherwise (local: read-only). */
  readonly capabilities?: Partial<ConsoleCapabilities>;
  /** Cloud mode only: the host app's own pages, mounted inside the shell. */
  readonly extraRoutes?: readonly ExtraRoute[];
  /** The host's query client; the console makes its own otherwise. */
  readonly queryClient?: QueryClient;
  /** The clock relative times are read against. */
  readonly clock?: () => number;
  /** Called when a screen crashes, for the host's error reporting. */
  readonly onError?: (error: unknown, info: ErrorInfo) => void;
  /** Carries out the actions the host offers (exports, the policy editor); see `ConsoleAction`. */
  readonly onAction?: (action: ConsoleAction) => void;
}

function PageFallback() {
  return (
    <div className="page" aria-busy="true">
      <SkeletonBlock lines={2} />
      <SkeletonBlock lines={8} />
    </div>
  );
}

function NotFound() {
  const to = usePath();
  return (
    <div className="page">
      <EmptyState
        icon="alert"
        tone="info"
        title={shell.notFound.title}
        body={shell.notFound.body}
        action={
          <Link className="btn2" to={to('')}>
            {shell.notFound.back}
          </Link>
        }
      />
    </div>
  );
}

function Layout({ config, shellProps, onError }: { readonly config: Omit<ConsoleConfig, 'base'>; readonly shellProps: Omit<ConsoleShellProps, 'children'>; readonly onError?: ConsoleAppProps['onError'] }) {
  const resolved = useResolvedPath('.').pathname;
  const base = resolved === '/' ? '' : resolved.replace(/\/+$/, '');
  const value = useMemo(() => ({ ...config, base }), [config, base]);
  return (
    <ConsoleConfigContext.Provider value={value}>
      <ConsoleShell {...shellProps}>
        <ErrorBoundary {...(onError ? { onError } : {})}>
          <Suspense fallback={<PageFallback />}>
            <Outlet />
          </Suspense>
        </ErrorBoundary>
      </ConsoleShell>
    </ConsoleConfigContext.Provider>
  );
}

export function ConsoleApp({ data, mode, capabilities, extraRoutes = [], queryClient, clock, onError, onAction, ...shellProps }: ConsoleAppProps) {
  const [ownClient] = useState(() => new QueryClient({ defaultOptions: { queries: { retry: 1, staleTime: 15_000, refetchOnWindowFocus: false } } }));
  const client = queryClient ?? ownClient;
  const config = useMemo<Omit<ConsoleConfig, 'base'>>(
    () => ({
      mode,
      capabilities: { ...(mode === 'cloud' ? CLOUD_CAPABILITIES : LOCAL_CAPABILITIES), ...capabilities },
      clock: clock ?? (() => Date.now()),
      onAction: onAction ?? (() => undefined),
    }),
    [mode, capabilities, clock, onAction],
  );
  const extras = mode === 'cloud' ? extraRoutes : [];
  return (
    <QueryClientProvider client={client}>
      <ConsoleDataContext.Provider value={data}>
        <Routes>
          <Route element={<Layout config={config} shellProps={shellProps} {...(onError ? { onError } : {})} />}>
            <Route index element={<OverviewPage />} />
            <Route path="findings" element={<FindingsPage />} />
            <Route path="analytics" element={<AnalyticsPage />} />
            <Route path="machines" element={<MachinesPage />} />
            <Route path="machines/:machineId" element={<MachineDetailPage />} />
            <Route path="agents" element={<AgentsPage />} />
            <Route path="sessions" element={<SessionsPage />} />
            <Route path="sessions/:sessionId" element={<SessionDetailPage />} />
            <Route path="live" element={<LivePage />} />
            <Route path="approvals" element={<ApprovalsPage />} />
            <Route path="policies" element={<PoliciesPage />} />
            <Route path="mcp" element={<McpPage />} />
            <Route path="secrets" element={<SecretsPage />} />
            <Route path="connect" element={<ConnectPage />} />
            {extras.map((r) => (
              <Route key={r.path} path={r.path} element={r.element} />
            ))}
            <Route path="*" element={<NotFound />} />
          </Route>
        </Routes>
      </ConsoleDataContext.Provider>
    </QueryClientProvider>
  );
}
