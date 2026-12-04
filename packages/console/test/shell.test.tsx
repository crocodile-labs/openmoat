import { QueryClient } from '@tanstack/react-query';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes, useParams } from 'react-router';
import { describe, expect, it, vi } from 'vitest';
import { ConsoleApp, navFor } from '../src';
import type { Workspace } from '../src';
import { ACME, MAYA, NORTHWIND, renderConsole, sample } from './helpers';

const TEAM_ONLY = [
  'Cases',
  'Machine approvals',
  'Policy rollout',
  'Policy library',
  'Members',
  'Roles',
  'Groups',
  'Service accounts',
  'API keys',
  'Agent access',
  'SSO',
  'Access reviews',
  'Evidence',
  'Audit export',
  'Billing',
  'Organisation',
  'Activity log',
];

/** Opens every closed group of the sidebar. */
async function openAll(nav: HTMLElement, user: ReturnType<typeof userEvent.setup>): Promise<void> {
  for (const b of within(nav).queryAllByRole('button', { expanded: false })) await user.click(b);
}

describe('the shell', () => {
  it('local mode: one machine, no team-only entries and no workspace switcher', async () => {
    const user = userEvent.setup();
    renderConsole({ mode: 'local', data: sample({ scenario: 'personal' }) });
    const nav = screen.getByRole('navigation', { name: 'Console' });
    await openAll(nav, user);
    for (const label of TEAM_ONLY) expect(within(nav).queryByRole('link', { name: label })).toBeNull();
    expect(within(nav).queryByText('Identity & access')).toBeNull();
    expect(within(nav).queryByText('Settings')).toBeNull();
    expect(within(nav).getByRole('link', { name: 'Machines' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: /Workspace:/ })).toBeNull();
    expect(await screen.findByText(/on this machine need you$/)).toBeTruthy();
  });

  it('Cloud mode: the boards’ order, Inbox first, team entries and the workspace switcher', async () => {
    const user = userEvent.setup();
    renderConsole();
    const nav = screen.getByRole('navigation', { name: 'Console' });
    expect(within(nav).getByRole('link', { name: 'Inbox' }).getAttribute('aria-current')).toBe('page');
    await openAll(nav, user);
    for (const label of TEAM_ONLY) expect(within(nav).getByRole('link', { name: label })).toBeTruthy();
    expect(screen.getByRole('button', { name: /Workspace: Acme Labs/ })).toBeTruthy();
    expect(within(nav).getAllByRole('button', { expanded: true }).map((b) => b.textContent)).toEqual(['Home', 'Observe', 'Control', 'Identity & access', 'Settings']);
    const labels = within(nav)
      .getAllByRole('link')
      .map((a) => a.querySelector('.nav-label')?.textContent);
    expect(labels.slice(0, 18)).toEqual([
      'Inbox',
      'Findings',
      'Cases',
      'Analytics',
      'Usage',
      'Machines',
      'Machine approvals',
      'Fleet health',
      'Agents',
      'Sessions',
      'Live activity',
      'Approvals',
      'Policies',
      'Policy rollout',
      'Policy library',
      'Prompt checks',
      'MCP servers',
      'Secrets',
    ]);
    expect(await within(nav).findByLabelText('3 waiting')).toBeTruthy();
  });

  it('groups open and close; only the current page’s opens by itself, and a closed one sums its badges', async () => {
    const user = userEvent.setup();
    renderConsole();
    const nav = screen.getByRole('navigation', { name: 'Console' });
    const home = within(nav).getByRole('button', { name: /^Home/ });
    const control = within(nav).getByRole('button', { name: /^Control/ });
    expect(home.getAttribute('aria-expanded')).toBe('true');
    expect(control.getAttribute('aria-expanded')).toBe('false');
    expect(within(nav).queryByRole('link', { name: /^Approvals/ })).toBeNull();
    expect(await within(control).findByLabelText('3 waiting in this group')).toBeTruthy();
    await user.click(control);
    expect(control.getAttribute('aria-expanded')).toBe('true');
    expect(within(nav).getByRole('link', { name: /^Approvals/ })).toBeTruthy();
    await user.click(home);
    expect(within(nav).queryByRole('link', { name: /^Inbox/ })).toBeNull();
    // Going to a page in a closed group opens it.
    await user.click(within(nav).getByRole('link', { name: /^Approvals/ }));
    expect(control.getAttribute('aria-expanded')).toBe('true');
  });

  it('Cloud mode mounts the host’s extra routes and nav entries inside the shell', async () => {
    const user = userEvent.setup();
    renderConsole({
      route: '/members',
      extraRoutes: [{ path: 'members', element: <h1>Members page of the host</h1> }],
      extraNav: [{ section: 'settings', id: 'plan-usage', label: 'Plan usage', path: 'plan-usage', icon: 'M4 4h16v16H4z', after: 'billing' }],
    });
    expect(await screen.findByRole('heading', { name: 'Members page of the host' })).toBeTruthy();
    const nav = screen.getByRole('navigation', { name: 'Console' });
    expect(within(nav).getByRole('button', { name: /^Identity & access/ }).getAttribute('aria-expanded')).toBe('true');
    await openAll(nav, user);
    const links = within(nav).getAllByRole('link').map((a) => a.textContent);
    expect(links.indexOf('Plan usage')).toBe(links.indexOf('Billing') + 1);
  });

  it('local mode ignores extra routes: a team page is not part of the local console', async () => {
    renderConsole({ mode: 'local', route: '/members', extraRoutes: [{ path: 'members', element: <h1>Members page of the host</h1> }] });
    expect(await screen.findByText('This page does not exist')).toBeTruthy();
    expect(screen.queryByText('Members page of the host')).toBeNull();
  });

  it('navFor keeps team-only entries out of local mode', () => {
    const local = navFor('local').flatMap((s) => s.entries.map((e) => e.label));
    for (const label of TEAM_ONLY) expect(local).not.toContain(label);
    expect(navFor('local').map((s) => s.id)).toEqual(['home', 'observe', 'control']);
  });
});

