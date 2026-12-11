// The console's frame. The sidebar is 232px and white: a fixed 56px top row with the
// product's mark and name and the collapse button; the page list in flat groups (the
// daily pages, then Observe, Control and Workspace under 12px labels), which alone
// scrolls, a thin line showing under the top row once it has; and a fixed footer with
// the workspace (its mark, name, plan and members) that opens the workspace menu.
// Collapsed, it is a rail of icons, each with its name for screen readers and as a tip.
// The 56px top bar holds the breadcrumb, the page's quiet actions, "Search ⌘K", New, the
// bell and the person's avatar, which opens the profile menu. The host's optional
// `banner` runs full width under the top bar. A page opens the workspace menu with
// `useWorkspaceMenu().open()`.
//
// Local mode keeps the same frame: the footer names this machine and its menu holds
// Appearance, Help and how to stop; there is no bell, New, avatar or workspace list.
//
// Keyboard: a skip link leads to the page; ⌘K (Ctrl+K) opens the palette, ⌘\ collapses
// or expands the sidebar, ⌘O opens the workspace menu, Escape closes what is open and
// gives focus back to its opener.
//
// `<main key={screenKey}>` remounts the screen when the screen changes: each screen starts
// fresh (its filters, its selection, its focus). The key is the cache scope (the
// organisation) plus the path inside the console's mount, not the whole address: a host
// that forwards one workspace's old address to its new one keeps the screen, while
// another organisation's scope always starts it afresh.

import { useIsFetching } from '@tanstack/react-query';
import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { MouseEvent } from 'react';
import { Link, NavLink, useLocation } from 'react-router';
import { useBrand } from '../brand';
import { PageChromeContext, avatarFill } from '../components/Parts';
import type { BreadcrumbMode, Crumb } from '../components/Parts';
import { useConsoleKeys, useShellInfo, useThisMachine } from '../data/hooks';
import type { ShellInfo } from '../data/types';
import { cx } from '../lib/cx';
import { useConsoleConfig, useNow, usePath } from '../lib/config';
import { sameOriginHref } from '../lib/href';
import { Icon } from './icons';
import { shell } from './messages';
import { activeEntry, navFor, visibleEntries } from './nav';
import type { NavEntry, NavSection } from './nav';
import { NewMenu, useNewItems } from './NewMenu';
import { ShellPalette } from './ShellPalette';
import type { ConsoleShellProps, NavBadge, ThemeChoice } from './types';
import { useMenu } from './useMenu';
import { WorkspaceMenuContext } from './menuControl';
import { ElevationLine, LocalMenu, ProfileMenu, WorkspaceControl, WorkspaceMark, WorkspaceMenu } from './WorkspaceMenu';

export type { ConsoleShellProps, ConsoleUser, NavBadge, ShellElevation, ShellLinks, ShellPermission, ThemeChoice, Workspace, WorkspaceLive, WorkspaceMarkTone } from './types';

