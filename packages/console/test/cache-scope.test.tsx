// Two workspaces on one QueryClient never share a cache entry, and nothing in the
// console can file a query or a mutation outside the host's cache scope. Cloud passes
// `cacheScope={['org', orgId]}` and may keep one QueryClient for every organisation a
// person opens; a key without the organisation would show one organisation's data under
// another's name.
import { QueryClient } from '@tanstack/react-query';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { useState } from 'react';
import { MemoryRouter, Route, Routes, useNavigate } from 'react-router';
import { describe, expect, it, vi } from 'vitest';
import { ConsoleApp, consoleKeys } from '../src';
import type { ConsoleAppProps, SampleData } from '../src';
import { ACME, MAYA, sample } from './helpers';

function client(): QueryClient {
  return new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: Infinity } } });
}

function mount(data: SampleData, props: Partial<ConsoleAppProps> & { readonly route?: string; readonly queryClient: QueryClient }) {
  const { route = '/', ...rest } = props;
  return render(
    <MemoryRouter initialEntries={[route]}>
      <ConsoleApp data={data} mode="cloud" clock={data.now} workspace={ACME} user={{ name: 'Maya R.', initials: 'MR' }} {...rest} />
    </MemoryRouter>,
  );
}

const startsWith = (key: readonly unknown[], prefix: readonly unknown[]): boolean => prefix.every((p, i) => key[i] === p);