describe('the workspace switcher', () => {
  /** Cloud's layout: the console mounted under `/:workspace/*`, one data and one scope per workspace. */
  function renderCloud(route: string, onSwitchWorkspace?: (id: string) => void) {
    const byPath: Record<string, Workspace> = { 'acme-labs': ACME, northwind: NORTHWIND, '~maya': MAYA };
    const data = { 'acme-labs': sample(), northwind: sample(), '~maya': sample({ scenario: 'personal' }) } as Record<string, ReturnType<typeof sample>>;
    function WorkspaceRoute() {
      const { workspace = '' } = useParams();
      const ws = byPath[workspace];
      const d = data[workspace];
      if (!ws || !d) return <p>No access to this workspace</p>;
      return (
        <ConsoleApp
          key={ws.id}
          data={d}
          mode="cloud"
          clock={d.now}
          queryClient={qc}
          cacheScope={['org', ws.id]}
          workspace={ws}
          workspaces={[ACME, NORTHWIND, MAYA]}
          {...(onSwitchWorkspace ? { onSwitchWorkspace } : {})}
        />
      );
    }
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    return render(
      <MemoryRouter initialEntries={[route]}>
        <Routes>
          <Route path="/:workspace/*" element={<WorkspaceRoute />} />
        </Routes>
      </MemoryRouter>,
    );
  }

  it('lists every workspace as a link to its address, with its role, plan and mark, and a new-tab link', async () => {
    const user = userEvent.setup();
    renderConsole({ workspaces: [ACME, NORTHWIND, MAYA] });
    const button = screen.getByRole('button', { name: 'Workspace: Acme Labs' });
    expect(button.getAttribute('aria-expanded')).toBe('false');
    await user.click(button);
    expect(button.getAttribute('aria-expanded')).toBe('true');
    const list = screen.getByRole('list', { name: 'Workspaces' });
    const links = within(list).getAllByRole('link');
    expect(links.map((a) => [a.getAttribute('href'), a.getAttribute('target')])).toEqual([
      ['/acme-labs', null],
      ['/acme-labs', '_blank'],
      ['/northwind', null],
      ['/northwind', '_blank'],
      ['/~maya', null],
      ['/~maya', '_blank'],
    ]);
    const acme = within(list).getByRole('link', { name: 'Acme Labs Admin · Teams' });
    expect(acme.getAttribute('href')).toBe('/acme-labs');
    expect(acme.getAttribute('aria-current')).toBe('page');
    const northwind = within(list).getByRole('link', { name: 'Northwind Member · Business' });
    expect(northwind.getAttribute('aria-current')).toBeNull();
    const newTab = within(list).getByRole('link', { name: 'Open Northwind in a new tab' });
    expect(newTab.getAttribute('href')).toBe('/northwind');
    expect(newTab.getAttribute('target')).toBe('_blank');
    expect(newTab.getAttribute('rel')).toBe('noopener');
    // Marks: a team in its tone (blue by default), the Personal workspace round and neutral.
    expect(northwind.querySelector('.ws-mark')?.className).toBe('ws-mark ok');
    expect(acme.querySelector('.ws-mark')?.className).toBe('ws-mark');
    const maya = within(list).getByRole('link', { name: 'Maya Owner · Personal' });
    expect(maya.getAttribute('href')).toBe('/~maya');
    expect(maya.querySelector('.ws-mark')?.className).toBe('ws-mark personal');
  });

  it('Escape closes it and gives focus back to the button', async () => {
    const user = userEvent.setup();
    renderConsole({ workspaces: [ACME, MAYA] });
    const button = screen.getByRole('button', { name: 'Workspace: Acme Labs' });
    await user.click(button);
    expect(screen.getByRole('list', { name: 'Workspaces' })).toBeTruthy();
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('list', { name: 'Workspaces' })).toBeNull();
    expect(document.activeElement).toBe(button);
  });

  it('mounted under /:workspace/*, its links stay under the workspace, and switching is navigation', async () => {
    const user = userEvent.setup();
    const onSwitch = vi.fn();
    renderCloud('/acme-labs/machines', onSwitch);
    const nav = screen.getByRole('navigation', { name: 'Console' });
    expect(within(nav).getByRole('link', { name: 'Machines' }).getAttribute('href')).toBe('/acme-labs/machines');
    expect(await screen.findByRole('heading', { level: 1, name: /^Machines/ })).toBeTruthy();
    expect(await screen.findByText('dev-linux-04')).toBeTruthy();
    // A machine's own link stays under the workspace too.
    expect(screen.getAllByRole('link').some((a) => a.getAttribute('href') === '/acme-labs/machines/dev-linux-04')).toBe(true);

    await user.click(screen.getByRole('button', { name: 'Workspace: Acme Labs' }));
    await user.click(screen.getByRole('link', { name: 'Maya Owner · Personal' }));
    expect(onSwitch).toHaveBeenCalledWith('maya');
    expect(await screen.findByRole('button', { name: 'Workspace: Maya' })).toBeTruthy();
    expect(screen.queryByRole('list', { name: 'Workspaces' })).toBeNull();
    const navNow = screen.getByRole('navigation', { name: 'Console' });
    expect(within(navNow).getByRole('link', { name: /^Inbox/ }).getAttribute('href')).toBe('/~maya/');
    expect(await screen.findByText('4 things for you · Personal workspace')).toBeTruthy();
  });
});

