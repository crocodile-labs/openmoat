// The shell's three menus and the sidebar's footer control:
// - the workspace menu, from the footer: the workspace with its plan and members, Invite
//   team members, Workspace settings, "Switch workspace" (every workspace of the person,
//   with its live line and a tick on this one), Create workspace and Sign out;
// - the profile menu, from the avatar at the top right: the person, Account settings,
//   Documentation, Help and feedback, Theme, Switch account and Sign out;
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
import { avatarFill, markFill } from '../components/Parts';
import { externalHref, sameOriginHref } from '../lib/href';
import { cx } from '../lib/cx';
import { Icon } from './icons';
import type { IconName } from './icons';
import { shell } from './messages';
import type { ConsoleShellProps, ConsoleUser, ShellPermission, ThemeChoice, Workspace } from './types';
import type { MenuState } from './useMenu';

const w = shell.workspace;
/** At this many workspaces the list gets a filter field. */
export const FILTER_AT = 7;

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

function LiveLine({ workspace }: { readonly workspace: Workspace }) {
  if (workspace.live === undefined) return null;
  if (workspace.live === null) return <span className="ws-live">{w.liveFailed}</span>;
  const tone = workspace.live.tone ?? 'plain';
  return (
    <span className={cx('ws-live', tone === 'waiting' && 'waiting')}>
      {(tone === 'sign-in' || workspace.needsSso) && <Icon name="lock" size={12} />}
      {workspace.live.text}
    </span>
  );
}

/** A menu's separator. */
function Sep() {
  return <div className="shell-menu-div" role="separator" />;
}

/** Light, Dark or System: the label on its own line in full, the choice as a segmented control under it. */
function ThemeRow({ label, theme, onTheme }: { readonly label: string; readonly theme: ThemeChoice; readonly onTheme: (t: ThemeChoice) => void }) {
  const id = useId();
  const l = shell.local;
  const choices: readonly [ThemeChoice, string][] = [
    ['light', l.light],
    ['dark', l.dark],
    ['system', l.system],
  ];
  return (
    <li role="none" className="shell-menu-item static theme-row">
      <Icon name="moon" size={16} />
      <span className="theme-label" id={id}>
        {label}
      </span>
      <span role="group" aria-labelledby={id} className="seg">
        {choices.map(([value, text]) => (
          <button key={value} type="button" aria-pressed={theme === value} onClick={() => onTheme(value)}>
            {text}
          </button>
        ))}
      </span>
    </li>
  );
}

export type WorkspaceMenuProps = Pick<ConsoleShellProps, 'workspace' | 'workspaces' | 'onSwitchWorkspace' | 'onSsoStepUp' | 'user' | 'links' | 'permissions' | 'onSignOut' | 'onSwitchAccount'> & {
  readonly current: Workspace;
  readonly menu: MenuState;
  readonly placement: 'bottom' | 'beside';
};

export function WorkspaceMenu({ current, workspaces = [], onSwitchWorkspace, onSsoStepUp, user, links = {}, permissions, onSignOut, menu, placement }: WorkspaceMenuProps) {
  const navigate = useNavigate();
  const listId = useId();
  const [filter, setFilter] = useState('');
  const can = (p: ShellPermission): boolean => permissions === undefined || permissions.includes(p);
  const all = workspaces.some((x) => x.id === current.id) ? workspaces : [current, ...workspaces];
  const rows = all.flatMap((x) => {
    const to = sameOriginHref(x.href);
    return to === null ? [] : [{ ws: x, to }];
  });
  const shown = filter.trim() === '' ? rows : rows.filter((r) => r.ws.name.toLowerCase().includes(filter.trim().toLowerCase()));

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
    <div id={menu.menuId} className={cx('shell-menu', placement)} role="menu" tabIndex={-1} aria-label={w.menu} onKeyDown={menu.onKeyDown}>
      <div className="shell-menu-head">
        <WorkspaceMark workspace={current} size="lg" user={user} />
        <span className="grow ws-row-text">
          <span className="shell-menu-title">{current.name}</span>
          <span className="shell-menu-meta">{w.meta(current.plan, current.members)}</span>
        </span>
      </div>
      <Sep />
      <ul role="none">
        {can('members.manage') && <ActionRow icon="userplus" label={w.invite} href={links.invite} onSelect={undefined} close={menu.close} />}
        <ActionRow icon="settings" label={w.settings} href={links.settings} onSelect={undefined} close={menu.close} />
      </ul>
      <Sep />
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
                className="shell-menu-item"
                to={to}
                onClick={(e) => {
                  if (plainClick(e)) choose(ws, e);
                }}
              >
                <WorkspaceMark workspace={ws} size="sm" user={user} />
                <span className="ws-row-text">
                  <span>{ws.name}</span>
                  <LiveLine workspace={ws} />
                </span>
                {here && (
                  <span className="ws-tick">
                    <Icon name="check" size={14} strokeWidth={2} />
                  </span>
                )}
              </Link>
            </li>
          );
        })}
      </ul>
      <ul role="none">
        <ActionRow icon="plus" label={w.newWorkspace} href={links.newWorkspace} onSelect={undefined} close={menu.close} />
      </ul>
      {/* Sign out is the profile menu's when there is one (a `user`); here only without it. */}
      {user === undefined && (
        <>
          <Sep />
          <ul role="none">
            <ActionRow icon="logout" label={w.signOut} href={links.signOut} onSelect={onSignOut} close={menu.close} />
          </ul>
        </>
      )}
    </div>
  );
}