describe('cache scope', () => {
  it('two workspaces on one QueryClient share no entry, and each shows its own data', async () => {
    const qc = client();
    const team = sample();
    const personal = sample({ scenario: 'personal' });
    mount(team, { queryClient: qc, cacheScope: ['org', 'a'] });
    mount(personal, { queryClient: qc, cacheScope: ['org', 'b'], workspace: MAYA });
    const a = consoleKeys(['org', 'a']);
    const b = consoleKeys(['org', 'b']);
    await waitFor(() => {
      expect(qc.getQueryState(a.shell())?.status).toBe('success');
      expect(qc.getQueryState(b.shell())?.status).toBe('success');
      expect(qc.getQueryState(a.inbox())?.status).toBe('success');
      expect(qc.getQueryState(b.inbox())?.status).toBe('success');
    });

    const all = qc.getQueryCache().getAll();
    // Every entry is filed under one of the two organisations: none outside a scope.
    for (const q of all) expect(startsWith(q.queryKey, ['org', 'a']) || startsWith(q.queryKey, ['org', 'b'])).toBe(true);
    const hashesA = new Set(all.filter((q) => startsWith(q.queryKey, ['org', 'a'])).map((q) => q.queryHash));
    const hashesB = new Set(all.filter((q) => startsWith(q.queryKey, ['org', 'b'])).map((q) => q.queryHash));
    expect(hashesA.size).toBeGreaterThan(0);
    expect(hashesB.size).toBeGreaterThan(0);
    for (const h of hashesA) expect(hashesB.has(h)).toBe(false);
    // The same screens asked the same questions, each into its own entry, with its own answer.
    expect(qc.getQueryData<{ enrolCommand: string | null }>(a.shell())?.enrolCommand).toBe('openmoat cloud enrol acme-labs');
    expect(qc.getQueryData<{ enrolCommand: string | null }>(b.shell())?.enrolCommand).toBeNull();
    expect(qc.getQueryData<{ workspace: string }>(a.inbox())?.workspace).toBe('team');
    expect(qc.getQueryData<{ workspace: string }>(b.inbox())?.workspace).toBe('personal');
  });

  it('without a scope the two would share entries: the leak the scope prevents', async () => {
    const qc = client();
    const team = sample();
    const personal = sample({ scenario: 'personal' });
    mount(team, { queryClient: qc });
    mount(personal, { queryClient: qc, workspace: MAYA });
    await waitFor(() => expect(qc.getQueryState(consoleKeys().shell())?.status).toBe('success'));
    // One entry for both: whichever answered last is what both workspaces show.
    expect(qc.getQueryCache().findAll({ queryKey: consoleKeys().shell() })).toHaveLength(1);
    expect(qc.getQueryCache().findAll({ queryKey: consoleKeys().inbox() })).toHaveLength(1);
  });

  it('a mutation carries the scope in its key and invalidates only its own workspace; revoke and e-mail still work', async () => {
    const user = userEvent.setup();
    const qc = client();
    const team = sample();
    const other = sample();
    const revoke = vi.spyOn(team, 'revokeMachine');
    const onAction = vi.fn();
    const viewA = mount(team, { queryClient: qc, cacheScope: ['org', 'a'], route: '/machines/ravi-mbp', onAction });
    mount(other, { queryClient: qc, cacheScope: ['org', 'b'], route: '/machines/ravi-mbp' });
    const a = within(viewA.container);
    await waitFor(() => expect(qc.getQueryState(consoleKeys(['org', 'b']).machine('ravi-mbp'))?.status).toBe('success'));

    await user.click(await a.findByRole('button', { name: 'E-mail Ravi' }));
    expect(onAction).toHaveBeenCalledWith({ type: 'email-person', machine: 'ravi-mbp', person: 'Ravi S.' });

    await user.click(a.getByRole('button', { name: 'Revoke token' }));
    await user.click(within(a.getByRole('alertdialog', { name: 'Revoke token' })).getByRole('button', { name: 'Yes, revoke the token' }));
    await waitFor(() => expect(revoke).toHaveBeenCalledWith('ravi-mbp'));
    expect(await a.findByText("ravi-mbp's token is revoked. Its events are refused from now on.")).toBeTruthy();

    const mutations = qc.getMutationCache().getAll();
    expect(mutations.map((m) => m.options.mutationKey)).toEqual([consoleKeys(['org', 'a']).mutation('revoke-machine')]);
    // Workspace b was not touched: none of its entries was marked stale or fetched again.
    const bQueries = qc.getQueryCache().findAll({ queryKey: consoleKeys(['org', 'b']).all() });
    expect(bQueries.length).toBeGreaterThan(0);
    for (const q of bQueries) expect(q.state.isInvalidated).toBe(false);
    // Its machine is still valid in b, revoked in a.
    expect(qc.getQueryData<{ token: { valid: boolean } }>(consoleKeys(['org', 'b']).machine('ravi-mbp'))?.token.valid).toBe(true);
    await waitFor(() => expect(qc.getQueryData<{ token: { valid: boolean } }>(consoleKeys(['org', 'a']).machine('ravi-mbp'))?.token.valid).toBe(false));
  });

  it('a new scope remounts the screens; the same scope in a new array does not', async () => {
    const user = userEvent.setup();
    const qc = client();
    const data = sample();
    const page = await data.findings({ view: 'needs-review', type: 'all' });
    const first = page.items[0];
    if (!first) throw new Error('the sample has findings');
    const tree = (scope: readonly unknown[]) => (
      <MemoryRouter initialEntries={['/findings']}>
        <ConsoleApp data={data} mode="cloud" clock={data.now} queryClient={qc} cacheScope={scope} workspace={ACME} />
      </MemoryRouter>
    );
    const box = async (): Promise<HTMLInputElement> => (await screen.findAllByRole('checkbox', { name: `Select: ${first.title}` }))[0] as HTMLInputElement;
    const view = render(tree(['org', 'a']));
    await user.click(await box());
    expect((await box()).checked).toBe(true);

    view.rerender(tree(['org', 'a']));
    expect((await box()).checked).toBe(true);

    view.rerender(tree(['org', 'b']));
    await waitFor(() => expect((screen.getAllByRole('checkbox', { name: `Select: ${first.title}` })[0] as HTMLInputElement).checked).toBe(false));
  });

  it('a forwarded address keeps the screen; another screen or another scope starts it afresh', async () => {
    // A host page with state of its own, like Cloud's "Invite sent" after "Name your team",
    // whose workspace then moves from /~sam to /globex-labs.
    function Counter() {
      const [count, setCount] = useState(0);
      const go = useNavigate();
      return (
        <>
          <p>{`Count ${String(count)}`}</p>
          <button type="button" onClick={() => setCount((n) => n + 1)}>Add</button>
          <button type="button" onClick={() => void go('/globex-labs/members', { replace: true })}>Forward</button>
          <button type="button" onClick={() => void go('/globex-labs/billing')}>Other screen</button>
        </>
      );
    }
    const user = userEvent.setup();
    const qc = client();
    const data = sample();
    const routes = [
      { path: 'members', element: <Counter /> },
      { path: 'billing', element: <Counter /> },
    ];
    const tree = (scope: readonly unknown[]) => (
      <MemoryRouter initialEntries={['/~sam/members']}>
        <Routes>
          <Route
            path=":workspace/*"
            element={<ConsoleApp data={data} mode="cloud" clock={data.now} queryClient={qc} cacheScope={scope} workspace={ACME} extraRoutes={routes} />}
          />
        </Routes>
      </MemoryRouter>
    );
    const view = render(tree(['org', 'a']));
    await user.click(await screen.findByRole('button', { name: 'Add' }));
    expect(screen.getByText('Count 1')).toBeTruthy();

    // Same organisation, same screen, new address: the screen and its state stay.
    await user.click(screen.getByRole('button', { name: 'Forward' }));
    expect(await screen.findByText('Count 1')).toBeTruthy();

    // Another screen starts fresh.
    await user.click(screen.getByRole('button', { name: 'Other screen' }));
    expect(await screen.findByText('Count 0')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Add' }));
    expect(screen.getByText('Count 1')).toBeTruthy();

    // Another organisation at the same inner path starts fresh.
    view.rerender(tree(['org', 'b']));
    expect(await screen.findByText('Count 0')).toBeTruthy();
  });
});

// ---- the source scan ----

const SRC = join(import.meta.dirname, '..', 'src');

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return sources(path);
    return /\.(ts|tsx)$/.test(name) ? [path] : [];
  });
}

const stripComments = (code: string): string => code.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:'"`])\/\/.*$/gm, '$1');

