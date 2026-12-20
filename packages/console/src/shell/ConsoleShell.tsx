// The console's frame. The sidebar is 240px and grey: a fixed 56px top row with the
// product's mark and name and the collapse button; the page list in flat groups (the
// daily pages, then You, Policy and Team under 12px labels; Team's Governance and Audit
// open to show their pages), which alone scrolls; and a fixed footer with the workspace
// (its mark and name) that opens the workspace menu. Collapsed, it is a rail of icons,
// each with its name for screen readers and as a tip. The 56px top bar holds the
// workspace's name, which opens the switcher, a page's own trail, its quiet actions,
// Search, the bell and the person's avatar, which opens the profile menu. The host's
// optional `banner` runs full width under the top bar. A page opens the switcher with
// `useWorkspaceMenu().open()`.
//
// Local mode keeps the same frame: the top bar and the footer name this machine, and the
// footer's menu holds Appearance, Help and how to stop; there is no switcher, bell or avatar.
//
// Keyboard: a skip link leads to the page; ⌘K (Ctrl+K) opens the palette, ⌘\ collapses
// or expands the sidebar, ⌘O opens the switcher (this machine's menu locally), Escape
// closes what is open and gives focus back to its opener.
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
import { PageChromeContext } from '../components/Parts';
import type { BreadcrumbMode, Crumb } from '../components/Parts';
import { useConsoleKeys, useShellInfo, useThisMachine } from '../data/hooks';
import type { ShellInfo } from '../data/types';
import { cx } from '../lib/cx';
import { useConsoleConfig, useNow, usePath } from '../lib/config';
import { sameOriginHref } from '../lib/href';
import { Icon } from './icons';
import { shell } from './messages';
import { activeEntry, navFor, sectionEntries } from './nav';
import type { NavEntry, NavFolder, NavSection } from './nav';
import { ShellPalette } from './ShellPalette';
import { documentTitle, titleNames, titleProduct } from './title';
import type { ConsoleShellProps, NavBadge, ThemeChoice } from './types';
import { useMenu } from './useMenu';
import { WorkspaceMenuContext } from './menuControl';
import { ElevationLine, LocalMenu, ProfileMenu, SHORTCUT_O, WorkspaceControl, WorkspaceMenu, WorkspaceSwitcher } from './WorkspaceMenu';

export type { ConsoleShellProps, ConsoleUser, NavBadge, ShellElevation, ShellLinks, ShellPermission, ThemeChoice, Workspace, WorkspaceMarkTone } from './types';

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
    <span className="nav-badge num" aria-label={badge.waiting ? shell.waitingBadge(badge.count) : shell.countBadge(badge.count)}>
      {badge.count}
    </span>
  );
}

/** Whether a row's link matches only its own path: the Overview (the home, ""), and Analytics, whose Usage page is not its row. */
function exact(e: NavEntry): boolean {
  return e.path === '' || e.path === 'analytics';
}

/**
 * A row's address without a trailing slash, so the Overview's row (`base/`) matches the
 * workspace's own address (`/acme`) as well as `/acme/`.
 */
function rowHref(to: (path: string) => string, path: string): string {
  const href = to(path);
  return href.length > 1 ? href.replace(/\/$/, '') : href;
}

/** A page's row; inside a folder it has no icon and sits under the folder's name. */
function NavRow({ entry, badge, sub = false }: { readonly entry: NavEntry; readonly badge: NavBadge | undefined; readonly sub?: boolean }) {
  const to = usePath();
  return (
    <NavLink to={rowHref(to, entry.path)} end={exact(entry)} className={cx('nav-item', sub && 'nav-sub')}>
      {!sub && <Icon d={entry.icon} size={16} />}
      <span className="nav-label">{entry.label}</span>
      <Badge badge={badge} />
    </NavLink>
  );
}

