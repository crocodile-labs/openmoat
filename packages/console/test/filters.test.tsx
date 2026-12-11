// The list pages' filters, end to end: each one in the
// address, sent to the data, and applied again by the page for an implementation that
// does not know it; the Sessions page's views, rules and saved filters; and the states of
// a workspace before its first report.
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useLocation } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { filterActivity, filterCases, filterMachines, filterSessions } from '../src/data/filters';
import type { SessionFilter } from '../src/data/filters';
import { MY_TEAM } from '../src/data/sample/fixtures';
import { renderConsole, sample } from './helpers';

/** The rows of the page's one table, by the text of their first cell. */
function firstCells(): string[] {
  const table = screen.getByRole('table');
  return within(table)
    .getAllByRole('row')
    .slice(1)
    .map((r) => {
      // A two-line cell's first line is the name ("ci-runner-02" over "Ubuntu 24.04 · CI · ½ seat").
      const cell = within(r).getAllByRole('cell')[0];
      return (cell?.querySelector('.cell-stack > :first-child') ?? cell)?.textContent ?? '';
    });
}

/** Shows the address's query, so a test can read what the filters wrote. */
function Address() {
  const { search } = useLocation();
  return <output data-testid="address">{search}</output>;
}

afterEach(() => {
  window.localStorage.clear();
});

describe('Machines: kind and OS', () => {
  it('reads the filters from the address and sends them to the data', async () => {
    const data = sample();
    const machines = vi.spyOn(data, 'machines');
    renderConsole({ route: '/machines?kind=ci', data });
    await screen.findByRole('table');
    await waitFor(() => expect(firstCells().length).toBeGreaterThan(0));
    expect(firstCells().every((name) => name.startsWith('ci-runner'))).toBe(true);
    expect(machines).toHaveBeenLastCalledWith(expect.objectContaining({ kind: 'ci' }), expect.anything());
    expect((screen.getByRole('combobox', { name: 'Kind' }) as HTMLSelectElement).value).toBe('ci');
  });

  it('writes a choice to the address, and filters by OS', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/machines', extraRoutes: [], data: sample() });
    await screen.findByRole('table');
    await user.selectOptions(await screen.findByRole('combobox', { name: 'OS' }), 'Windows 11');
    await waitFor(() => expect(firstCells()).toEqual(expect.arrayContaining(['sam-thinkpad'])));
    expect(firstCells().every((n) => n.startsWith('sam-'))).toBe(true);
  });

  it('filters on the page too when the data ignores a filter it does not know', async () => {
    const data = sample();
    const full = await data.machines({ search: '', protection: 'all' });
    vi.spyOn(data, 'machines').mockResolvedValue({ ...full, facets: undefined } as never);
    renderConsole({ route: '/machines?kind=ci', data });
    await screen.findByRole('table');
    await waitFor(() => expect(firstCells().length).toBe(3));
    expect(firstCells().sort()).toEqual(['ci-runner-02', 'ci-runner-05', 'ci-runner-07']);
  });
});

describe('Cases: owner, severity and rule', () => {
  it('filters by owner and severity, offering every owner of the workspace', async () => {
    renderConsole({ route: '/cases?status=all&owner=Ravi%20S.&severity=high' });
    await screen.findByRole('table');
    await waitFor(() => expect(firstCells()).toEqual(['CASE-43']));
    const owner = screen.getByRole('combobox', { name: 'Owner' });
    expect(within(owner).getAllByRole('option').map((o) => o.textContent)).toEqual(['Owner: anyone', 'Lena W.', 'Maya R.', 'Ravi S.', 'Sam O.']);
  });

  it('a rule filter from an old link still shows, so it can be cleared', async () => {
    renderConsole({ route: '/cases?rule=no-such-rule' });
    const rule = await screen.findByRole('combobox', { name: 'Rule' });
    expect((rule as HTMLSelectElement).value).toBe('no-such-rule');
    expect(await screen.findByText('No case matches. Clear the search or a filter.')).toBeTruthy();
  });
});

describe('Activity log: person, action and day', () => {
  it('filters by person and action', async () => {
    renderConsole({ route: '/activity?person=Maya%20R.&action=member.role.changed' });
    await screen.findByRole('table');
    expect(screen.getAllByRole('link', { name: /\./ }).map((a) => a.textContent)).toEqual(['member.role.changed']);
  });

  it('offers the entries without a person as “system” and “break-glass”', async () => {
    renderConsole({ route: '/activity?person=break-glass' });
    await screen.findByRole('table');
    expect(screen.getAllByRole('link', { name: /\./ }).map((a) => a.textContent)).toEqual(['breakglass.signin']);
    const person = screen.getByRole('combobox', { name: 'Person' });
    expect(within(person).getByRole('option', { name: 'break-glass' })).toBeTruthy();
  });
});

