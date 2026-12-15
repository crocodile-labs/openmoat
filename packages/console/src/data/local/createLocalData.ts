// The local ConsoleData: the console of `openmoat serve` (ADR-157), over `openmoat-api`
// on this machine. Every request goes to the same origin the page came from, with the
// run's token in an `Authorization: Bearer` header (never in an address), no cookie and
// no referrer. The API is read-only: every change the console could ask for is refused
// with `forbidden`, and the local console keeps those capabilities off anyway.

import { ConsoleDataError } from '../ConsoleData';
import type { ConsoleData, ConsoleDataErrorKind, RequestOptions, StreamStatus, Unsubscribe } from '../ConsoleData';
import type { Decision, DecisionFilter, DecisionsPage, InventoryPage, MachineProtection, MachinesPage, Overview } from '../types';

export interface LocalDataOptions {
  /** The run's token, from the link `openmoat serve` opened (`readToken`). */
  readonly token: string;
  /** Where the API is; the page's own origin by default. */
  readonly base?: string;
  /** The `fetch` to use; the browser's by default. */
  readonly fetch?: typeof fetch;
  /** How often live activity asks for new decisions, in milliseconds. */
  readonly pollEvery?: number;
}

const READ_ONLY = 'The local console is read-only: run the matching openmoat command at your terminal.';

/** The error kind of an HTTP status. */
export function kindOfStatus(status: number): ConsoleDataErrorKind {
  if (status === 401) return 'unauthorised';
  if (status === 403) return 'forbidden';
  if (status === 404) return 'not-found';
  if (status === 409) return 'conflict';
  return 'server';
}

/** `filter` as the API's query parameters. */
export function filterParams(filter: DecisionFilter): Record<string, string> {
  const out: Record<string, string> = {};
  if (filter.verdicts && filter.verdicts.length > 0) out['verdicts'] = filter.verdicts.join(',');
  if (filter.tools && filter.tools !== 'all') out['tools'] = filter.tools;
  return out;
}

