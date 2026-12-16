// The shell's host options for Cloud: a breadcrumb without the workspace, the banner
// strip under the top bar, the switcher opened from a page, the sidebar's groups,
// the avatar and organisation-mark fills, and the host's tabs of Findings. Each is
// optional: a host that passes none gets the shell as before.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { Link } from 'react-router';
import { FindingsTabs, WorkspaceMark, avatarFill, markFill, useTrail, useWorkspaceMenu } from '../src';
import type { ConsoleAppProps, ExtraRoute } from '../src';
import { ACME, CONTOSO, LINKS, MAYA, NORTHWIND, renderConsole, sample } from './helpers';

const nav = (): HTMLElement => screen.getByRole('navigation', { name: 'Workspace' });
const crumbs = (): HTMLElement => screen.getByRole('navigation', { name: 'Breadcrumb' });
const groupLabels = (): string[] => [...nav().querySelectorAll('.nav-group-label')].map((p) => p.textContent ?? '');

const HOST_PAGES: readonly ExtraRoute[] = [
  { path: 'members', element: <h1>Members</h1> },
  { path: 'billing', element: <h1>Billing</h1> },
];

function cloud(props: Partial<ConsoleAppProps> & { readonly route?: string } = {}) {
  return renderConsole({ workspaces: [MAYA, ACME, NORTHWIND, CONTOSO], links: LINKS, user: { name: 'Maya R.', initials: 'MR', email: 'maya@acme.example' }, extraRoutes: HOST_PAGES, ...props });
}

