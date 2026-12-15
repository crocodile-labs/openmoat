import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ConsoleData, Overview } from '../src';
import { OVERVIEW_SETUP_POLL_MS, overviewOf } from '../src';
import { LINKS, renderConsole, sample } from './helpers';

/** The sample with its Overview replaced: the person and workspace a test needs. */
function withOverview(overview: Overview, data: ConsoleData = sample()): ConsoleData {
  return { ...data, overview: () => Promise.resolve(overview) };
}

const setupRegion = async () => screen.findByRole('region', { name: 'Setup' });
const stepNames = (region: HTMLElement) => within(region).getAllByRole('listitem').map((li) => li.querySelector('.overview-row-title')?.textContent);

afterEach(() => {
  window.localStorage.clear();
});

describe('the Overview is the workspace’s home', () => {
  it('is the first sidebar row and the page at the console’s root; the Inbox has its own path', async () => {
    renderConsole({ links: LINKS });
    expect(await screen.findByRole('heading', { level: 1, name: 'Overview' })).toBeTruthy();
    const nav = screen.getByRole('navigation', { name: 'Workspace' });
    const rows = within(nav).getAllByRole('link').filter((a) => a.classList.contains('nav-item'));
    expect(rows[0]?.textContent).toBe('Overview');
    expect(rows[0]?.getAttribute('aria-current')).toBe('page');
    expect(within(nav).getByRole('link', { name: /^Inbox/ }).getAttribute('href')).toBe('/inbox');
  });
});

describe('an Owner’s setup', () => {
  it('a new workspace: nothing done, Connect, View policy and Invite', async () => {
    renderConsole({ data: sample({ scenario: 'empty' }), links: LINKS });
    const setup = await setupRegion();
    expect(within(setup).getByText('0 of 3 done')).toBeTruthy();
    expect(stepNames(setup)).toEqual(['Connect a machine', 'Built-in policy', 'Invite your team']);
    expect(within(setup).getByRole('link', { name: 'Connect' }).getAttribute('href')).toBe('/connect');
    expect(within(setup).getByRole('link', { name: 'View policy' }).getAttribute('href')).toBe('/policies');
    expect(within(setup).getByRole('link', { name: 'Invite' }).getAttribute('href')).toBe(LINKS.invite);
    // No machine of their own yet: no "Your machine", no line about its activity.
    expect(screen.queryByRole('region', { name: 'Your machine' })).toBeNull();
    expect(screen.queryByText(/No agent activity has been recorded yet/)).toBeNull();
  });

  it('after the machine enrolled: connected, and the built-in policy init applied with it', async () => {
    renderConsole({ data: sample({ scenario: 'enrolled' }), links: LINKS });
    const setup = await setupRegion();
    expect(within(setup).getByText('2 of 3 done')).toBeTruthy();
    expect(within(setup).getByText('maya-mbp is connected.')).toBeTruthy();
    expect(within(setup).getByText('Done')).toBeTruthy();
    const machine = screen.getByRole('region', { name: 'Your machine' });
    expect(within(machine).getByText('maya-mbp')).toBeTruthy();
    expect(within(machine).getByText('Online')).toBeTruthy();
    expect(within(machine).getByRole('link', { name: 'Add machine' }).getAttribute('href')).toBe('/connect');
    expect(await screen.findByText('No agent activity has been recorded yet. Activity from maya-mbp is reported here as it happens.')).toBeTruthy();
  });

  it('a machine that connected under a minute ago reads “Connected just now”', async () => {
    const data = sample({ scenario: 'empty' });
    renderConsole({
      data: withOverview({ machine: { name: 'maya-macbook', os: 'macOS', connectedAt: data.now(), online: true }, setup: { kind: 'owner', connected: 'maya-macbook', pending: null, policyApplied: true, invited: false }, team: { members: 1, invitations: 0 } }, data),
      links: LINKS,
    });
    const setup = await setupRegion();
    expect(within(setup).getByText('2 of 3 done')).toBeTruthy();
    expect(screen.getByText('macOS · Connected just now')).toBeTruthy();
  });

  it('every step done: “Setup is complete.”, the activity, the machine and the members; Dismiss keeps it away', async () => {
    const user = userEvent.setup();
    const view = renderConsole({ links: LINKS });
    expect(await screen.findByText('Setup is complete.')).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Setup' })).toBeNull();
    const activity = await screen.findByRole('region', { name: 'Recent activity' });
    expect(within(activity).getByRole('link', { name: 'Open Inbox' }).getAttribute('href')).toBe('/inbox');
    expect(within(activity).getAllByRole('listitem').length).toBeGreaterThan(0);
    const team = screen.getByRole('region', { name: 'Members' });
    expect(within(team).getByText('12 members')).toBeTruthy();
    expect(within(team).getByText('3 invitations pending')).toBeTruthy();
    expect(within(team).getByRole('link', { name: 'View members' }).getAttribute('href')).toBe('/members');
    await user.click(screen.getByRole('button', { name: 'Dismiss' }));
    expect(screen.queryByText('Setup is complete.')).toBeNull();
    view.unmount();
    renderConsole({ links: LINKS });
    expect(await screen.findByRole('region', { name: 'Recent activity' })).toBeTruthy();
    expect(screen.queryByText('Setup is complete.')).toBeNull();
  });

  it('no activity yet once set up: “No activity recorded yet.”', async () => {
    const data = sample({ scenario: 'empty' });
    renderConsole({
      data: withOverview({ machine: { name: 'maya-macbook', os: 'macOS', connectedAt: data.now(), online: true }, setup: { kind: 'owner', connected: 'maya-macbook', pending: null, policyApplied: true, invited: true }, team: { members: 1, invitations: 3 } }, data),
      links: LINKS,
    });
    expect(await screen.findByText('Setup is complete.')).toBeTruthy();
    expect(await screen.findByText('No activity recorded yet.')).toBeTruthy();
    expect(screen.getByText('1 member')).toBeTruthy();
  });
});

