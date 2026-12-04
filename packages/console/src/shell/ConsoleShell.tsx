// The console's frame (Console-* boards, Acct-1-1-SeatBanner): the sidebar with its five
// sections and the "Find…" box, and the 60px top bar with the workspace switcher and the
// person's initials. Local mode has no workspace switcher and no team-only entries.
//
// `<main key={location.pathname}>` remounts the screen on every path change: each screen
// starts fresh (its filters, its selection, its focus), and in Cloud a switch to another
// workspace's address never keeps the previous one's screen state.

import { useIsFetching } from '@tanstack/react-query';
import { Fragment, useCallback, useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import { NavLink, useLocation } from 'react-router';
import { useConsoleKeys, useShellInfo } from '../data/hooks';
import { useConsoleConfig, usePath } from '../lib/config';
import { Icon, Logo } from './Logo';
import { shell } from './messages';
import { navFor } from './nav';
import type { ExtraNavItem, NavEntry } from './nav';
import { ShellPalette } from './ShellPalette';
import { WorkspaceSwitcher } from './WorkspaceSwitcher';
import type { Workspace } from './WorkspaceSwitcher';

export type { Workspace, WorkspaceMarkTone } from './WorkspaceSwitcher';

export interface ConsoleUser {
  readonly name: string;
  readonly initials: string;
}

export interface ConsoleShellProps {
  /** The workspace on screen (Cloud mode); the switcher shows it and links to the others. */
  readonly workspace?: Workspace;
  /** Every workspace of the person, each a link to its own address. */
  readonly workspaces?: readonly Workspace[];
  /** Optional: told which workspace the person is switching to in this tab, before the navigation. */
  readonly onSwitchWorkspace?: (id: string) => void;
  readonly user?: ConsoleUser;
  readonly extraNav?: readonly ExtraNavItem[];
  /** Shown at the start of the top bar (a host's notice, the playground's "Sample data"). */
  readonly topBarStart?: ReactNode;
  readonly theme?: 'light' | 'dark';
  readonly onThemeChange?: (theme: 'light' | 'dark') => void;
  readonly children: ReactNode;
}

function NavItem({ entry, badge }: { readonly entry: NavEntry; readonly badge: number }) {
  const to = usePath();
  return (
    <NavLink to={to(entry.path)} end={entry.path === ''} className="nav-item">
      <Icon d={entry.icon} />
      <span className="nav-label">{entry.label}</span>
      {badge > 0 && (
        <span className="nav-badge" aria-label={shell.waitingBadge(badge)}>
          {badge}
        </span>
      )}
    </NavLink>
  );
}

function useTheme(theme: 'light' | 'dark' | undefined, onChange: ((t: 'light' | 'dark') => void) | undefined) {
  const [own, setOwn] = useState<'light' | 'dark'>(() => (document.documentElement.dataset['theme'] === 'dark' ? 'dark' : 'light'));
  const current = theme ?? own;
  const toggle = useCallback(() => {
    const next = current === 'dark' ? 'light' : 'dark';
    if (onChange) onChange(next);
    else {
      document.documentElement.dataset['theme'] = next;
      setOwn(next);
    }
  }, [current, onChange]);
  return [current, toggle] as const;
}

export function ConsoleShell({ workspace, workspaces = [], onSwitchWorkspace, user, extraNav = [], topBarStart, theme, onThemeChange, children }: ConsoleShellProps) {
  const { mode } = useConsoleConfig();
  const info = useShellInfo();
  const keys = useConsoleKeys();
  // Only this workspace's requests: a host's other queries on the same client do not count.
  const fetching = useIsFetching({ queryKey: keys.all() });
  const location = useLocation();
  const [collapsed, setCollapsed] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [current, toggleTheme] = useTheme(theme, onThemeChange);
  const sections = navFor(mode, extraNav);
  const waiting = info.data?.approvalsWaiting ?? 0;

  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      const target = e.target as HTMLElement | null;
      const typing = target !== null && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen(true);
      } else if (!typing && !e.metaKey && !e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        setPaletteOpen(true);
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, []);

  return (
    <div className="x app-shell" data-collapsed={collapsed || undefined}>
      <nav aria-label={shell.navLabel} className="side-nav">
        <div className="side-brand">
          <Logo />
          <span>{shell.brand}</span>
          <button type="button" className="icon-btn outline push" aria-label={collapsed ? shell.expand : shell.collapse} aria-pressed={collapsed} onClick={() => setCollapsed((c) => !c)}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
              <rect x="3" y="4" width="18" height="16" rx="2" />
              <path d="M9 4v16M15 10l-2 2 2 2" />
            </svg>
          </button>
        </div>
        <button type="button" className="find" onClick={() => setPaletteOpen(true)} aria-keyshortcuts="F Meta+K Control+K">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
            <circle cx="11" cy="11" r="7" />
            <path d="M20 20l-3.5-3.5" />
          </svg>
          <span>{shell.find}</span>
          <kbd className="kbd">{shell.findKey}</kbd>
        </button>
        {sections.map((s) => (
          <Fragment key={s.id}>
            <p className="nav-sec">{s.name}</p>
            {s.entries.map((e) => (
              <NavItem key={e.id} entry={e} badge={e.id === 'approvals' ? waiting : 0} />
            ))}
          </Fragment>
        ))}
      </nav>
      <div className="app-body">
        <header className="top-bar">
          {fetching > 0 && <span className="topbar-progress" role="progressbar" aria-label={shell.loadingData} />}
          <span className="sm">{topBarStart}</span>
          <button type="button" className="icon-btn push" aria-label={current === 'dark' ? shell.lightTheme : shell.darkTheme} onClick={toggleTheme}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
              <path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z" />
            </svg>
          </button>
          {mode === 'cloud' && workspace && <WorkspaceSwitcher current={workspace} workspaces={workspaces} {...(onSwitchWorkspace ? { onSwitch: onSwitchWorkspace } : {})} />}
          {user && (
            <span className="avatar" role="img" aria-label={user.name}>
              {user.initials}
            </span>
          )}
        </header>
        <main className="main" key={location.pathname}>
          {children}
        </main>
      </div>
      <ShellPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} enrolCommand={info.data?.enrolCommand ?? null} sections={sections} />
    </div>
  );
}
