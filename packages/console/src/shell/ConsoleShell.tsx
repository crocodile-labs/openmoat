// The console's frame (the Final design's chapter 0, F-0-1 … F-0-6): a quiet sidebar with
// collapse, the bell and New at the top, "Search ⌘K", the five folding sections (Inbox
// first), and one bottom-left control for the workspace and the person; its 56px rail
// when collapsed; a 44px top bar with the breadcrumb and quiet actions; and the host's
// optional `banner`, full width under the top bar (F-7-3, F-7-6, F-7-7). A page opens the
// workspace menu with `useWorkspaceMenu().open()` (F-2-5). Local mode
// keeps the same frame, names this machine at the bottom, and has no bell, New or
// workspace list.
//
// Keyboard: ⌘K (Ctrl+K) opens the palette, ⌘\ collapses or expands the sidebar, ⌘O opens
// the workspace menu, Escape closes what is open and gives focus back to its opener.
//
// `<main key={screenKey}>` remounts the screen when the screen changes: each screen starts
// fresh (its filters, its selection, its focus). The key is the cache scope (the
// organisation) plus the path inside the console's mount, not the whole address: a host
// that forwards one workspace's old address to its new one keeps the screen, while
// another organisation's scope always starts it afresh.

import { useIsFetching } from '@tanstack/react-query';
import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Link, NavLink, useLocation } from 'react-router';
import { useBrand } from '../brand';
import { PageChromeContext } from '../components/Parts';
import type { BreadcrumbMode, Crumb } from '../components/Parts';
import { useConsoleKeys, useShellInfo, useThisMachine } from '../data/hooks';
import type { ShellInfo } from '../data/types';
import { cx } from '../lib/cx';
import { useConsoleConfig, useNow, usePath } from '../lib/config';
import { sameOriginHref } from '../lib/href';
import { ICON, Icon } from './icons';
import { shell } from './messages';
import { ELEVATION_H, SIDEBAR_CHROME_H, activeEntry, navFor, openSectionsFor, visibleEntries } from './nav';
import type { NavEntry, NavSection, NavSectionId } from './nav';
import { NewMenu, useNewItems } from './NewMenu';
import { ShellPalette } from './ShellPalette';
import type { ConsoleShellProps, NavBadge, ThemeChoice } from './types';
import { useMenu } from './useMenu';
import { WorkspaceMenuContext } from './menuControl';
import { ElevationLine, LocalMenu, WorkspaceControl, WorkspaceMark, WorkspaceMenu } from './WorkspaceMenu';

export type { ConsoleShellProps, ConsoleUser, NavBadge, ShellElevation, ShellLinks, ShellPermission, ThemeChoice, Workspace, WorkspaceLive, WorkspaceMarkTone } from './types';

function useWindowHeight(): number {
  const [h, setH] = useState(() => (typeof window === 'undefined' ? 900 : window.innerHeight));
  useEffect(() => {
    const on = (): void => setH(window.innerHeight);
    window.addEventListener('resize', on);
    return () => window.removeEventListener('resize', on);
  }, []);
  return h;
}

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

/** Which sections are open: the fold rule's choice, overridden by what the person opened or closed. */
function useOpenSections(sections: readonly NavSection[], activeId: string | null, activeSection: NavSectionId | null, budget: number) {
  const [overrides, setOverrides] = useState<ReadonlyMap<NavSectionId, boolean>>(new Map());
  // Going to a page opens its section (React's "adjusting state while rendering" pattern).
  const [seen, setSeen] = useState(activeSection);
  if (seen !== activeSection) {
    setSeen(activeSection);
    if (activeSection !== null && overrides.get(activeSection) === false) {
      const next = new Map(overrides);
      next.delete(activeSection);
      setOverrides(next);
    }
  }
  const auto = openSectionsFor(sections, activeId, activeSection, budget);
  const isOpen = (id: NavSectionId): boolean => overrides.get(id) ?? auto.has(id);
  const set = (id: NavSectionId, open: boolean): void => setOverrides((was) => new Map(was).set(id, open));
  return { isOpen, toggle: (id: NavSectionId) => set(id, !isOpen(id)), open: (id: NavSectionId) => set(id, true) };
}

function Badge({ badge }: { readonly badge: NavBadge | undefined }) {
  if (!badge || badge.count <= 0) return null;
  return (
    <span className={cx('nav-badge num', badge.waiting && 'wait')} aria-label={badge.waiting ? shell.waitingBadge(badge.count) : shell.countBadge(badge.count)}>
      {badge.count}
    </span>
  );
}