function applyTheme(choice: ThemeChoice): void {
  const dark = choice === 'dark' || (choice === 'system' && typeof window.matchMedia === 'function' && window.matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset['theme'] = dark ? 'dark' : 'light';
}

function useTheme(theme: ThemeChoice | undefined, onChange: ((t: ThemeChoice) => void) | undefined) {
  const [own, setOwn] = useState<ThemeChoice>(() => {
    const t = document.documentElement.dataset['theme'];
    return t === 'dark' || t === 'light' ? t : 'system';
  });
  const current = theme ?? own;
  const choose = useCallback(
    (next: ThemeChoice) => {
      if (onChange) onChange(next);
      else {
        applyTheme(next);
        setOwn(next);
      }
    },
    [onChange],
  );
  return [current, choose] as const;
}

function Badge({ badge }: { readonly badge: NavBadge | undefined }) {
  if (!badge || badge.count <= 0) return null;
  return (
    <span className={cx('nav-badge num', badge.waiting && 'wait')} aria-label={badge.waiting ? shell.waitingBadge(badge.count) : shell.countBadge(badge.count)}>
      {badge.count}
    </span>
  );
}

/** Whether a row's link matches only its own path (the Inbox, Analytics with Usage under it). */
function exact(e: NavEntry): boolean {
  return e.path === '' || e.path === 'analytics';
}

function NavRow({ entry, badge }: { readonly entry: NavEntry; readonly badge: NavBadge | undefined }) {
  const to = usePath();
  return (
    <NavLink to={to(entry.path)} end={exact(entry)} className={cx('nav-item', entry.sub && 'nav-sub')}>
      {!entry.sub && <Icon d={entry.icon} size={16} />}
      <span className="nav-label">{entry.label}</span>
      {entry.planTag !== undefined ? (
        <span className="nav-tag" title={shell.planTag(entry.planTag)}>
          {entry.planTag}
        </span>
      ) : (
        <Badge badge={badge} />
      )}
    </NavLink>
  );
}

/** One group: its 12px label (none on the first) and its rows. */
function NavGroup({ section, activeId, badges }: { readonly section: NavSection; readonly activeId: string | null; readonly badges: Readonly<Record<string, NavBadge>> }) {
  const id = useId();
  const labelled = section.unlabelled !== true;
  return (
    <div className="nav-group" role="group" {...(labelled ? { 'aria-labelledby': id } : { 'aria-label': section.name })}>
      {labelled && (
        <p className="nav-group-label" id={id}>
          {section.name}
        </p>
      )}
      {visibleEntries(section, activeId).map((e) => (
        <NavRow key={e.id} entry={e} badge={badges[e.id]} />
      ))}
    </div>
  );
}

function NavSkeleton() {
  return (
    <div role="status" aria-label={shell.loadingNav}>
      {[5, 6, 5].map((rows, s) => (
        <div key={s} className="nav-group">
          <div className="nav-skel sec">
            <span className="skel short" />
          </div>
          {Array.from({ length: rows }, (_, i) => (
            <div key={i} className="nav-skel">
              <span className="skel icon" />
              <span className="skel" />
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

/**
 * The amber Approvals badge alerts only people who can answer: every held call where the
 * console relays answers; otherwise (approvals v1, read-only until the relay) only the
 * signed-in person's own calls, which they answer at their own terminal. The local
 * console is one person's machine: every call there is theirs.
 */
function approvalsBadgeCount(info: ShellInfo | undefined, local: boolean, relay: boolean): number {
  if (info === undefined) return 0;
  if (local || relay) return info.approvalsWaiting;
  return info.approvalsOwn ?? 0;
}

/** Whether the page list has scrolled: the top row then draws its line. */
function useScrolled() {
  const [scrolled, setScrolled] = useState(false);
  const onScroll = useCallback((e: { readonly currentTarget: HTMLElement }) => setScrolled(e.currentTarget.scrollTop > 0), []);
  return [scrolled, onScroll] as const;
}

export function ConsoleShell(props: ConsoleShellProps) {
  const { workspace, user, links = {}, permissions, bellCount, onOpenNotifications, elevation, navLoading = false, hiddenNav, navBadges, extraNav = [], machineName, topBarActions, topBarStart, banner, theme, onThemeChange, onSignOut, onSwitchAccount, children } = props;
  const { mode, base, capabilities } = useConsoleConfig();
  const brand = useBrand();
  const info = useShellInfo();
  const keys = useConsoleKeys();
  // Only this workspace's requests: a host's other queries on the same client do not count.
  const fetching = useIsFetching({ queryKey: keys.all() });
  const location = useLocation();
  const to = usePath();
  const now = useNow(1000);
  const rootRef = useRef<HTMLDivElement>(null);
  const toggleRef = useRef<HTMLButtonElement>(null);
  const mainId = useId();
  const moveFocusToToggle = useRef(false);
  const [collapsed, setCollapsed] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [scrolled, onNavScroll] = useScrolled();
  const [themeNow, chooseTheme] = useTheme(theme, onThemeChange);
  const wsMenu = useMenu();
  const newMenu = useMenu();
  const profileMenu = useMenu();
  // A page's quiet actions render into this slot; its trail replaces the nav row's name.
  const [slot, setSlot] = useState<HTMLSpanElement | null>(null);
  const [trail, setTrailState] = useState<{ readonly crumbs: readonly Crumb[] | null; readonly mode: BreadcrumbMode }>({ crumbs: null, mode: 'after-workspace' });
  const setTrail = useCallback((crumbs: readonly Crumb[] | null, mode: BreadcrumbMode = 'after-workspace') => setTrailState({ crumbs, mode }), []);
  const chrome = useMemo(() => ({ slot, setTrail }), [slot, setTrail]);
  const local = mode === 'local';
  const thisMachine = useThisMachine(local && machineName === undefined);
  const machine = local ? (machineName ?? thisMachine.data ?? shell.local.fallbackName) : null;

  const sections = navFor(mode, extraNav, {
    kind: workspace?.kind ?? 'team',
    ...(workspace ? { plan: workspace.plan } : {}),
    capabilities,
    ...(hiddenNav ? { hidden: hiddenNav } : {}),
  });
  const path = location.pathname.slice(base.length).replace(/^\/+|\/+$/g, '');
  const active = activeEntry(sections, path);
  const activeId = active?.entry.id ?? null;
  const left = elevation ? elevation.endsAt - now : 0;
  const elevated = elevation !== undefined && elevation !== null && left > 0;
  const badges: Record<string, NavBadge> = {
    inbox: { count: info.data?.inbox ?? 0 },
    approvals: { count: approvalsBadgeCount(info.data, local, capabilities.answerApprovals), waiting: true },
    ...navBadges,
  };
  const newItems = useNewItems(links, permissions);
  const screenKey = `${JSON.stringify(keys.all())}/${path}`;
  const bellHref = sameOriginHref(links.notifications);
  const showBell = !local && (bellHref !== null || onOpenNotifications !== undefined);
  const hasMenu = local || workspace !== undefined;
  const profileUser = local ? undefined : user;

  // The brand's colours, written onto this wrapper as tokens: everything inside reads them.
  useLayoutEffect(() => {
    const el = rootRef.current;
    if (!el) return;
    const set = Object.entries(brand.tokens);
    for (const [token, value] of set) el.style.setProperty(token, value);
    return () => {
      for (const [token] of set) el.style.removeProperty(token);
    };
  }, [brand.tokens]);

  const toggleCollapsed = useCallback(() => {
    moveFocusToToggle.current = document.activeElement === toggleRef.current;
    setCollapsed((c) => !c);
  }, [setCollapsed]);
  useEffect(() => {
    if (moveFocusToToggle.current) toggleRef.current?.focus();
    moveFocusToToggle.current = false;
  }, [collapsed]);

  const { show: showWsMenu } = wsMenu;
  const wsMenuControl = useMemo(() => ({ available: hasMenu, open: () => (hasMenu ? showWsMenu() : undefined) }), [hasMenu, showWsMenu]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey) return;
      const k = e.key.toLowerCase();
      if (k === 'k') {
        e.preventDefault();
        setPaletteOpen(true);
      } else if (k === '\\') {
        e.preventDefault();
        toggleCollapsed();
      } else if (k === 'o' && hasMenu) {
        e.preventDefault();
        showWsMenu();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [toggleCollapsed, showWsMenu, hasMenu]);

  const menuPlacement = collapsed ? 'beside' : 'bottom';
  const menu = !wsMenu.mounted ? null : local ? (
    <LocalMenu machine={machine ?? ''} theme={themeNow} onTheme={chooseTheme} menu={wsMenu} placement={menuPlacement} />
  ) : workspace ? (
    <WorkspaceMenu {...props} current={workspace} menu={wsMenu} placement={menuPlacement} />
  ) : null;

  const bellLabel = shell.notifications(bellCount ?? 0);
  const bellDot = bellCount !== undefined && bellCount > 0 ? <span className="top-dot" aria-hidden="true" /> : null;
  const bell = !showBell ? null : bellHref !== null ? (
    <Link
      className="top-icon"
      to={bellHref}
      aria-label={bellLabel}
      onClick={(e) => {
        if (onOpenNotifications && e.button === 0 && !e.metaKey && !e.ctrlKey && !e.shiftKey) {
          e.preventDefault();
          onOpenNotifications();
        }
      }}
    >
      <Icon name="bell" />
      {bellDot}
    </Link>
  ) : (
    <button type="button" className="top-icon" aria-label={bellLabel} onClick={onOpenNotifications}>
      <Icon name="bell" />
      {bellDot}
    </button>
  );

  const skipToMain = (e: MouseEvent<HTMLAnchorElement>): void => {
    const main = document.getElementById(mainId);
    if (main === null) return;
    e.preventDefault();
    main.focus();
  };

  const footer = hasMenu && (
    <div className="ws-control">
      {elevated && elevation && <ElevationLine role={elevation.role} left={left} onEnd={elevation.onEnd} />}
      <WorkspaceControl workspace={workspace} user={user} machine={machine} menu={wsMenu} />
    </div>
  );

  const sidebar = (
    <nav aria-label={shell.navLabel} className="side-nav">
      <div className={cx('side-top', scrolled && 'scrolled')}>
        <Link className="side-brand" to={to('')} aria-label={shell.home(brand.productName)}>
          {brand.logo !== null && <span className="side-logo">{brand.logo}</span>}
          <span className="side-product">{brand.productName}</span>
        </Link>
        <button ref={toggleRef} type="button" className="side-btn" aria-label={shell.collapse} aria-keyshortcuts="Meta+\ Control+\" onClick={toggleCollapsed}>
          <Icon name="collapse" />
        </button>
      </div>
      <div className="nav-scroll" onScroll={onNavScroll}>
        {navLoading ? <NavSkeleton /> : sections.map((s) => <NavGroup key={s.id} section={s} activeId={activeId} badges={badges} />)}
      </div>
      {footer}
      {menu}
    </nav>
  );

  const railItem = (e: NavEntry) => {
    const b = badges[e.id];
    const waiting = b?.waiting ? b.count : 0;
    const count = b && !b.waiting ? b.count : 0;
    const label = shell.railItem(e.label, waiting, count);
    return (
      <NavLink key={e.id} to={to(e.path)} end={exact(e)} className="rail-btn" aria-label={label} data-tip={label}>
        <Icon d={e.icon} />
        {b && b.count > 0 && <span className={cx('rail-dot', b.waiting && 'wait')} aria-hidden="true" />}
      </NavLink>
    );
  };
  const rail = (
    <nav aria-label={shell.navLabel} className="side-nav">
      <div className="side-top">
        <button ref={toggleRef} type="button" className="rail-btn" aria-label={shell.expand} data-tip={shell.expand} aria-keyshortcuts="Meta+\ Control+\" onClick={toggleCollapsed}>
          <Icon name="expand" />
        </button>
      </div>
      <div className="nav-scroll">
        {!navLoading &&
          sections.map((s, i) => (
            <div key={s.id} className="rail-group" role="group" aria-label={s.name}>
              {i > 0 && <span className="rail-div" aria-hidden="true" />}
              {s.entries.filter((e) => !e.sub).map(railItem)}
            </div>
          ))}
      </div>
      {hasMenu && (
        <div className="ws-control">
          <button
            id={wsMenu.buttonId}
            type="button"
            className="rail-btn ws"
            aria-haspopup="menu"
            aria-expanded={wsMenu.open}
            aria-controls={wsMenu.open ? wsMenu.menuId : undefined}
            aria-label={machine !== null ? shell.local.control(machine) : shell.workspace.control(workspace?.name ?? '')}
            aria-keyshortcuts="Meta+O Control+O"
            onClick={wsMenu.toggle}
          >
            {workspace && !local ? (
              <WorkspaceMark workspace={workspace} size="md" user={user} />
            ) : (
              <span className="ws-mark md machine" aria-hidden="true">
                <Icon name="machine" size={14} />
              </span>
            )}
          </button>
        </div>
      )}
      {menu}
    </nav>
  );

  const crumbs: { readonly text: string; readonly to: string | null }[] = [];
  if (trail.mode !== 'full') {
    if (machine !== null) crumbs.push({ text: machine, to: to('') });
    else if (workspace) crumbs.push({ text: workspace.name, to: to('') });
  }
  if (trail.crumbs !== null) for (const c of trail.crumbs) crumbs.push({ text: c.text, to: c.to ?? null });
  else if (active) crumbs.push({ text: active.entry.label, to: null });

  return (
    <PageChromeContext.Provider value={chrome}>
    <WorkspaceMenuContext.Provider value={wsMenuControl}>
    <div ref={rootRef} className="x app-shell" data-collapsed={collapsed || undefined}>
      <a className="skip-link" href={`#${mainId}`} onClick={skipToMain}>
        {shell.skip}
      </a>
      {collapsed ? rail : sidebar}
      <div className="app-body">
        <header className="top-bar">
          {fetching > 0 && <span className="topbar-progress" role="progressbar" aria-label={shell.loadingData} />}
          <nav className="top-crumbs" aria-label={shell.breadcrumb}>
            {crumbs.map((c, i) => {
              const last = i === crumbs.length - 1;
              return (
                <span key={`${i}-${c.text}`} className="row">
                  {last ? (
                    <span aria-current="page">{c.text}</span>
                  ) : (
                    <>
                      {c.to !== null ? <Link to={c.to}>{c.text}</Link> : <span>{c.text}</span>}
                      <span className="sep" aria-hidden="true">
                        /
                      </span>
                    </>
                  )}
                </span>
              );
            })}
          </nav>
          {topBarStart !== undefined && <span className="top-note">{topBarStart}</span>}
          <div className="top-actions" role="group" aria-label={shell.pageActions}>
            <span ref={setSlot} className="row page-actions" />
            {topBarActions}
          </div>
          <div className="top-tools">
            <button type="button" className="top-search" aria-label={shell.searchLabel} aria-keyshortcuts="Meta+K Control+K" onClick={() => setPaletteOpen(true)}>
              <Icon name="search" size={16} />
              <span>{shell.search}</span>
              <kbd aria-hidden="true">{shell.searchKey}</kbd>
            </button>
            {!local && newItems.length > 0 && (
              <button id={newMenu.buttonId} type="button" className="top-icon" aria-label={shell.newMenu} aria-haspopup="menu" aria-expanded={newMenu.open} aria-controls={newMenu.open ? newMenu.menuId : undefined} onClick={newMenu.toggle}>
                <Icon name="plus" />
              </button>
            )}
            {bell}
            {profileUser !== undefined && (
              <button
                id={profileMenu.buttonId}
                type="button"
                className={`avatar md top-avatar a${avatarFill(profileUser.name)}`}
                aria-label={shell.profile.button(profileUser.name)}
                aria-haspopup="menu"
                aria-expanded={profileMenu.open}
                aria-controls={profileMenu.open ? profileMenu.menuId : undefined}
                onClick={profileMenu.toggle}
              >
                {profileUser.initials}
              </button>
            )}
          </div>
          {newMenu.mounted && <NewMenu items={newItems} menu={newMenu} placement="below" />}
          {profileMenu.mounted && profileUser !== undefined && (
            <ProfileMenu user={profileUser} links={links} {...(onSignOut ? { onSignOut } : {})} {...(onSwitchAccount ? { onSwitchAccount } : {})} theme={themeNow} onTheme={chooseTheme} menu={profileMenu} />
          )}
        </header>
        {banner !== undefined && banner !== null && banner !== false && <div className="shell-banner">{banner}</div>}
        <main className="main" id={mainId} tabIndex={-1} key={screenKey}>
          {children}
        </main>
      </div>
      <ShellPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} sections={sections} />
    </div>
    </WorkspaceMenuContext.Provider>
    </PageChromeContext.Provider>
  );
}