describe('someone who joined', () => {
  it('connects their own machine only, with the workspace’s policy named', async () => {
    renderConsole({ data: withOverview({ machine: null, setup: { kind: 'member', connected: null, pending: null }, team: { members: 13, invitations: 0 } }), links: LINKS });
    const setup = await setupRegion();
    expect(within(setup).getByText('0 of 1 done')).toBeTruthy();
    expect(stepNames(setup)).toEqual(['Connect a machine']);
    expect(within(setup).getByText((_, el) => el?.classList.contains('overview-row-sub') === true && el.textContent === 'Run openmoat init on your laptop. Acme Labs’s policy applies to your agents from then on.')).toBeTruthy();
    expect(within(setup).getByRole('link', { name: 'Connect' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Members' })).toBeNull();
  });

  it('once their machine connects, setup is complete', async () => {
    const data = sample({ scenario: 'empty' });
    renderConsole({ data: withOverview({ machine: { name: 'omar-mbp', os: 'macOS', connectedAt: data.now(), online: true }, setup: { kind: 'member', connected: 'omar-mbp', pending: null }, team: null }, data) });
    expect(await screen.findByText('Setup is complete.')).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Members' })).toBeNull();
  });

  it('a role that enrols no machine has nothing to set up: the activity and the members', async () => {
    renderConsole({ data: withOverview({ machine: null, setup: null, team: { members: 12, invitations: 3 } }, sample({ scenario: 'empty' })) });
    expect(await screen.findByRole('region', { name: 'Recent activity' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Setup' })).toBeNull();
    expect(screen.queryByText('Setup is complete.')).toBeNull();
    expect(screen.getByRole('region', { name: 'Members' })).toBeTruthy();
  });

  it('a silent machine reads Offline', async () => {
    const data = sample({ scenario: 'empty' });
    renderConsole({ data: withOverview({ machine: { name: 'omar-mbp', os: 'Linux', connectedAt: data.now() - 3_600_000, online: false }, setup: { kind: 'member', connected: 'omar-mbp', pending: null }, team: null }, data) });
    const machine = await screen.findByRole('region', { name: 'Your machine' });
    expect(within(machine).getByText('Offline')).toBeTruthy();
    expect(within(machine).getByText('Linux · Connected 1 h ago')).toBeTruthy();
  });
});

describe('the local console', () => {
  it('this machine and its activity: no setup, no members, no Add machine', async () => {
    const data = sample({ scenario: 'personal' });
    renderConsole({ mode: 'local', data: withOverview(overviewOf(await data.machines({ search: '', protection: 'all' })), data), machineName: 'maya-mbp' });
    const machine = await screen.findByRole('region', { name: 'Your machine' });
    expect(within(machine).getByText('maya-mbp')).toBeTruthy();
    expect(within(machine).getByText('macOS 15')).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Setup' })).toBeNull();
    expect(within(machine).queryByRole('link', { name: 'Add machine' })).toBeNull();
    expect(await screen.findByRole('region', { name: 'Recent activity' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Members' })).toBeNull();
  });
});

describe('when the Overview cannot load', () => {
  it('says what happened and offers a retry, under the title', async () => {
    const failing = sample();
    failing.failWith('offline');
    renderConsole({ data: failing });
    expect(screen.getByRole('heading', { level: 1, name: 'Overview' })).toBeTruthy();
    expect((await screen.findAllByRole('alert', {}, { timeout: 5000 }))[0]?.textContent).toContain('This console cannot reach its data');
  });
});

describe('changes the workspace cannot take now', () => {
  it('read-only: Connect, Invite and Add machine stay visible but off, with the host’s reason', async () => {
    const reason = 'Acme Labs is read-only until the invoice is paid.';
    const data = sample();
    renderConsole({
      readOnly: reason,
      links: LINKS,
      data: withOverview({ machine: { name: 'maya-mbp', os: 'macOS', connectedAt: data.now(), online: true }, setup: { kind: 'owner', connected: null, pending: null, policyApplied: false, invited: false }, team: null }, data),
    });
    const setup = await setupRegion();
    for (const name of ['Connect', 'Invite']) {
      const control = within(setup).getByRole('button', { name });
      expect(control.getAttribute('aria-disabled')).toBe('true');
      expect(control.getAttribute('aria-describedby')).toBeTruthy();
      expect(within(setup).queryByRole('link', { name })).toBeNull();
    }
    const machine = screen.getByRole('region', { name: 'Your machine' });
    expect(within(machine).getByRole('button', { name: 'Add machine' }).getAttribute('aria-disabled')).toBe('true');
    expect(screen.getAllByText(reason).length).toBeGreaterThan(0);
    // Reading stays open.
    expect(within(setup).getByRole('link', { name: 'View policy' }).getAttribute('href')).toBe('/policies');
  });
});

describe('a machine waiting for approval', () => {
  const waiting = () => withOverview({ machine: null, setup: { kind: 'member', connected: null, pending: 'omar-mbp' }, team: null });

  it('the connect step names it and stays to do; someone who cannot approve is told an admin will', async () => {
    renderConsole({ data: waiting(), grants: ['org.read', 'machines.enrol_own'] });
    const setup = await setupRegion();
    expect(within(setup).getByText('0 of 1 done')).toBeTruthy();
    expect(within(setup).getByText('omar-mbp is waiting for an admin to approve it.')).toBeTruthy();
    expect(within(setup).queryByRole('link', { name: 'Machine approvals' })).toBeNull();
  });

  it('someone who may approve machines is told it waits for them, with the way to Machine approvals', async () => {
    renderConsole({ data: waiting(), grants: ['org.read', 'machines.manage'] });
    const setup = await setupRegion();
    const row = within(setup).getByRole('link', { name: 'Machine approvals' }).closest('.overview-row-sub');
    expect(row?.textContent).toBe('omar-mbp is waiting for your approval in Machine approvals.');
    expect(within(setup).getByRole('link', { name: 'Machine approvals' }).getAttribute('href')).toBe('/machine-approvals');
    expect(within(setup).queryByText(/waiting for an admin/)).toBeNull();
  });

  it('the local console has no approvals page, so the line never points to one', async () => {
    renderConsole({ data: waiting(), mode: 'local' });
    const setup = await setupRegion();
    expect(within(setup).getByText('omar-mbp is waiting for an admin to approve it.')).toBeTruthy();
  });
});

describe('the Overview keeps itself current', () => {
  it('asks again every few seconds while a step is left, so an enrolment elsewhere ticks it', async () => {
    let overview: Overview = { machine: null, setup: { kind: 'member', connected: null, pending: null }, team: null };
    const data = { ...sample(), overview: () => Promise.resolve(overview) };
    renderConsole({ data });
    expect(within(await setupRegion()).getByText('0 of 1 done')).toBeTruthy();
    overview = { machine: { name: 'omar-mbp', os: 'macOS', connectedAt: Date.now(), online: true }, setup: { kind: 'member', connected: 'omar-mbp', pending: null }, team: null };
    expect(await screen.findByText('Setup is complete.', {}, { timeout: OVERVIEW_SETUP_POLL_MS + 3000 })).toBeTruthy();
  }, 15_000);
});

describe('Dismiss when the browser keeps nothing', () => {
  it('hides the note for this visit and says it will show again', async () => {
    const user = userEvent.setup();
    const data = sample();
    const refuse = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('quota');
    });
    renderConsole({ data: withOverview({ machine: null, setup: { kind: 'member', connected: 'omar-mbp', pending: null }, team: null }, data) });
    await user.click(await screen.findByRole('button', { name: 'Dismiss' }));
    expect(screen.queryByText('Setup is complete.')).toBeNull();
    expect(screen.getByRole('status').textContent).toBe('Hidden for this visit. This browser could not save that, so it shows again next time.');
    refuse.mockRestore();
  });
});