describe('the breadcrumb without the workspace', () => {
  it('a host route with breadcrumbMode full draws its own trail alone: “Settings / Profile”', async () => {
    cloud({
      route: '/settings/profile',
      extraRoutes: [{ path: 'settings/profile', element: <h1>Profile</h1>, breadcrumb: [{ text: 'Settings', to: 'settings' }, { text: 'Profile' }], breadcrumbMode: 'full' }],
    });
    expect(await screen.findByRole('heading', { name: 'Profile' })).toBeTruthy();
    expect(crumbs().textContent).toBe('Settings/Profile');
    expect(within(crumbs()).getByRole('link', { name: 'Settings' }).getAttribute('href')).toBe('/settings');
    expect(within(crumbs()).getByText('Profile').getAttribute('aria-current')).toBe('page');
    expect(screen.queryByRole('button', { name: 'Switch workspace' })).toBeNull();
  });

  it('left out, a host trail follows the workspace’s switcher', async () => {
    cloud({ route: '/members/requests', extraRoutes: [{ path: 'members/requests', element: <h1>Join requests</h1>, breadcrumb: [{ text: 'Members', to: 'members' }, { text: 'Join requests' }] }] });
    expect(await screen.findByRole('heading', { name: 'Join requests' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Switch workspace' }).textContent).toBe('Acme Labs');
    expect(crumbs().textContent).toBe('Members/Join requests');
  });

  it('a page sets it with useTrail(trail, "full"); leaving the page gives the switcher back', async () => {
    const user = userEvent.setup();
    function Account() {
      useTrail([{ text: 'Settings' }, { text: 'Notifications' }], 'full');
      return <Link to="/">Back to the inbox</Link>;
    }
    cloud({ route: '/account', extraRoutes: [{ path: 'account', element: <Account /> }] });
    expect(await screen.findByRole('link', { name: 'Back to the inbox' })).toBeTruthy();
    expect(crumbs().textContent).toBe('Settings/Notifications');
    expect(screen.queryByRole('button', { name: 'Switch workspace' })).toBeNull();
    await user.click(screen.getByRole('link', { name: 'Back to the inbox' }));
    expect(screen.queryByRole('navigation', { name: 'Breadcrumb' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Switch workspace' })).toBeTruthy();
  });

  it('in local mode a full trail leaves out this machine too', async () => {
    function Page() {
      useTrail([{ text: 'About' }], 'full');
      return <p>About</p>;
    }
    // Local mode mounts no host routes; a screen's own trail takes the same path.
    renderConsole({ mode: 'local', machineName: 'maya-mbp', data: sample({ scenario: 'personal' }), topBarStart: <Page /> });
    expect(await screen.findByText('About', { selector: '[aria-current="page"]' })).toBeTruthy();
    expect(crumbs().textContent).toBe('About');
  });
});

describe('the banner slot', () => {
  const strip = (
    <div role="status" className="bn warn">
      A 4th developer joined. You have 14 days to upgrade.
    </div>
  );

  it('draws the host’s strip full width under the top bar and above the page, and keeps it across pages', async () => {
    const user = userEvent.setup();
    cloud({ banner: strip });
    const banner = screen.getByText(/A 4th developer joined/);
    const slot = banner.parentElement;
    expect(slot?.className).toBe('shell-banner');
    expect(slot?.previousElementSibling?.tagName).toBe('HEADER');
    expect(slot?.nextElementSibling?.tagName).toBe('MAIN');
    expect(slot?.parentElement?.className).toBe('app-body');
    await user.click(within(nav()).getByRole('link', { name: /^Machines/ }));
    expect(screen.getByText(/A 4th developer joined/)).toBe(banner);
  });

  it('left out (or null), nothing is drawn', () => {
    const { unmount } = cloud();
    expect(document.querySelector('.shell-banner')).toBeNull();
    unmount();
    cloud({ banner: null });
    expect(document.querySelector('.shell-banner')).toBeNull();
  });
});

describe('opening the switcher from a page', () => {
  function GoToWorkspaces() {
    const menu = useWorkspaceMenu();
    return (
      <button type="button" disabled={!menu.available} onClick={menu.open}>
        Go to your workspaces
      </button>
    );
  }

  it('useWorkspaceMenu().open() opens the switcher; Escape closes it and gives focus back to the page’s button', async () => {
    const user = userEvent.setup();
    cloud({ route: '/no-access', extraRoutes: [{ path: 'no-access', element: <GoToWorkspaces /> }] });
    const go = await screen.findByRole('button', { name: 'Go to your workspaces' });
    expect(go.hasAttribute('disabled')).toBe(false);
    await user.click(go);
    const menu = screen.getByRole('menu', { name: 'Switch workspace' });
    expect(within(menu).getAllByRole('menuitemradio').map((r) => r.querySelector('.ws-row-name')?.textContent)).toEqual(['Personal', 'Acme Labs', 'Northwind', 'Contoso']);
    expect(screen.getByRole('button', { name: 'Switch workspace' }).getAttribute('aria-expanded')).toBe('true');
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(go);
  });

  it('the switcher’s button itself still gets focus back', async () => {
    const user = userEvent.setup();
    cloud();
    const control = screen.getByRole('button', { name: 'Switch workspace' });
    await user.click(control);
    await user.keyboard('{Escape}');
    expect(document.activeElement).toBe(control);
  });

  it('outside a shell there is no menu: available is false and open does nothing', async () => {
    const user = userEvent.setup();
    render(<GoToWorkspaces />);
    expect(screen.getByRole('button', { name: 'Go to your workspaces' }).hasAttribute('disabled')).toBe(true);
    await user.click(screen.getByRole('button', { name: 'Go to your workspaces' }));
    expect(screen.queryByRole('menu')).toBeNull();
  });
});

describe('the sidebar groups', () => {
  // Every group is open on every page: the list scrolls between the fixed top row and footer.
  it.each([
    ['Inbox', '/'],
    ['Members', '/members'],
    ['Billing', '/billing'],
  ])('%s shows every group with its rows', (_page, route) => {
    cloud({ route });
    expect(groupLabels()).toEqual(['You', 'Policy', 'Team']);
    for (const label of ['Inbox', 'Machines', 'Approvals', 'Members']) expect(within(nav()).getByRole('link', { name: new RegExp(`^${label}`) })).toBeTruthy();
    for (const label of ['Governance', 'Audit']) expect(within(nav()).getByRole('button', { name: label })).toBeTruthy();
  });
});

/** The light theme's value of a token, from @openmoat/ui's tokens.css. */
const require = createRequire(import.meta.url);
const tokens = readFileSync(require.resolve('@openmoat/ui/tokens.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
function light(name: string): string {
  const block = /:root,\s*:root\[data-theme='light'\]\s*\{([^}]*)\}/.exec(tokens)?.[1] ?? '';
  const m = new RegExp(`${name}\\s*:\\s*([^;]+);`).exec(block);
  if (!m?.[1]) throw new Error(`no ${name} in the light theme`);
  return m[1].trim();
}

describe('the avatar palette', () => {
  it.each([
    ['Maya R.', '#1f7a4f'],
    ['Lena W.', '#7c3aed'],
    ['Arjun K.', '#0f6e8c'],
    ['Ravi S.', '#4b5563'],
    ['Sam O.', '#c2410c'],
    ['Priya N.', '#be123c'],
    ['CI', '#111827'],
  ])('%s is drawn in %s', (name, hex) => {
    expect(light(`--avatar-${avatarFill(name)}`)).toBe(hex);
  });
});

describe('organisation marks', () => {
  it.each([
    ['Acme Labs', '#0f6e8c'],
    ['Northwind', '#111827'],
  ])('markFill gives %s %s', (name, hex) => {
    expect(light(`--avatar-${markFill(name)}`)).toBe(hex);
  });

  it('a workspace with markTone "name" is drawn in its own fill; the default stays blue', () => {
    render(
      <>
        <WorkspaceMark workspace={{ ...ACME, markTone: 'name' }} />
        <WorkspaceMark workspace={{ ...NORTHWIND, markTone: 'name' }} />
        <WorkspaceMark workspace={ACME} />
      </>,
    );
    const [acme, northwind, plain] = [...document.querySelectorAll('.ws-mark')];
    expect(acme?.className).toBe(`ws-mark a${markFill('Acme Labs')}`);
    expect(northwind?.className).toBe(`ws-mark a${markFill('Northwind')}`);
    expect(plain?.className).toBe('ws-mark');
  });
});

describe('the host’s tabs of Findings', () => {
  const tabs = [{ path: 'repositories', label: 'Repositories' }];
  function Repositories() {
    return (
      <>
        <h1>Repository findings</h1>
        <FindingsTabs current="repositories" />
      </>
    );
  }

  it('Findings leads with the machines’ tab, then the host’s, each a link to its page', async () => {
    const user = userEvent.setup();
    cloud({ route: '/findings', findingsTabs: tabs, extraRoutes: [...HOST_PAGES, { path: 'findings/repositories', element: <Repositories /> }] });
    const nav = await screen.findByRole('navigation', { name: 'Findings from' });
    expect(within(nav).getByRole('link', { name: 'Machines' }).getAttribute('aria-current')).toBe('page');
    await user.click(within(nav).getByRole('link', { name: 'Repositories' }));
    expect(await screen.findByRole('heading', { name: 'Repository findings' })).toBeTruthy();
    const again = screen.getByRole('navigation', { name: 'Findings from' });
    expect(within(again).getByRole('link', { name: 'Repositories' }).getAttribute('aria-current')).toBe('page');
    expect(within(again).getByRole('link', { name: 'Machines' }).getAttribute('href')).toBe('/findings');
  });

  it('without host tabs, and always in local mode, Findings has none', async () => {
    cloud({ route: '/findings' });
    expect(await screen.findByRole('heading', { name: 'Findings' })).toBeTruthy();
    expect(screen.queryByRole('navigation', { name: 'Findings from' })).toBeNull();
  });

  it('local mode ignores a host’s tabs', async () => {
    renderConsole({ mode: 'local', route: '/findings', machineName: 'maya-mbp', data: sample({ scenario: 'personal' }), findingsTabs: tabs });
    expect(await screen.findByRole('heading', { name: 'Findings' })).toBeTruthy();
    expect(screen.queryByRole('navigation', { name: 'Findings from' })).toBeNull();
  });
});