describe('Sessions: views, filters and saved filters', () => {
  it('Rule shows the sessions a rule held or denied in', async () => {
    renderConsole({ route: '/sessions?rule=destructive' });
    await screen.findByRole('table');
    await waitFor(() => expect(firstCells().length).toBe(2));
    expect(within(screen.getByRole('table')).getAllByRole('link').map((a) => a.textContent)).toEqual(['Claude Code', 'Codex']);
  });

  it('“My team” shows the viewer’s group only', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/sessions' });
    await screen.findByRole('table');
    await user.click(screen.getByRole('button', { name: 'My team' }));
    const people = within(screen.getByRole('table')).getAllByRole('row').slice(1).map((r) => within(r).getAllByRole('cell')[1]?.textContent ?? '');
    expect(people.length).toBeGreaterThan(0);
    expect(people.every((p) => MY_TEAM.some((name) => p.endsWith(name)))).toBe(true);
  });

  it('saves the current filters for this person in this browser, and says so', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/sessions?risk=high', extraRoutes: [], topBarStart: <Address /> });
    await screen.findByRole('table');
    expect(screen.getByText('Saved views are kept in this browser, for you only.')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Save current filters' }));
    const saved = await screen.findByRole('button', { name: 'Risk: High' });
    expect(saved.getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByRole('button', { name: 'Save current filters' }).hasAttribute('disabled')).toBe(true);
    // Another view, then the saved one again: its filters come back.
    await user.click(screen.getByRole('button', { name: 'All sessions' }));
    await waitFor(() => expect(screen.getByTestId('address').textContent).toBe(''));
    await user.click(screen.getByRole('button', { name: 'Risk: High' }));
    await waitFor(() => expect(screen.getByTestId('address').textContent).toBe('?risk=high'));
    const key = Object.keys(window.localStorage).find((k) => k.includes('saved-views'));
    expect(key).toContain('Maya R.');
  });
});

describe('the filters’ meaning', () => {
  it('match what each filter names, and `all` filters nothing', async () => {
    const data = sample();
    const machines = (await data.machines({ search: '', protection: 'all' })).items;
    expect(filterMachines(machines, { search: '', protection: 'all', kind: 'all', os: 'all', status: 'all' })).toHaveLength(machines.length);
    expect(filterMachines(machines, { search: '', protection: 'all', status: 'silent' }).map((m) => m.name).sort()).toEqual(['ci-runner-07', 'dev-linux-04']);
    const cases = (await data.cases({ status: 'all' })).items;
    expect(filterCases(cases, { status: 'open', rule: 'destructive' }).map((c) => c.id)).toEqual(['CASE-42']);
    const log = (await data.activity({ search: '' })).items;
    expect(filterActivity(log, { search: '', day: 'today' }, data.now()).length).toBe(log.length);
    expect(filterActivity(log, { search: 'sso' }, data.now()).map((e) => e.action)).toEqual(['sso.setting.changed']);
    const sessions = (await data.sessions({ range: '7d' })).items;
    const none: SessionFilter = { view: 'all', search: '', person: 'all', machine: 'all', agent: 'all', model: 'all', verdict: 'all', rule: 'all', risk: 'all' };
    expect(filterSessions(sessions, none, null)).toHaveLength(sessions.length);
    expect(filterSessions(sessions, { ...none, model: 'none' }, null).every((s) => s.model === null)).toBe(true);
    expect(filterSessions(sessions, { ...none, view: 'team' }, null)).toEqual([]);
  });
});

describe('before the first report', () => {
  it('no machine yet: the enrol commands, Get set up and Recent decisions', async () => {
    renderConsole({ data: sample({ scenario: 'empty' }) });
    expect(await screen.findByText('Nothing here yet: no machine has reported.')).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'No machines yet' })).toBeTruthy();
    const setup = screen.getByRole('region', { name: 'Get set up' });
    expect(within(setup).getByText('0 of 4 done')).toBeTruthy();
    expect(within(setup).getByText('Invite (optional)')).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Recent decisions' }).textContent).toContain('openmoat watch');
  });

  it('enrolled, not sending yet: what happens next on each machine, and the inbox row', async () => {
    const data = sample({ scenario: 'enrolled' });
    const view = renderConsole({ route: '/machines', data });
    expect(await screen.findByText('2 enrolled · none reporting yet')).toBeTruthy();
    expect(screen.getByRole('columnheader', { name: 'What happens next' })).toBeTruthy();
    expect(screen.getByText('Not sending yet')).toBeTruthy();
    view.unmount();
    renderConsole({ data });
    expect((await screen.findAllByText('maya-mbp enrolled · not sending yet')).length).toBeGreaterThan(0);
  });
});

describe('a host page’s breadcrumb', () => {
  it('names its parent page, linked, then the page', async () => {
    renderConsole({
      route: '/members/join-requests',
      extraRoutes: [{ path: 'members/join-requests', element: <h1>Join requests</h1>, breadcrumb: [{ text: 'Members', to: 'members' }, { text: 'Join requests' }] }],
    });
    const crumbs = await screen.findByRole('navigation', { name: 'Breadcrumb' });
    await waitFor(() => expect(crumbs.textContent).toBe('Acme Labs/Members/Join requests'));
    expect(within(crumbs).getByRole('link', { name: 'Members' }).getAttribute('href')).toBe('/members');
  });
});
