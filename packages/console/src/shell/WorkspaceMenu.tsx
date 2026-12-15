// The shell's four menus and the sidebar's footer control:
// - the workspace menu, from the footer: the workspace and its members, Invite team
//   members, Team settings and Sign out;
// - the switcher, from the workspace's name at the top left: "Workspaces" (every workspace
//   of the person, with its plan and members and a tick on this one), then New workspace
//   when the host links it (Cloud: Owners and Admins);
// - the profile menu, from the avatar at the top right: the person, Profile and Settings;
// - the local console's menu, from the same footer: this machine, Appearance, Help and
//   how to stop. There is no workspace, person or team there.
//
// Each workspace row is a link to the workspace's own address, so ⌘-click opens it in a
// new tab; ⌘1–9 jumps to the first nine. A row that needs company sign-in calls the
// host's `onSsoStepUp` on a plain click. Every address comes from the host and is
// kept only when it stays in the host's origin.

import { useEffect, useId, useState } from 'react';
import type { MouseEvent } from 'react';
import { Link, useNavigate } from 'react-router';
import { useBrand } from '../brand';
import { markFill } from '../components/Parts';
import { SubMenu } from '../components/SubMenu';
import { externalHref, sameOriginHref } from '../lib/href';
import { cx } from '../lib/cx';
import { Icon } from './icons';
import type { IconName } from './icons';
import { shell } from './messages';
import type { ConsoleShellProps, ConsoleUser, ShellPermission, ThemeChoice, Workspace } from './types';
import type { MenuState } from './useMenu';

const w = shell.workspace;
/** The shortcut that opens the switcher (Cloud) or this machine's menu (local), as `aria-keyshortcuts` says it. */
export const SHORTCUT_O = 'Meta+O Control+O';
/** At this many workspaces the list gets a filter field. */
export const FILTER_AT = 7;

/** The shell's own mark of a workspace: its first letter on a quiet square. */
function ShellMark({ workspace, size }: { readonly workspace: Workspace; readonly size: 'md' | 'ml' | 'xl' }) {
  return (
    <span className={cx('ws-mark plain', size)} aria-hidden="true">
      {workspace.name.slice(0, 1).toUpperCase()}
    </span>
  );
}

/** A workspace's mark for a host's own pages, in its tone; a Personal workspace's is round, with the person's initials. */
export function WorkspaceMark({ workspace, size = 'sm', user }: { readonly workspace: Workspace; readonly size?: 'sm' | 'md' | 'lg'; readonly user?: ConsoleUser | undefined }) {
  const personal = workspace.kind === 'personal';
  const tone = personal ? undefined : workspace.markTone;
  const letters = personal && user ? user.initials : workspace.name.slice(0, 1).toUpperCase();
  const fill = tone === 'name' ? `a${markFill(workspace.name)}` : tone !== undefined && tone !== 'info' && tone;
  return (
    <span className={cx('ws-mark', size !== 'sm' && size, personal && 'personal', fill)} aria-hidden="true">
      {letters}
    </span>
  );
}

function MachineMark({ size = 'md' }: { readonly size?: 'md' | 'lg' }) {
  return (
    <span className={cx('ws-mark machine', size)} aria-hidden="true">
      <Icon name="machine" size={size === 'lg' ? 18 : 14} />
    </span>
  );
}

/** A plain left click, with no key held: the one that navigates in this tab. */
function plainClick(e: MouseEvent): boolean {
  return !e.defaultPrevented && e.button === 0 && !e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey;
}

function MenuLink({ to, icon, label, onNavigate }: { readonly to: string; readonly icon: IconName; readonly label: string; readonly onNavigate: () => void }) {
  return (
    <li role="none">
      <Link role="menuitem" className="shell-menu-item" to={to} onClick={(e) => plainClick(e) && onNavigate()}>
        <Icon name={icon} size={16} />
        <span className="grow">{label}</span>
      </Link>
    </li>
  );
}

