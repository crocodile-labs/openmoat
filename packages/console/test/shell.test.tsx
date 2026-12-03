import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { navFor } from '../src';
import { renderConsole, sample } from './helpers';

const TEAM_ONLY = ['Members', 'API keys', 'SSO', 'Billing', 'Organisation', 'Policy library', 'Audit export', 'Activity log'];

describe('the shell', () => {
  it('local mode: one machine, no team-only entries and no workspace switcher', async () => {
    renderConsole({ mode: 'local', data: sample({ scenario: 'personal' }) });
    const nav = screen.getByRole('navigation', { name: 'Console' });
    for (const label of TEAM_ONLY) expect(within(nav).queryByRole('link', { name: label })).toBeNull();
    expect(within(nav).queryByText('Identity & access')).toBeNull();
    expect(within(nav).queryByText('Settings')).toBeNull();
    expect(within(nav).getByRole('link', { name: 'Machines' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: /Workspace:/ })).toBeNull();
    expect(await screen.findByText('Everything your agents did on your machines today.')).toBeTruthy();
  });

  it('Cloud mode: the five sections, team entries and the workspace switcher', async () => {
    renderConsole();
    const nav = screen.getByRole('navigation', { name: 'Console' });
    for (const label of TEAM_ONLY) expect(within(nav).getByRole('link', { name: label })).toBeTruthy();
    expect(screen.getByRole('button', { name: /Workspace: Acme Labs/ })).toBeTruthy();
    expect(within(nav).getByRole('link', { name: 'Overview' }).getAttribute('aria-current')).toBe('page');
    expect(await within(nav).findByLabelText('2 waiting')).toBeTruthy();
  });

  it('Cloud mode mounts the host’s extra routes and nav entries inside the shell', async () => {
    renderConsole({
      route: '/members',
      extraRoutes: [{ path: 'members', element: <h1>Members page of the host</h1> }],
      extraNav: [{ section: 'settings', id: 'usage', label: 'Usage', path: 'usage', icon: 'M4 4h16v16H4z', after: 'billing' }],
    });
    expect(await screen.findByRole('heading', { name: 'Members page of the host' })).toBeTruthy();
    const nav = screen.getByRole('navigation', { name: 'Console' });
    const links = within(nav).getAllByRole('link').map((a) => a.textContent);
    expect(links.indexOf('Usage')).toBe(links.indexOf('Billing') + 1);
  });

  it('local mode ignores extra routes: a team page is not part of the local console', async () => {
    renderConsole({ mode: 'local', route: '/members', extraRoutes: [{ path: 'members', element: <h1>Members page of the host</h1> }] });
    expect(await screen.findByText('This page does not exist')).toBeTruthy();
    expect(screen.queryByText('Members page of the host')).toBeNull();
  });

  it('navFor keeps team-only entries out of local mode', () => {
    const local = navFor('local').flatMap((s) => s.entries.map((e) => e.label));
    for (const label of TEAM_ONLY) expect(local).not.toContain(label);
    expect(navFor('local').map((s) => s.id)).toEqual(['overview', 'observe', 'control']);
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
