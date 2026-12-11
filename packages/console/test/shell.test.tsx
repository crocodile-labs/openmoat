// The shell: the sidebar and top bar, the workspace and profile menus, the collapsed rail
// and the loading nav, elevation and the SSO step-up, the command palette, the New menu,
// local mode, white-label branding, and the THREAT_MODEL's Console rows for the shell.
import brandFacts from '@openmoat/facts/brand.json';
import { QueryClient } from '@tanstack/react-query';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { MemoryRouter, Route, Routes, useParams } from 'react-router';
import { ConsoleApp, navFor, resolveBrand, defaultBrand } from '../src';
import type { ConsoleAppProps, SearchHit, Workspace } from '../src';
import { ACME, CONTOSO, LINKS, MAYA, NORTHWIND, renderConsole, sample } from './helpers';


const TEAM_ONLY = ['Cases', 'Usage', 'Machine approvals', 'Policy rollout', 'Policy library', 'Roles', 'Groups', 'Service accounts', 'SSO', 'Access reviews'];
const CLOUD_ONLY = ['Members', 'API keys', 'Agent access', 'Evidence', 'Audit export', 'Billing', 'Organisation', 'Activity log'];

const nav = (): HTMLElement => screen.getByRole('navigation', { name: 'Workspace' });

/** The groups' labels, in order (the first group, the daily pages, has none). */
function sections(): string[] {
  return [...nav().querySelectorAll('.nav-group-label')].map((p) => p.textContent ?? '');
}

function cloud(props: Partial<ConsoleAppProps> & { readonly route?: string } = {}) {
  return renderConsole({ workspaces: [MAYA, ACME, NORTHWIND, CONTOSO], links: LINKS, bellCount: 5, user: { name: 'Maya R.', initials: 'MR', email: 'maya@acme.example' }, ...props });
}