/** Governance, Audit: a button that shows or hides its pages; open from the start while one of them is the page. */
function NavFolderRow({ folder, activeId, badges }: { readonly folder: NavFolder; readonly activeId: string | null; readonly badges: Readonly<Record<string, NavBadge>> }) {
  const listId = useId();
  const holdsActive = folder.entries.some((e) => e.id === activeId);
  const [state, setState] = useState({ open: holdsActive, holdsActive });
  // Arriving at one of its pages from elsewhere opens it; leaving keeps it as it was.
  if (state.holdsActive !== holdsActive) setState({ open: state.open || holdsActive, holdsActive });
  const { open } = state;
  return (
    <>
      <button type="button" className="nav-item nav-folder" aria-expanded={open} aria-controls={listId} onClick={() => setState({ open: !open, holdsActive })}>
        <Icon d={folder.icon} size={16} />
        <span className="nav-label">{folder.label}</span>
        <span className="nav-chev">
          <Icon name="chevr" size={14} strokeWidth={2} />
        </span>
      </button>
      <div id={listId} className="nav-folder-list" hidden={!open}>
        {folder.entries.map((e) => (
          <NavRow key={e.id} entry={e} badge={badges[e.id]} sub />
        ))}
      </div>
    </>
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
      {section.items.map((item) => {
        switch (item.kind) {
          case 'page':
            return <NavRow key={item.id} entry={item} badge={badges[item.id]} />;
          case 'folder':
            return <NavFolderRow key={item.id} folder={item} activeId={activeId} badges={badges} />;
        }
      })}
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

export function ConsoleShell(props: ConsoleShellProps) {
  const { workspace, user, links = {}, permissions, bellCount, onOpenNotifications, elevation, navLoading = false, hiddenNav, navBadges, machineName, topBarActions, topBarStart, banner, theme, onThemeChange, onSignOut, children } = props;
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
  const [themeNow, chooseTheme] = useTheme(theme, onThemeChange);
  const wsMenu = useMenu();
  const switcher = useMenu();
  const profileMenu = useMenu();
  // A page's quiet actions render into this slot; its trail replaces the nav row's name.
  const [slot, setSlot] = useState<HTMLSpanElement | null>(null);
  const [trail, setTrailState] = useState<{ readonly crumbs: readonly Crumb[] | null; readonly mode: BreadcrumbMode }>({ crumbs: null, mode: 'after-workspace' });
  const setTrail = useCallback((crumbs: readonly Crumb[] | null, mode: BreadcrumbMode = 'after-workspace') => setTrailState({ crumbs, mode }), []);
  const chrome = useMemo(() => ({ slot, setTrail }), [slot, setTrail]);
  const local = mode === 'local';
  const thisMachine = useThisMachine(local && machineName === undefined);
  const machine = local ? (machineName ?? thisMachine.data ?? shell.local.fallbackName) : null;

  const sections = navFor(mode, {
    kind: workspace?.kind ?? 'team',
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
  const screenKey = `${JSON.stringify(keys.all())}/${path}`;
  const bellHref = sameOriginHref(links.notifications);
  const showBell = !local && (bellHref !== null || onOpenNotifications !== undefined);
  const hasMenu = local || workspace !== undefined;
  const hasSwitcher = !local && workspace !== undefined;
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

  // ⌘O and a page's `useWorkspaceMenu().open()` open the switcher, or locally this machine's menu.
  const showWsMenu = hasSwitcher ? switcher.show : wsMenu.show;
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
    <WorkspaceMenu links={links} {...(permissions ? { permissions } : {})} {...(onSignOut ? { onSignOut } : {})} current={workspace} menu={wsMenu} placement={menuPlacement} />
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
      <WorkspaceControl workspace={workspace} machine={machine} menu={wsMenu} rail={false} />
    </div>
  );

  const sidebar = (
    <nav aria-label={shell.navLabel} className="side-nav">
      <div className="side-top">
        <Link className="side-brand" to={to('')} aria-label={shell.home(brand.productName)}>
          {brand.logo !== null && <span className="side-logo">{brand.logo}</span>}
          <span className="side-product">{brand.productName}</span>
        </Link>
        <button ref={toggleRef} type="button" className="side-btn" aria-label={shell.collapse} aria-keyshortcuts="Meta+\ Control+\" onClick={toggleCollapsed}>
          <Icon name="collapse" />
        </button>
      </div>
      <div className="nav-scroll">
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
      <NavLink key={e.id} to={rowHref(to, e.path)} end={exact(e)} className="rail-btn" aria-label={label} data-tip={label}>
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
              {sectionEntries(s).map(railItem)}
            </div>
          ))}
      </div>
      {hasMenu && (
        <div className="ws-control">
          <WorkspaceControl workspace={workspace} machine={machine} menu={wsMenu} rail />
        </div>
      )}
      {menu}
    </nav>
  );

  // In Cloud the workspace's name opens the switcher and a page's own trail follows it; a
  // nav page has none, its row already says where it is. Locally the trail starts at this
  // machine and ends at the page.
  const crumbs: { readonly text: string; readonly to: string | null }[] = [];
  const startsAtWorkspace = trail.mode !== 'full';
  if (startsAtWorkspace && machine !== null) crumbs.push({ text: machine, to: to('') });
  if (trail.crumbs !== null) for (const c of trail.crumbs) crumbs.push({ text: c.text, to: c.to ?? null });
  else if (local && active) crumbs.push({ text: active.entry.label, to: null });
  const showSwitcher = hasSwitcher && startsAtWorkspace && workspace !== undefined;
  const tabTitle = documentTitle({ names: titleNames(path, trail.crumbs), workspace: local ? null : (workspace?.name ?? null), product: titleProduct(mode, brand.productName) });
  useEffect(() => {
    if (tabTitle !== null) document.title = tabTitle;
  }, [tabTitle]);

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
          {showSwitcher && (
            <button
              id={switcher.buttonId}
              type="button"
              className="top-workspace"
              aria-label={shell.workspace.switcher}
              aria-haspopup="menu"
              aria-expanded={switcher.open}
              aria-controls={switcher.open ? switcher.menuId : undefined}
              aria-keyshortcuts={SHORTCUT_O}
              onClick={switcher.toggle}
            >
              {workspace.name}
              <Icon name="chevud" size={14} strokeWidth={2} />
            </button>
          )}
          {switcher.mounted && workspace !== undefined && (
            <WorkspaceSwitcher
              current={workspace}
              links={links}
              {...(props.workspaces ? { workspaces: props.workspaces } : {})}
              {...(props.onSwitchWorkspace ? { onSwitchWorkspace: props.onSwitchWorkspace } : {})}
              {...(props.onSsoStepUp ? { onSsoStepUp: props.onSsoStepUp } : {})}
              menu={switcher}
            />
          )}
          {crumbs.length > 0 && (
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
          )}
          {topBarStart !== undefined && <span className="top-note">{topBarStart}</span>}
          <div className="top-actions" role="group" aria-label={shell.pageActions}>
            <span ref={setSlot} className="row page-actions" />
            {topBarActions}
          </div>
          <div className="top-tools">
            <button type="button" className="top-search" aria-label={shell.searchLabel} aria-keyshortcuts="Meta+K Control+K" onClick={() => setPaletteOpen(true)}>
              <Icon name="search" size={16} />
              <span>{shell.search}</span>
            </button>
            {bell}
            {profileUser !== undefined && (
              <button
                id={profileMenu.buttonId}
                type="button"
                className="avatar top-avatar"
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
          {profileMenu.mounted && profileUser !== undefined && (
            <ProfileMenu user={profileUser} links={links} menu={profileMenu} />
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