function MenuButton({ icon, label, onSelect }: { readonly icon: IconName; readonly label: string; readonly onSelect: () => void }) {
  return (
    <li role="none">
      <button type="button" role="menuitem" className="shell-menu-item" onClick={onSelect}>
        <Icon name={icon} size={16} />
        <span className="grow">{label}</span>
      </button>
    </li>
  );
}

/** A row to another site (the docs): opens in a new tab. */
function ExternalRow({ href, icon, label, close }: { readonly href: string | null; readonly icon: IconName; readonly label: string; readonly close: (focus?: boolean) => void }) {
  if (href === null) return null;
  return (
    <li role="none">
      <a role="menuitem" className="shell-menu-item" href={href} target="_blank" rel="noopener noreferrer" onClick={() => close(false)}>
        <Icon name={icon} size={16} />
        <span className="grow">{label}</span>
      </a>
    </li>
  );
}

/** A row that is a link (same-origin `href`) or a button (`onSelect`); nothing when it has neither. */
function ActionRow({ icon, label, href, onSelect, close }: { readonly icon: IconName; readonly label: string; readonly href: string | undefined; readonly onSelect: (() => void) | undefined; readonly close: (focus?: boolean) => void }) {
  if (onSelect) {
    return (
      <MenuButton
        icon={icon}
        label={label}
        onSelect={() => {
          close(false);
          onSelect();
        }}
      />
    );
  }
  const to = sameOriginHref(href);
  return to === null ? null : <MenuLink to={to} icon={icon} label={label} onNavigate={() => close(false)} />;
}

/** A menu's separator. */
function Sep() {
  return <div className="shell-menu-div" role="separator" />;
}

/** One row, "Appearance  System ›", that opens a sub-menu of Light, Dark and System. */
function ThemeRow({ label, theme, onTheme }: { readonly label: string; readonly theme: ThemeChoice; readonly onTheme: (t: ThemeChoice) => void }) {
  const l = shell.local;
  const names: Record<ThemeChoice, string> = { light: l.light, dark: l.dark, system: l.system };
  const order: readonly ThemeChoice[] = ['light', 'dark', 'system'];
  return (
    <li role="none">
      <SubMenu
        icon="moon"
        label={label}
        value={names[theme]}
        side="end"
        items={order.map((value) => ({ key: value, label: names[value], checked: theme === value, onSelect: () => onTheme(value) }))}
      />
    </li>
  );
}

export type WorkspaceMenuProps = Pick<ConsoleShellProps, 'links' | 'permissions' | 'onSignOut'> & {
  readonly current: Workspace;
  readonly menu: MenuState;
  readonly placement: 'bottom' | 'beside';
};

/** The footer's menu: the workspace and its members, Invite team members, Team settings and Sign out. */
export function WorkspaceMenu({ current, links = {}, permissions, onSignOut, menu, placement }: WorkspaceMenuProps) {
  const can = (p: ShellPermission): boolean => permissions === undefined || permissions.includes(p);
  return (
    <div id={menu.menuId} className={cx('shell-menu', placement)} role="menu" tabIndex={-1} aria-label={w.menu} onKeyDown={menu.onKeyDown} {...menu.presence}>
      <div className="shell-menu-head">
        <ShellMark workspace={current} size="xl" />
        <span className="grow ws-row-text">
          <span className="shell-menu-title">{current.name}</span>
          {current.members !== undefined && <span className="shell-menu-meta">{w.members(current.members)}</span>}
        </span>
      </div>
      <Sep />
      <ul role="none">
        {can('members.manage') && <ActionRow icon="userplus" label={w.invite} href={links.invite} onSelect={undefined} close={menu.close} />}
        <ActionRow icon="settings" label={w.settings} href={links.settings} onSelect={undefined} close={menu.close} />
      </ul>
      <Sep />
      <ul role="none">
        <ActionRow icon="logout" label={w.signOut} href={links.signOut} onSelect={onSignOut} close={menu.close} />
      </ul>
    </div>
  );
}