describe('the shell', () => {
  it('renders the sidebar, the top bar and the footer; Inbox first, the groups in order and sentence case', async () => {
    cloud();
    expect(sections()).toEqual(['Observe', 'Control', 'Workspace']);
    const links = within(nav()).getAllByRole('link');
    expect(links[0]?.getAttribute('aria-label')).toBe('OpenMoat home');
    expect(links[0]?.getAttribute('href')).toBe('/');
    expect(links[1]?.textContent).toMatch(/^Inbox/);
    expect(within(nav()).getByRole('group', { name: 'Observe' })).toBeTruthy();
    expect(within(nav()).getByRole('link', { name: /^Inbox/ }).getAttribute('aria-current')).toBe('page');
    const crumbs = screen.getByRole('navigation', { name: 'Breadcrumb' });
    expect(crumbs.textContent).toBe('Acme Labs/Inbox');
    expect(within(crumbs).getByText('Inbox').getAttribute('aria-current')).toBe('page');
    expect(screen.getByRole('button', { name: 'Workspace: Acme Labs. Open the workspace menu' }).getAttribute('aria-expanded')).toBe('false');
    expect(screen.getByRole('link', { name: 'Notifications, 5 unread' }).getAttribute('href')).toBe('/acme-labs/notifications');
    expect(screen.getByRole('button', { name: 'New' }).getAttribute('aria-haspopup')).toBe('menu');
    // Search, New, the bell and the avatar are in the top bar, not the sidebar.
    const top = document.querySelector<HTMLElement>('.top-bar');
    if (top === null) throw new Error('no top bar');
    expect(within(top).getByRole('button', { name: 'Search, shortcut Command K' })).toBeTruthy();
    expect(within(top).getByRole('button', { name: 'Your profile: Maya R.' }).getAttribute('aria-haspopup')).toBe('menu');
    expect(within(nav()).queryByRole('button', { name: /^Search/ })).toBeNull();
    expect(screen.getByRole('link', { name: 'Skip to content' })).toBeTruthy();
    // Approvals v1: the console relays no answer, so nobody is alerted to another
    // person's held call; the sample's three are none of them Maya's own.
    expect(await within(nav()).findByRole('link', { name: /^Approvals/ })).toBeTruthy();
    expect(within(nav()).queryByLabelText(/waiting$/)).toBeNull();
  });

  it('the amber Approvals badge: every held call where the console relays answers, else only the person’s own', async () => {
    const { unmount } = cloud({ capabilities: { answerApprovals: true } });
    expect(await within(nav()).findByLabelText('3 waiting')).toBeTruthy();
    unmount();
    const data = sample();
    const shellInfo = await data.shell();
    vi.spyOn(data, 'shell').mockResolvedValue({ ...shellInfo, approvalsOwn: 1 });
    cloud({ data });
    expect(await within(nav()).findByLabelText('1 waiting')).toBeTruthy();
    expect(within(nav()).queryByLabelText('3 waiting')).toBeNull();
  });

  it('every group is open on every page: a host page marks its row current, with no toggles', async () => {
    cloud({ route: '/members', extraRoutes: [{ path: 'members', element: <h1>Members page of the host</h1> }] });
    expect(await screen.findByRole('heading', { name: 'Members page of the host' })).toBeTruthy();
    expect(within(nav()).getByRole('link', { name: /^Members/ }).getAttribute('aria-current')).toBe('page');
    expect(within(nav()).getByRole('link', { name: /^Inbox/ }).getAttribute('aria-current')).toBeNull();
    // The only button that opens something is the footer's workspace control.
    expect(within(nav()).getAllByRole('button', { expanded: false }).map((b) => b.className)).toEqual(['ws-button']);
    expect(sections()).toEqual(['Observe', 'Control', 'Workspace']);
  });

  it('the skip link moves focus to the page', async () => {
    const user = userEvent.setup();
    cloud();
    await user.click(screen.getByRole('link', { name: 'Skip to content' }));
    expect(document.activeElement).toBe(screen.getByRole('main'));
  });

  it('Usage shows under Analytics only while one of them is the page', async () => {
    cloud({ route: '/analytics' });
    expect(await within(nav()).findByRole('link', { name: 'Usage' })).toBeTruthy();
    expect(within(nav()).getByRole('link', { name: 'Usage' }).className).toContain('nav-sub');
  });

  it('a Personal workspace hides the team-only rows (not greyed) and keeps the Cloud ones', () => {
    cloud({ workspace: MAYA, data: sample({ scenario: 'personal' }) });
    for (const label of TEAM_ONLY) expect(within(nav()).queryByRole('link', { name: new RegExp(`^${label}`) })).toBeNull();
    for (const label of CLOUD_ONLY) expect(within(nav()).getByRole('link', { name: new RegExp(`^${label}`) })).toBeTruthy();
    expect(nav().querySelector('.nav-tag')).toBeNull();
  });

  it('plan gating: on Teams, Groups and SSO carry a Business tag and Service accounts and Access reviews an Enterprise tag; on Enterprise none', () => {
    const { unmount } = cloud();
    const tag = (label: string): string | null | undefined => within(nav()).getByRole('link', { name: new RegExp(`^${label}`) }).querySelector('.nav-tag')?.textContent;
    expect(tag('Groups')).toBe('Business');
    expect(tag('SSO')).toBe('Business');
    expect(tag('Service accounts')).toBe('Enterprise');
    expect(tag('Access reviews')).toBe('Enterprise');
    expect(tag('Roles')).toBeUndefined();
    unmount();
    cloud({ workspace: { ...ACME, plan: 'Enterprise' } });
    expect(nav().querySelector('.nav-tag')).toBeNull();
  });

  it('capabilities and the role hide rows: cases off hides Cases, rollout links off hide Policy rollout, hiddenNav hides Billing', () => {
    cloud({ capabilities: { cases: false, rolloutLinks: false }, hiddenNav: ['billing'] });
    expect(within(nav()).queryByRole('link', { name: /^Cases/ })).toBeNull();
    expect(within(nav()).queryByRole('link', { name: /^Policy rollout/ })).toBeNull();
    expect(within(nav()).queryByRole('link', { name: /^Billing/ })).toBeNull();
    expect(within(nav()).getByRole('link', { name: /^Organisation/ })).toBeTruthy();
  });

  it('nav links carry their href, so a new tab works; host rows and badges are placed', () => {
    cloud({
      extraNav: [{ section: 'settings', id: 'plan-usage', label: 'Plan usage', path: 'plan-usage', icon: 'M4 4h16v16H4z', after: 'billing' }],
      navBadges: { 'machine-approvals': { count: 2, waiting: true } },
    });
    expect(within(nav()).getByRole('link', { name: /^Machines/ }).getAttribute('href')).toBe('/machines');
    const labels = within(nav()).getAllByRole('link').map((a) => a.querySelector('.nav-label')?.textContent);
    expect(labels.indexOf('Plan usage')).toBe(labels.indexOf('Billing') + 1);
    expect(within(within(nav()).getByRole('link', { name: /^Machine approvals/ })).getByLabelText('2 waiting')).toBeTruthy();
  });

  it('the loading state: skeleton rows until the workspace answers', () => {
    cloud({ navLoading: true });
    expect(screen.getByRole('status', { name: 'Loading navigation' })).toBeTruthy();
    expect(within(nav()).queryByRole('link', { name: /^Inbox/ })).toBeNull();
  });

  it('navFor: local mode keeps only the local rows; a Personal workspace drops the team rows', () => {
    const local = navFor('local').flatMap((s) => s.entries.map((e) => e.label));
    for (const label of [...TEAM_ONLY, ...CLOUD_ONLY]) expect(local).not.toContain(label);
    expect(navFor('local').map((s) => s.id)).toEqual(['home', 'observe', 'control']);
    const personal = navFor('cloud', [], { kind: 'personal', plan: 'Personal' }).flatMap((s) => s.entries.map((e) => e.label));
    for (const label of TEAM_ONLY) expect(personal).not.toContain(label);
    for (const label of CLOUD_ONLY) expect(personal).toContain(label);
  });
});

