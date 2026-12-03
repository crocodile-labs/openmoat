// The screens' data hooks: one per ConsoleData read, each a TanStack Query, so every
// screen gets loading, error and refetch the same way. Mutations invalidate what they
// change.

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { createContext, useContext, useEffect, useRef, useState } from 'react';
import type { ConsoleData } from './ConsoleData';
import type {
  AgentView,
  ApprovalAnswer,
  Decision,
  DecisionFilter,
  FindingType,
  FindingView,
  Protection,
  Range,
  SessionView,
} from './types';

export const ConsoleDataContext = createContext<ConsoleData | null>(null);

export function useConsoleData(): ConsoleData {
  const data = useContext(ConsoleDataContext);
  if (!data) throw new Error('useConsoleData: render inside <ConsoleApp> or <ConsoleDataContext.Provider>.');
  return data;
}

/** Query keys, in one place so mutations can invalidate them. */
export const keys = {
  all: ['openmoat-console'] as const,
  shell: () => [...keys.all, 'shell'] as const,
  overview: (range: Range) => [...keys.all, 'overview', range] as const,
  findings: (view: FindingView, type: FindingType | 'all') => [...keys.all, 'findings', view, type] as const,
  findingsAll: () => [...keys.all, 'findings'] as const,
  analytics: (range: Range) => [...keys.all, 'analytics', range] as const,
  machines: (search: string, protection: Protection | 'all') => [...keys.all, 'machines', search, protection] as const,
  machine: (id: string) => [...keys.all, 'machine', id] as const,
  agents: (view: AgentView) => [...keys.all, 'agents', view] as const,
  sessions: (view: SessionView) => [...keys.all, 'sessions', view] as const,
  session: (id: string) => [...keys.all, 'session', id] as const,
  decisions: (filter: DecisionFilter, limit: number) => [...keys.all, 'decisions', filter, limit] as const,
  liveSummary: () => [...keys.all, 'live-summary'] as const,
  approvals: () => [...keys.all, 'approvals'] as const,
  policies: () => [...keys.all, 'policies'] as const,
  mcp: () => [...keys.all, 'mcp'] as const,
  secrets: () => [...keys.all, 'secrets'] as const,
  search: (q: string) => [...keys.all, 'search', q] as const,
  enrolment: () => [...keys.all, 'enrolment'] as const,
};

export function useShellInfo() {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.shell(), queryFn: ({ signal }) => data.shell({ signal }) });
}

export function useOverview(range: Range) {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.overview(range), queryFn: ({ signal }) => data.overview({ range }, { signal }) });
}

export function useFindings(view: FindingView, type: FindingType | 'all') {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.findings(view, type), queryFn: ({ signal }) => data.findings({ view, type }, { signal }) });
}

export function useMarkReviewed() {
  const data = useConsoleData();
  const client = useQueryClient();
  return useMutation({
    mutationFn: (ids: readonly string[]) => data.markReviewed(ids),
    onSuccess: () => client.invalidateQueries({ queryKey: keys.findingsAll() }),
  });
}

export function useAnalytics(range: Range) {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.analytics(range), queryFn: ({ signal }) => data.analytics({ range }, { signal }) });
}

export function useMachines(search: string, protection: Protection | 'all') {
  const data = useConsoleData();
  return useQuery({
    queryKey: keys.machines(search, protection),
    queryFn: ({ signal }) => data.machines({ search, protection }, { signal }),
    placeholderData: (previous) => previous,
  });
}

export function useMachine(id: string) {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.machine(id), queryFn: ({ signal }) => data.machine(id, { signal }) });
}

/** Revokes one machine's token, then reloads the machines. */
export function useRevokeMachine() {
  const data = useConsoleData();
  const client = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => data.revokeMachine(id),
    onSettled: () => client.invalidateQueries({ queryKey: [...keys.all] }),
  });
}

export function useAgents(view: AgentView) {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.agents(view), queryFn: ({ signal }) => data.agents({ view }, { signal }) });
}

export function useSessions(view: SessionView) {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.sessions(view), queryFn: ({ signal }) => data.sessions({ view }, { signal }) });
}

export function useSession(id: string) {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.session(id), queryFn: ({ signal }) => data.session(id, { signal }) });
}

export function useLiveSummary() {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.liveSummary(), queryFn: ({ signal }) => data.liveSummary({ signal }) });
}

/**
 * The newest decisions, then each new one as machines make it, newest first, at most
 * `limit`. While `paused`, new decisions are counted, not shown.
 */
export function useLiveDecisions(filter: DecisionFilter, limit: number, paused: boolean) {
  const data = useConsoleData();
  const page = useQuery({
    queryKey: keys.decisions(filter, limit),
    queryFn: ({ signal }) => data.decisions({ filter, cursor: null, limit }, { signal }),
  });
  const [fresh, setFresh] = useState<readonly Decision[]>([]);
  const [missed, setMissed] = useState(0);
  const filterKey = JSON.stringify(filter);
  // Reset while rendering when the inputs change (React's "adjusting state" pattern).
  const [seen, setSeen] = useState({ paused, filterKey });
  if (seen.paused !== paused || seen.filterKey !== filterKey) {
    setSeen({ paused, filterKey });
    if (!paused) setMissed(0);
    if (seen.filterKey !== filterKey) setFresh([]);
  }
  const pausedRef = useRef(paused);
  useEffect(() => {
    pausedRef.current = paused;
  }, [paused]);
  useEffect(() => {
    const parsed = JSON.parse(filterKey) as DecisionFilter;
    return data.subscribeDecisions(parsed, (d) => {
      if (pausedRef.current) {
        setMissed((n) => n + 1);
        return;
      }
      setFresh((list) => [d, ...list].slice(0, limit));
    });
  }, [data, filterKey, limit]);
  const items = page.data ? [...fresh, ...page.data.items.filter((d) => !fresh.some((f) => f.id === d.id))].slice(0, limit) : [];
  return { ...page, items, freshIds: new Set(fresh.map((d) => d.id)), missed };
}

export function useApprovals() {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.approvals(), queryFn: ({ signal }) => data.approvals({ signal }) });
}

/** Answers one held call: exactly the request id and digest given, nothing else. */
export function useAnswerApproval() {
  const data = useConsoleData();
  const client = useQueryClient();
  return useMutation({
    mutationFn: (answer: ApprovalAnswer) => data.answerApproval({ id: answer.id, digest: answer.digest, answer: answer.answer }),
    onSettled: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: keys.approvals() }),
        client.invalidateQueries({ queryKey: keys.shell() }),
      ]),
  });
}

export function usePolicies() {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.policies(), queryFn: ({ signal }) => data.policies({ signal }) });
}

export function useMcpServers() {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.mcp(), queryFn: ({ signal }) => data.mcpServers({ signal }) });
}

export function useSecrets() {
  const data = useConsoleData();
  return useQuery({ queryKey: keys.secrets(), queryFn: ({ signal }) => data.secrets({ signal }) });
}

export function useSearch(q: string) {
  const data = useConsoleData();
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
  return useQuery({
    queryKey: keys.enrolment(),
    queryFn: ({ signal }) => data.enrolment({ signal }),
    refetchInterval: (query) => (query.state.data?.connected ? false : 2000),
  });
}
