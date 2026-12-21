// The list pages' filters, end to end: each one in the
// address, sent to the data, and applied again by the page for an implementation that
// does not know it; and the states of
// a workspace before its first report.
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { filterActivity, filterCases, filterMachines, filterSessions } from '../src/data/filters';
import type { SessionFilter } from '../src/data/filters';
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

afterEach(() => {
  window.localStorage.clear();
});

describe('Machines: person, status and protection; a kind or an OS from a link', () => {
  it('reads the filters from the address and sends them to the data; a kind from a link shows so it can be taken off', async () => {
    const data = sample();
    const machines = vi.spyOn(data, 'machines');
    renderConsole({ route: '/machines?kind=ci', data });
    await screen.findByRole('table');
    await waitFor(() => expect(firstCells().length).toBeGreaterThan(0));
    expect(firstCells().every((name) => name.startsWith('ci-runner'))).toBe(true);
    expect(machines).toHaveBeenLastCalledWith(expect.objectContaining({ kind: 'ci' }), expect.anything());
    expect(screen.getByRole('button', { name: 'Kind: CI' }).classList.contains('on')).toBe(true);
    expect(screen.queryByRole('button', { name: /^OS/ })).toBeNull();
    expect(screen.queryByRole('combobox')).toBeNull();
  });

  it('the toolbar: search, then Person, Status and Protection, no off-policy line', async () => {
    renderConsole({ route: '/machines', data: sample() });
    await screen.findByRole('table');
    for (const name of ['Person', 'Status', 'Protection']) expect(screen.getByRole('button', { name }).classList.contains('filter-btn')).toBe(true);
    expect(screen.queryByText('Off the team policy?')).toBeNull();
  });

  it('a filter opens its choices under its name; choosing one filters and shades the button, choosing it again takes it off', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/machines', data: sample() });
    await screen.findByRole('table');
    const all = firstCells().length;
    await user.click(screen.getByRole('button', { name: 'Status' }));
    const menu = screen.getByRole('menu', { name: 'Filter by status' });
    expect(menu.classList.contains('filter-list')).toBe(true);
    expect(menu.querySelector('.menu-head')?.textContent).toBe('Status');
    await user.click(within(menu).getByRole('menuitemradio', { name: 'Silent' }));
    await waitFor(() => expect(firstCells().sort()).toEqual(['ci-runner-07', 'dev-linux-04']));
    const chosen = screen.getByRole('button', { name: 'Status: Silent' });
    expect(chosen.classList.contains('on')).toBe(true);
    await user.click(chosen);
    const again = screen.getByRole('menuitemradio', { name: 'Silent' });
    expect(again.getAttribute('aria-checked')).toBe('true');
    expect(again.querySelector('.menu-box.on')).toBeTruthy();
    await user.click(again);
    await waitFor(() => expect(firstCells()).toHaveLength(all));
  });

  it('the waiting strip: how many wait, the first one, and Approve sends exactly it; none waiting, no strip', async () => {
    const user = userEvent.setup();
    const data = sample();
    const first = (await data.machineApprovals()).waiting[0];
    if (!first) throw new Error('the sample has a waiting machine');
    const decide = vi.spyOn(data, 'decideMachine');
    const view = renderConsole({ route: '/machines', data });
    const strip = await screen.findByRole('region', { name: 'Machine approvals' });
    expect(strip.textContent).toContain(first.name);
    expect(strip.textContent).toMatch(/^\d+ waiting/);
    expect(screen.getByRole('link', { name: 'Protect a machine' }).querySelector('svg')).toBeNull();
    await user.click(within(strip).getByRole('button', { name: `Approve ${first.name}` }));
    await waitFor(() => expect(decide).toHaveBeenCalledWith({ id: first.id, decision: 'approve' }, expect.anything()));
    view.unmount();
    const none = sample();
    vi.spyOn(none, 'machineApprovals').mockResolvedValue({ ...(await none.machineApprovals()), waiting: [] });
    renderConsole({ route: '/machines', data: none });
    await screen.findByRole('table');
    expect(screen.queryByRole('region', { name: 'Machine approvals' })).toBeNull();
  });

  it('the waiting strip: a failed Reject says so, naming the machine', async () => {
    const user = userEvent.setup();
    const data = sample();
    const first = (await data.machineApprovals()).waiting[0];
    if (!first) throw new Error('the sample has a waiting machine');
    vi.spyOn(data, 'decideMachine').mockRejectedValue(new Error('offline'));
    renderConsole({ route: '/machines', data });
    const strip = await screen.findByRole('region', { name: 'Machine approvals' });
    await user.click(within(strip).getByRole('button', { name: `Reject ${first.name}` }));
    expect((await screen.findByRole('alert')).textContent).toBe(`${first.name} was not rejected. Try again.`);
  });

  it('filters by person on the page', async () => {
    const user = userEvent.setup();
    const data = sample();
    const items = (await data.machines({ search: '', protection: 'all' })).items;
    const person = items.find((x) => x.name === 'sam-thinkpad')?.person ?? '';
    const theirs = items.filter((x) => x.person === person).map((x) => x.name).sort();
    renderConsole({ route: '/machines', data });
    await screen.findByRole('table');
    await user.click(screen.getByRole('button', { name: 'Person' }));
    await user.click(screen.getByRole('menuitemradio', { name: person }));
    await waitFor(() => expect(firstCells().sort()).toEqual(theirs));
    expect(screen.getByRole('button', { name: `Person: ${person}` })).toBeTruthy();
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
    const none: SessionFilter = { view: 'all', chip: 'all', search: '', person: 'all', machine: 'all', agent: 'all', model: 'all', risk: 'all' };
    expect(filterSessions(sessions, none)).toHaveLength(sessions.length);
    expect(filterSessions(sessions, { ...none, model: 'none' }).every((s) => s.model === null)).toBe(true);
    expect(filterSessions(sessions, { ...none, view: 'ci' }).map((s) => s.machine)).toEqual(['ci-runner-02', 'ci-runner-05']);
    expect(filterSessions(sessions, { ...none, chip: 'stopped' }).every((s) => s.verdicts.review + s.verdicts.deny > 0)).toBe(true);
  });
});

describe('before the first report', () => {
  it('enrolled, not sending yet: what happens next on each machine, and the inbox row', async () => {
    const data = sample({ scenario: 'enrolled' });
    const view = renderConsole({ route: '/machines', data });
    expect(await screen.findByText('2 enrolled · none reporting yet')).toBeTruthy();
    expect(screen.getByRole('columnheader', { name: 'What happens next' })).toBeTruthy();
    expect(screen.getByText('Not sending yet')).toBeTruthy();
    view.unmount();
    renderConsole({ route: '/inbox', data });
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
    await waitFor(() => expect(crumbs.textContent).toBe('Members/Join requests'));
    expect(within(crumbs).getByRole('link', { name: 'Members' }).getAttribute('href')).toBe('/members');
  });
});
