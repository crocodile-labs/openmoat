// The screens' data hooks: one per ConsoleData read, each a TanStack Query, so every
// screen gets loading, error and refetch the same way. Mutations invalidate what they
// change.
//
// Every query key, mutation key and invalidation comes from `useConsoleKeys()`, which
// puts the host's cache scope first (Cloud: `['org', orgId]`). Two workspaces on one
// QueryClient therefore never share an entry, and invalidating one never touches the
// other. `test/cache-scope.test.tsx` reads the sources and fails on any call that
// bypasses the factory.

import { hashKey, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { createContext, useContext, useEffect, useMemo, useRef, useState } from 'react';
import type { ConsoleData, StreamStatus } from './ConsoleData';
import type {
  ActivityFilter,
  ApprovalAnswer,
  ApprovalSettingsInput,
  CaseFilter,
  MachineFilter,
  ResolveCaseInput,
  Decision,
  DecisionFilter,
  DecisionsPage,
  DraftRuleInput,
  FindingMark,
  FindingType,
  FindingView,
  McpDecisionInput,
  OverviewSetup,
  Range,
  SessionCallFilter,
  Verdict,
} from './types';

/** No decision missed yet, by verdict. */
const NONE_MISSED: Readonly<Record<Verdict, number>> = { allow: 0, defer: 0, review: 0, deny: 0 };

/** The Machines list with no filter: the local console's one machine reads this entry too. */
const ALL_MACHINES: MachineFilter = { search: '', protection: 'all' };

/** Every decision, whatever its verdict or tool. */
const NO_FILTER: DecisionFilter = {};

export const ConsoleDataContext = createContext<ConsoleData | null>(null);

export function useConsoleData(): ConsoleData {
  const data = useContext(ConsoleDataContext);
  if (!data) throw new Error('useConsoleData: render inside <ConsoleApp> or <ConsoleDataContext.Provider>.');
  return data;
}

/**
 * What every key starts with: `[]` for the local console, `['org', orgId]` in Cloud.
 * Its values must be JSON values (strings, numbers), as TanStack Query's keys are.
 */
export type CacheScope = readonly unknown[];

export const CacheScopeContext = createContext<CacheScope>([]);

/** The names of the console's mutations, for their `mutationKey`. */
export type ConsoleMutation =
  | 'mark-reviewed'
  | 'revoke-machine'
  | 'answer-approval'
  | 'add-draft-rule'
  | 'decide-mcp'
  | 'save-approval-settings'
  | 'set-machine-approval'
  | 'decide-machine'
  | 'add-case-note'
  | 'resolve-case';

/** The console's query and mutation keys under one cache scope. */
export function consoleKeys(scope: CacheScope = []) {
  const all = [...scope, 'openmoat-console'] as const;
  return {
    /** Every key of this scope starts with this: invalidate or remove it to drop the workspace's data. */
    all: () => all,
    shell: () => [...all, 'shell'] as const,
    overview: () => [...all, 'overview'] as const,
    inbox: () => [...all, 'inbox'] as const,
    findings: (view: FindingView, type: FindingType | 'all') => [...all, 'findings', view, type] as const,
    findingsAll: () => [...all, 'findings'] as const,
    analytics: (range: Range) => [...all, 'analytics', range] as const,
    usage: (range: Range) => [...all, 'usage', range] as const,
    /** Every optional filter at `all` when left out, so the unfiltered list is one entry. */
    machines: (q: MachineFilter) => [...all, 'machines', q.search, q.protection, q.status ?? 'all', q.kind ?? 'all', q.os ?? 'all'] as const,
    machine: (id: string) => [...all, 'machine', id] as const,
    fleet: () => [...all, 'fleet'] as const,
    inventory: () => [...all, 'inventory'] as const,
    sessions: (range: Range) => [...all, 'sessions', range] as const,
    session: (id: string) => [...all, 'session', id] as const,
    sessionCalls: (id: string, filter: SessionCallFilter) => [...all, 'session', id, 'calls', filter] as const,
    decisions: (filter: DecisionFilter, limit: number) => [...all, 'decisions', filter, limit] as const,
    liveSummary: () => [...all, 'live-summary'] as const,
    approvals: () => [...all, 'approvals'] as const,
    policies: () => [...all, 'policies'] as const,
    mcp: () => [...all, 'mcp'] as const,
    promptChecks: () => [...all, 'prompt-checks'] as const,
    secrets: () => [...all, 'secrets'] as const,
    search: (q: string) => [...all, 'search', q] as const,
    enrolment: () => [...all, 'enrolment'] as const,
    protection: (id: string) => [...all, 'protection', id] as const,
    approvalSettings: () => [...all, 'approval-settings'] as const,
    machineApprovals: () => [...all, 'machine-approvals'] as const,
    cases: (q: CaseFilter) => [...all, 'cases', q.status, q.owner ?? 'all', q.severity ?? 'all', q.rule ?? 'all'] as const,
    casesAll: () => [...all, 'cases'] as const,
    case: (id: string) => [...all, 'case', id] as const,
    evidence: () => [...all, 'evidence'] as const,
    audit: () => [...all, 'audit'] as const,
    activity: (q: ActivityFilter) => [...all, 'activity', q.search, q.person ?? 'all', q.action ?? 'all', q.day ?? 'all'] as const,
    activityEntry: (id: string) => [...all, 'activity-entry', id] as const,
    ciRuns: () => [...all, 'ci-runs'] as const,
    library: () => [...all, 'library'] as const,
    rollout: () => [...all, 'rollout'] as const,
    mutation: (name: ConsoleMutation) => [...all, 'mutation', name] as const,
  };
}

export type ConsoleKeys = ReturnType<typeof consoleKeys>;

/** The keys of the cache scope this console was mounted with. */
export function useConsoleKeys(): ConsoleKeys {
  const scope = useContext(CacheScopeContext);
  // Compared by value: a host may pass a new `['org', orgId]` array on every render.
  const hash = hashKey(scope);
  return useMemo(() => consoleKeys(JSON.parse(hash) as CacheScope), [hash]);
}

export function useShellInfo() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.shell(), queryFn: ({ signal }) => data.shell({ signal }) });
}

