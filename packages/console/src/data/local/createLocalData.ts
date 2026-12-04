// The local ConsoleData: the console of `openmoat serve` (ADR-157), over `openmoat-api`
// on this machine. Every request goes to the same origin the page came from, with the
// run's token in an `Authorization: Bearer` header (never in an address), no cookie and
// no referrer. The API is read-only: every change the console could ask for is refused
// with `forbidden`, and the local console keeps those capabilities off anyway.

import { ConsoleDataError } from '../ConsoleData';
import type { ConsoleData, ConsoleDataErrorKind, RequestOptions, Unsubscribe } from '../ConsoleData';
import type { Decision, DecisionFilter, DecisionsPage } from '../types';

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
    subscribeDecisions(filter: DecisionFilter, onDecision: (d: Decision) => void): Unsubscribe {
      let stopped = false;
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
        } catch {
          // A missed look is retried on the next; the screen's own queries show errors.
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
  };
}