describe('local mode', () => {
  it('the same shell: local rows only, no bell, New or avatar, the footer names this machine', async () => {
    renderConsole({ mode: 'local', data: sample({ scenario: 'personal' }), machineName: 'maya-mbp' });
    for (const label of [...TEAM_ONLY, ...CLOUD_ONLY]) expect(within(nav()).queryByRole('link', { name: new RegExp(`^${label}`) })).toBeNull();
    expect(sections()).toEqual(['Observe', 'Control']);
    expect(screen.queryByRole('button', { name: 'New' })).toBeNull();
    // No person, no team: no avatar, no profile menu.
    expect(screen.queryByRole('button', { name: /^Your profile/ })).toBeNull();
    expect(screen.getByRole('button', { name: 'maya-mbp: this machine, read-only. Open the menu' }).textContent).toBe('maya-mbpThis machine · read-only');
    expect(screen.queryByRole('link', { name: /^Notifications/ })).toBeNull();
    expect(screen.getByRole('navigation', { name: 'Breadcrumb' }).textContent).toBe('maya-mbp/Inbox');
    expect(await screen.findByText(/on this machine need you$/)).toBeTruthy();
  });

  it('its menu holds Appearance, Help and how to stop, and no workspace list', async () => {
    const user = userEvent.setup();
    renderConsole({ mode: 'local', data: sample({ scenario: 'personal' }), machineName: 'maya-mbp', workspaces: [ACME, MAYA] });
    await user.click(screen.getByRole('button', { name: 'maya-mbp: this machine, read-only. Open the menu' }));
    const menu = screen.getByRole('menu', { name: 'This machine' });
    expect(within(menu).getByText('This machine · read-only')).toBeTruthy();
    const row = within(menu).getByRole('menuitem', { name: /^Appearance/ });
    expect(row.getAttribute('aria-haspopup')).toBe('menu');
    expect(within(menu).getByRole('menuitem', { name: 'Help' }).getAttribute('href')).toBe(brandFacts.urls.docs);
    expect(within(menu).getByText('Ctrl-C in the terminal')).toBeTruthy();
    expect(within(menu).queryByRole('group', { name: 'Workspaces' })).toBeNull();
    expect(within(menu).queryByText('Acme Labs')).toBeNull();
    await user.click(row);
    await user.click(within(screen.getByRole('menu', { name: 'Appearance' })).getByRole('menuitemradio', { name: 'Dark' }));
    expect(document.documentElement.dataset['theme']).toBe('dark');
    expect(row.querySelector('.menu-value')?.textContent).toBe('Dark');
    document.documentElement.dataset['theme'] = 'light';
  });
});