function NavRow({ entry, badge }: { readonly entry: NavEntry; readonly badge: NavBadge | undefined }) {
  const to = usePath();
  return (
    <NavLink to={to(entry.path)} end={entry.path === '' || entry.path === 'analytics'} className={cx('nav-item', entry.sub && 'nav-sub')}>
      {!entry.sub && <Icon d={entry.icon} />}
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

function SectionBlock({ section, first, open, onToggle, activeId, badges }: { readonly section: NavSection; readonly first: boolean; readonly open: boolean; readonly onToggle: () => void; readonly activeId: string | null; readonly badges: Readonly<Record<string, NavBadge>> }) {
  const id = useId();
  const waiting = section.entries.reduce((n, e) => n + (badges[e.id]?.waiting ? badges[e.id]?.count ?? 0 : 0), 0);
  return (
    <>
      <button type="button" className={cx('nav-sec', first && 'first')} aria-expanded={open} aria-controls={id} onClick={onToggle}>
        <span>{section.name}</span>
        <Icon name={open ? 'chevd' : 'chevr'} size={12} strokeWidth={2} />
        {!open && <Badge badge={waiting > 0 ? { count: waiting, waiting: true } : undefined} />}
      </button>
      <div id={id} hidden={!open}>
        {open && visibleEntries(section, activeId).map((e) => <NavRow key={e.id} entry={e} badge={badges[e.id]} />)}
      </div>
    </>
  );
}

function NavSkeleton() {
  return (
    <div role="status" aria-label={shell.loadingNav}>
      {[5, 6, 5].map((rows, s) => (
        <div key={s}>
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

const SECTION_ICON: Partial<Record<NavSectionId, string>> = { identity: ICON.members, settings: ICON.settings };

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
  const { workspace, user, links = {}, permissions, bellCount, onOpenNotifications, elevation, navLoading = false, hiddenNav, navBadges, extraNav = [], machineName, topBarActions, topBarStart, banner, theme, onThemeChange, children } = props;
  const { mode, base, capabilities } = useConsoleConfig();
  const brand = useBrand();
  const info = useShellInfo();
  const keys = useConsoleKeys();
  // Only this workspace's requests: a host's other queries on the same client do not count.
  const fetching = useIsFetching({ queryKey: keys.all() });
  const location = useLocation();
  const to = usePath();
  const now = useNow(1000);
  const height = useWindowHeight();
  const rootRef = useRef<HTMLDivElement>(null);
  const toggleRef = useRef<HTMLButtonElement>(null);
  const moveFocusToToggle = useRef(false);
  const [collapsed, setCollapsed] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [themeNow, chooseTheme] = useTheme(theme, onThemeChange);
  const wsMenu = useMenu();
  const newMenu = useMenu();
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
  const groups = useOpenSections(sections, activeId, active?.section ?? null, height - SIDEBAR_CHROME_H - (elevated ? ELEVATION_H : 0));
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
  const menu = !wsMenu.open ? null : local ? (
    <LocalMenu machine={machine ?? ''} theme={themeNow} onTheme={chooseTheme} menu={wsMenu} placement={menuPlacement} />
  ) : workspace ? (
    <WorkspaceMenu {...props} current={workspace} menu={wsMenu} placement={menuPlacement} />
  ) : null;

  const bell = (cls: 'side-btn' | 'rail-btn') => {
    const label = shell.notifications(bellCount ?? 0);
    const count =
      bellCount !== undefined && bellCount > 0 ? (
        <span className={cls === 'side-btn' ? 'side-count' : 'rail-count'} aria-hidden="true">
          {bellCount}
        </span>
      ) : null;
    const tip = cls === 'rail-btn' ? { 'data-tip': label } : {};
    if (bellHref !== null) {
      return (
        <Link
          className={cls}
          to={bellHref}
          aria-label={label}
          {...tip}
          onClick={(e) => {
            if (onOpenNotifications && e.button === 0 && !e.metaKey && !e.ctrlKey && !e.shiftKey) {
              e.preventDefault();
              onOpenNotifications();
            }
          }}
        >
          <Icon name="bell" />
          {count}
        </Link>
      );
    }
    return (
      <button type="button" className={cls} aria-label={label} {...tip} onClick={onOpenNotifications}>
        <Icon name="bell" />
        {count}
      </button>
    );
  };
  const newButton = (cls: 'side-btn' | 'rail-btn') => (
    <button id={newMenu.buttonId} type="button" className={cls} aria-label={shell.newMenu} aria-haspopup="menu" aria-expanded={newMenu.open} aria-controls={newMenu.open ? newMenu.menuId : undefined} onClick={newMenu.toggle} {...(cls === 'rail-btn' ? { 'data-tip': shell.newMenu } : {})}>
      <Icon name="new" />
    </button>
  );
  const searchLabel = shell.searchLabel;

  const sidebar = (
    <nav aria-label={shell.navLabel} className="side-nav">
      <div className="side-top">
        <button ref={toggleRef} type="button" className="side-btn" aria-label={shell.collapse} aria-keyshortcuts="Meta+\ Control+\" onClick={toggleCollapsed}>
          <Icon name="collapse" />
        </button>
        <span className="grow" />
        {showBell && bell('side-btn')}
        {!local && newItems.length > 0 && newButton('side-btn')}
      </div>
      <button type="button" className="nav-search" aria-label={searchLabel} aria-keyshortcuts="Meta+K Control+K" onClick={() => setPaletteOpen(true)}>
        <Icon name="search" size={16} />
        <span>{shell.search}</span>
        <kbd aria-hidden="true">{shell.searchKey}</kbd>
      </button>
      <div className="nav-scroll">
        {navLoading ? (
          <NavSkeleton />
        ) : (
          sections.map((s, i) => (
            <SectionBlock key={s.id} section={s} first={i === 0} open={groups.isOpen(s.id)} onToggle={() => groups.toggle(s.id)} activeId={activeId} badges={badges} />
          ))
        )}
      </div>
      {hasMenu && (
        <div className="ws-control">
          {elevated && elevation && <ElevationLine role={elevation.role} left={left} onEnd={elevation.onEnd} />}
          <WorkspaceControl workspace={workspace} user={user} machine={machine} menu={wsMenu} />
        </div>
      )}
      {newMenu.open && <NewMenu items={newItems} menu={newMenu} placement="below" />}
      {menu}
    </nav>
  );

  const railItem = (e: NavEntry) => {
    const b = badges[e.id];
    const waiting = b?.waiting ? b.count : 0;
    const count = b && !b.waiting ? b.count : 0;
    const label = shell.railItem(e.label, waiting, count);
    return (
      <NavLink key={e.id} to={to(e.path)} end={e.path === '' || e.path === 'analytics'} className="rail-btn" aria-label={label} data-tip={label}>
        <Icon d={e.icon} />
        {b && b.count > 0 && (
          <span className={cx('rail-count', b.waiting && 'wait')} aria-hidden="true">
            {b.count}
          </span>
        )}
      </NavLink>
    );
  };
  const rail = (
    <nav aria-label={shell.navLabel} className="side-nav">
      <button ref={toggleRef} type="button" className="rail-btn" aria-label={shell.expand} data-tip={shell.expand} aria-keyshortcuts="Meta+\ Control+\" onClick={toggleCollapsed}>
        <Icon name="expand" />
      </button>
      {showBell && bell('rail-btn')}
      {!local && newItems.length > 0 && newButton('rail-btn')}
      <button type="button" className="rail-btn" aria-label={searchLabel} data-tip={searchLabel} aria-keyshortcuts="Meta+K Control+K" onClick={() => setPaletteOpen(true)}>
        <Icon name="search" />
      </button>
      {!navLoading &&
        sections.map((s) => (
          <div key={s.id} className="rail-group">
            <span className="rail-div" aria-hidden="true" />
            {groups.isOpen(s.id)
              ? s.entries.filter((e) => !e.sub).map(railItem)
              : s.entries[0] && (
                  <button
                    type="button"
                    className="rail-btn"
                    aria-label={shell.railSection(s.name)}
                    data-tip={shell.railSection(s.name)}
                    onClick={() => {
                      groups.open(s.id);
                      setCollapsed(false);
                    }}
                  >
                    <Icon d={SECTION_ICON[s.id] ?? s.entries[0].icon} />
                  </button>
                )}
          </div>
        ))}
      {hasMenu && (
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
              <Icon name="machine" size={16} />
            </span>
          )}
        </button>
      )}
      {newMenu.open && <NewMenu items={newItems} menu={newMenu} placement="beside-top" />}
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
        </header>
        {banner !== undefined && banner !== null && banner !== false && <div className="shell-banner">{banner}</div>}
        <main className="main" key={screenKey}>
          {children}
        </main>
      </div>
      <ShellPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} sections={sections} />
    </div>
    </WorkspaceMenuContext.Provider>
    </PageChromeContext.Provider>
  );
}