/**
 * How often the Overview asks again while a setup step is left, so a machine enrolled from
 * a terminal or another tab ticks its step without a reload. Done, it asks again only when
 * the window regains focus.
 */
export const OVERVIEW_SETUP_POLL_MS = 5_000;

export function useOverview() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({
    queryKey: keys.overview(),
    queryFn: ({ signal }) => data.overview({ signal }),
    refetchInterval: (query) => (setupLeft(query.state.data?.setup ?? null) ? OVERVIEW_SETUP_POLL_MS : false),
  });
}

/** Whether a step of `setup` is still to do. */
function setupLeft(setup: OverviewSetup | null): boolean {
  if (setup === null) return false;
  switch (setup.kind) {
    case 'member':
      return setup.connected === null;
    case 'owner':
      return setup.connected === null || !setup.policyApplied || !setup.invited;
  }
}

/** The newest decisions, at most `limit`, as they were when asked (no stream). */
export function useRecentDecisions(limit: number) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({
    queryKey: keys.decisions(NO_FILTER, limit),
    queryFn: ({ signal }) => data.decisions({ filter: NO_FILTER, cursor: null, limit }, { signal }),
  });
}

export function useInbox() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.inbox(), queryFn: ({ signal }) => data.inbox({ signal }) });
}

export function useFindings(view: FindingView, type: FindingType | 'all') {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.findings(view, type), queryFn: ({ signal }) => data.findings({ view, type }, { signal }) });
}

/** Marks findings as reviewed, each against the version the person saw. */
export function useMarkReviewed() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return useMutation({
    mutationKey: keys.mutation('mark-reviewed'),
    mutationFn: (marks: readonly FindingMark[]) => data.markReviewed(marks),
    onSuccess: () => client.invalidateQueries({ queryKey: keys.findingsAll() }),
  });
}

/** Reloads every finding list, after a conflict: "Review" shows what changed. */
export function useReloadFindings() {
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: keys.findingsAll() });
}

export function useAnalytics(range: Range) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.analytics(range), queryFn: ({ signal }) => data.analytics({ range }, { signal }) });
}

export function useUsage(range: Range) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.usage(range), queryFn: ({ signal }) => data.usage({ range }, { signal }) });
}

export function useFleet() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.fleet(), queryFn: ({ signal }) => data.fleet({ signal }) });
}

export function useInventory() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.inventory(), queryFn: ({ signal }) => data.inventory({ signal }) });
}

export function useMachines(q: MachineFilter) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({
    queryKey: keys.machines(q),
    queryFn: ({ signal }) => data.machines(q, { signal }),
    placeholderData: (previous) => previous,
  });
}

/**
 * The local console's one machine, for the sidebar's footer ("maya-mbp"). It reads
 * the same entry as the Machines page with no filter, and only when `enabled`.
 */