export function createLocalData(options: LocalDataOptions): ConsoleData {
  const base = options.base ?? '';
  const doFetch = options.fetch ?? ((input, init) => fetch(input, init));
  const pollEvery = options.pollEvery ?? 2000;

  async function get<T>(path: string, params: Record<string, string> = {}, opts?: RequestOptions): Promise<T> {
    const query = new URLSearchParams(params).toString();
    const url = `${base}/api/v1/${path}${query ? `?${query}` : ''}`;
    let response: Response;
    try {
      response = await doFetch(url, {
        method: 'GET',
        headers: { Authorization: `Bearer ${options.token}`, Accept: 'application/json' },
        credentials: 'omit',
        cache: 'no-store',
        referrerPolicy: 'no-referrer',
        ...(opts?.signal ? { signal: opts.signal } : {}),
      });
    } catch (error) {
      if (error instanceof DOMException && error.name === 'AbortError') throw error;
      throw new ConsoleDataError('offline', 'openmoat serve is not answering; is it still running?');
    }
    if (!response.ok) {
      let message: string | undefined;
      try {
        const body = (await response.json()) as { message?: unknown };
        if (typeof body.message === 'string') message = body.message;
      } catch {
        // A body that is not JSON says nothing more than the status.
      }
      throw new ConsoleDataError(kindOfStatus(response.status), message);
    }
    return (await response.json()) as T;
  }

  const refuse = (): Promise<never> => Promise.reject(new ConsoleDataError('forbidden', READ_ONLY));

  return {
    shell: (opts) => get('shell', {}, opts),
    // The API has no overview endpoint: this machine is the person's own, and there is
    // no setup or team on one machine.
    overview: async (opts) => overviewOf(await get<MachinesPage>('machines', { search: '', protection: 'all' }, opts)),
    inbox: (opts) => get('inbox', {}, opts),
    findings: (q, opts) => get('findings', { view: q.view, type: q.type }, opts),
    markReviewed: refuse,
    analytics: (q, opts) => get('analytics', { range: q.range }, opts),
    usage: (q, opts) => get('usage', { range: q.range }, opts),
    machines: (q, opts) => get('machines', { search: q.search, protection: q.protection }, opts),
    machine: (id, opts) => get(`machines/${encodeURIComponent(id)}`, {}, opts),
    revokeMachine: refuse,
    fleet: (opts) => get('fleet', {}, opts),
    inventory: (opts) => get('inventory', {}, opts),
    sessions: (q, opts) => get('sessions', { range: q.range }, opts),
    session: (id, opts) => get(`sessions/${encodeURIComponent(id)}`, {}, opts),
    decisions: (q, opts) =>
      get(
        'decisions',
        { ...filterParams(q.filter), ...(q.cursor === null ? {} : { cursor: q.cursor }), limit: String(q.limit) },
        opts,
      ),
    subscribeDecisions(filter: DecisionFilter, onDecision: (d: Decision) => void, onStatus?: (status: StreamStatus) => void): Unsubscribe {
      let stopped = false;
      // Told only on a change: a failed look means the stream is reconnecting, the next good one that it is live.
      let status: StreamStatus = 'live';
      const report = (next: StreamStatus): void => {
        if (stopped || next === status) return;
        status = next;
        onStatus?.(next);
      };
      let after: string | null = null;
      let timer: ReturnType<typeof setTimeout> | undefined;
      const controller = new AbortController();
      const tick = async () => {
        try {
          if (after === null) {
            // Start from the newest decision: only new ones are streamed.
            const newest = await get<DecisionsPage>('decisions', { limit: '1' }, { signal: controller.signal });
            after = newest.items[0]?.id ?? '0';
          } else {
            const page = await get<DecisionsPage>('decisions', { ...filterParams(filter), after }, { signal: controller.signal });
            for (const d of page.items) if (!stopped) onDecision(d);
            after = page.next ?? after;
          }
          report('live');
        } catch {
          // A missed look is retried on the next; the screen's own queries show errors.
          if (!controller.signal.aborted) report('reconnecting');
        }
        if (!stopped) timer = setTimeout(() => void tick(), pollEvery);
      };
      void tick();
      return () => {
        stopped = true;
        controller.abort();
        if (timer !== undefined) clearTimeout(timer);
      };
    },
    liveSummary: (opts) => get('live-summary', {}, opts),
    approvals: (opts) => get('approvals', {}, opts),
    answerApproval: refuse,
    policies: (opts) => get('policies', {}, opts),
    addDraftRule: refuse,
    mcpServers: (opts) => get('mcp-servers', {}, opts),
    decideMcpServer: refuse,
    promptChecks: (opts) => get('prompt-checks', {}, opts),
    secrets: (opts) => get('secrets', {}, opts),
    search: (query, opts) => get('search', { q: query.slice(0, 200) }, opts),
    enrolment: (opts) => get('enrolment', {}, opts),
    // The API has no protection endpoint: the agents' own sandboxes come from the
    // inventory it has; every other row reads "not recorded on this machine", and the
    // page names the command that shows it at the terminal (`openmoat status`).
    machineProtection: async (_id, opts) => protectionOf(await get<InventoryPage>('inventory', {}, opts), await get<MachinesPage>('machines', { search: '', protection: 'all' }, opts)),
    approvalSettings: cloudOnly,
    saveApprovalSettings: refuse,
    machineApprovals: cloudOnly,
    setMachineApproval: refuse,
    decideMachine: refuse,
    cases: cloudOnly,
    case: cloudOnly,
    addCaseNote: refuse,
    resolveCase: refuse,
    evidence: cloudOnly,
    audit: cloudOnly,
    activity: cloudOnly,
    activityEntry: cloudOnly,
    ciRuns: cloudOnly,
    library: cloudOnly,
    rollout: cloudOnly,
  };
}

/** The Overview of the local console: this machine, which enrolled nowhere it can tell. */
export function overviewOf(machines: MachinesPage): Overview {
  const self = machines.items[0];
  return {
    machine: self === undefined ? null : { name: self.name, os: self.os, connectedAt: null, online: self.status !== 'silent' },
    setup: null,
    team: null,
  };
}

const CLOUD_ONLY_PAGE = 'This page is in the Cloud console only; the local console shows this machine.';

/** A Cloud page's read: the local console never offers one, and the API has none. */
function cloudOnly(): Promise<never> {
  return Promise.reject(new ConsoleDataError('not-found', CLOUD_ONLY_PAGE));
}

/**
 * This machine's protection from what the local API has: which agents run in their own
 * OS sandbox (the inventory's tier). Everything else is `null`: not reported, never off.
 */
export function protectionOf(inventory: InventoryPage, machines: MachinesPage): MachineProtection {
  const os = machines.items[0]?.os.toLowerCase() ?? '';
  const present = inventory.items.filter((r) => r.protection !== 'none' || r.hook !== 'missing');
  return {
    sandbox: present.length === 0 ? null : { on: present.filter((r) => r.protection === 'hook-and-os-sandbox').map((r) => r.agent), off: present.filter((r) => r.protection !== 'hook-and-os-sandbox').map((r) => r.agent) },
    sandboxedStart: null,
    strict: null,
    managedHooks: null,
    proxy: null,
    decoys: null,
    gate: null,
    agentAccount: os === '' ? null : os.startsWith('windows') ? null : 'not-applicable',
  };
}
