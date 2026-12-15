// A note a person dismissed ("Setup is complete."): kept in this browser, under the
// workspace's cache scope and the person, as saved views are (savedViews.ts), so another
// workspace or another person on the same browser still sees it.

import { useCallback, useState } from 'react';
import { useConsoleKeys } from '../data/hooks';
import { useConsoleConfig } from './config';

/** The notes a person can dismiss. */
export type DismissibleNote = 'setup-complete';

const DISMISSED = '1';

function readDismissed(key: string): boolean {
  try {
    return window.localStorage.getItem(key) === DISMISSED;
  } catch {
    return false;
  }
}

/**
 * Whether `note` was dismissed here, and how to dismiss it. Dismissing answers whether the
 * browser kept it; one that keeps nothing still hides it until the page is left.
 */
export function useDismissed(note: DismissibleNote): readonly [boolean, () => boolean] {
  const { viewer } = useConsoleConfig();
  const keys = useConsoleKeys();
  const key = `openmoat-console:dismissed:${JSON.stringify(keys.all())}:${viewer ?? 'anyone'}:${note}`;
  const [state, setState] = useState(() => ({ key, dismissed: readDismissed(key) }));
  const dismissed = state.key === key ? state.dismissed : readDismissed(key);
  if (state.key !== key) setState({ key, dismissed });
  const dismiss = useCallback((): boolean => {
    setState({ key, dismissed: true });
    try {
      window.localStorage.setItem(key, DISMISSED);
      return true;
    } catch {
      // Storage refused (private mode, quota): hidden for this visit only.
      return false;
    }
  }, [key]);
  return [dismissed, dismiss] as const;
}