export function useThisMachine(enabled: boolean) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({
    queryKey: keys.machines(ALL_MACHINES),
    queryFn: ({ signal }) => data.machines(ALL_MACHINES, { signal }),
    enabled,
    select: (page) => page.items[0]?.name ?? null,
  });
}

/** The local console's one machine, whole (its name, its OS, whether it sends full text). */
export function useThisMachineFacts(enabled: boolean) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({
    queryKey: keys.machines(ALL_MACHINES),
    queryFn: ({ signal }) => data.machines(ALL_MACHINES, { signal }),
    enabled,
    select: (page) => page.items[0] ?? null,
  });
}

export function useMachine(id: string) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.machine(id), queryFn: ({ signal }) => data.machine(id, { signal }) });
}

/** Revokes one machine's token, then reloads this workspace's data. */
export function useRevokeMachine() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return useMutation({
    mutationKey: keys.mutation('revoke-machine'),
    mutationFn: (id: string) => data.revokeMachine(id),
    onSettled: () => client.invalidateQueries({ queryKey: keys.all() }),
  });
}

export function useSessions(range: Range) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.sessions(range), queryFn: ({ signal }) => data.sessions({ range }, { signal }), placeholderData: (previous) => previous });
}

export function useSession(id: string) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.session(id), queryFn: ({ signal }) => data.session(id, { signal }) });
}

/** How many of a session's calls one page asks for. */
export const SESSION_CALLS_PAGE = 50;

/**
 * One session's calls that `filter` picks, a page at a time, newest first, where the host
 * pages them (`ConsoleData.sessionCalls`); `null` where it does not, and the page lists
 * `SessionDetail.events` itself. While `on` is false nothing is asked.
 */
export function useSessionCalls(id: string, filter: SessionCallFilter, on = true) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const page = data.sessionCalls?.bind(data);
  const query = useInfiniteQuery({
    queryKey: keys.sessionCalls(id, filter),
    enabled: page !== undefined && on,
    initialPageParam: null as string | null,
    getNextPageParam: (last: DecisionsPage) => last.next,
    queryFn: ({ pageParam, signal }) => {
      if (page === undefined) return Promise.reject(new Error('sessionCalls is not offered by this host'));
      return page(id, { filter, cursor: pageParam, limit: SESSION_CALLS_PAGE }, { signal });
    },
  });
  return page === undefined ? null : query;
}

export function useLiveSummary() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.liveSummary(), queryFn: ({ signal }) => data.liveSummary({ signal }) });
}

/**
 * The newest decisions, then each new one as machines make it, newest first, at most
 * `limit`. While `paused`, new decisions are counted, not shown: `missed` in all,
 * `missedBy` per verdict ("38 new calls since, 1 held").
 */
export function useLiveDecisions(filter: DecisionFilter, limit: number, paused: boolean) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const page = useQuery({
    queryKey: keys.decisions(filter, limit),
    queryFn: ({ signal }) => data.decisions({ filter, cursor: null, limit }, { signal }),
  });
  const [fresh, setFresh] = useState<readonly Decision[]>([]);
  const [missedBy, setMissedBy] = useState<Readonly<Record<Verdict, number>>>(NONE_MISSED);
  // Whether the stream flows; only an implementation that reports it can say "reconnecting".
  const [stream, setStream] = useState<StreamStatus>('live');
  const filterKey = JSON.stringify(filter);
  // Reset while rendering when the inputs change (React's "adjusting state" pattern).
  const [seen, setSeen] = useState({ paused, filterKey });
  if (seen.paused !== paused || seen.filterKey !== filterKey) {
    setSeen({ paused, filterKey });
    if (!paused) setMissedBy(NONE_MISSED);
    if (seen.filterKey !== filterKey) {
      setFresh([]);
      // A new subscription starts out live until its stream says otherwise.
      setStream('live');
    }
  }
  const pausedRef = useRef(paused);
  useEffect(() => {
    pausedRef.current = paused;
  }, [paused]);
  useEffect(() => {
    const parsed = JSON.parse(filterKey) as DecisionFilter;
    return data.subscribeDecisions(
      parsed,
      (d) => {
        if (pausedRef.current) {
          setMissedBy((by) => ({ ...by, [d.verdict]: by[d.verdict] + 1 }));
          return;
        }
        setFresh((list) => [d, ...list].slice(0, limit));
      },
      setStream,
    );
  }, [data, filterKey, limit]);
  const items = page.data ? [...fresh, ...page.data.items.filter((d) => !fresh.some((f) => f.id === d.id))].slice(0, limit) : [];
  const missed = missedBy.allow + missedBy.defer + missedBy.review + missedBy.deny;
  return { ...page, items, freshIds: new Set(fresh.map((d) => d.id)), missed, missedBy, stream };
}

