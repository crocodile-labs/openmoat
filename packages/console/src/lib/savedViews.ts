// A person's saved filters for a list page ("Save current filters", F-5-6). For now they
// live in this browser only, under the workspace's cache scope and the person, so another
// workspace or another person on the same browser does not see them; the page says so.
// A view holds the page's filters as they appear in the address, nothing else.

import { useCallback, useState } from 'react';
import { useConsoleKeys } from '../data/hooks';
import { useConsoleConfig } from './config';

export interface SavedView {
  readonly id: string;
  readonly name: string;
  /** The filters, as the address's query string (`agent=Codex&risk=high`). */
  readonly query: string;
}

const MAX_VIEWS = 20;

function read(key: string): SavedView[] {
  try {
    const raw = window.localStorage.getItem(key);
    const parsed: unknown = raw === null ? [] : JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((v): v is SavedView => typeof v === 'object' && v !== null && typeof (v as SavedView).id === 'string' && typeof (v as SavedView).name === 'string' && typeof (v as SavedView).query === 'string')
      .slice(0, MAX_VIEWS);
  } catch {
    return [];
  }
}

function write(key: string, views: readonly SavedView[]): boolean {
  try {
    window.localStorage.setItem(key, JSON.stringify(views));
    return true;
  } catch {
    return false;
  }
}

/** The views a person saved for `page` in this browser, and how to add and remove one. */
export function useSavedViews(page: string) {
  const { viewer } = useConsoleConfig();
  const keys = useConsoleKeys();
  const key = `openmoat-console:saved-views:${JSON.stringify(keys.all())}:${viewer ?? 'anyone'}:${page}`;
  const [state, setState] = useState(() => ({ key, views: read(key) }));
  // Another workspace or person: read their own list.
  const views = state.key === key ? state.views : read(key);
  if (state.key !== key) setState({ key, views });
  const save = useCallback(
    (name: string, query: string): boolean => {
      const next = [...read(key).filter((v) => v.query !== query), { id: `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`, name, query }].slice(-MAX_VIEWS);
      const ok = write(key, next);
      if (ok) setState({ key, views: next });
      return ok;
    },
    [key],
  );
  const remove = useCallback(
    (id: string): void => {
      const next = read(key).filter((v) => v.id !== id);
      if (write(key, next)) setState({ key, views: next });
    },
    [key],
  );
  return { views, save, remove };
}
