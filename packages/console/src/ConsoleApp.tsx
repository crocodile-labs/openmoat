// The console: the shell and every shared screen, on one ConsoleData. A host renders it
// inside its own React Router (`<BrowserRouter>`, or a route like `/app/*` or Cloud's
// `/:workspace/*`); the console's paths are relative to where it is mounted. Cloud also
// passes `cacheScope` (README, "Embedding in a host app (Cloud)").
//
//   <BrowserRouter>
//     <ConsoleApp data={createSampleData()} mode="local" machineName="maya-mbp" />
//   </BrowserRouter>
//
// Every page that is not on every plan, workspace and mode sits behind `Guard`: in the
// local console a Cloud page is not offered (its row is hidden, a deep link says it is
// in Cloud only); a page whose capability is off does not exist; a page the role cannot
// use (`hiddenNav`) says who to ask. The host still checks every request.

import { QueryClient, QueryClientProvider, hashKey } from '@tanstack/react-query';
import { Suspense, lazy, useMemo, useState } from 'react';
import type { ErrorInfo, ReactNode } from 'react';
import { Link, Outlet, Route, Routes, useLocation, useParams, useResolvedPath } from 'react-router';
import { NoAccess, StateBlock, TopBarActions, useTrail } from './components/Parts';
import type { BreadcrumbMode, Crumb } from './components/Parts';
import { EmptyState, ErrorBoundary, SkeletonBlock } from './components/States';
import type { ConsoleData } from './data/ConsoleData';
import { errorKind } from './data/ConsoleData';
import { CacheScopeContext, ConsoleDataContext, useShellInfo, useThisMachineFacts } from './data/hooks';
import type { CacheScope } from './data/hooks';
import { ConsoleConfigContext, capabilitiesFor, hostHref, useConsoleConfig, usePath } from './lib/config';
import type { ShellLinks } from './shell/types';
import type { ConsoleAction, ConsoleCapabilities, ConsoleConfig, ConsoleMode, FindingsTab } from './lib/config';
import { BrandContext, defaultBrand, resolveBrand } from './brand';
import type { ConsoleBrand } from './brand';
import { LocalStopped, localMessages as local } from './features/local';
import { parts } from './messages';
import { ConsoleShell } from './shell/ConsoleShell';
import type { ConsoleShellProps } from './shell/ConsoleShell';
import { Icon } from './shell/icons';
import { shell } from './shell/messages';
import { INBOX_PATH, entryById } from './shell/nav';

const OverviewPage = lazy(() => import('./features/overview'));
const InboxPage = lazy(() => import('./features/inbox'));
const FindingsPage = lazy(() => import('./features/findings'));
const AnalyticsPage = lazy(() => import('./features/analytics'));
const UsagePage = lazy(() => import('./features/analytics').then((x) => ({ default: x.UsagePage })));
const CiRunsPage = lazy(() => import('./features/ci'));
const MachinesPage = lazy(() => import('./features/machines'));
const MachineDetailPage = lazy(() => import('./features/machines').then((x) => ({ default: x.MachineDetailPage })));
const ProtectionPage = lazy(() => import('./features/machines').then((x) => ({ default: x.ProtectionPage })));
const MachineApprovalsPage = lazy(() => import('./features/machines').then((x) => ({ default: x.MachineApprovalsPage })));
const FleetPage = lazy(() => import('./features/fleet'));
const AgentsPage = lazy(() => import('./features/agents'));
const SessionsPage = lazy(() => import('./features/sessions'));
const SessionDetailPage = lazy(() => import('./features/sessions').then((x) => ({ default: x.SessionDetailPage })));
const LivePage = lazy(() => import('./features/live'));
const ApprovalsPage = lazy(() => import('./features/approvals'));
const ApprovalSettingsPage = lazy(() => import('./features/approvals').then((x) => ({ default: x.ApprovalSettingsPage })));
const PoliciesPage = lazy(() => import('./features/policies'));
const NewRulePage = lazy(() => import('./features/policies').then((x) => ({ default: x.NewRulePage })));
const PolicyLibraryPage = lazy(() => import('./features/policies').then((x) => ({ default: x.PolicyLibraryPage })));
const RolloutPage = lazy(() => import('./features/policies').then((x) => ({ default: x.RolloutPage })));
const PromptChecksPage = lazy(() => import('./features/prompts'));
const McpPage = lazy(() => import('./features/mcp'));
const SecretsPage = lazy(() => import('./features/secrets'));
const CasesPage = lazy(() => import('./features/cases'));
const CaseDetailPage = lazy(() => import('./features/cases').then((x) => ({ default: x.CaseDetailPage })));
const EvidencePage = lazy(() => import('./features/evidence'));
const AuditExportPage = lazy(() => import('./features/audit'));
const ActivityLogPage = lazy(() => import('./features/activity'));
const ConnectPage = lazy(() => import('./features/connect'));