describe('the workspace menu', () => {
  it('holds the header, Invite and Settings, every workspace with a tick and its live line, and Create workspace, in order', async () => {
    const user = userEvent.setup();
    cloud();
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    const menu = screen.getByRole('menu', { name: 'Workspace menu' });
    expect(menu.querySelector('.shell-menu-head')?.textContent).toBe('AAcme LabsTeams · 6 members');
    const items = [...menu.querySelectorAll('[role^="menuitem"]')].map((m) => m.textContent);
    expect(items).toEqual([
      'Invite team members',
      'Workspace settings',
      'MRPersonalnothing waiting',
      'AAcme Labs2 waiting for you',
      'NNorthwindneeds company sign-in',
      'CContosoread-only',
      'Create workspace',
    ]);
    // Sign out and the person's e-mail are the profile menu's, not the workspace's.
    expect(within(menu).queryByRole('menuitem', { name: 'Sign out' })).toBeNull();
    expect(within(menu).queryByText('maya@acme.example')).toBeNull();
    const rows = within(within(menu).getByRole('group', { name: 'Switch workspace' })).getAllByRole('menuitemradio');
    expect(rows.map((r) => r.getAttribute('aria-checked'))).toEqual(['false', 'true', 'false', 'false']);
    expect(rows[1]?.querySelector('.ws-tick')).toBeTruthy();
    expect(rows[1]?.querySelector('.ws-live.waiting')?.textContent).toBe('2 waiting for you');
    expect(rows[0]?.querySelector('.ws-mark.personal')?.textContent).toBe('MR');
  });

  it('rows follow the role: Invite needs members.manage; without a profile menu, Sign out is here and is the host’s callback', async () => {
    const user = userEvent.setup();
    const { unmount } = cloud({ permissions: ['members.manage'] });
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    expect(screen.getByRole('menuitem', { name: 'Invite team members' })).toBeTruthy();
    expect(screen.queryByRole('menuitem', { name: 'Upgrade' })).toBeNull();
    unmount();
    const second = cloud({ permissions: ['billing.manage'] });
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    expect(screen.queryByRole('menuitem', { name: 'Invite team members' })).toBeNull();
    second.unmount();
    // No person, so no avatar and no profile menu: Sign out stays in the workspace menu.
    const onSignOut = vi.fn();
    render(
      <MemoryRouter>
        <ConsoleApp data={sample()} mode="cloud" workspace={ACME} workspaces={[MAYA, ACME]} links={LINKS} onSignOut={onSignOut} queryClient={new QueryClient()} />
      </MemoryRouter>,
    );
    expect(screen.queryByRole('button', { name: /^Your profile/ })).toBeNull();
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    await user.click(screen.getByRole('menuitem', { name: 'Sign out' }));
    expect(onSignOut).toHaveBeenCalledTimes(1);
  });

  it('its links carry their href, so ⌘-click opens a new tab; a plain click on a workspace switches and closes', async () => {
    const user = userEvent.setup();
    const onSwitchWorkspace = vi.fn();
    cloud({ onSwitchWorkspace });
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    const menu = screen.getByRole('menu', { name: 'Workspace menu' });
    expect(within(menu).getByRole('menuitem', { name: 'Workspace settings' }).getAttribute('href')).toBe('/account/profile');
    expect(within(menu).getByRole('menuitem', { name: 'Invite team members' }).getAttribute('href')).toBe('/acme-labs/members/invite');
    expect(within(menu).getByRole('menuitem', { name: 'Create workspace' }).getAttribute('href')).toBe('/new');
    const contoso = within(menu).getByRole('menuitemradio', { name: /^Contoso/ });
    expect(contoso.getAttribute('href')).toBe('/contoso');
    await user.click(contoso);
    expect(onSwitchWorkspace).toHaveBeenCalledWith('contoso');
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('a row that needs company sign-in calls the host’s step-up instead of navigating', async () => {
    const user = userEvent.setup();
    const onSsoStepUp = vi.fn();
    const onSwitchWorkspace = vi.fn();
    cloud({ onSsoStepUp, onSwitchWorkspace });
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    const row = screen.getByRole('menuitemradio', { name: /Northwind/ });
    expect(row.querySelector('.ws-live svg')).toBeTruthy();
    await user.click(row);
    expect(onSsoStepUp).toHaveBeenCalledWith('northwind');
    expect(onSwitchWorkspace).not.toHaveBeenCalled();
    expect(screen.getByRole('navigation', { name: 'Breadcrumb' }).textContent).toBe('Acme Labs/Inbox');
  });

  it('a live line that failed to load reads “—”; at 7 workspaces a filter field narrows the list', async () => {
    const user = userEvent.setup();
    const many: Workspace[] = Array.from({ length: 7 }, (_, i) => ({ ...CONTOSO, id: `w${i}`, name: `Team ${i}`, href: `/team-${i}`, live: i === 0 ? null : { text: 'nothing waiting' } }));
    cloud({ workspaces: [ACME, ...many] });
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    expect(screen.getByRole('menuitemradio', { name: 'Team 0—' })).toBeTruthy();
    await user.type(screen.getByRole('searchbox', { name: 'Filter workspaces' }), 'Team 3');
    expect(within(screen.getByRole('group', { name: 'Switch workspace' })).getAllByRole('menuitemradio').map((r) => r.textContent)).toEqual(['TTeam 3nothing waiting']);
  });

  it('focus is trapped while it is open; Escape closes it and gives focus back to the control', async () => {
    const user = userEvent.setup();
    cloud();
    const control = screen.getByRole('button', { name: /^Workspace: Acme Labs/ });
    await user.click(control);
    const menu = screen.getByRole('menu', { name: 'Workspace menu' });
    expect(document.activeElement).toBe(within(menu).getByRole('menuitem', { name: 'Invite team members' }));
    await user.keyboard('{Shift>}{Tab}{/Shift}');
    expect(document.activeElement).toBe(within(menu).getByRole('menuitem', { name: 'Create workspace' }));
    await user.keyboard('{Tab}');
    expect(document.activeElement).toBe(within(menu).getByRole('menuitem', { name: 'Invite team members' }));
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(within(menu).getByRole('menuitem', { name: 'Workspace settings' }));
    await user.keyboard('{End}');
    expect(document.activeElement).toBe(within(menu).getByRole('menuitem', { name: 'Create workspace' }));
    await user.keyboard('{Home}');
    expect(document.activeElement).toBe(within(menu).getByRole('menuitem', { name: 'Invite team members' }));
    for (let i = 0; i < 12; i++) await user.tab();
    expect(menu.contains(document.activeElement)).toBe(true);
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(control);
    expect(control.getAttribute('aria-expanded')).toBe('false');
  });

  it('⌘O opens it, and ⌘1–9 jumps to a workspace', async () => {
    const user = userEvent.setup();
    const onSwitchWorkspace = vi.fn();
    cloud({ onSwitchWorkspace });
    await user.keyboard('{Meta>}o{/Meta}');
    expect(screen.getByRole('menu', { name: 'Workspace menu' })).toBeTruthy();
    await user.keyboard('{Meta>}4{/Meta}');
    expect(onSwitchWorkspace).toHaveBeenCalledWith('contoso');
    expect(screen.queryByRole('menu')).toBeNull();
  });
});

describe('the profile menu', () => {
  it('holds the person, Account settings, Documentation, Help and feedback, Theme and Sign out; Escape gives focus back', async () => {
    const user = userEvent.setup();
    const onSignOut = vi.fn();
    const onSwitchAccount = vi.fn();
    cloud({ links: { ...LINKS, account: '/account/profile' }, onSignOut, onSwitchAccount });
    const avatar = screen.getByRole('button', { name: 'Your profile: Maya R.' });
    expect(avatar.textContent).toBe('MR');
    await user.click(avatar);
    const menu = screen.getByRole('menu', { name: 'Your profile' });
    expect(avatar.getAttribute('aria-expanded')).toBe('true');
    expect(menu.querySelector('.shell-menu-head')?.textContent).toBe('MRMaya R.maya@acme.example');
    expect([...menu.querySelectorAll('[role="menuitem"]')].map((m) => m.textContent)).toEqual(['Account settings', 'Documentation', 'Help and feedback', 'ThemeLight', 'Switch account', 'Sign out']);
    expect(within(menu).getByRole('menuitem', { name: 'Account settings' }).getAttribute('href')).toBe('/account/profile');
    expect(within(menu).getByRole('menuitem', { name: 'Documentation' }).getAttribute('href')).toBe(brandFacts.urls.docs);
    expect(within(menu).getByRole('menuitem', { name: 'Documentation' }).getAttribute('target')).toBe('_blank');
    expect(within(menu).getByRole('menuitem', { name: 'Help and feedback' }).getAttribute('href')).toBe(brandFacts.urls.issues);
    expect(document.activeElement).toBe(within(menu).getByRole('menuitem', { name: 'Account settings' }));
    // Theme is one row, "Theme  Light ›", whose sub-menu opens before it (the menu is at the window's right edge).
    const theme = within(menu).getByRole('menuitem', { name: /^Theme/ });
    expect(theme.getAttribute('aria-haspopup')).toBe('menu');
    expect(theme.getAttribute('aria-expanded')).toBe('false');
    expect(theme.querySelector('.menu-value')?.textContent).toBe('Light');
    await user.click(theme);
    const sub = screen.getByRole('menu', { name: 'Theme' });
    expect(sub.classList.contains('start')).toBe(true);
    expect(within(sub).getAllByRole('menuitemradio').map((r) => [r.textContent, r.getAttribute('aria-checked')])).toEqual([
      ['✓Light', 'true'],
      ['Dark', 'false'],
      ['System', 'false'],
    ]);
    await user.click(within(sub).getByRole('menuitemradio', { name: 'Dark' }));
    expect(document.documentElement.dataset['theme']).toBe('dark');
    // the sub-menu closes, the menu stays open with the row focused and its new value
    expect(screen.queryByRole('menu', { name: 'Theme' })).toBeNull();
    expect(document.activeElement).toBe(theme);
    expect(theme.querySelector('.menu-value')?.textContent).toBe('Dark');
    document.documentElement.dataset['theme'] = 'light';
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(avatar);
    await user.click(avatar);
    await user.click(screen.getByRole('menuitem', { name: 'Switch account' }));
    expect(onSwitchAccount).toHaveBeenCalledTimes(1);
    await user.click(avatar);
    await user.click(screen.getByRole('menuitem', { name: 'Sign out' }));
    expect(onSignOut).toHaveBeenCalledTimes(1);
  });

  it('the theme sub-menu works from the keyboard: ArrowRight or Enter opens it, ArrowLeft or Escape closes it alone', async () => {
    const user = userEvent.setup();
    cloud({ links: { ...LINKS, account: '/account/profile' } });
    await user.click(screen.getByRole('button', { name: 'Your profile: Maya R.' }));
    const menu = screen.getByRole('menu', { name: 'Your profile' });
    const theme = within(menu).getByRole('menuitem', { name: /^Theme/ });
    // Down from Help and feedback reaches the row; the sub-menu's items are not in the menu's own order
    within(menu).getByRole('menuitem', { name: 'Help and feedback' }).focus();
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(theme);
    await user.keyboard('{ArrowRight}');
    const sub = screen.getByRole('menu', { name: 'Theme' });
    expect(theme.getAttribute('aria-expanded')).toBe('true');
    // focus lands on the checked choice
    expect(document.activeElement).toBe(within(sub).getByRole('menuitemradio', { name: 'Light' }));
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(within(sub).getByRole('menuitemradio', { name: 'Dark' }));
    await user.keyboard('{ArrowLeft}');
    expect(screen.queryByRole('menu', { name: 'Theme' })).toBeNull();
    expect(document.activeElement).toBe(theme);
    await user.keyboard('{Enter}');
    expect(screen.getByRole('menu', { name: 'Theme' })).toBeTruthy();
    // Escape closes the sub-menu only; the profile menu stays open
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('menu', { name: 'Theme' })).toBeNull();
    expect(screen.getByRole('menu', { name: 'Your profile' })).toBeTruthy();
    expect(document.activeElement).toBe(theme);
    await user.keyboard('{ArrowRight}{ArrowDown}{ArrowDown}{Enter}');
    expect(document.documentElement.dataset['theme']).toBe(window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
    expect(theme.querySelector('.menu-value')?.textContent).toBe('System');
    document.documentElement.dataset['theme'] = 'light';
  });

  it('without an account link the row is not drawn; without a person there is no avatar', async () => {
    const user = userEvent.setup();
    const { unmount } = cloud();
    await user.click(screen.getByRole('button', { name: 'Your profile: Maya R.' }));
    expect(screen.queryByRole('menuitem', { name: 'Account settings' })).toBeNull();
    unmount();
    render(
      <MemoryRouter>
        <ConsoleApp data={sample()} mode="cloud" workspace={ACME} queryClient={new QueryClient()} />
      </MemoryRouter>,
    );
    expect(screen.queryByRole('button', { name: /^Your profile/ })).toBeNull();
  });
});

describe('just-in-time elevation', () => {
  it('an amber line counts down above the control; End now calls the host and asks nothing; at zero it is gone', async () => {
    const user = userEvent.setup();
    const data = sample();
    const onEnd = vi.fn();
    const { rerender } = render(
      <MemoryRouter>
        <ConsoleApp data={data} mode="cloud" clock={data.now} workspace={ACME} elevation={{ role: 'Admin', endsAt: data.now() + 72 * 60_000, onEnd }} queryClient={new QueryClient()} />
      </MemoryRouter>,
    );
    const line = screen.getByRole('status', { name: 'Admin access, 1 h 12 min left' });
    expect(line.className).toBe('elev-line');
    expect(line.textContent).toBe('Admin · 1 h 12 min leftEnd access');
    await user.click(within(line).getByRole('button', { name: 'End access' }));
    expect(onEnd).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('dialog')).toBeNull();
    rerender(
      <MemoryRouter>
        <ConsoleApp data={data} mode="cloud" clock={data.now} workspace={ACME} elevation={{ role: 'Admin', endsAt: data.now() - 1, onEnd }} queryClient={new QueryClient()} />
      </MemoryRouter>,
    );
    expect(screen.queryByRole('status', { name: /Admin access/ })).toBeNull();
  });
});

describe('the collapsed rail', () => {
  it('⌘\\ collapses to icons with names and dots, the mark opens the menu beside it, and ⌘\\ expands again', async () => {
    const user = userEvent.setup();
    cloud({ capabilities: { answerApprovals: true } });
    await user.keyboard('{Meta>}\\{/Meta}');
    expect(document.querySelector('.app-shell')?.hasAttribute('data-collapsed')).toBe(true);
    expect(within(nav()).getByRole('button', { name: 'Expand sidebar' })).toBeTruthy();
    const approvals = await within(nav()).findByRole('link', { name: 'Approvals · 3 waiting' });
    expect(approvals.getAttribute('data-tip')).toBe('Approvals · 3 waiting');
    expect(approvals.querySelector('.rail-dot.wait')).toBeTruthy();
    expect(within(nav()).getByRole('link', { name: /^Inbox/ }).getAttribute('aria-current')).toBe('page');
    // Every row of every group is there, each with its name.
    for (const label of ['Machines', 'Policies', 'Members', 'Billing']) expect(within(nav()).getByRole('link', { name: label })).toBeTruthy();
    expect(within(nav()).getByRole('group', { name: 'Workspace' })).toBeTruthy();
    const mark = within(nav()).getByRole('button', { name: /^Workspace: Acme Labs/ });
    await user.click(mark);
    expect(screen.getByRole('menu', { name: 'Workspace menu' }).className).toContain('beside');
    await user.keyboard('{Escape}');
    expect(document.activeElement).toBe(mark);
    await user.keyboard('{Control>}\\{/Control}');
    expect(document.querySelector('.app-shell')?.hasAttribute('data-collapsed')).toBe(false);
  });

  it('the collapse button keeps focus on the toggle it becomes', async () => {
    const user = userEvent.setup();
    cloud();
    await user.click(screen.getByRole('button', { name: 'Collapse sidebar' }));
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Expand sidebar' }));
  });
});

describe('the New menu', () => {
  it('items by capability and role: everyone protects a machine; a Developer sees only that', async () => {
    const user = userEvent.setup();
    const { unmount } = cloud();
    const button = screen.getByRole('button', { name: 'New' });
    await user.click(button);
    const menu = screen.getByRole('menu', { name: 'New' });
    expect(within(menu).getAllByRole('menuitem').map((m) => [m.textContent, m.getAttribute('href')])).toEqual([
      ['Protect a machine', '/connect'],
      ['Invite team members', '/acme-labs/members/invite'],
      ['New rule', '/policies/new'],
      ['New case', '/acme-labs/cases/new'],
    ]);
    expect(button.getAttribute('aria-expanded')).toBe('true');
    await user.keyboard('{Escape}');
    expect(document.activeElement).toBe(button);
    unmount();
    cloud({ permissions: [] });
    await user.click(screen.getByRole('button', { name: 'New' }));
    expect(within(screen.getByRole('menu', { name: 'New' })).getAllByRole('menuitem').map((m) => m.textContent)).toEqual(['Protect a machine']);
  });
});

describe('the command palette', () => {
  it('⌘K opens it with the first result selected; the arrows move; Enter opens; Escape closes and gives focus back', async () => {
    const user = userEvent.setup();
    cloud();
    const search = screen.getByRole('button', { name: 'Search, shortcut Command K' });
    search.focus();
    await user.keyboard('{Meta>}k{/Meta}');
    const dialog = await screen.findByRole('dialog', { name: 'Search' });
    const input = within(dialog).getByRole('combobox', { name: 'Search pages, machines, sessions, rules or people' });
    expect(document.activeElement).toBe(input);
    await user.type(input, 'lena');
    const machine = await within(within(dialog).getByRole('group', { name: 'Machines' })).findByRole('option', { name: /^lena-air/ });
    expect(machine.getAttribute('aria-selected')).toBe('true');
    expect(within(dialog).getByRole('group', { name: 'People' })).toBeTruthy();
    await user.keyboard('{ArrowDown}');
    expect(machine.getAttribute('aria-selected')).toBe('false');
    await user.keyboard('{ArrowUp}');
    expect(input.getAttribute('aria-activedescendant')).toBe(machine.id);
    await user.keyboard('{Enter}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(await screen.findByRole('heading', { name: 'lena-air' })).toBeTruthy();

    await user.click(search);
    expect(await screen.findByRole('dialog', { name: 'Search' })).toBeTruthy();
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(search);
  });

  it('pages match by name; a query with no results says so, for this workspace', async () => {
    const user = userEvent.setup();
    cloud();
    await user.keyboard('{Control>}k{/Control}');
    const dialog = await screen.findByRole('dialog', { name: 'Search' });
    await user.type(within(dialog).getByRole('combobox'), 'polic');
    expect(within(within(dialog).getByRole('group', { name: 'Pages' })).getAllByRole('option').map((o) => o.textContent)).toEqual(['PoliciesControl↵', 'Policy rolloutControl', 'Policy libraryControl']);
    await user.clear(within(dialog).getByRole('combobox'));
    await user.type(within(dialog).getByRole('combobox'), 'northwind-db');
    expect(await within(dialog).findByText('No results for “northwind-db”')).toBeTruthy();
    expect(within(dialog).getByText('Search looks at pages, machines, sessions, rules and people you can see in Acme Labs.')).toBeTruthy();
    expect(within(dialog).queryAllByRole('option')).toHaveLength(0);
  });

  it('⌘Enter opens the selected result in a new tab; Tab keeps focus in the palette', async () => {
    const user = userEvent.setup();
    const open = vi.spyOn(window, 'open').mockImplementation(() => null);
    cloud();
    await user.keyboard('{Meta>}k{/Meta}');
    const dialog = await screen.findByRole('dialog', { name: 'Search' });
    const input = within(dialog).getByRole('combobox');
    await user.type(input, 'secrets');
    await user.keyboard('{Meta>}{Enter}{/Meta}');
    expect(open).toHaveBeenCalledWith('/secrets', '_blank', 'noopener');
    expect(screen.getByRole('dialog', { name: 'Search' })).toBeTruthy();
    await user.tab();
    expect(document.activeElement).toBe(input);
  });

  it('never shows another workspace’s results: search is filed under the workspace’s cache scope', async () => {
    const user = userEvent.setup();
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: Infinity } } });
    const hit = (title: string): SearchHit[] => [{ kind: 'machine', title, detail: 'x', to: 'machines/x' }];
    const a = { ...sample(), search: () => Promise.resolve(hit('only-in-acme')) };
    const b = { ...sample(), search: () => Promise.resolve(hit('only-in-northwind')) };
    const mount = (data: typeof a, ws: Workspace, scope: string) => (
      <MemoryRouter>
        <ConsoleApp data={data} mode="cloud" clock={data.now} queryClient={qc} cacheScope={['org', scope]} workspace={ws} />
      </MemoryRouter>
    );
    const { rerender } = render(mount(a, ACME, 'acme'));
    await user.keyboard('{Meta>}k{/Meta}');
    await user.type(await screen.findByRole('combobox'), 'box');
    expect(await screen.findByRole('option', { name: /only-in-acme/ })).toBeTruthy();
    await user.keyboard('{Escape}');
    rerender(mount(b, NORTHWIND, 'northwind'));
    await user.keyboard('{Meta>}k{/Meta}');
    await user.type(await screen.findByRole('combobox'), 'box');
    expect(await screen.findByRole('option', { name: /only-in-northwind/ })).toBeTruthy();
    expect(screen.queryByRole('option', { name: /only-in-acme/ })).toBeNull();
  });
});