export type ProfileMenuProps = Pick<ConsoleShellProps, 'links' | 'onSignOut' | 'onSwitchAccount'> & {
  readonly user: ConsoleUser;
  readonly theme: ThemeChoice;
  readonly onTheme: (t: ThemeChoice) => void;
  readonly menu: MenuState;
};

/** The avatar's menu: the person, their settings, the docs and help, the theme, and signing out. */
export function ProfileMenu({ user, links = {}, onSignOut, onSwitchAccount, theme, onTheme, menu }: ProfileMenuProps) {
  const brand = useBrand();
  const p = shell.profile;
  const docs = externalHref(brand.docsUrl);
  const help = externalHref(brand.supportUrl);
  return (
    <div id={menu.menuId} className="shell-menu profile" role="menu" tabIndex={-1} aria-label={p.menu} onKeyDown={menu.onKeyDown}>
      <div className="shell-menu-head">
        <span className={`avatar md a${avatarFill(user.name)}`} aria-hidden="true">
          {user.initials}
        </span>
        <span className="grow ws-row-text">
          <span className="shell-menu-title">{user.name}</span>
          {user.email !== undefined && <span className="shell-menu-meta">{user.email}</span>}
        </span>
      </div>
      <Sep />
      <ul role="none">
        <ActionRow icon="user" label={p.account} href={links.account} onSelect={undefined} close={menu.close} />
        <ExternalRow href={docs} icon="page" label={p.docs} close={menu.close} />
        <ExternalRow href={help} icon="help" label={p.help} close={menu.close} />
        <ThemeRow label={p.theme} theme={theme} onTheme={onTheme} />
      </ul>
      <Sep />
      <ul role="none">
        <ActionRow icon="switch" label={p.switchAccount} href={links.switchAccount} onSelect={onSwitchAccount} close={menu.close} />
        <ActionRow icon="logout" label={p.signOut} href={links.signOut} onSelect={onSignOut} close={menu.close} />
      </ul>
    </div>
  );
}

/** The local console's menu: this machine, Appearance, Help, and how to stop. */
export function LocalMenu({ machine, theme, onTheme, menu, placement }: { readonly machine: string; readonly theme: ThemeChoice; readonly onTheme: (t: ThemeChoice) => void; readonly menu: MenuState; readonly placement: 'bottom' | 'beside' }) {
  const brand = useBrand();
  const l = shell.local;
  return (
    <div id={menu.menuId} className={cx('shell-menu', placement)} role="menu" tabIndex={-1} aria-label={l.menu} onKeyDown={menu.onKeyDown}>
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

/** The sidebar's footer: the workspace's mark, name and "plan · N members", or this machine. */
export function WorkspaceControl({ workspace, user, machine, menu }: { readonly workspace: Workspace | undefined; readonly user: ConsoleUser | undefined; readonly machine: string | null; readonly menu: MenuState }) {
  const label = machine !== null ? shell.local.control(machine) : shell.workspace.control(workspace?.name ?? '');
  return (
    <button id={menu.buttonId} type="button" className="ws-button" aria-haspopup="menu" aria-expanded={menu.open} aria-controls={menu.open ? menu.menuId : undefined} aria-label={label} aria-keyshortcuts="Meta+O Control+O" onClick={menu.toggle}>
      {machine !== null ? <MachineMark /> : workspace && <WorkspaceMark workspace={workspace} size="md" user={user} />}
      <span className="ws-name">
        <span className="ws-title">{machine ?? workspace?.name}</span>
        <span className="ws-sub">{machine !== null ? shell.local.sub : workspace ? w.meta(workspace.plan, workspace.members) : ''}</span>
      </span>
      <span className="ws-chev">
        <Icon name="chevud" size={14} />
      </span>
    </button>
  );
}