/** The text between the parentheses of the call whose `(` is at `open`. */
function argumentsAt(code: string, open: number): string {
  let depth = 0;
  for (let i = open; i < code.length; i += 1) {
    if (code[i] === '(') depth += 1;
    else if (code[i] === ')') {
      depth -= 1;
      if (depth === 0) return code.slice(open + 1, i);
    }
  }
  return code.slice(open + 1);
}

const QUERY_HOOKS = ['useQuery', 'useQueries', 'useSuspenseQuery', 'useSuspenseQueries', 'useInfiniteQuery', 'useSuspenseInfiniteQuery', 'usePrefetchQuery', 'useIsFetching'];
const MUTATION_HOOKS = ['useMutation', 'useIsMutating', 'useMutationState'];
const CLIENT_BY_FILTER = ['invalidateQueries', 'refetchQueries', 'removeQueries', 'resetQueries', 'cancelQueries', 'fetchQuery', 'prefetchQuery', 'ensureQueryData', 'getQueriesData', 'setQueriesData', 'isFetching'];
const CLIENT_BY_KEY = ['getQueryData', 'setQueryData', 'getQueryState'];

/** Every place in `code` that files or finds a cache entry without the scoped key factory. */
function unscopedCalls(code: string): string[] {
  const text = stripComments(code);
  const problems: string[] = [];
  const names = [...QUERY_HOOKS, ...MUTATION_HOOKS].join('|');
  const methods = [...CLIENT_BY_FILTER, ...CLIENT_BY_KEY].join('|');
  for (const m of text.matchAll(new RegExp(`\\b(${names})\\s*(?:<[^()]*>)?\\(|\\.(${methods})\\s*(?:<[^()]*>)?\\(`, 'g'))) {
    const name = m[1] ?? m[2] ?? '';
    const args = argumentsAt(text, (m.index ?? 0) + m[0].length - 1);
    const ok = MUTATION_HOOKS.includes(name)
      ? /\bmutationKey:\s*keys\./.test(args)
      : CLIENT_BY_KEY.includes(name)
        ? /^\s*keys\./.test(args)
        : /\bqueryKey:\s*keys\./.test(args);
    if (!ok) problems.push(`${name}(${args.replace(/\s+/g, ' ').slice(0, 80)})`);
  }
  // `keys` is the scoped factory only: every file that uses it takes it from useConsoleKeys().
  if (/\bkeys\./.test(text) && !/const keys = useConsoleKeys\(\);/.test(text) && !/export function consoleKeys/.test(text)) {
    problems.push('uses keys. without `const keys = useConsoleKeys();`');
  }
  return problems;
}

describe('the source scan', () => {
  it('finds a query, a mutation or an invalidation that bypasses the key factory', () => {
    expect(unscopedCalls("const keys = useConsoleKeys();\nuseQuery({ queryKey: ['openmoat-console', 'shell'], queryFn })")).toHaveLength(1);
    expect(unscopedCalls('const keys = useConsoleKeys();\nuseMutation({ mutationFn: (id) => data.revokeMachine(id) })')).toHaveLength(1);
    expect(unscopedCalls("const keys = useConsoleKeys();\nclient.invalidateQueries({ queryKey: ['openmoat-console'] })")).toHaveLength(1);
    expect(unscopedCalls('const keys = useConsoleKeys();\nclient.invalidateQueries()')).toHaveLength(1);
    expect(unscopedCalls('const keys = useConsoleKeys();\nclient.setQueryData<X>(other.shell(), x)')).toHaveLength(1);
    expect(unscopedCalls('useQuery({ queryKey: keys.shell(), queryFn })')).toEqual(['uses keys. without `const keys = useConsoleKeys();`']);
    expect(unscopedCalls('const keys = useConsoleKeys();\nuseQuery({ queryKey: keys.shell(), queryFn: () => f() })')).toEqual([]);
    expect(unscopedCalls("const keys = useConsoleKeys();\nuseMutation({ mutationKey: keys.mutation('x'), mutationFn })")).toEqual([]);
  });

  it('no file in src/ files a query or mutation outside the cache scope', () => {
    const files = sources(SRC);
    const found = files.flatMap((f) => unscopedCalls(readFileSync(f, 'utf8')).map((p) => `${relative(SRC, f)}: ${p}`));
    expect(found).toEqual([]);
    // The scan is not empty: it saw the console's queries and mutations.
    const hooks = readFileSync(join(SRC, 'data', 'hooks.ts'), 'utf8');
    expect(hooks.match(/\buseQuery\(/g)?.length ?? 0).toBeGreaterThan(10);
    expect(hooks.match(/\buseMutation\(/g)?.length ?? 0).toBe(5);
  });

  it('the key prefix and the unscoped factory appear only in the factory itself', () => {
    for (const f of sources(SRC)) {
      if (f.endsWith(join('data', 'hooks.ts'))) continue;
      const code = stripComments(readFileSync(f, 'utf8'));
      expect(code.includes("'openmoat-console'"), relative(SRC, f)).toBe(false);
      expect(/\bconsoleKeys\(/.test(code), relative(SRC, f)).toBe(false);
    }
  });
});
