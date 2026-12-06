// '@openmoat/console/screens': every shared screen, for a host that composes its own
// routes (Cloud's setup flow shows ConnectPanel on a page of its own). Each must render
// inside <ConsoleApp>'s providers, or ConsoleDataContext and a QueryClientProvider.

export { default as InboxPage } from './features/inbox';
export { default as FindingsPage } from './features/findings';
export { default as AnalyticsPage, UsagePage } from './features/analytics';
export { default as CiRunsPage } from './features/ci';
export { default as MachinesPage, MachineApprovalsPage, MachineDetailPage, ProtectionPage } from './features/machines';
export { default as FleetPage } from './features/fleet';
export { default as AgentsPage } from './features/agents';
export { default as SessionsPage, SessionDetailPage } from './features/sessions';
export { default as LivePage } from './features/live';
export { default as ApprovalsPage, ApprovalSettingsPage } from './features/approvals';
export { default as PoliciesPage, NewRulePage, PolicyLibraryPage, RolloutPage } from './features/policies';
export { default as PromptChecksPage } from './features/prompts';
export { default as McpPage } from './features/mcp';
export { default as SecretsPage } from './features/secrets';
export { default as CasesPage, CaseDetailPage } from './features/cases';
export { default as EvidencePage } from './features/evidence';
export { default as AuditExportPage } from './features/audit';
export { default as ActivityLogPage } from './features/activity';
export { LocalStopped } from './features/local';
export { ConnectPanel, ConnectedPanel } from './features/connect';
export type { ConnectedProps } from './features/connect';