export type WorkspaceSwitcherProps = Pick<ConsoleShellProps, 'workspaces' | 'onSwitchWorkspace' | 'onSsoStepUp' | 'links'> & {
  readonly current: Workspace;
  readonly menu: MenuState;
};

/** The top bar's switcher: every workspace with its plan and members, a tick on this one, and New workspace. */
export function WorkspaceSwitcher({ current, workspaces = [], onSwitchWorkspace, onSsoStepUp, links = {}, menu }: WorkspaceSwitcherProps) {
  const navigate = useNavigate();
  const listId = useId();
  const [filter, setFilter] = useState('');
  const all = workspaces.some((x) => x.id === current.id) ? workspaces : [current, ...workspaces];
  const rows = all.flatMap((x) => {
    const to = sameOriginHref(x.href);
    return to === null ? [] : [{ ws: x, to }];
  });
  const shown = filter.trim() === '' ? rows : rows.filter((r) => r.ws.name.toLowerCase().includes(filter.trim().toLowerCase()));
  const newWorkspace = sameOriginHref(links.newWorkspace);

  const choose = (ws: Workspace, e: MouseEvent | null): boolean => {
    if (ws.needsSso && onSsoStepUp) {
      e?.preventDefault();
      menu.close(false);
      onSsoStepUp(ws.id);
      return false;
    }
    onSwitchWorkspace?.(ws.id);
    menu.close(false);
    return true;
  };

  // ⌘1–9 (Ctrl on other systems) jumps to the first nine workspaces while the menu is open.
  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (!(e.metaKey || e.ctrlKey) || !/^[1-9]$/.test(e.key)) return;
      const row = shown[Number(e.key) - 1];
      if (!row) return;
      e.preventDefault();
      if (choose(row.ws, null)) void navigate(row.to);
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  });

  return (
    <div id={menu.menuId} className="shell-menu switcher" role="menu" tabIndex={-1} aria-label={w.switcher} onKeyDown={menu.onKeyDown} {...menu.presence}>
      <div className="shell-menu-label" id={listId}>
        {w.list}
      </div>
      {rows.length >= FILTER_AT && (
        <input className="in ws-filter" type="search" aria-label={w.filter} placeholder={w.filter} value={filter} onChange={(e) => setFilter(e.target.value)} />
      )}
      <ul role="group" aria-labelledby={listId}>
        {shown.map(({ ws, to }) => {
          const here = ws.id === current.id;
          return (
            <li key={ws.id} role="none">
              <Link
                role="menuitemradio"
                aria-checked={here}
                className="shell-menu-item ws-row"
                to={to}
                onClick={(e) => {
                  if (plainClick(e)) choose(ws, e);
                }}
              >
                <ShellMark workspace={ws} size="ml" />
                <span className="ws-row-text">
                  <span className="ws-row-name">{ws.name}</span>
                  <span className="ws-row-meta">
                    {ws.needsSso === true && <Icon name="lock" size={12} />}
                    {w.meta(ws.plan, ws.members)}
                    {ws.needsSso === true && <span className="sr-only">{`, ${w.needsSso}`}</span>}
                  </span>
                </span>
                {here && (
                  <span className="ws-tick">
                    <Icon name="check" size={16} strokeWidth={2} />
                  </span>
                )}
              </Link>
            </li>
          );
        })}
      </ul>
      {newWorkspace !== null && (
        <>
          <Sep />
          <ul role="none">
            <MenuLink to={newWorkspace} icon="plus" label={w.newWorkspace} onNavigate={() => menu.close(false)} />
          </ul>
        </>
      )}
    </div>
  );
}

export type ProfileMenuProps = Pick<ConsoleShellProps, 'links'> & {
  readonly user: ConsoleUser;
  readonly menu: MenuState;
};

