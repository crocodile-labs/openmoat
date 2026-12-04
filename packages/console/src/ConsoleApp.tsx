// The console: the shell and every shared screen, on one ConsoleData. A host renders it
// inside its own React Router (`<BrowserRouter>`, or a route like `/app/*` or Cloud's
// `/:workspace/*`); the console's paths are relative to where it is mounted. Cloud also
// passes `cacheScope` (README, "Embedding in a host app (Cloud)").
//
//   <BrowserRouter>
//     <ConsoleApp data={createSampleData()} mode="local" machineName="maya-mbp" />
//   </BrowserRouter>

import { QueryClient, QueryClientProvider, hashKey } from '@tanstack/react-query';
import { Suspense, lazy, useMemo, useState } from 'react';
import type { ErrorInfo, ReactNode } from 'react';
import { Link, Outlet, Route, Routes, useLocation, useParams, useResolvedPath } from 'react-router';
import { EmptyState, ErrorBoundary, SkeletonBlock } from './components/States';
import type { ConsoleData } from './data/ConsoleData';
import { CacheScopeContext, ConsoleDataContext } from './data/hooks';
import type { CacheScope } from './data/hooks';
import { ConsoleConfigContext, capabilitiesFor, usePath } from './lib/config';
import type { ConsoleAction, ConsoleCapabilities, ConsoleConfig, ConsoleMode } from './lib/config';
import { BrandContext, defaultBrand, resolveBrand } from './brand';
import type { ConsoleBrand } from './brand';
import { ConsoleShell } from './shell/ConsoleShell';
import type { ConsoleShellProps } from './shell/ConsoleShell';
import { shell } from './shell/messages';

const InboxPage = lazy(() => import('./features/inbox'));
const FindingsPage = lazy(() => import('./features/findings'));
const AnalyticsPage = lazy(() => import('./features/analytics'));
const UsagePage = lazy(() => import('./features/analytics').then((x) => ({ default: x.UsagePage })));
const MachinesPage = lazy(() => import('./features/machines'));
const MachineDetailPage = lazy(() => import('./features/machines').then((x) => ({ default: x.MachineDetailPage })));
const FleetPage = lazy(() => import('./features/fleet'));
const AgentsPage = lazy(() => import('./features/agents'));
const SessionsPage = lazy(() => import('./features/sessions'));
const SessionDetailPage = lazy(() => import('./features/sessions').then((x) => ({ default: x.SessionDetailPage })));
const LivePage = lazy(() => import('./features/live'));
const ApprovalsPage = lazy(() => import('./features/approvals'));
const PoliciesPage = lazy(() => import('./features/policies'));
const NewRulePage = lazy(() => import('./features/policies').then((x) => ({ default: x.NewRulePage })));
const PromptChecksPage = lazy(() => import('./features/prompts'));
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
  /**
   * White-label branding: the product's name, logo, links and colours. Each field is
   * checked (`resolveBrand`); left out, OpenMoat's own (`defaultBrand`).
   */
  readonly brand?: ConsoleBrand;
  readonly mode: ConsoleMode;
  /** What this console may do; the mode's defaults otherwise (local: read-only). */
  readonly capabilities?: Partial<ConsoleCapabilities>;
  /** Cloud mode only: the host app's own pages, mounted inside the shell. */
  readonly extraRoutes?: readonly ExtraRoute[];
  /** The host's query client; the console makes its own otherwise. */
  readonly queryClient?: QueryClient;
  /**
   * What every query and mutation key starts with, so the workspace's data is filed apart
   * from every other's on a shared query client. Cloud passes `['org', orgId]`; the local
   * console leaves it out (`[]`). A new scope also remounts the screens, so no screen
   * state (a selection, live decisions) carries over to another workspace.
   */
  readonly cacheScope?: CacheScope;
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

/**
 * Where the console is mounted, without a trailing slash ("" at the root, "/acme-labs"
 * under Cloud's `/:workspace/*`). Under a splat route React Router resolves "." to the
 * whole current path, splat included (`/acme-labs/machines`), so the mount point is the
 * current path less the splat's segments.
 */
function useMountBase(): string {
  const { pathname } = useLocation();
  const splat = useParams()['*'];
  const resolved = useResolvedPath('.').pathname;
  const trim = (p: string): string => p.replace(/\/+$/, '');
  if (splat === undefined) return trim(resolved);
  const segments = trim(pathname).split('/');
  const extra = trim(splat) === '' ? 0 : trim(splat).split('/').length;
  return segments.slice(0, segments.length - extra).join('/');
}

function Layout({ config, shellProps, onError }: { readonly config: ConsoleConfig; readonly shellProps: Omit<ConsoleShellProps, 'children'>; readonly onError?: ConsoleAppProps['onError'] }) {
  return (
    <ConsoleConfigContext.Provider value={config}>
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

const NO_SCOPE: CacheScope = [];

export function ConsoleApp({ data, mode, brand, capabilities, extraRoutes = [], queryClient, cacheScope = NO_SCOPE, clock, onError, onAction, ...shellProps }: ConsoleAppProps) {
  const resolvedBrand = useMemo(() => resolveBrand(brand, defaultBrand), [brand]);
  const [ownClient] = useState(() => new QueryClient({ defaultOptions: { queries: { retry: 1, staleTime: 15_000, refetchOnWindowFocus: false } } }));
  const client = queryClient ?? ownClient;
  const scopeHash = hashKey(cacheScope);
  const scope = useMemo(() => JSON.parse(scopeHash) as CacheScope, [scopeHash]);
  const base = useMountBase();
  const config = useMemo<ConsoleConfig>(
    () => ({
      mode,
      capabilities: capabilitiesFor(mode, capabilities),
      clock: clock ?? (() => Date.now()),
      onAction: onAction ?? (() => undefined),
      base,
      workspaceName: mode === 'cloud' ? (shellProps.workspace?.name ?? null) : null,
    }),
    [mode, capabilities, clock, onAction, base, shellProps.workspace?.name],
  );
  const extras = mode === 'cloud' ? extraRoutes : [];
  return (
    <QueryClientProvider client={client}>
      <BrandContext.Provider value={resolvedBrand}>
      <CacheScopeContext.Provider value={scope}>
        <ConsoleDataContext.Provider value={data}>
          <Routes key={scopeHash}>
            <Route element={<Layout config={config} shellProps={shellProps} {...(onError ? { onError } : {})} />}>
              <Route index element={<InboxPage />} />
              <Route path="findings" element={<FindingsPage />} />
              <Route path="analytics" element={<AnalyticsPage />} />
              <Route path="analytics/usage" element={<UsagePage />} />
              <Route path="machines" element={<MachinesPage />} />
              <Route path="machines/:machineId" element={<MachineDetailPage />} />
              <Route path="fleet" element={<FleetPage />} />
              <Route path="agents" element={<AgentsPage />} />
              <Route path="sessions" element={<SessionsPage />} />
              <Route path="sessions/:sessionId" element={<SessionDetailPage />} />
              <Route path="live" element={<LivePage />} />
              <Route path="approvals" element={<ApprovalsPage />} />
              <Route path="policies" element={<PoliciesPage />} />
              <Route path="policies/new" element={<NewRulePage />} />
              <Route path="prompt-checks" element={<PromptChecksPage />} />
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
      </CacheScopeContext.Provider>
      </BrandContext.Provider>
    </QueryClientProvider>
  );
}
