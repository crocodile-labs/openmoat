// '@openmoat/console/screens': every shared screen, for a host that composes its own
// routes (Cloud's setup flow shows ConnectPanel on a page of its own). Each must render
// inside <ConsoleApp>'s providers, or ConsoleDataContext and a QueryClientProvider.

export { default as OverviewPage } from './features/overview';
export { default as FindingsPage } from './features/findings';
export { default as AnalyticsPage } from './features/analytics';
export { default as MachinesPage, MachineDetailPage } from './features/machines';
export { default as AgentsPage } from './features/agents';
export { default as SessionsPage, SessionDetailPage } from './features/sessions';
export { default as LivePage } from './features/live';
export { default as ApprovalsPage } from './features/approvals';
export { default as PoliciesPage } from './features/policies';
export { default as McpPage } from './features/mcp';
export { default as SecretsPage } from './features/secrets';
export { ConnectPanel } from './features/connect';