/** The avatar's menu: the person, then Profile and Settings. Signing out is the workspace menu's. */
export function ProfileMenu({ user, links = {}, menu }: ProfileMenuProps) {
  const p = shell.profile;
  return (
    <div id={menu.menuId} className="shell-menu profile" role="menu" tabIndex={-1} aria-label={p.menu} onKeyDown={menu.onKeyDown} {...menu.presence}>
      <div className="shell-menu-head">
        <span className="avatar" aria-hidden="true">
          {user.initials}
        </span>
        <span className="grow ws-row-text">
          <span className="shell-menu-title">{user.name}</span>
          {user.email !== undefined && <span className="shell-menu-meta">{user.email}</span>}
        </span>
      </div>
      <ul role="none">
        <ActionRow icon="user" label={p.profile} href={links.account} onSelect={undefined} close={menu.close} />
        <ActionRow icon="settings" label={p.settings} href={links.settings} onSelect={undefined} close={menu.close} />
      </ul>
    </div>
  );
}

/** The local console's menu: this machine, Appearance, Help, and how to stop. */
export function LocalMenu({ machine, theme, onTheme, menu, placement }: { readonly machine: string; readonly theme: ThemeChoice; readonly onTheme: (t: ThemeChoice) => void; readonly menu: MenuState; readonly placement: 'bottom' | 'beside' }) {
  const brand = useBrand();
  const l = shell.local;
  return (
    <div id={menu.menuId} className={cx('shell-menu', placement)} role="menu" tabIndex={-1} aria-label={l.menu} onKeyDown={menu.onKeyDown} {...menu.presence}>
      <div className="shell-menu-head">
        <MachineMark size="lg" />
        <span className="grow ws-row-text">
          <span className="shell-menu-title">{machine}</span>
          <span className="shell-menu-meta">{l.sub}</span>
        </span>
      </div>
      <Sep />
      <ul role="none">
        <ThemeRow label={l.appearance} theme={theme} onTheme={onTheme} />
        <ExternalRow href={externalHref(brand.docsUrl)} icon="help" label={l.help} close={menu.close} />
      </ul>
      <Sep />
      <div className="shell-menu-item static">
        <Icon name="stop" size={16} />
        <span className="grow">{l.stop}</span>
        <span className="shell-menu-meta">{l.stopHow}</span>
      </div>
    </div>
  );
}

/** "Admin · 1 h 12 min left · End now", counting down; nothing once it has ended. */
export function ElevationLine({ role, left, onEnd }: { readonly role: string; readonly left: number; readonly onEnd: () => void }) {
  if (left <= 0) return null;
  const minutes = Math.ceil(left / 60_000);
  const time = shell.elevation.hours(Math.floor(minutes / 60), minutes % 60);
  return (
    <div className="elev-line" role="status" aria-label={shell.elevation.label(role, time)}>
      <Icon name="clock" size={14} />
      <span>
        <b>{role}</b> · <span className="num">{shell.elevation.left(time)}</span>
      </span>
      <button type="button" onClick={onEnd}>
        {shell.elevation.endNow}
      </button>
    </div>
  );
}

/** The sidebar's footer: the workspace's mark and name, or this machine, its name and "read-only". */
export function WorkspaceControl({ workspace, machine, menu, rail }: { readonly workspace: Workspace | undefined; readonly machine: string | null; readonly menu: MenuState; readonly rail: boolean }) {
  const label = machine !== null ? shell.local.control(machine) : shell.workspace.control(workspace?.name ?? '');
  const mark = machine !== null ? <MachineMark /> : workspace && <ShellMark workspace={workspace} size="md" />;
  return (
    <button id={menu.buttonId} type="button" className={rail ? 'rail-btn ws' : 'ws-button'} aria-haspopup="menu" aria-expanded={menu.open} aria-controls={menu.open ? menu.menuId : undefined} aria-label={label} aria-keyshortcuts={machine !== null ? SHORTCUT_O : undefined} onClick={menu.toggle}>
      {mark}
      {!rail && (
        <>
          <span className="ws-name">
            <span className="ws-title">{machine ?? workspace?.name}</span>
            {machine !== null && <span className="ws-sub">{shell.local.sub}</span>}
          </span>
          <span className="ws-chev">
            <Icon name="chevd" size={14} />
          </span>
        </>
      )}
    </button>
  );
}
