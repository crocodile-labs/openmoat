// The palette's contents: the console's pages that match, then what
// ConsoleData.search finds, grouped as machines, people, sessions, rules and approvals.
// Search runs on this workspace's ConsoleData under its cache scope, so it never shows
// another workspace's results; it lists only what the data returns, so results the role
// cannot see are left out, never shown locked. Opening an item navigates inside the
// console; nothing here runs a command.

import { useState } from 'react';
import { useNavigate } from 'react-router';
import { CommandPalette } from '../components/CommandPalette';
import type { PaletteGroup, PaletteItem } from '../components/CommandPalette';
import { useSearch } from '../data/hooks';
import type { SearchHit, SearchKind } from '../data/types';
import { useConsoleConfig, usePath } from '../lib/config';
import { ICON } from './icons';
import { shell } from './messages';
import { sectionEntries } from './nav';
import type { NavSection } from './nav';

const p = shell.palette;
const KINDS: readonly SearchKind[] = ['machine', 'member', 'session', 'rule', 'approval'];
const KIND_ICON: Record<SearchKind, string> = {
  machine: ICON.machine,
  member: ICON.user,
  session: ICON.session,
  rule: ICON.rule,
  approval: ICON.approvals,
};

export function ShellPalette({ open, onClose, sections }: { readonly open: boolean; readonly onClose: () => void; readonly sections: readonly NavSection[] }) {
  const { mode, workspaceName } = useConsoleConfig();
  const to = usePath();
  const navigate = useNavigate();
  const [query, setQuery] = useState('');
  const q = query.trim();
  const search = useSearch(open ? q : '');

  const close = (): void => {
    setQuery('');
    onClose();
  };
  const item = (key: string, title: string, detail: string, icon: string, path: string, mono = false): PaletteItem => {
    const href = to(path);
    return { key, title, detail, icon, href, mono, onOpen: () => void navigate(href) };
  };

  const pages = sections
    .flatMap((s) => sectionEntries(s).map((e) => ({ e, section: s.name })))
    .filter(({ e }) => q === '' || e.label.toLowerCase().includes(q.toLowerCase()))
    .map(({ e, section }) => item(`page-${e.id}`, e.label, section, e.icon, e.path));
  const hits: readonly SearchHit[] = q === '' ? [] : (search.data ?? []);
  const groups: PaletteGroup[] = [
    { name: p.groups.page, items: pages },
    ...KINDS.map((kind) => ({
      name: p.groups[kind],
      items: hits.filter((h) => h.kind === kind).map((h, i) => item(`${kind}-${i}-${h.to}`, h.title, h.detail, KIND_ICON[kind], h.to, kind === 'session')),
    })),
  ];
  const where = mode === 'cloud' && workspaceName !== null ? p.emptyBody(workspaceName) : p.emptyBodyLocal;
  const searching = q !== '' && search.isFetching;

  return (
    <CommandPalette
      open={open}
      onClose={close}
      query={query}
      onQueryChange={setQuery}
      groups={groups}
      onOpenInNewTab={(it) => window.open(it.href, '_blank', 'noopener')}
      labels={{
        dialog: p.dialog,
        input: p.input,
        results: p.results,
        esc: p.esc,
        enterKey: p.keyEnter,
        footer: (
          <>
            <span>
              <kbd className="kbd">{p.keyUp}</kbd>
              <kbd className="kbd">{p.keyDown}</kbd> {p.move}
            </span>
            <span>
              <kbd className="kbd">{p.keyEnter}</kbd> {p.open}
            </span>
            <span>
              <kbd className="kbd">{p.keyCmd}</kbd>
              <kbd className="kbd">{p.keyEnter}</kbd> {p.newTab}
            </span>
          </>
        ),
      }}
      empty={
        searching ? null : (
          <div className="palette-empty" role="status">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true">
              <path d={ICON.search} />
            </svg>
            <strong>{p.emptyTitle(q)}</strong>
            <span>{where}</span>
          </div>
        )
      }
    />
  );
}