describe('the command palette', () => {
  it('opens with ⌘K, moves with the arrow keys, opens with Enter, closes with Escape', async () => {
    const user = userEvent.setup();
    renderConsole();
    const find = screen.getByRole('button', { name: /Find…/ });
    find.focus();
    await user.keyboard('{Control>}k{/Control}');
    const dialog = await screen.findByRole('dialog', { name: 'Find' });
    const input = within(dialog).getByRole('combobox');
    expect(document.activeElement).toBe(input);

    await user.type(input, 'lena');
    const machine = await within(dialog).findByRole('option', { name: /^lena-air/ });
    expect(machine.getAttribute('aria-selected')).toBe('true');
    await user.keyboard('{ArrowDown}');
    expect(machine.getAttribute('aria-selected')).toBe('false');
    await user.keyboard('{ArrowUp}');
    expect(machine.getAttribute('aria-selected')).toBe('true');
    expect(input.getAttribute('aria-activedescendant')).toBe(machine.id);

    await user.keyboard('{Enter}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(await screen.findByRole('heading', { name: 'lena-air' })).toBeTruthy();
  });

  it('Escape closes it and gives focus back', async () => {
    const user = userEvent.setup();
    renderConsole();
    const find = screen.getByRole('button', { name: /Find…/ });
    await user.click(find);
    expect(await screen.findByRole('dialog', { name: 'Find' })).toBeTruthy();
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(find);
  });

  it('the F key opens it, but not while typing in a field', async () => {
    const user = userEvent.setup();
    renderConsole({ route: '/machines' });
    const search = await screen.findByRole('searchbox', { name: 'Search machines or people' });
    await user.type(search, 'f');
    expect(screen.queryByRole('dialog')).toBeNull();
    search.blur();
    await user.keyboard('f');
    expect(await screen.findByRole('dialog', { name: 'Find' })).toBeTruthy();
  });

  it('⌘Enter copies an action’s command instead of opening it', async () => {
    const user = userEvent.setup();
    const write = vi.spyOn(navigator.clipboard, 'writeText');
    renderConsole();
    await user.keyboard('{Control>}k{/Control}');
    const dialog = await screen.findByRole('dialog', { name: 'Find' });
    expect(within(dialog).getByRole('option', { name: /Copy the enrol command/ }).getAttribute('aria-selected')).toBe('true');
    await user.keyboard('{Meta>}{Enter}{/Meta}');
    await waitFor(() => expect(write).toHaveBeenCalledWith('openmoat cloud enrol acme-labs'));
    expect(screen.getByRole('dialog', { name: 'Find' })).toBeTruthy();
  });
});