describe('threat model: the shell’s host input', () => {
  it('workspace-menu links are built only from same-origin hrefs: javascript:, data:, another host and //host are dropped', async () => {
    const user = userEvent.setup();
    const evil: Workspace = { ...CONTOSO, id: 'evil', name: 'Evil', href: 'javascript:alert(1)' };
    const other: Workspace = { ...CONTOSO, id: 'other', name: 'Other', href: 'https://evil.example/acme' };
    const slashes: Workspace = { ...CONTOSO, id: 'slashes', name: 'Slashes', href: '//evil.example/x' };
    const same: Workspace = { ...CONTOSO, id: 'same', name: 'Same', href: `${window.location.origin}/same?x=1` };
    cloud({
      workspaces: [ACME, evil, other, slashes, same],
      links: { upgrade: 'javascript:alert(1)', settings: 'https://evil.example/settings', invite: '//evil.example/i', newWorkspace: 'data:text/html,x', signOut: '/\\evil.example', notifications: 'javascript:alert(2)' },
    });
    expect(screen.queryByRole('link', { name: /^Notifications/ })).toBeNull();
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    const menu = screen.getByRole('menu', { name: 'Workspace menu' });
    expect(within(menu).queryAllByRole('menuitem')).toHaveLength(0);
    expect(within(menu).getAllByRole('menuitemradio').map((r) => [r.textContent, r.getAttribute('href')])).toEqual([
      ['AAcme Labs2 waiting for you', '/acme-labs'],
      ['SSameread-only', '/same?x=1'],
    ]);
    for (const a of document.querySelectorAll('a[href]')) expect(a.getAttribute('href')).not.toMatch(/^(javascript|data):|evil\.example/);
  });

  it('live lines, names and e-mails are rendered as text', async () => {
    const user = userEvent.setup();
    const markup = '<img src=x onerror="alert(1)">';
    cloud({ workspaces: [ACME, { ...CONTOSO, name: `<b>${markup}</b>`, live: { text: markup, tone: 'waiting' } }], user: { name: markup, initials: 'XX', email: markup } });
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    const menu = screen.getByRole('menu', { name: 'Workspace menu' });
    expect(within(menu).getAllByText(markup)).toHaveLength(1);
    expect(menu.querySelector('img, b')).toBeNull();
    await user.keyboard('{Escape}');
    await user.click(screen.getByRole('button', { name: `Your profile: ${markup}` }));
    const profile = screen.getByRole('menu', { name: 'Your profile' });
    expect(within(profile).getAllByText(markup)).toHaveLength(2);
    expect(profile.querySelector('img, b')).toBeNull();
  });
});

