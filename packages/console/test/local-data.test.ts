// The local ConsoleData (createLocalData) and the token's reading (readToken): every
// request is a GET to the same origin with the token in the Authorization header, never
// in the address; errors map to the console's kinds; every change is refused; live
// activity polls only new decisions.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ConsoleDataError, createLocalData, filterParams, kindOfStatus, readToken } from '../src';
import type { TokenPage } from '../src';

const TOKEN = 'ab'.repeat(32);

interface Call {
  readonly url: string;
  readonly init: RequestInit | undefined;
}

function fakeFetch(answer: (url: string) => { status: number; body: unknown }) {
  const calls: Call[] = [];
  const impl = (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const url = String(input);
    calls.push({ url, init });
    const { status, body } = answer(url);
    return Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } }));
  };
  return { calls, fetch: impl as typeof fetch };
}

afterEach(() => {
  vi.useRealTimers();
});

describe('createLocalData', () => {
  it('sends GETs with the bearer token, no cookie and no referrer, and the token never in the address', async () => {
    const f = fakeFetch(() => ({ status: 200, body: { items: [] } }));
    const data = createLocalData({ token: TOKEN, fetch: f.fetch });
    await data.sessions({ range: '30d' });
    await data.machines({ search: 'my mac', protection: 'all' });
    await data.session('a'.repeat(64));
    expect(f.calls.map((c) => c.url)).toEqual([
      '/api/v1/sessions?range=30d',
      '/api/v1/machines?search=my+mac&protection=all',
      `/api/v1/sessions/${'a'.repeat(64)}`,
    ]);
    for (const call of f.calls) {
      expect(call.url).not.toContain(TOKEN);
      expect(call.init?.method).toBe('GET');
      expect(call.init?.credentials).toBe('omit');
      expect(call.init?.referrerPolicy).toBe('no-referrer');
      expect((call.init?.headers as Record<string, string>)['Authorization']).toBe(`Bearer ${TOKEN}`);
    }
  });

  it('pages decisions with the filter, cursor and limit', async () => {
    const f = fakeFetch(() => ({ status: 200, body: { items: [], next: null } }));
    const data = createLocalData({ token: TOKEN, fetch: f.fetch });
    await data.decisions({ filter: { verdicts: ['deny', 'review'], tools: 'shell' }, cursor: '41', limit: 25 });
    await data.decisions({ filter: { tools: 'all' }, cursor: null, limit: 50 });
    expect(f.calls.map((c) => c.url)).toEqual([
      '/api/v1/decisions?verdicts=deny%2Creview&tools=shell&cursor=41&limit=25',
      '/api/v1/decisions?limit=50',
    ]);
  });

  it('maps statuses and a lost server to the console error kinds', async () => {
    for (const [status, kind] of [
      [401, 'unauthorised'],
      [403, 'forbidden'],
      [404, 'not-found'],
      [500, 'server'],
    ] as const) {
      const f = fakeFetch(() => ({ status, body: { error: kind, message: `said ${status}` } }));
      const data = createLocalData({ token: TOKEN, fetch: f.fetch });
      const error = await data.inbox().catch((e: unknown) => e);
      expect(error).toBeInstanceOf(ConsoleDataError);
      expect((error as ConsoleDataError).kind).toBe(kind);
      expect((error as ConsoleDataError).message).toBe(`said ${status}`);
    }
    const down = createLocalData({ token: TOKEN, fetch: (() => Promise.reject(new TypeError('Failed to fetch'))) as typeof fetch });
    await expect(down.shell()).rejects.toMatchObject({ kind: 'offline' });
    expect(kindOfStatus(409)).toBe('conflict');
  });

  it('refuses every change: the local console is read-only', async () => {
    const f = fakeFetch(() => ({ status: 200, body: {} }));
    const data = createLocalData({ token: TOKEN, fetch: f.fetch });
    await expect(data.answerApproval({ id: 'a'.repeat(32), digest: 'b'.repeat(64), answer: 'approve' }, { idempotencyKey: 'k' })).rejects.toMatchObject({ kind: 'forbidden' });
    await expect(data.markReviewed([{ id: '1' }])).rejects.toMatchObject({ kind: 'forbidden' });
    await expect(data.revokeMachine('local')).rejects.toMatchObject({ kind: 'forbidden' });
    expect(f.calls).toHaveLength(0);
  });

  it('streams only decisions newer than the newest at subscription, and stops', async () => {
    vi.useFakeTimers();
    let polls = 0;
    const f = fakeFetch((url) => {
      if (url.includes('after=')) {
        polls += 1;
        return polls === 1
          ? { status: 200, body: { items: [{ id: '8' }, { id: '9' }], next: '9' } }
          : { status: 200, body: { items: [], next: '9' } };
      }
      return { status: 200, body: { items: [{ id: '7' }], next: '6' } };
    });
    const data = createLocalData({ token: TOKEN, fetch: f.fetch, pollEvery: 1000 });
    const seen: string[] = [];
    const stop = data.subscribeDecisions({ verdicts: ['deny'] }, (d) => seen.push(d.id));
    await vi.advanceTimersByTimeAsync(2500);
    expect(seen).toEqual(['8', '9']);
    expect(f.calls[0]?.url).toBe('/api/v1/decisions?limit=1');
    expect(f.calls[1]?.url).toBe('/api/v1/decisions?verdicts=deny&after=7');
    expect(f.calls[2]?.url).toBe('/api/v1/decisions?verdicts=deny&after=9');
    stop();
    const count = f.calls.length;
    await vi.advanceTimersByTimeAsync(5000);
    expect(f.calls.length).toBe(count);
  });

  it('writes only the filter fields it was given', () => {
    expect(filterParams({})).toEqual({});
    expect(filterParams({ verdicts: [], tools: 'all' })).toEqual({});
    expect(filterParams({ verdicts: ['allow'], tools: 'mcp' })).toEqual({ verdicts: 'allow', tools: 'mcp' });
  });
});

function page(hash: string, stored: string | null = null) {
  const store = new Map<string, string>();
  if (stored !== null) store.set('openmoat-serve-token', stored);
  const replaced: string[] = [];
  const p: TokenPage = {
    location: { hash, pathname: '/sessions', search: '?range=7d' },
    history: { replaceState: (_d, _u, url) => replaced.push(url ?? '') },
    sessionStorage: { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) },
  };
  return { p, store, replaced };
}

describe('readToken', () => {
  it('takes the token from the fragment, keeps it for the tab and clears the address', () => {
    const { p, store, replaced } = page(`#token=${TOKEN}`);
    expect(readToken(p)).toBe(TOKEN);
    expect(store.get('openmoat-serve-token')).toBe(TOKEN);
    expect(replaced).toEqual(['/sessions?range=7d']);
  });

  it('reads the kept token on a reload', () => {
    expect(readToken(page('', TOKEN).p)).toBe(TOKEN);
  });

  it('refuses a token of another shape and has none without one', () => {
    const odd = page('#token=<script>');
    expect(readToken(odd.p)).toBeNull();
    expect(odd.replaced).toHaveLength(1);
    expect(readToken(page('').p)).toBeNull();
    expect(readToken(page('', 'short').p)).toBeNull();
  });
});
