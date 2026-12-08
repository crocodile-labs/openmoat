// The shell's host options for Cloud: a breadcrumb without the workspace, the banner
// strip under the top bar, the workspace menu opened from a page, the sidebar's open
// sections, and the avatar and organisation-mark fills. Each is optional: a host that passes none gets the shell as before.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { Link } from 'react-router';
import { WorkspaceMark, avatarFill, markFill, useTrail, useWorkspaceMenu } from '../src';
import type { ConsoleAppProps, ExtraRoute } from '../src';
import { navFor } from '../src';
import { openSectionsFor, NAV_ROW_H, NAV_SECTION_H, SIDEBAR_CHROME_H } from '../src/shell/nav';
import { ACME, CONTOSO, LINKS, MAYA, NORTHWIND, renderConsole, sample } from './helpers';

const nav = (): HTMLElement => screen.getByRole('navigation', { name: 'Workspace' });
const crumbs = (): HTMLElement => screen.getByRole('navigation', { name: 'Breadcrumb' });
const openSections = (): string[] =>
  [...nav().querySelectorAll('.nav-sec')].filter((b) => b.getAttribute('aria-expanded') === 'true').map((b) => b.querySelector('span')?.textContent ?? '');

let height = window.innerHeight;
function windowHeight(h: number): void {
  height = window.innerHeight;
  Object.defineProperty(window, 'innerHeight', { configurable: true, value: h });
}
afterEach(() => {
  Object.defineProperty(window, 'innerHeight', { configurable: true, value: height });
});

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
    expect(within(crumbs()).queryByText('Acme Labs')).toBeNull();
  });

  it('left out, a host trail still starts at the workspace, as before', async () => {
    cloud({ route: '/members/requests', extraRoutes: [{ path: 'members/requests', element: <h1>Join requests</h1>, breadcrumb: [{ text: 'Members', to: 'members' }, { text: 'Join requests' }] }] });
    expect(await screen.findByRole('heading', { name: 'Join requests' })).toBeTruthy();
    expect(crumbs().textContent).toBe('Acme Labs/Members/Join requests');
  });

  it('a page sets it with useTrail(trail, "full"); leaving the page gives the workspace back', async () => {
    const user = userEvent.setup();
    function Account() {
      useTrail([{ text: 'Settings' }, { text: 'Notifications' }], 'full');
      return <Link to="/">Back to the inbox</Link>;
    }
    cloud({ route: '/account', extraRoutes: [{ path: 'account', element: <Account /> }] });
    expect(await screen.findByRole('link', { name: 'Back to the inbox' })).toBeTruthy();
    expect(crumbs().textContent).toBe('Settings/Notifications');
    await user.click(screen.getByRole('link', { name: 'Back to the inbox' }));
    expect(crumbs().textContent).toBe('Acme Labs/Inbox');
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

describe('opening the workspace menu from a page', () => {
  function GoToWorkspaces() {
    const menu = useWorkspaceMenu();
    return (
      <button type="button" disabled={!menu.available} onClick={menu.open}>
        Go to your workspaces
      </button>
    );
  }

  it('useWorkspaceMenu().open() opens the workspace menu; Escape closes it and gives focus back to the page’s button', async () => {
    const user = userEvent.setup();
    cloud({ route: '/no-access', extraRoutes: [{ path: 'no-access', element: <GoToWorkspaces /> }] });
    const go = await screen.findByRole('button', { name: 'Go to your workspaces' });
    expect(go.hasAttribute('disabled')).toBe(false);
    await user.click(go);
    const menu = screen.getByRole('menu', { name: 'Workspace menu' });
    expect(within(menu).getAllByRole('menuitemradio').map((r) => r.textContent)).toEqual([
      'MRPersonalnothing waiting',
      'AAcme Labs2 waiting for you',
      'NNorthwindneeds company sign-in',
      'CContosoread-only',
    ]);
    expect(screen.getByRole('button', { name: /^Workspace: Acme Labs/ }).getAttribute('aria-expanded')).toBe('true');
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(go);
  });

  it('the control itself still gives focus back to the control', async () => {
    const user = userEvent.setup();
    cloud();
    const control = screen.getByRole('button', { name: /^Workspace: Acme Labs/ });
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

describe('the open sections', () => {
  // The sections each page opens with at 1440×900.
  it.each([
    ['Inbox', '/', ['Home', 'Observe', 'Control']],
    ['Members', '/members', ['Home', 'Observe', 'Identity & access']],
    ['Billing', '/billing', ['Home', 'Observe', 'Settings']],
  ])('%s at 1440×900 opens its sections', async (_page, route, open) => {
    windowHeight(900);
    cloud({ route });
    expect(openSections()).toEqual(open);
  });

  it('Personal inbox at 1440×900 opens its sections', () => {
    windowHeight(900);
    cloud({ workspace: MAYA, data: sample({ scenario: 'personal' }) });
    expect(openSections()).toEqual(['Home', 'Observe', 'Control']);
  });

  it('a browser window on a 900px screen (790px inside) keeps Observe open on Members and Billing', () => {
    windowHeight(790);
    const { unmount } = cloud({ route: '/members' });
    expect(openSections()).toEqual(['Home', 'Observe', 'Identity & access']);
    unmount();
    cloud({ route: '/billing' });
    expect(openSections()).toEqual(['Home', 'Observe', 'Settings']);
  });

  it('a shorter window still folds by height: Control first; Home, Observe and the page’s section hold', () => {
    const sections = navFor('cloud', [], { kind: 'team', plan: 'Teams' });
    const budget = (h: number): number => h - SIDEBAR_CHROME_H;
    expect([...openSectionsFor(sections, 'inbox', 'home', budget(900))]).toEqual(['home', 'observe', 'control']);
    expect([...openSectionsFor(sections, 'inbox', 'home', budget(790))]).toEqual(['home', 'observe']);
    expect([...openSectionsFor(sections, 'members', 'identity', budget(500))]).toEqual(['home', 'observe', 'identity']);
    // The sidebar's sizes: a row is 31px with its gap, a section label 44px.
    expect([NAV_ROW_H, NAV_SECTION_H, SIDEBAR_CHROME_H]).toEqual([31, 44, 128]);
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