describe('white-label branding', () => {
  const brand = {
    productName: 'Bastion',
    docsUrl: 'https://docs.bastion.example/',
    colors: { accent: '#7c3aed', onAccent: '#ffffff', sidebar: '#fafaff', navSelected: '#ede9fe', navHover: '#f5f3ff', focus: '#6d28d9' },
  } as const;

  it('a non-default brand: no default name or colour leaks into the shell', async () => {
    const user = userEvent.setup();
    cloud({ brand });
    const root = document.querySelector<HTMLElement>('.app-shell');
    expect(root?.style.getPropertyValue('--accent')).toBe('#7c3aed');
    expect(root?.style.getPropertyValue('--button')).toBe('#7c3aed');
    expect(root?.style.getPropertyValue('--sidebar')).toBe('#fafaff');
    expect(root?.style.getPropertyValue('--focus')).toBe('#6d28d9');
    expect(within(nav()).getByRole('link', { name: 'Bastion home' }).textContent).toBe('Bastion');
    await user.click(screen.getByRole('button', { name: 'Your profile: Maya R.' }));
    expect(screen.getByRole('menuitem', { name: 'Documentation' }).getAttribute('href')).toBe('https://docs.bastion.example/');
    await user.keyboard('{Escape}');
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    await user.keyboard('{Escape}');
    await user.keyboard('{Meta>}k{/Meta}');
    await screen.findByRole('dialog', { name: 'Search' });
    const shellParts = [nav(), document.querySelector('.top-bar'), screen.getByRole('dialog', { name: 'Search' })];
    for (const part of shellParts) {
      const text = `${part?.textContent ?? ''} ${[...(part?.querySelectorAll('[aria-label],[title],[href]') ?? [])].map((e) => `${e.getAttribute('aria-label')} ${e.getAttribute('title')} ${e.getAttribute('href')}`).join(' ')}`;
      expect(text).not.toMatch(/openmoat/i);
    }
    for (const el of document.querySelectorAll<HTMLElement>('[style]')) expect(el.getAttribute('style')).not.toMatch(/#1f7a4f|#f7f7f5|#ebebea|#0f6e8c/i);
    expect(document.querySelector('.logo-body')).toBeNull();
  });

  it('brand injection: markup in the name is text; unsafe logo, links and colours are dropped', () => {
    const r = resolveBrand(
      {
        productName: '<img src=x onerror=alert(1)>',
        logo: { src: 'https://evil.example/logo.png' },
        docsUrl: 'javascript:alert(1)',
        supportUrl: 'http://evil.example/',
        legal: [{ label: 'Terms', href: 'data:text/html,x' }],
        colors: { accent: 'red; background: url(https://evil.example/x)', focus: '#12345g' },
      },
      defaultBrand,
    );
    expect(r.productName).toBe('<img src=x onerror=alert(1)>');
    expect(r.logo).toBeNull();
    expect([r.docsUrl, r.supportUrl, r.legal.length]).toEqual([null, null, 0]);
    expect(r.tokens).toEqual({});
    expect(resolveBrand({ productName: 'X', logo: { src: 'data:image/png;base64,iVBORw0KGgo=' } }, defaultBrand).logo).toBeNull();
    expect(resolveBrand({ productName: 'X', logo: { src: 'data:image/png;base64,iVBORw0KGgo=', allowDataUrl: true } }, defaultBrand).logo).not.toBeNull();
    expect(resolveBrand({ productName: 'X', logo: { src: 'data:text/html;base64,PHNjcmlwdD4=', allowDataUrl: true } }, defaultBrand).logo).toBeNull();
    expect(resolveBrand({ productName: '   ' }, defaultBrand).productName).toBe('OpenMoat');

    cloud({ brand: { productName: '<img src=x onerror=alert(1)>', docsUrl: 'https://docs.example/' } });
    const home = screen.getByRole('link', { name: '<img src=x onerror=alert(1)> home' });
    expect(home.querySelector('img')).toBeNull();
    expect(document.querySelector('img[src="x"]')).toBeNull();
  });
});

describe('Cloud’s layout: mounted under /:workspace/*', () => {
  it('its links stay under the workspace, and switching is navigation', async () => {
    const user = userEvent.setup();
    const onSwitch = vi.fn();
    const byPath: Record<string, Workspace> = { 'acme-labs': ACME, '~maya': MAYA };
    const data = { 'acme-labs': sample(), '~maya': sample({ scenario: 'personal' }) } as Record<string, ReturnType<typeof sample>>;
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    function WorkspaceRoute() {
      const { workspace = '' } = useParams();
      const ws = byPath[workspace];
      const d = data[workspace];
      if (!ws || !d) return <p>No access to this workspace</p>;
      return <ConsoleApp key={ws.id} data={d} mode="cloud" clock={d.now} queryClient={qc} cacheScope={['org', ws.id]} workspace={ws} workspaces={[MAYA, ACME]} onSwitchWorkspace={onSwitch} user={{ name: 'Maya R.', initials: 'MR' }} />;
    }
    render(
      <MemoryRouter initialEntries={['/acme-labs/machines']}>
        <Routes>
          <Route path="/:workspace/*" element={<WorkspaceRoute />} />
        </Routes>
      </MemoryRouter>,
    );
    expect(within(nav()).getByRole('link', { name: 'Machines' }).getAttribute('href')).toBe('/acme-labs/machines');
    expect(screen.getByRole('navigation', { name: 'Breadcrumb' }).textContent).toBe('Acme Labs/Machines');
    expect(await screen.findByText('dev-linux-04')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }));
    await user.click(screen.getByRole('menuitemradio', { name: /Personal/ }));
    expect(onSwitch).toHaveBeenCalledWith('maya');
    expect(await screen.findByRole('button', { name: /^Workspace: Personal/ })).toBeTruthy();
    expect(within(nav()).getByRole('link', { name: /^Inbox/ }).getAttribute('href')).toBe('/~maya/');
    expect(await screen.findByText('4 things for you · Personal workspace')).toBeTruthy();
  });
});