export function useApprovals() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.approvals(), queryFn: ({ signal }) => data.approvals({ signal }) });
}

export function newIdempotencyKey(): string {
  return globalThis.crypto.randomUUID();
}

/**
 * Answers one held call: exactly the request id and digest given, nothing else. The same
 * answer to the same call is sent with the same idempotency key, so a retry or a double
 * submit cannot count twice.
 */
export function useAnswerApproval() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  const sent = useRef(new Map<string, string>());
  return useMutation({
    mutationKey: keys.mutation('answer-approval'),
    mutationFn: (answer: ApprovalAnswer) => {
      const intent = `${answer.id}:${answer.digest}:${answer.answer}`;
      let idempotencyKey = sent.current.get(intent);
      if (idempotencyKey === undefined) {
        idempotencyKey = newIdempotencyKey();
        sent.current.set(intent, idempotencyKey);
      }
      return data.answerApproval({ id: answer.id, digest: answer.digest, answer: answer.answer }, { idempotencyKey });
    },
    onSettled: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: keys.approvals() }),
        client.invalidateQueries({ queryKey: keys.inbox() }),
        client.invalidateQueries({ queryKey: keys.shell() }),
      ]),
  });
}

/** The policies; `enabled: false` asks nothing (a page that needs them only for an edit the person cannot make). */
export function usePolicies(enabled = true) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.policies(), queryFn: ({ signal }) => data.policies({ signal }), enabled });
}

/** What adding a rule sends: the rule, the draft version the person saw, and the key of this one add. */
export interface AddDraftRule {
  readonly rule: DraftRuleInput;
  readonly ifVersion: number;
  readonly idempotencyKey: string;
}

/** Adds a rule to the team bundle's draft against the version the person saw. */
export function useAddDraftRule() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return useMutation({
    mutationKey: keys.mutation('add-draft-rule'),
    mutationFn: ({ rule, ifVersion, idempotencyKey }: AddDraftRule) => data.addDraftRule(rule, { ifVersion, idempotencyKey }),
    onSuccess: () => client.invalidateQueries({ queryKey: keys.policies() }),
  });
}

/** Reloads the policies, after a conflict: "Review" shows the draft as it is now. */
export function useReloadPolicies() {
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: keys.policies() });
}

export function useMcpServers() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.mcp(), queryFn: ({ signal }) => data.mcpServers({ signal }) });
}

/** What one team decision on a server sends. */
export interface DecideMcp {
  readonly decision: McpDecisionInput;
  readonly ifVersion: number;
  readonly idempotencyKey: string;
}

/** Records the team's decision on one MCP server (Cloud); machines still accept it themselves. */
export function useDecideMcp() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return useMutation({
    mutationKey: keys.mutation('decide-mcp'),
    mutationFn: ({ decision, ifVersion, idempotencyKey }: DecideMcp) => data.decideMcpServer(decision, { ifVersion, idempotencyKey }),
    onSettled: () => Promise.all([client.invalidateQueries({ queryKey: keys.mcp() }), client.invalidateQueries({ queryKey: keys.inbox() })]),
  });
}

/** Reloads the MCP servers, after a conflict. */
export function useReloadMcp() {
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: keys.mcp() });
}

export function usePromptChecks() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.promptChecks(), queryFn: ({ signal }) => data.promptChecks({ signal }) });
}

export function useSecrets() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.secrets(), queryFn: ({ signal }) => data.secrets({ signal }) });
}

export function useSearch(q: string) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({
    queryKey: keys.search(q),
    queryFn: ({ signal }) => data.search(q, { signal }),
    enabled: q.trim() !== '',
    placeholderData: (previous) => previous,
  });
}

/** The enrolment panel: asks again every two seconds until the machine is connected. */
export function useEnrolment() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({
    queryKey: keys.enrolment(),
    queryFn: ({ signal }) => data.enrolment({ signal }),
    refetchInterval: (query) => (query.state.data?.connected ? false : 2000),
  });
}

export function useMachineProtection(id: string) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.protection(id), queryFn: ({ signal }) => data.machineProtection(id, { signal }) });
}

// ---- Cloud's pages: each read only where its capability is on ----

export function useApprovalSettings() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.approvalSettings(), queryFn: ({ signal }) => data.approvalSettings({ signal }) });
}

