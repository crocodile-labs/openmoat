// The palette's contents: matches from ConsoleData.search, a few actions, and the pages
// opened last. Opening an item navigates inside the console; nothing here runs a command.

import { useState } from 'react';
import { useLocation, useNavigate } from 'react-router';
import { CommandPalette } from '../components/CommandPalette';
import type { PaletteGroup, PaletteItem } from '../components/CommandPalette';
import { useSearch, useShellInfo } from '../data/hooks';
import type { SearchHit } from '../data/types';
import { copyText } from '../lib/clipboard';
import { useConsoleConfig, usePath } from '../lib/config';
import { shell } from './messages';
import type { NavSection } from './nav';

const p = shell.palette;

function initials(name: string): string {
  return name
    .split(/\s+/)
    .map((w) => w.slice(0, 1).toUpperCase())
    .join('')
    .slice(0, 2);
}

function hitItem(hit: SearchHit, i: number, open: (to: string) => void): PaletteItem {
  const base = { key: `hit-${i}-${hit.to}`, title: hit.title, detail: `${p.kind[hit.kind]} · ${hit.detail}`, onOpen: () => open(hit.to) };
  switch (hit.kind) {
    case 'machine':
      return { ...base, icon: '▣', tone: 'info' };
    case 'approval':
      return { ...base, icon: '?', tone: 'warn' };
    case 'member':
      return { ...base, icon: initials(hit.title), tone: 'person' };
    case 'rule':
      return { ...base, icon: '§', tone: 'grey' };
    case 'session':
      return { ...base, icon: '◷', tone: 'grey' };
  }
}

export function ShellPalette({ open, onClose, enrolCommand, sections }: { readonly open: boolean; readonly onClose: () => void; readonly enrolCommand: string | null; readonly sections: readonly NavSection[] }) {
  const { mode, base } = useConsoleConfig();
  const to = usePath();
  const navigate = useNavigate();
  const location = useLocation();
  const [query, setQuery] = useState('');
  const [copied, setCopied] = useState<string | null>(null);
  const [recent, setRecent] = useState<readonly string[]>([]);
  const search = useSearch(open ? query : '');
  const info = useShellInfo();

  // The pages opened last, newest first; updated while rendering when the path changes.
  const path = location.pathname.slice(base.length).replace(/^\/+/, '').split('/')[0] ?? '';
  if (recent[0] !== path) setRecent([path, ...recent.filter((x) => x !== path)].slice(0, 4));

  const close = (): void => {
    setQuery('');
    setCopied(null);
    onClose();
  };

  const go = (path: string): void => {
    void navigate(to(path));
  };
  const copy = (text: string): void => {
    void copyText(text).then((ok) => setCopied(ok ? text : null));
  };

  const entries = sections.flatMap((s) => s.entries.map((e) => ({ ...e, section: s.name })));
  const actions: PaletteItem[] = [];
  if (enrolCommand !== null) {
    actions.push({ key: 'enrol', title: p.copyEnrol, detail: enrolCommand, icon: '$', tone: 'prompt', copy: enrolCommand, onOpen: () => copy(enrolCommand) });
  }
  if (mode === 'cloud' && entries.some((e) => e.id === 'members')) {
    actions.push({ key: 'invite', title: p.invite, detail: p.inviteDetail, icon: '+', tone: 'grey', onOpen: () => go('members') });
  }
  actions.push({ key: 'explain', title: p.explain, detail: p.explainDetail, icon: 'i', tone: 'grey', copy: p.explainCommand, onOpen: () => copy(p.explainCommand) });

  const pages: PaletteItem[] = recent
    .slice(1)
    .map((path) => entries.find((e) => e.path === path))
    .filter((e): e is NonNullable<typeof e> => e !== undefined)
    .slice(0, 2)
    .map((e) => ({
      key: `page-${e.id}`,
      title: e.label,
      detail: e.id === 'approvals' && info.data ? shell.waitingBadge(info.data.approvalsWaiting) : e.section,
      icon: e.id === 'approvals' ? '✓' : '›',
      tone: e.id === 'approvals' ? 'ok' : 'grey',
      onOpen: () => go(e.path),
    }));

  const groups: PaletteGroup[] = [];
  if (query.trim() !== '') groups.push({ name: p.matches(query.trim()), items: (search.data ?? []).map((h, i) => hitItem(h, i, go)) });
  groups.push({ name: p.actions, items: actions });
  groups.push({ name: p.recent, items: pages });

  return (
    <CommandPalette
      open={open}
      onClose={close}
      query={query}
      onQueryChange={setQuery}
      groups={groups}
      onCopy={copy}
      labels={{
        dialog: p.dialog,
        input: p.input,
        esc: p.esc,
        hintEnterShort: p.enter,
        hintCopyShort: p.copyHint,
        footer: p.footer,
        footerAside: copied !== null ? p.copied(copied) : p.aside,
        empty: p.empty,
      }}
    />
  );
}