/** A page a host app adds to the console (Cloud: Members, Billing, …), shown inside the shell. */
export interface ExtraRoute {
  /** Relative to the console's mount point, as React Router writes it ("members", "billing/*"). */
  readonly path: string;
  readonly element: ReactNode;
  /**
   * The top bar's breadcrumb after the workspace, for a page under another (the join
   * requests: `[{ text: 'Members', to: 'members' }, { text: 'Join requests' }]`). Each `to` is
   * relative to the console's mount; the last crumb is the page. Left out, the nav row's
   * name. A page can also set it while it shows with `useTrail`.
   */
  readonly breadcrumb?: readonly Crumb[];
  /**
   * Where `breadcrumb` starts: after the workspace's name (`after-workspace`, the
   * default), or on its own (`full`) for a page outside the workspace, as the account
   * settings use it (`[{ text: 'Settings', to: 'settings' }, { text: 'Profile' }]`
   * reads "Settings / Profile").
   */
  readonly breadcrumbMode?: BreadcrumbMode;
}

/** An extra route's page with its breadcrumb in the top bar. */
function WithTrail({ trail, mode, children }: { readonly trail: readonly Crumb[]; readonly mode: BreadcrumbMode; readonly children: ReactNode }) {
  const to = usePath();
  useTrail(
    trail.map((c) => (c.to === undefined ? { text: c.text } : { text: c.text, to: to(c.to) })),
    mode,
  );
  return <>{children}</>;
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
  /**
   * The person's permissions in the workspace (`mcp.govern`, `policies.edit`,
   * `policies.publish`, `machines.manage`, `cases.manage`…). Left out, every control
   * shows. A page whose whole use needs one is hidden with `hiddenNav` instead.
   */
  readonly grants?: readonly string[];
  /** Who a person without access asks, as one phrase ("Maya R. (Owner) or Lena W. (Admin)"). */
  readonly accessContact?: string;
  /** Why the workspace takes no changes now (Cloud's read-only line); left out while it does. */
  readonly readOnly?: string;
  /**
   * Shows the host's sign-in over the page when a change the person sent was
   * refused as `unauthorised` (New rule's "Add to draft"); the form is kept meanwhile.
   */
  readonly onSessionExpired?: () => void;
  /**
   * Cloud mode only: the host's own kinds of finding, each a tab of Findings after the
   * machines' ("Repositories"), its page one of `extraRoutes` at `findings/<path>`.
   */
  readonly findingsTabs?: readonly FindingsTab[];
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

/** A Cloud page reached in the local console: it is not offered here. */
function NotInLocal() {
  const to = usePath();
  return (
    <div className="page">
      <div className="card flush">
        <StateBlock
          icon="lock"
          title={parts.notInLocal.title}
          body={parts.notInLocal.body}
          action={
            <Link className="btn2" to={to('')}>
              {shell.notFound.back}
            </Link>
          }
        />
      </div>
    </div>
  );
}

/**
 * Shows a page only where it applies (its nav row's or page's availability and
 * capability), and "no access" when the host hid it for the person's role.
 */
function Guard({ id, children }: { readonly id: string; readonly children: ReactNode }) {
  const { mode, capabilities, hidden, workspaceKind } = useConsoleConfig();
  const entry = entryById(id);
  if (entry === null) return <>{children}</>;
  const where = entry.availability ?? 'everywhere';
  if (mode === 'local' && where !== 'everywhere') return <NotInLocal />;
  if (mode === 'cloud' && where === 'team' && workspaceKind === 'personal') return <NotFound />;
  if (entry.capability !== undefined && !capabilities[entry.capability]) return <NotFound />;
  if (hidden.includes(id)) {
    return (
      <div className="page">
        <NoAccess page={entry.label.toLowerCase()} {...(entry.permission !== undefined ? { permission: entry.permission } : {})} />
      </div>
    );
  }
  return <>{children}</>;
}

/** The local console's quiet line in the top bar: what this page shows and where. */
function LocalMetaLine() {
  const facts = useThisMachineFacts(true);
  const fullText = facts.data?.fullText === true;
  return (
    <TopBarActions>
      <span className="quiet-action" role="status">
        <Icon name="lock" size={16} />
        {fullText ? local.fullTextLine : local.metaLine}
      </span>
    </TopBarActions>
  );
}

/**
 * The local console's API answers no more (the server stopped) or refuses this tab's
 * token: the whole page becomes "This console stopped".
 */
function useLocalStopped(mode: ConsoleMode): boolean {
  const info = useShellInfo();
  if (mode !== 'local' || !info.isError) return false;
  const kind = errorKind(info.error);
  return kind === 'offline' || kind === 'unauthorised';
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
  const stopped = useLocalStopped(config.mode);
  if (stopped) return <LocalStopped />;
  return (
    <ConsoleConfigContext.Provider value={config}>
      <ConsoleShell {...shellProps}>
        {config.mode === 'local' && <LocalMetaLine />}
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

export function ConsoleApp({ data, mode, brand, capabilities, extraRoutes = [], queryClient, cacheScope = NO_SCOPE, clock, onError, onAction, grants, accessContact, readOnly, onSessionExpired, findingsTabs, ...shellProps }: ConsoleAppProps) {
  const resolvedBrand = useMemo(() => resolveBrand(brand, defaultBrand), [brand]);
  const [ownClient] = useState(() => new QueryClient({ defaultOptions: { queries: { retry: 1, staleTime: 15_000, refetchOnWindowFocus: false } } }));
  const client = queryClient ?? ownClient;
  const scopeHash = hashKey(cacheScope);
  const scope = useMemo(() => JSON.parse(scopeHash) as CacheScope, [scopeHash]);
  const base = useMountBase();
  const hiddenKey = JSON.stringify(shellProps.hiddenNav ?? []);
  const grantsKey = grants === undefined ? null : JSON.stringify(grants);
  const upgrade = shellProps.links?.upgrade;
  const linksKey = JSON.stringify(shellProps.links ?? {});
  const tabsKey = JSON.stringify(findingsTabs ?? []);
  const viewer = shellProps.user?.email ?? shellProps.user?.name ?? null;
  const config = useMemo<ConsoleConfig>(
    () => ({
      mode,
      capabilities: capabilitiesFor(mode, capabilities),
      clock: clock ?? (() => Date.now()),
      onAction: onAction ?? (() => undefined),
      base,
      workspaceName: mode === 'cloud' ? (shellProps.workspace?.name ?? null) : null,
      workspaceKind: mode === 'cloud' ? (shellProps.workspace?.kind ?? 'team') : 'personal',
      permissions: grantsKey === null ? null : (JSON.parse(grantsKey) as string[]),
      hidden: JSON.parse(hiddenKey) as string[],
      accessContact: accessContact ?? null,
      readOnly: readOnly ?? null,
      upgradeHref: hostHref(upgrade),
      links: JSON.parse(linksKey) as ShellLinks,
      viewer,
      onSessionExpired: onSessionExpired ?? null,
      findingsTabs: mode === 'cloud' ? (JSON.parse(tabsKey) as FindingsTab[]) : [],
    }),
    [mode, capabilities, clock, onAction, base, shellProps.workspace?.name, shellProps.workspace?.kind, grantsKey, hiddenKey, accessContact, readOnly, upgrade, linksKey, viewer, onSessionExpired, tabsKey],
  );
  const extras = mode === 'cloud' ? extraRoutes : [];
  const g = (id: string, el: ReactNode) => <Guard id={id}>{el}</Guard>;
  return (
    <QueryClientProvider client={client}>
      <BrandContext.Provider value={resolvedBrand}>
        <CacheScopeContext.Provider value={scope}>
          <ConsoleDataContext.Provider value={data}>
            <Routes key={scopeHash}>
              <Route element={<Layout config={config} shellProps={shellProps} {...(onError ? { onError } : {})} />}>
                <Route index element={<OverviewPage />} />
                <Route path={INBOX_PATH} element={<InboxPage />} />
                <Route path="findings" element={<FindingsPage />} />
                <Route path="findings/:findingId" element={<FindingsPage />} />
                <Route path="cases" element={g('cases', <CasesPage />)} />
                <Route path="cases/:caseId" element={g('cases', <CaseDetailPage />)} />
                <Route path="analytics" element={<AnalyticsPage />} />
                <Route path="analytics/usage" element={g('usage', <UsagePage />)} />
                <Route path="ci" element={g('ci-runs', <CiRunsPage />)} />
                <Route path="machines" element={<MachinesPage />} />
                <Route path="machines/:machineId" element={<MachineDetailPage />} />
                <Route path="machines/:machineId/protection" element={<ProtectionPage />} />
                <Route path="machine-approvals" element={g('machine-approvals', <MachineApprovalsPage />)} />
                <Route path="fleet" element={<FleetPage />} />
                <Route path="agents" element={<AgentsPage />} />
                <Route path="sessions" element={<SessionsPage />} />
                <Route path="sessions/:sessionId" element={<SessionDetailPage />} />
                <Route path="live" element={<LivePage />} />
                <Route path="approvals" element={g('approvals', <ApprovalsPage />)} />
                <Route path="approvals/settings" element={g('approval-settings', <ApprovalSettingsPage />)} />
                <Route path="policies" element={<PoliciesPage />} />
                <Route path="policies/new" element={<NewRulePage />} />
                <Route path="policy-library" element={g('policy-library', <PolicyLibraryPage />)} />
                <Route path="policy-rollout" element={g('policy-rollout', <RolloutPage />)} />
                <Route path="prompt-checks" element={<PromptChecksPage />} />
                <Route path="mcp" element={<McpPage />} />
                <Route path="secrets" element={<SecretsPage />} />
                <Route path="evidence" element={g('evidence', <EvidencePage />)} />
                <Route path="audit" element={g('audit', <AuditExportPage />)} />
                <Route path="activity" element={g('activity', <ActivityLogPage />)} />
                <Route path="activity/:entryId" element={g('activity', <ActivityLogPage />)} />
                <Route path="connect" element={<ConnectPage />} />
                {extras.map((r) => (
                  <Route
                    key={r.path}
                    path={r.path}
                    element={
                      r.breadcrumb === undefined ? (
                        r.element
                      ) : (
                        <WithTrail trail={r.breadcrumb} mode={r.breadcrumbMode ?? 'after-workspace'}>
                          {r.element}
                        </WithTrail>
                      )
                    }
                  />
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