/** Saves who may answer, against the version the person saw. */
export function useSaveApprovalSettings() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return useMutation({
    mutationKey: keys.mutation('save-approval-settings'),
    mutationFn: ({ input, ifVersion, idempotencyKey }: { readonly input: ApprovalSettingsInput; readonly ifVersion: number; readonly idempotencyKey: string }) =>
      data.saveApprovalSettings(input, { ifVersion, idempotencyKey }),
    onSettled: () => client.invalidateQueries({ queryKey: keys.approvalSettings() }),
  });
}

/** Reloads the settings, after a conflict: "Review" shows what changed. */
export function useReloadApprovalSettings() {
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: keys.approvalSettings() });
}

export function useMachineApprovals() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.machineApprovals(), queryFn: ({ signal }) => data.machineApprovals({ signal }) });
}

export function useSetMachineApproval() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return useMutation({
    mutationKey: keys.mutation('set-machine-approval'),
    mutationFn: ({ required, ifVersion, idempotencyKey }: { readonly required: boolean; readonly ifVersion: number; readonly idempotencyKey: string }) =>
      data.setMachineApproval(required, { ifVersion, idempotencyKey }),
    onSettled: () => client.invalidateQueries({ queryKey: keys.machineApprovals() }),
  });
}

/** Approves or rejects one waiting machine; the same decision is sent with the same key. */
export function useDecideMachine() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  const sent = useRef(new Map<string, string>());
  return useMutation({
    mutationKey: keys.mutation('decide-machine'),
    mutationFn: (input: { readonly id: string; readonly decision: 'approve' | 'reject' }) => {
      const intent = `${input.id}:${input.decision}`;
      const idempotencyKey = sent.current.get(intent) ?? newIdempotencyKey();
      sent.current.set(intent, idempotencyKey);
      return data.decideMachine(input, { idempotencyKey });
    },
    onSettled: () => Promise.all([client.invalidateQueries({ queryKey: keys.machineApprovals() }), client.invalidateQueries({ queryKey: keys.shell() })]),
  });
}

export function useCases(q: CaseFilter) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.cases(q), queryFn: ({ signal }) => data.cases(q, { signal }), placeholderData: (previous) => previous });
}

export function useCase(id: string) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.case(id), queryFn: ({ signal }) => data.case(id, { signal }) });
}

export function useAddCaseNote(id: string) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return useMutation({
    mutationKey: keys.mutation('add-case-note'),
    mutationFn: ({ text, idempotencyKey }: { readonly text: string; readonly idempotencyKey: string }) => data.addCaseNote({ id, text }, { idempotencyKey }),
    onSettled: () => client.invalidateQueries({ queryKey: keys.case(id) }),
  });
}

export function useResolveCase() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  const client = useQueryClient();
  return useMutation({
    mutationKey: keys.mutation('resolve-case'),
    mutationFn: ({ input, ifVersion, idempotencyKey }: { readonly input: ResolveCaseInput; readonly ifVersion: number; readonly idempotencyKey: string }) =>
      data.resolveCase(input, { ifVersion, idempotencyKey }),
    onSettled: (_r, _e, v) => Promise.all([client.invalidateQueries({ queryKey: keys.case(v.input.id) }), client.invalidateQueries({ queryKey: keys.casesAll() })]),
  });
}

/** Evidence; `refreshEvery` (ms) reads it again while a report is being made, until it shows. */
export function useEvidence(refreshEvery: number | false = false) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.evidence(), queryFn: ({ signal }) => data.evidence({ signal }), refetchInterval: refreshEvery });
}

export function useAudit() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.audit(), queryFn: ({ signal }) => data.audit({ signal }) });
}

export function useActivity(q: ActivityFilter) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.activity(q), queryFn: ({ signal }) => data.activity(q, { signal }), placeholderData: (previous) => previous });
}

export function useActivityEntry(id: string | null) {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.activityEntry(id ?? ''), queryFn: ({ signal }) => data.activityEntry(id ?? '', { signal }), enabled: id !== null });
}

export function useCiRuns() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.ciRuns(), queryFn: ({ signal }) => data.ciRuns({ signal }) });
}

export function useLibrary() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.library(), queryFn: ({ signal }) => data.library({ signal }) });
}

export function useRollout() {
  const data = useConsoleData();
  const keys = useConsoleKeys();
  return useQuery({ queryKey: keys.rollout(), queryFn: ({ signal }) => data.rollout({ signal }) });
}
